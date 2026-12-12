use crate::application::ports::{
    ActiveContextPort, AppError, InjectionOutcome, TextInjectorPort,
};
use crate::domain::entities::ActiveWindowContext;
use crate::infrastructure::platform::LowLevelPttEvent;

/// Adaptador multiplataforma de respaldo (usado al compilar y probar en macOS / Linux).
/// En Windows se compila `platform::windows` con soporte Win32 completo.
pub struct FallbackContextAdapter;

impl FallbackContextAdapter {
    pub fn new() -> Self {
        Self
    }
}

impl Default for FallbackContextAdapter {
    fn default() -> Self {
        Self::new()
    }
}

impl ActiveContextPort for FallbackContextAdapter {
    fn snapshot_active_window(&self) -> ActiveWindowContext {
        ActiveWindowContext::unknown()
    }
}

pub struct FallbackTextInjector;

impl FallbackTextInjector {
    pub fn new() -> Self {
        Self
    }
}

impl Default for FallbackTextInjector {
    fn default() -> Self {
        Self::new()
    }
}

impl TextInjectorPort for FallbackTextInjector {
    fn inject_text(
        &self,
        text: &str,
        _target: &ActiveWindowContext,
    ) -> Result<InjectionOutcome, AppError> {
        let mut clipboard = arboard::Clipboard::new()
            .map_err(|e| AppError::Injection(format!("No se pudo acceder al portapapeles: {e}")))?;
        clipboard
            .set_text(text.to_string())
            .map_err(|e| AppError::Injection(format!("No se pudo copiar al portapapeles: {e}")))?;
        Ok(InjectionOutcome::CopiedOnlyFallback)
    }
}

pub fn configure_overlay_window(_window: &tauri::WebviewWindow) {}

pub fn install_right_alt_ptt_hook<F>(_on_event: F)
where
    F: Fn(LowLevelPttEvent) + Send + Sync + 'static,
{
    // En macOS / Linux los atajos globales se gestionan vía tauri-plugin-global-shortcut.
}
