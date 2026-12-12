use crate::domain::entities::{ActiveWindowContext, DictationMode, DictationPhase};

#[derive(Debug, Clone)]
pub struct ActiveSessionContext {
    pub effective_mode: DictationMode,
    pub target_window: ActiveWindowContext,
    pub profile_name: String,
    pub allowed_categories: Vec<String>,
    pub style_prompt: String,
}

#[derive(Debug, Clone)]
pub enum SessionState {
    Idle,
    Recording(ActiveSessionContext),
    Processing(ActiveSessionContext),
}

impl SessionState {
    pub fn phase(&self) -> DictationPhase {
        match self {
            Self::Idle => DictationPhase::Idle,
            Self::Recording(_) => DictationPhase::Recording,
            Self::Processing(_) => DictationPhase::Transcribing,
        }
    }

    pub fn is_recording(&self) -> bool {
        matches!(self, Self::Recording(_))
    }

    pub fn is_idle(&self) -> bool {
        matches!(self, Self::Idle)
    }
}
