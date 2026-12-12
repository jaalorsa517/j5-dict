use std::sync::Arc;

use crate::application::ports::{
    AppError, AudioCapturePort, SecretStorePort, ServerHealthReport, SpeechToTextPort, StoragePort,
};
use crate::domain::entities::LanConnectionSettings;

pub struct SettingsUseCase {
    storage: Arc<dyn StoragePort>,
    secrets: Arc<dyn SecretStorePort>,
    stt: Arc<dyn SpeechToTextPort>,
    audio: Arc<dyn AudioCapturePort>,
}

impl SettingsUseCase {
    pub fn new(
        storage: Arc<dyn StoragePort>,
        secrets: Arc<dyn SecretStorePort>,
        stt: Arc<dyn SpeechToTextPort>,
        audio: Arc<dyn AudioCapturePort>,
    ) -> Self {
        Self {
            storage,
            secrets,
            stt,
            audio,
        }
    }

    pub fn get_settings(&self) -> Result<LanConnectionSettings, AppError> {
        let mut settings = self.storage.load_settings()?;
        settings.has_api_key = self
            .secrets
            .get_api_key()
            .map(|opt| opt.is_some_and(|k| !k.trim().is_empty()))
            .unwrap_or(false);
        Ok(settings)
    }

    pub fn update_settings(
        &self,
        mut settings: LanConnectionSettings,
        new_api_key: Option<String>,
        clear_api_key: bool,
    ) -> Result<LanConnectionSettings, AppError> {
        settings.validate()?;
        settings.base_url = settings.normalized_base_url();
        settings.vad_threshold = settings.vad_threshold.clamp(0.05, 0.95);
        settings.fuzzy_threshold = settings.fuzzy_threshold.clamp(0.05, 0.45);

        if clear_api_key {
            self.secrets.delete_api_key()?;
        } else if let Some(key) = new_api_key {
            let trimmed = key.trim();
            if !trimmed.is_empty() {
                self.secrets.set_api_key(trimmed)?;
            }
        }

        self.storage.save_settings(&settings)?;
        self.get_settings()
    }

    pub async fn test_connection(
        &self,
        candidate_settings: Option<LanConnectionSettings>,
        candidate_api_key: Option<String>,
    ) -> Result<ServerHealthReport, AppError> {
        let settings = match candidate_settings {
            Some(s) => {
                s.validate()?;
                s
            }
            None => self.storage.load_settings()?,
        };

        let resolved_key = match candidate_api_key {
            Some(k) if !k.trim().is_empty() => Some(k.trim().to_string()),
            _ => self.secrets.get_api_key()?,
        };

        self.stt
            .probe_server(&settings, resolved_key.as_deref())
            .await
    }

    pub fn list_microphones(&self) -> Result<Vec<String>, AppError> {
        self.audio.list_input_devices()
    }
}
