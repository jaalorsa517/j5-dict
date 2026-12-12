use std::sync::Arc;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::domain::entities::{
    ActiveWindowContext, AppProfile, DictationMode, DictationPhase, DictationRecord,
    LanConnectionSettings, NewVocabularyTerm, ThemePreference, VocabularyTerm,
};
use crate::domain::errors::DomainError;

#[derive(Debug, Error)]
pub enum AppError {
    #[error(transparent)]
    Domain(#[from] DomainError),
    #[error("Transición de estado inválida: {0}")]
    InvalidState(String),
    #[error("Error de audio: {0}")]
    Audio(String),
    #[error("Error de red / oMLX: {0}")]
    Network(String),
    #[error("Error de almacenamiento local: {0}")]
    Storage(String),
    #[error("Error en bóveda de credenciales del SO: {0}")]
    SecretStore(String),
    #[error("Error al inyectar texto en la ventana activa: {0}")]
    Injection(String),
}

#[derive(Debug, Clone)]
pub struct CapturedAudio {
    pub samples_16k_mono: Vec<f32>,
    pub duration_ms: u64,
}

#[derive(Debug, Clone)]
pub struct VadTrimmedAudio {
    pub wav_bytes: Vec<u8>,
    pub speech_duration_ms: u64,
    pub has_speech: bool,
}

#[derive(Debug, Clone)]
pub struct RawSttOutput {
    pub text: String,
    pub latency_ms: u64,
}

#[derive(Debug, Clone)]
pub struct RefinedLlmOutput {
    pub text: String,
    pub latency_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerHealthReport {
    pub reachable: bool,
    pub latency_ms: u64,
    pub available_models: Vec<String>,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InjectionOutcome {
    InjectedDirect,
    PastedViaClipboard,
    CopiedOnlyElevatedTarget,
    CopiedOnlyFallback,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DictationUiEvent {
    PhaseChanged {
        phase: DictationPhase,
        mode: DictationMode,
        profile_name: String,
        target_exe: String,
        message: String,
    },
    AudioSpectrum {
        levels: Vec<f32>,
    },
    DictationCompleted {
        record: DictationRecord,
        outcome: InjectionOutcome,
    },
    ThemeChanged {
        theme: ThemePreference,
    },
    NavigateTab {
        tab_id: String,
    },
}

pub type AudioSpectrumCallback = Arc<dyn Fn(Vec<f32>) + Send + Sync>;

pub trait AudioCapturePort: Send + Sync {
    fn list_input_devices(&self) -> Result<Vec<String>, AppError>;
    fn start_recording(&self, on_spectrum: AudioSpectrumCallback) -> Result<(), AppError>;
    fn stop_recording(&self) -> Result<CapturedAudio, AppError>;
    fn cancel_recording(&self);
}

pub trait VoiceActivityPort: Send + Sync {
    fn trim_and_encode_wav(
        &self,
        samples_16k: &[f32],
        threshold: f32,
    ) -> Result<VadTrimmedAudio, AppError>;
}

#[async_trait]
pub trait SpeechToTextPort: Send + Sync {
    async fn prewarm(
        &self,
        settings: &LanConnectionSettings,
        api_key: Option<&str>,
    ) -> Result<(), AppError>;

    async fn transcribe(
        &self,
        settings: &LanConnectionSettings,
        api_key: Option<&str>,
        wav_bytes: &[u8],
        glossary_prompt: &str,
    ) -> Result<RawSttOutput, AppError>;

    async fn probe_server(
        &self,
        settings: &LanConnectionSettings,
        api_key: Option<&str>,
    ) -> Result<ServerHealthReport, AppError>;
}

#[async_trait]
pub trait TextRefinerPort: Send + Sync {
    async fn refine(
        &self,
        settings: &LanConnectionSettings,
        api_key: Option<&str>,
        system_prompt: &str,
        target_exe: &str,
        raw_text: &str,
    ) -> Result<RefinedLlmOutput, AppError>;
}

pub trait ActiveContextPort: Send + Sync {
    fn snapshot_active_window(&self) -> ActiveWindowContext;
}

pub trait TextInjectorPort: Send + Sync {
    fn inject_text(
        &self,
        text: &str,
        target: &ActiveWindowContext,
    ) -> Result<InjectionOutcome, AppError>;
}

pub trait StoragePort: Send + Sync {
    fn load_settings(&self) -> Result<LanConnectionSettings, AppError>;
    fn save_settings(&self, settings: &LanConnectionSettings) -> Result<(), AppError>;

    fn list_terms(&self) -> Result<Vec<VocabularyTerm>, AppError>;
    fn upsert_term(&self, term: &NewVocabularyTerm) -> Result<VocabularyTerm, AppError>;
    fn delete_term(&self, id: i64) -> Result<(), AppError>;

    fn list_profiles(&self) -> Result<Vec<AppProfile>, AppError>;
    fn upsert_profile(&self, profile: &AppProfile) -> Result<AppProfile, AppError>;
    fn delete_profile(&self, id: i64) -> Result<(), AppError>;

    fn append_history(&self, record: &DictationRecord) -> Result<DictationRecord, AppError>;
    fn list_history(&self, limit: usize) -> Result<Vec<DictationRecord>, AppError>;
    fn clear_history(&self) -> Result<(), AppError>;
}

pub trait SecretStorePort: Send + Sync {
    fn get_api_key(&self) -> Result<Option<String>, AppError>;
    fn set_api_key(&self, api_key: &str) -> Result<(), AppError>;
    fn delete_api_key(&self) -> Result<(), AppError>;
}

pub trait UiEventPort: Send + Sync {
    fn emit(&self, event: DictationUiEvent);
}
