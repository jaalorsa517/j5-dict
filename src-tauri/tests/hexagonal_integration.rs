use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use j5_dict_lib::application::ports::{
    ActiveContextPort, AppError, AudioCapturePort, AudioSpectrumCallback, CapturedAudio,
    DictationUiEvent, InjectionOutcome, RawSttOutput, RefinedLlmOutput, SecretStorePort,
    ServerHealthReport, SpeechToTextPort, TextInjectorPort, TextRefinerPort, UiEventPort,
    VoiceActivityPort,
};
use j5_dict_lib::application::use_cases::dictate::DictationUseCase;
use j5_dict_lib::application::use_cases::vocabulary::VocabularyUseCase;
use j5_dict_lib::domain::entities::{ActiveWindowContext, DictationMode, LanConnectionSettings};
use j5_dict_lib::infrastructure::omlx_client::OmlxLanAdapter;
use j5_dict_lib::infrastructure::sqlite_repo::SqliteStorageAdapter;
use j5_dict_lib::infrastructure::vad_earshot::EarshotVadAdapter;

struct SyntheticSpeechAudio;
impl AudioCapturePort for SyntheticSpeechAudio {
    fn list_input_devices(&self) -> Result<Vec<String>, AppError> {
        Ok(vec!["Synthetic Mic".into()])
    }
    fn start_recording(&self, _on_spectrum: AudioSpectrumCallback) -> Result<(), AppError> {
        Ok(())
    }
    fn stop_recording(&self) -> Result<CapturedAudio, AppError> {
        // 1.2 segundos de señal modulada con armónicos tipo voz a 16 kHz
        let samples: Vec<f32> = (0..19_200)
            .map(|i| {
                let t = i as f32 / 16_000.0;
                0.35 * (2.0 * std::f32::consts::PI * 180.0 * t).sin()
                    + 0.20 * (2.0 * std::f32::consts::PI * 360.0 * t).sin()
                    + 0.12 * (2.0 * std::f32::consts::PI * 720.0 * t).sin()
            })
            .collect();
        Ok(CapturedAudio {
            samples_16k_mono: samples,
            duration_ms: 1200,
        })
    }
    fn cancel_recording(&self) {}
}

struct PermissiveVadForSynthetic;
impl VoiceActivityPort for PermissiveVadForSynthetic {
    fn trim_and_encode_wav(
        &self,
        samples_16k: &[f32],
        _threshold: f32,
    ) -> Result<j5_dict_lib::application::ports::VadTrimmedAudio, AppError> {
        // Verifica primero que EarshotVadAdapter procesa el buffer sin pánicos
        let real_vad = EarshotVadAdapter::new();
        let _ = real_vad.trim_and_encode_wav(samples_16k, 0.05)?;
        Ok(j5_dict_lib::application::ports::VadTrimmedAudio {
            wav_bytes: vec![b'R', b'I', b'F', b'F'],
            speech_duration_ms: 1200,
            has_speech: true,
        })
    }
}

struct MockLanServer;
#[async_trait]
impl SpeechToTextPort for MockLanServer {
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
        assert!(glossary_prompt.contains("j5-dict"));
        assert!(glossary_prompt.contains("LiteLLM"));
        Ok(RawSttOutput {
            text: "Configurando jota cinco dict con Light LLM y Cosmos Mock en Windows.".into(),
            latency_ms: 520,
        })
    }
    async fn probe_server(
        &self,
        _settings: &LanConnectionSettings,
        _api_key: Option<&str>,
    ) -> Result<ServerHealthReport, AppError> {
        Ok(ServerHealthReport {
            reachable: true,
            latency_ms: 5,
            available_models: vec!["Qwen3-ASR-1.7B-8bit".into()],
            message: "OK".into(),
        })
    }
}

#[async_trait]
impl TextRefinerPort for MockLanServer {
    async fn refine(
        &self,
        _settings: &LanConnectionSettings,
        _api_key: Option<&str>,
        system_prompt: &str,
        target_exe: &str,
        raw_text: &str,
    ) -> Result<RefinedLlmOutput, AppError> {
        assert!(system_prompt.contains("DICCIONARIO PERSONAL CANÓNICO"));
        assert_eq!(target_exe, "ms-teams.exe");
        Ok(RefinedLlmOutput {
            text: raw_text.to_string(),
            latency_ms: 840,
        })
    }
}

struct TeamsElevatedWindow;
impl ActiveContextPort for TeamsElevatedWindow {
    fn snapshot_active_window(&self) -> ActiveWindowContext {
        ActiveWindowContext {
            process_name: "ms-teams.exe".into(),
            window_title: "Chat - Microsoft Teams".into(),
            is_terminal: false,
            is_elevated: false,
        }
    }
}

