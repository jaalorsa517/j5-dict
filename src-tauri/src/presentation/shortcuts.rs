use std::str::FromStr;
use std::sync::{Mutex, OnceLock};

use serde::Serialize;
use tauri::{AppHandle, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

use crate::application::ports::AppError;
use crate::domain::entities::{DictationMode, LanConnectionSettings};
use crate::infrastructure::platform::{install_right_alt_ptt_hook, LowLevelPttEvent};
use crate::presentation::AppContainer;

#[derive(Debug, Clone, Serialize)]
pub struct ShortcutStatus {
    pub label: String,
    pub shortcut: String,
    pub registered: bool,
    pub detail: String,
}

static LAST_SHORTCUT_STATUSES: OnceLock<Mutex<Vec<ShortcutStatus>>> = OnceLock::new();

fn status_store() -> &'static Mutex<Vec<ShortcutStatus>> {
    LAST_SHORTCUT_STATUSES.get_or_init(|| Mutex::new(Vec::new()))
}

pub fn get_shortcut_statuses() -> Vec<ShortcutStatus> {
    status_store()
        .lock()
        .map(|g| g.clone())
        .unwrap_or_default()
}

/// Registra o actualiza en caliente el atajo global único de dictado (y el secundario solo si se configuró).
pub fn reload_global_shortcuts(
    app: &AppHandle,
    settings: &LanConnectionSettings,
) -> Result<(), AppError> {
    let manager = app.global_shortcut();
    let _ = manager.unregister_all();

    let primary_res = register_single_shortcut(
        app,
        "Atajo Principal de Dictado",
        &settings.hotkey_fast,
        None,
        settings.push_to_talk,
    );

    let mut statuses = vec![primary_res.clone()];
    let mut ai_err: Option<String> = None;

    if !settings.hotkey_ai.trim().is_empty() {
        let ai_res = register_single_shortcut(
            app,
            "Atajo Forzar Pulido IA",
            &settings.hotkey_ai,
            Some(DictationMode::AiPolished),
            settings.push_to_talk,
        );
        if !ai_res.registered {
            ai_err = Some(ai_res.detail.clone());
        }
        statuses.push(ai_res);
    }

    if let Ok(mut guard) = status_store().lock() {
        *guard = statuses;
    }

    if !primary_res.registered {
        return Err(AppError::InvalidState(primary_res.detail));
    }
    if let Some(err) = ai_err {
        return Err(AppError::InvalidState(err));
    }
    Ok(())
}

fn register_single_shortcut(
    app: &AppHandle,
    label: &str,
    shortcut_str: &str,
    mode_override: Option<DictationMode>,
    push_to_talk: bool,
) -> ShortcutStatus {
    let trimmed = shortcut_str.trim();
    if trimmed.is_empty() {
        return ShortcutStatus {
            label: label.into(),
            shortcut: String::new(),
            registered: false,
            detail: "Sin atajo asignado".into(),
        };
    }

    if trimmed.eq_ignore_ascii_case("RightAlt") {
        #[cfg(windows)]
        return ShortcutStatus {
            label: label.into(),
            shortcut: trimmed.into(),
            registered: true,
            detail: "Activo vía hook WH_KEYBOARD_LL (Windows)".into(),
        };
        #[cfg(not(windows))]
        return ShortcutStatus {
            label: label.into(),
            shortcut: trimmed.into(),
            registered: false,
            detail: "RightAlt puro solo aplica en Windows; usa Ctrl+Alt+Space o atajo del escritorio en Linux".into(),
        };
    }

    let shortcut = match Shortcut::from_str(trimmed) {
        Ok(sc) => sc,
        Err(e) => {
            return ShortcutStatus {
                label: label.into(),
                shortcut: trimmed.into(),
                registered: false,
                detail: format!("Sintaxis de atajo inválida: {e}"),
            };
        }
    };

    let handle = app.clone();
    match app
        .global_shortcut()
        .on_shortcut(shortcut, move |_app, _sc, event| {
            let container = handle.state::<AppContainer>();
            let dictation = container.dictation.clone();

            match (push_to_talk, event.state) {
                (true, ShortcutState::Pressed) => {
                    tauri::async_runtime::spawn(async move {
                        let _ = dictation.start_dictation(mode_override).await;
                    });
                }
                (true, ShortcutState::Released) => {
                    tauri::async_runtime::spawn(async move {
                        let _ = dictation.finish_dictation().await;
                    });
                }
                (false, ShortcutState::Pressed) => {
                    tauri::async_runtime::spawn(async move {
                        let _ = dictation.toggle_dictation(mode_override).await;
                    });
                }
                (false, ShortcutState::Released) => {}
            }
        }) {
        Ok(()) => ShortcutStatus {
            label: label.into(),
            shortcut: trimmed.into(),
            registered: true,
            detail: "Registrado correctamente".into(),
        },
        Err(e) => ShortcutStatus {
            label: label.into(),
            shortcut: trimmed.into(),
            registered: false,
            detail: format!("Bloqueado u ocupado por el sistema/Wayland: {e}"),
        },
    }
}

pub fn install_windows_modifier_hook(app: &AppHandle) {
    let handle = app.clone();
    install_right_alt_ptt_hook(move |evt| {
        let container = handle.state::<AppContainer>();
        let Ok(settings) = container.settings.get_settings() else {
            return;
        };

        let fast_is_ralt = settings.hotkey_fast.trim().eq_ignore_ascii_case("RightAlt");
        let ai_is_ralt = settings.hotkey_ai.trim().eq_ignore_ascii_case("RightAlt");
        if !fast_is_ralt && !ai_is_ralt {
            return;
        }

        let mode_override = if ai_is_ralt {
            Some(DictationMode::AiPolished)
        } else {
            None
        };

        let dictation = container.dictation.clone();
        match evt {
            LowLevelPttEvent::Pressed => {
                tauri::async_runtime::spawn(async move {
                    if settings.push_to_talk {
                        let _ = dictation.start_dictation(mode_override).await;
                    } else {
                        let _ = dictation.toggle_dictation(mode_override).await;
                    }
                });
            }
            LowLevelPttEvent::Released if settings.push_to_talk => {
                tauri::async_runtime::spawn(async move {
                    let _ = dictation.finish_dictation().await;
                });
            }
            LowLevelPttEvent::Released => {}
        }
    });
}
