pub mod commands;
pub mod events;
pub mod ipc;
pub mod shortcuts;
pub mod tray;
pub mod windows;

use std::sync::Arc;

use crate::application::use_cases::dictate::DictationUseCase;
use crate::application::use_cases::settings::SettingsUseCase;
use crate::application::use_cases::vocabulary::VocabularyUseCase;
use crate::presentation::events::TauriUiEventAdapter;

pub struct AppContainer {
    pub dictation: Arc<DictationUseCase>,
    pub vocabulary: Arc<VocabularyUseCase>,
    pub settings: Arc<SettingsUseCase>,
    pub ui_events: Arc<TauriUiEventAdapter>,
}