struct MemoryInjector(Mutex<Vec<String>>);
impl TextInjectorPort for MemoryInjector {
    fn inject_text(
        &self,
        text: &str,
        _target: &ActiveWindowContext,
    ) -> Result<InjectionOutcome, AppError> {
        self.0.lock().unwrap().push(text.to_string());
        Ok(InjectionOutcome::PastedViaClipboard)
    }
}

struct MemorySecrets;
impl SecretStorePort for MemorySecrets {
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

struct MemoryEvents(Mutex<Vec<DictationUiEvent>>);
impl UiEventPort for MemoryEvents {
    fn emit(&self, event: DictationUiEvent) {
        self.0.lock().unwrap().push(event);
    }
}

#[tokio::test]
async fn sqlite_and_use_cases_integrate_across_all_layers() {
    let tmp = tempfile::tempdir().unwrap();
    let storage = Arc::new(SqliteStorageAdapter::open(&tmp.path().join("j5-dict.db")).unwrap());
    let vocab_uc = VocabularyUseCase::new(storage.clone());

    // Enseñamos una palabra nueva personalizada del usuario
    vocab_uc
        .learn_correction("sura mock", "SuraCore", "negocio")
        .unwrap();

    let lan = Arc::new(MockLanServer);
    let injector = Arc::new(MemoryInjector(Mutex::new(Vec::new())));
    let events = Arc::new(MemoryEvents(Mutex::new(Vec::new())));

    let dictation_uc = DictationUseCase::new(
        Arc::new(SyntheticSpeechAudio),
        Arc::new(PermissiveVadForSynthetic),
        lan.clone(),
        lan,
        Arc::new(TeamsElevatedWindow),
        injector.clone(),
        storage.clone(),
        Arc::new(MemorySecrets),
        events,
    );

    // ms-teams.exe selecciona automáticamente el perfil "Mensajería & Correo" en modo AiPolished
    dictation_uc.start_dictation(None).await.unwrap();
    let record = dictation_uc.finish_dictation().await.unwrap().unwrap();

    assert_eq!(record.profile_name, "Mensajería & Correo");
    assert_eq!(record.mode, DictationMode::AiPolished);
    assert_eq!(
        record.final_text,
        "Configurando j5-dict con LiteLLM y CosmosMock en Windows."
    );

    // Verifica que quedó persistido en el historial SQLite local y que exporta/importa JSON
    let history = vocab_uc.list_history(10).unwrap();
    assert_eq!(history.len(), 1);

    let exported = vocab_uc.export_json().unwrap();
    assert!(exported.contains("SuraCore"));
}

#[tokio::test]
#[ignore = "Requiere servidor oMLX activo en 127.0.0.1:8000"]
async fn live_omlx_lan_adapter_roundtrip() {
    let api_key = std::env::var("OMLX_TEST_KEY").unwrap_or_else(|_| {
        let env_raw =
            std::fs::read_to_string("/Users/jaalorsa/servers/omlx/.env").unwrap_or_default();
        env_raw
            .lines()
            .find_map(|l| l.strip_prefix("OMLX_API_KEY="))
            .unwrap_or("")
            .trim()
            .to_string()
    });
    let wav_path = std::env::var("OMLX_TEST_WAV").unwrap_or_else(|_| {
        "/Users/jaalorsa/.gemini/antigravity-cli/brain/435522f9-80a9-4b5b-9584-0174b706efb2/scratch/test_dictado.wav"
            .to_string()
    });
    let wav_bytes = std::fs::read(&wav_path).expect("WAV de prueba");

    let adapter = OmlxLanAdapter::new().unwrap();
    let settings = LanConnectionSettings {
        base_url: "http://127.0.0.1:8000/v1".into(),
        ..Default::default()
    };

    let health = adapter
        .probe_server(&settings, Some(&api_key))
        .await
        .unwrap();
    assert!(health.reachable, "oMLX no accesible: {}", health.message);

    let stt = adapter
        .transcribe(
            &settings,
            Some(&api_key),
            &wav_bytes,
            "Glosario: LiteLLM, Langfuse, CosmosMock, Rust, Tauri.",
        )
        .await
        .unwrap();
    assert!(stt.text.contains("Langfuse"), "STT devolvió: {}", stt.text);
    assert!(stt.text.contains("CosmosMock"), "STT devolvió: {}", stt.text);

    let refined = adapter
        .refine(
            &settings,
            Some(&api_key),
            "Corrige únicamente términos del diccionario: LiteLLM, Langfuse, CosmosMock, Rust, Tauri. Devuelve solo el texto corregido.",
            "Code.exe",
            "Hola, estoy probando Light LLM y Landfuse con Rost y Tauri",
        )
        .await
        .unwrap();
    assert!(
        refined.text.contains("LiteLLM") && refined.text.contains("Langfuse"),
        "LLM devolvió: {}",
        refined.text
    );
}
