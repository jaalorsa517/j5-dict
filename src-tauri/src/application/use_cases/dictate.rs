use std::sync::{Arc, Mutex};

use chrono::Utc;

use crate::application::ports::{
    ActiveContextPort, AppError, AudioCapturePort, DictationUiEvent, InjectionOutcome,
    SecretStorePort, SpeechToTextPort, StoragePort, TextInjectorPort, TextRefinerPort, UiEventPort,
    VoiceActivityPort,
};
use crate::application::state_machine::{ActiveSessionContext, SessionState};
use crate::domain::entities::{DictationMode, DictationPhase, DictationRecord};
use crate::domain::glossary::{
    build_static_llm_system_prompt, build_stt_glossary_prompt, filter_terms_for_categories,
};
use crate::domain::phonetic::apply_vocabulary_corrections;

const STT_PROMPT_MAX_TERMS: usize = 30;
const STT_PROMPT_MAX_CHARS: usize = 560;

pub struct DictationUseCase {
    state: Mutex<SessionState>,
    audio: Arc<dyn AudioCapturePort>,
    vad: Arc<dyn VoiceActivityPort>,
    stt: Arc<dyn SpeechToTextPort>,
    refiner: Arc<dyn TextRefinerPort>,
    context: Arc<dyn ActiveContextPort>,
    injector: Arc<dyn TextInjectorPort>,
    storage: Arc<dyn StoragePort>,
    secrets: Arc<dyn SecretStorePort>,
    events: Arc<dyn UiEventPort>,
}

