use serde::{Deserialize, Serialize};

use crate::domain::errors::DomainError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum DictationMode {
    /// STT con glosario Top-30 + reemplazo fonético determinista en Rust (< 1 ms extra).
    #[default]
    FastLiteral,
    /// STT + Post-procesamiento semántico/formato con LLM ligero en oMLX (KV Prefix Cache).
    AiPolished,
}

impl DictationMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::FastLiteral => "fast_literal",
            Self::AiPolished => "ai_polished",
        }
    }

    pub fn from_db(value: &str) -> Self {
        match value {
            "ai_polished" => Self::AiPolished,
            _ => Self::FastLiteral,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DictationPhase {
    Idle,
    Recording,
    Transcribing,
    Refining,
    Injecting,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActiveWindowContext {
    pub process_name: String,
    pub window_title: String,
    pub is_terminal: bool,
    pub is_elevated: bool,
}

impl ActiveWindowContext {
    pub fn unknown() -> Self {
        Self {
            process_name: String::new(),
            window_title: String::new(),
            is_terminal: false,
            is_elevated: false,
        }
    }

    pub fn classify_terminal_exe(process_name: &str) -> bool {
        let lower = process_name.trim().to_ascii_lowercase();
        matches!(
            lower.as_str(),
            "windowsterminal.exe"
                | "cmd.exe"
                | "powershell.exe"
                | "pwsh.exe"
                | "mintty.exe"
                | "alacritty.exe"
                | "wezterm-gui.exe"
                | "kitty.exe"
                | "hyper.exe"
                | "conhost.exe"
                | "konsole"
                | "yakuake"
                | "gnome-terminal-server"
                | "kgx"
                | "xfce4-terminal"
                | "mate-terminal"
                | "tilix"
                | "terminator"
                | "foot"
                | "ghostty"
                | "kitty"
                | "alacritty"
                | "wezterm-gui"
                | "xterm"
                | "urxvt"
                | "iterm2"
                | "terminal"
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VocabularyTerm {
    pub id: i64,
    pub canonical: String,
    pub phonetic_aliases: Vec<String>,
    pub category: String,
    pub priority: u8,
    pub enabled: bool,
}

impl VocabularyTerm {
    pub fn validate(&self) -> Result<(), DomainError> {
        if self.canonical.trim().is_empty() {
            return Err(DomainError::EmptyCanonicalTerm);
        }
        if !(1..=10).contains(&self.priority) {
            return Err(DomainError::InvalidPriority(self.priority));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewVocabularyTerm {
    pub id: Option<i64>,
    pub canonical: String,
    pub phonetic_aliases: Vec<String>,
    pub category: String,
    pub priority: u8,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppProfile {
    pub id: i64,
    pub name: String,
    pub exe_pattern: String,
    pub default_mode: DictationMode,
    pub categories: Vec<String>,
    pub style_prompt: String,
    pub enabled: bool,
}

impl AppProfile {
    pub fn validate(&self) -> Result<(), DomainError> {
        if self.exe_pattern.trim().is_empty() {
            return Err(DomainError::InvalidProfilePattern(
                "El patrón de ejecutable no puede estar vacío".into(),
            ));
        }
        regex::Regex::new(&self.exe_pattern)
            .map(|_| ())
            .map_err(|e| DomainError::InvalidProfilePattern(e.to_string()))
    }

    pub fn matches_process(&self, process_name: &str) -> bool {
        if !self.enabled || process_name.is_empty() {
            return false;
        }
        regex::Regex::new(&self.exe_pattern)
            .map(|re| re.is_match(process_name))
            .unwrap_or(false)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ThemePreference {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LanConnectionSettings {
    pub base_url: String,
    pub stt_model: String,
    pub llm_model: String,
    pub language: String,
    pub hotkey_fast: String,
    #[serde(default)]
    pub hotkey_ai: String,
    pub push_to_talk: bool,
    pub vad_threshold: f32,
    pub fuzzy_threshold: f64,
    pub has_api_key: bool,
    #[serde(default)]
    pub theme: ThemePreference,
    #[serde(default)]
    pub default_mode: DictationMode,
}

impl Default for LanConnectionSettings {
    fn default() -> Self {
        #[cfg(target_os = "linux")]
        let (hotkey_fast, push_to_talk) = ("Ctrl+Alt+Space".into(), false);
        #[cfg(not(target_os = "linux"))]
        let (hotkey_fast, push_to_talk) = ("Alt+Space".into(), true);

        Self {
            base_url: "https://api.openai.com/v1".into(),
            stt_model: "whisper-1".into(),
            llm_model: "gpt-4o-mini".into(),
            language: "es".into(),
            hotkey_fast,
            hotkey_ai: String::new(),
            push_to_talk,
            vad_threshold: 0.45,
            fuzzy_threshold: 0.24,
            has_api_key: false,
            theme: ThemePreference::System,
            default_mode: DictationMode::FastLiteral,
        }
    }
}

impl LanConnectionSettings {
    pub fn validate(&self) -> Result<(), DomainError> {
        let trimmed = self.base_url.trim();
        if !(trimmed.starts_with("http://") || trimmed.starts_with("https://")) {
            return Err(DomainError::InvalidBaseUrl(trimmed.to_string()));
        }
        Ok(())
    }

    pub fn normalized_base_url(&self) -> String {
        self.base_url.trim().trim_end_matches('/').to_string()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DictationRecord {
    pub id: i64,
    pub created_at: String,
    pub target_exe: String,
    pub profile_name: String,
    pub mode: DictationMode,
    pub audio_duration_ms: u64,
    pub stt_latency_ms: u64,
    pub llm_latency_ms: u64,
    pub raw_text: String,
    pub final_text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VocabularyExportBundle {
    pub version: u32,
    pub exported_at: String,
    pub terms: Vec<VocabularyTerm>,
    pub profiles: Vec<AppProfile>,
}