impl DictationUseCase {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        audio: Arc<dyn AudioCapturePort>,
        vad: Arc<dyn VoiceActivityPort>,
        stt: Arc<dyn SpeechToTextPort>,
        refiner: Arc<dyn TextRefinerPort>,
        context: Arc<dyn ActiveContextPort>,
        injector: Arc<dyn TextInjectorPort>,
        storage: Arc<dyn StoragePort>,
        secrets: Arc<dyn SecretStorePort>,
        events: Arc<dyn UiEventPort>,
    ) -> Self {
        Self {
            state: Mutex::new(SessionState::Idle),
            audio,
            vad,
            stt,
            refiner,
            context,
            injector,
            storage,
            secrets,
            events,
        }
    }

    pub fn current_phase(&self) -> DictationPhase {
        self.state
            .lock()
            .map(|s| s.phase())
            .unwrap_or(DictationPhase::Error)
    }

    pub fn is_recording(&self) -> bool {
        self.state
            .lock()
            .map(|s| s.is_recording())
            .unwrap_or(false)
    }

    /// Inicia captura de micrófono, resuelve el perfil por `.exe` activo y dispara pre-warm a oMLX.
    pub async fn start_dictation(
        &self,
        mode_override: Option<DictationMode>,
    ) -> Result<(), AppError> {
        let target_window = self.context.snapshot_active_window();
        let profiles = self.storage.list_profiles()?;
        let default_mode = self
            .storage
            .load_settings()
            .map(|s| s.default_mode)
            .unwrap_or(DictationMode::FastLiteral);

        let matched_profile = profiles
            .into_iter()
            .find(|p| p.matches_process(&target_window.process_name));

        let (profile_name, effective_mode, allowed_categories, style_prompt) =
            if let Some(profile) = matched_profile {
                (
                    profile.name,
                    mode_override.unwrap_or(profile.default_mode),
                    profile.categories,
                    profile.style_prompt,
                )
            } else {
                (
                    "General".to_string(),
                    mode_override.unwrap_or(default_mode),
                    vec!["*".to_string()],
                    String::new(),
                )
            };

        let session_ctx = ActiveSessionContext {
            effective_mode,
            target_window: target_window.clone(),
            profile_name: profile_name.clone(),
            allowed_categories,
            style_prompt,
        };

        {
            let mut guard = self
                .state
                .lock()
                .map_err(|_| AppError::InvalidState("Mutex de sesión envenenado".into()))?;
            if !guard.is_idle() {
                return Err(AppError::InvalidState(
                    "Ya existe una sesión de dictado activa".into(),
                ));
            }
            *guard = SessionState::Recording(session_ctx);
        }

        let events_cb = self.events.clone();
        if let Err(err) = self.audio.start_recording(Arc::new(move |levels| {
            events_cb.emit(DictationUiEvent::AudioSpectrum { levels });
        })) {
            if let Ok(mut guard) = self.state.lock() {
                *guard = SessionState::Idle;
            }
            self.emit_error(effective_mode, &profile_name, &target_window.process_name, &err);
            return Err(err);
        }

        let status_msg = if target_window.is_elevated {
            format!("Escuchando ({profile_name} · Destino Admin)")
        } else {
            format!("Escuchando ({profile_name})")
        };

        self.events.emit(DictationUiEvent::PhaseChanged {
            phase: DictationPhase::Recording,
            mode: effective_mode,
            profile_name,
            target_exe: target_window.process_name,
            message: status_msg,
        });

        // Pre-warm asíncrono hacia oMLX mientras el usuario habla
        if let Ok(settings) = self.storage.load_settings() {
            let api_key = self.secrets.get_api_key().ok().flatten();
            let stt = self.stt.clone();
            tokio::spawn(async move {
                let _ = stt.prewarm(&settings, api_key.as_deref()).await;
            });
        }

        Ok(())
    }

    /// Detiene grabación, recorta silencios con VAD, transcribe en oMLX, aplica corrección e inyecta.
    pub async fn finish_dictation(&self) -> Result<Option<DictationRecord>, AppError> {
        let session = {
            let mut guard = self
                .state
                .lock()
                .map_err(|_| AppError::InvalidState("Mutex de sesión envenenado".into()))?;
            match std::mem::replace(&mut *guard, SessionState::Idle) {
                SessionState::Recording(ctx) => {
                    *guard = SessionState::Processing(ctx.clone());
                    ctx
                }
                other => {
                    *guard = other;
                    return Err(AppError::InvalidState(
                        "No hay una grabación en curso para finalizar".into(),
                    ));
                }
            }
        };

        let result = self.execute_pipeline(&session).await;

        if let Ok(mut guard) = self.state.lock() {
            *guard = SessionState::Idle;
        }

        match result {
            Ok(Some((record, outcome))) => {
                let done_msg = match outcome {
                    InjectionOutcome::InjectedDirect | InjectionOutcome::PastedViaClipboard => {
                        "Listo".into()
                    }
                    InjectionOutcome::CopiedOnlyElevatedTarget => {
                        "Destino Admin: copiado (Ctrl+V)".into()
                    }
                    InjectionOutcome::CopiedOnlyFallback => "Copiado al portapapeles (Ctrl+V)".into(),
                };
                self.events.emit(DictationUiEvent::DictationCompleted {
                    record: record.clone(),
                    outcome,
                });
                self.events.emit(DictationUiEvent::PhaseChanged {
                    phase: DictationPhase::Idle,
                    mode: session.effective_mode,
                    profile_name: session.profile_name,
                    target_exe: session.target_window.process_name,
                    message: done_msg,
                });
                Ok(Some(record))
            }
            Ok(None) => {
                self.events.emit(DictationUiEvent::PhaseChanged {
                    phase: DictationPhase::Idle,
                    mode: session.effective_mode,
                    profile_name: session.profile_name,
                    target_exe: session.target_window.process_name,
                    message: "Sin voz detectada".into(),
                });
                Ok(None)
            }
            Err(err) => {
                self.emit_error(
                    session.effective_mode,
                    &session.profile_name,
                    &session.target_window.process_name,
                    &err,
                );
                Err(err)
            }
        }
    }

    pub fn cancel_dictation(&self) {
        self.audio.cancel_recording();
        if let Ok(mut guard) = self.state.lock() {
            *guard = SessionState::Idle;
        }
        self.events.emit(DictationUiEvent::PhaseChanged {
            phase: DictationPhase::Idle,
            mode: DictationMode::FastLiteral,
            profile_name: "General".into(),
            target_exe: String::new(),
            message: "Cancelado".into(),
        });
    }

    pub async fn toggle_dictation(
        &self,
        mode: Option<DictationMode>,
    ) -> Result<Option<DictationRecord>, AppError> {
        if self.is_recording() {
            self.finish_dictation().await
        } else {
            self.start_dictation(mode).await?;
            Ok(None)
        }
    }

    async fn execute_pipeline(
        &self,
        session: &ActiveSessionContext,
    ) -> Result<Option<(DictationRecord, InjectionOutcome)>, AppError> {
        let captured = self.audio.stop_recording()?;
        let settings = self.storage.load_settings()?;
        let api_key = self.secrets.get_api_key()?;
        let all_terms = self.storage.list_terms()?;

        let trimmed = self
            .vad
            .trim_and_encode_wav(&captured.samples_16k_mono, settings.vad_threshold)?;
        if !trimmed.has_speech || trimmed.wav_bytes.is_empty() {
            return Ok(None);
        }

        self.events.emit(DictationUiEvent::PhaseChanged {
            phase: DictationPhase::Transcribing,
            mode: session.effective_mode,
            profile_name: session.profile_name.clone(),
            target_exe: session.target_window.process_name.clone(),
            message: "Transcribiendo en oMLX...".into(),
        });

        let stt_prompt = build_stt_glossary_prompt(
            &all_terms,
            &session.allowed_categories,
            STT_PROMPT_MAX_TERMS,
            STT_PROMPT_MAX_CHARS,
        );

        let stt_out = self
            .stt
            .transcribe(
                &settings,
                api_key.as_deref(),
                &trimmed.wav_bytes,
                &stt_prompt,
            )
            .await?;

        let raw_trimmed = stt_out.text.trim().to_string();
        if raw_trimmed.is_empty() {
            return Ok(None);
        }

        // Filtramos términos activos del perfil para el matcher fonético local
        let scoped_terms: Vec<_> =
            filter_terms_for_categories(&all_terms, &session.allowed_categories)
                .into_iter()
                .cloned()
                .collect();

        let phonetically_fixed =
            apply_vocabulary_corrections(&raw_trimmed, &scoped_terms, settings.fuzzy_threshold);

        let (final_text, llm_latency_ms) = match session.effective_mode {
            DictationMode::FastLiteral => (phonetically_fixed, 0),
            DictationMode::AiPolished => {
                self.events.emit(DictationUiEvent::PhaseChanged {
                    phase: DictationPhase::Refining,
                    mode: session.effective_mode,
                    profile_name: session.profile_name.clone(),
                    target_exe: session.target_window.process_name.clone(),
                    message: "Puliendo con IA...".into(),
                });

                // Usamos todas las entradas activas ordenadas para mantener estático el System Prompt (97% KV Cache en oMLX)
                let sys_prompt = build_static_llm_system_prompt(&all_terms, &session.style_prompt);
                let refined = self
                    .refiner
                    .refine(
                        &settings,
                        api_key.as_deref(),
                        &sys_prompt,
                        &session.target_window.process_name,
                        &phonetically_fixed,
                    )
                    .await?;
                // Re-aplicamos el matcher determinista por si el LLM dejó algún alias sin normalizar
                let verified = apply_vocabulary_corrections(
                    refined.text.trim(),
                    &scoped_terms,
                    settings.fuzzy_threshold,
                );
                (verified, refined.latency_ms)
            }
        };

        self.events.emit(DictationUiEvent::PhaseChanged {
            phase: DictationPhase::Injecting,
            mode: session.effective_mode,
            profile_name: session.profile_name.clone(),
            target_exe: session.target_window.process_name.clone(),
            message: "Insertando texto...".into(),
        });

        let outcome = self
            .injector
            .inject_text(&final_text, &session.target_window)?;

        let draft_record = DictationRecord {
            id: 0,
            created_at: Utc::now().to_rfc3339(),
            target_exe: session.target_window.process_name.clone(),
            profile_name: session.profile_name.clone(),
            mode: session.effective_mode,
            audio_duration_ms: trimmed.speech_duration_ms.max(captured.duration_ms),
            stt_latency_ms: stt_out.latency_ms,
            llm_latency_ms,
            raw_text: raw_trimmed,
            final_text,
        };

        let saved = self.storage.append_history(&draft_record)?;
        Ok(Some((saved, outcome)))
    }

    fn emit_error(
        &self,
        mode: DictationMode,
        profile_name: &str,
        target_exe: &str,
        err: &AppError,
    ) {
        self.events.emit(DictationUiEvent::PhaseChanged {
            phase: DictationPhase::Error,
            mode,
            profile_name: profile_name.to_string(),
            target_exe: target_exe.to_string(),
            message: err.to_string(),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::ports::{
        AudioSpectrumCallback, CapturedAudio, RawSttOutput, RefinedLlmOutput, ServerHealthReport,
        VadTrimmedAudio,
    };
    use crate::domain::entities::{
        ActiveWindowContext, AppProfile, LanConnectionSettings, NewVocabularyTerm, VocabularyTerm,
    };
    use async_trait::async_trait;

    struct FakeAudio;
    impl AudioCapturePort for FakeAudio {
        fn list_input_devices(&self) -> Result<Vec<String>, AppError> {
            Ok(vec!["Mic Test".into()])
        }
        fn start_recording(&self, _on_spectrum: AudioSpectrumCallback) -> Result<(), AppError> {
            Ok(())
        }
        fn stop_recording(&self) -> Result<CapturedAudio, AppError> {
            Ok(CapturedAudio {
                samples_16k_mono: vec![0.2; 16_000],
                duration_ms: 1000,
            })
        }
        fn cancel_recording(&self) {}
    }

    struct FakeVad;
    impl VoiceActivityPort for FakeVad {
        fn trim_and_encode_wav(
            &self,
            _samples_16k: &[f32],
            _threshold: f32,
        ) -> Result<VadTrimmedAudio, AppError> {
            Ok(VadTrimmedAudio {
                wav_bytes: vec![1, 2, 3, 4],
                speech_duration_ms: 900,
                has_speech: true,
            })
        }
    }

    struct FakeStt;
    #[async_trait]
    impl SpeechToTextPort for FakeStt {
        async fn prewarm(
            &self,
            _settings: &LanConnectionSettings,
            _api_key: Option<&str>,
        ) -> Result<(), AppError> {
            Ok(())
        }
        async fn transcribe(
            &self,
            _settings: &LanConnectionSettings,
            _api_key: Option<&str>,
            _wav_bytes: &[u8],
            glossary_prompt: &str,
        ) -> Result<RawSttOutput, AppError> {
            assert!(glossary_prompt.contains("LiteLLM"));
            Ok(RawSttOutput {
                text: "Probando Light LLM y Landfuse en Windows".into(),
                latency_ms: 540,
            })
        }
        async fn probe_server(
            &self,
            _settings: &LanConnectionSettings,
            _api_key: Option<&str>,
        ) -> Result<ServerHealthReport, AppError> {
            Ok(ServerHealthReport {
                reachable: true,
                latency_ms: 8,
                available_models: vec!["Qwen3-ASR-1.7B-8bit".into()],
                message: "OK".into(),
            })
        }
    }

    struct FakeRefiner;
    #[async_trait]
    impl TextRefinerPort for FakeRefiner {
        async fn refine(
            &self,
            _settings: &LanConnectionSettings,
            _api_key: Option<&str>,
            _system_prompt: &str,
            _target_exe: &str,
            raw_text: &str,
        ) -> Result<RefinedLlmOutput, AppError> {
            Ok(RefinedLlmOutput {
                text: format!("{raw_text}."),
                latency_ms: 810,
            })
        }
    }

    struct FakeContext;
    impl ActiveContextPort for FakeContext {
        fn snapshot_active_window(&self) -> ActiveWindowContext {
            ActiveWindowContext {
                process_name: "Code.exe".into(),
                window_title: "main.rs - VS Code".into(),
                is_terminal: false,
                is_elevated: false,
            }
        }
    }

    struct FakeInjector(Mutex<Vec<String>>);
    impl TextInjectorPort for FakeInjector {
        fn inject_text(
            &self,
            text: &str,
            _target: &ActiveWindowContext,
        ) -> Result<InjectionOutcome, AppError> {
            self.0.lock().unwrap().push(text.to_string());
            Ok(InjectionOutcome::InjectedDirect)
        }
    }

    struct FakeStorage;
    impl StoragePort for FakeStorage {
        fn load_settings(&self) -> Result<LanConnectionSettings, AppError> {
            Ok(LanConnectionSettings::default())
        }
        fn save_settings(&self, _settings: &LanConnectionSettings) -> Result<(), AppError> {
            Ok(())
        }
        fn list_terms(&self) -> Result<Vec<VocabularyTerm>, AppError> {
            Ok(vec![
                VocabularyTerm {
                    id: 1,
                    canonical: "LiteLLM".into(),
                    phonetic_aliases: vec![],
                    category: "tech".into(),
                    priority: 10,
                    enabled: true,
                },
                VocabularyTerm {
                    id: 2,
                    canonical: "Langfuse".into(),
                    phonetic_aliases: vec![],
                    category: "tech".into(),
                    priority: 9,
                    enabled: true,
                },
            ])
        }
        fn upsert_term(&self, _term: &NewVocabularyTerm) -> Result<VocabularyTerm, AppError> {
            unimplemented!()
        }
        fn delete_term(&self, _id: i64) -> Result<(), AppError> {
            Ok(())
        }
        fn list_profiles(&self) -> Result<Vec<AppProfile>, AppError> {
            Ok(vec![AppProfile {
                id: 1,
                name: "Desarrollo".into(),
                exe_pattern: "(?i)^code\\.exe$".into(),
                default_mode: DictationMode::FastLiteral,
                categories: vec!["tech".into()],
                style_prompt: String::new(),
                enabled: true,
            }])
        }
        fn upsert_profile(&self, _profile: &AppProfile) -> Result<AppProfile, AppError> {
            unimplemented!()
        }
        fn delete_profile(&self, _id: i64) -> Result<(), AppError> {
            Ok(())
        }
        fn append_history(&self, record: &DictationRecord) -> Result<DictationRecord, AppError> {
            let mut saved = record.clone();
            saved.id = 42;
            Ok(saved)
        }
        fn list_history(&self, _limit: usize) -> Result<Vec<DictationRecord>, AppError> {
            Ok(vec![])
        }
        fn clear_history(&self) -> Result<(), AppError> {
            Ok(())
        }
    }

    struct FakeSecrets;
    impl SecretStorePort for FakeSecrets {
        fn get_api_key(&self) -> Result<Option<String>, AppError> {
            Ok(Some("sk-omlx-test".into()))
        }
        fn set_api_key(&self, _api_key: &str) -> Result<(), AppError> {
            Ok(())
        }
        fn delete_api_key(&self) -> Result<(), AppError> {
            Ok(())
        }
    }

    struct NoopEvents;
    impl UiEventPort for NoopEvents {
        fn emit(&self, _event: DictationUiEvent) {}
    }

    #[tokio::test]
    async fn full_hexagonal_pipeline_routes_profile_and_fixes_custom_words() {
        let injector = Arc::new(FakeInjector(Mutex::new(Vec::new())));
        let uc = DictationUseCase::new(
            Arc::new(FakeAudio),
            Arc::new(FakeVad),
            Arc::new(FakeStt),
            Arc::new(FakeRefiner),
            Arc::new(FakeContext),
            injector.clone(),
            Arc::new(FakeStorage),
            Arc::new(FakeSecrets),
            Arc::new(NoopEvents),
        );

        uc.start_dictation(None).await.unwrap();
        let record = uc.finish_dictation().await.unwrap().expect("record");

        assert_eq!(record.profile_name, "Desarrollo");
        assert_eq!(
            record.final_text,
            "Probando LiteLLM y Langfuse en Windows"
        );
        assert_eq!(
            injector.0.lock().unwrap().as_slice(),
            &["Probando LiteLLM y Langfuse en Windows"]
        );
    }
}
