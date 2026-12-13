use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

use crate::domain::entities::DictationPhase;
use crate::presentation::windows::open_settings_window;
use crate::presentation::AppContainer;

const TRAY_ID: &str = "j5-dict-tray";
const TRAY_IDLE_PNG: &[u8] = include_bytes!("../../icons/tray_idle.png");
const TRAY_RECORDING_PNG: &[u8] = include_bytes!("../../icons/tray_recording.png");
const TRAY_PROCESSING_PNG: &[u8] = include_bytes!("../../icons/tray_processing.png");
const TRAY_ERROR_PNG: &[u8] = include_bytes!("../../icons/tray_error.png");

pub fn setup_system_tray(app: &AppHandle) -> tauri::Result<()> {
    let toggle_dictation = MenuItem::with_id(
        app,
        "toggle_dictation",
        "Iniciar / Detener Dictado",
        true,
        None::<&str>,
    )?;
    let sep1 = PredefinedMenuItem::separator(app)?;
    let open_cfg = MenuItem::with_id(
        app,
        "open_settings",
        "Configuración y Diccionario",
        true,
        None::<&str>,
    )?;
    let open_manual = MenuItem::with_id(app, "open_manual", "Manual de Uso", true, None::<&str>)?;
    let open_about = MenuItem::with_id(
        app,
        "open_about",
        format!("Acerca de j5-dict (v{})", env!("CARGO_PKG_VERSION")),
        true,
        None::<&str>,
    )?;
    let sep2 = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, "quit", "Salir de j5-dict", true, None::<&str>)?;

    let menu = Menu::with_items(
        app,
        &[
            &toggle_dictation,
            &sep1,
            &open_cfg,
            &open_manual,
            &open_about,
            &sep2,
            &quit,
        ],
    )?;

    let icon = Image::from_bytes(TRAY_IDLE_PNG)?;

    TrayIconBuilder::with_id(TRAY_ID)
        .icon(icon)
        .tooltip("j5-dict — Listo para dictar")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app_handle, event| match event.id().as_ref() {
            "toggle_dictation" => {
                let dictation = app_handle.state::<AppContainer>().dictation.clone();
                tauri::async_runtime::spawn(async move {
                    let _ = dictation.toggle_dictation(None).await;
                });
            }
            "open_settings" => {
                open_settings_window(app_handle);
            }
            "open_manual" => {
                app_handle
                    .state::<AppContainer>()
                    .ui_events
                    .open_tab("manual");
            }
            "open_about" => {
                app_handle
                    .state::<AppContainer>()
                    .ui_events
                    .open_tab("about");
            }
            "quit" => {
                app_handle.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                open_settings_window(tray.app_handle());
            }
        })
        .build(app)?;

    Ok(())
}

pub fn update_tray_visual(app: &AppHandle, phase: DictationPhase, tooltip: &str) {
    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        return;
    };
    let _ = tray.set_tooltip(Some(tooltip));

    let icon_bytes = match phase {
        DictationPhase::Recording => TRAY_RECORDING_PNG,
        DictationPhase::Transcribing | DictationPhase::Refining | DictationPhase::Injecting => {
            TRAY_PROCESSING_PNG
        }
        DictationPhase::Error => TRAY_ERROR_PNG,
        DictationPhase::Idle => TRAY_IDLE_PNG,
    };

    if let Ok(icon) = Image::from_bytes(icon_bytes) {
        let _ = tray.set_icon(Some(icon));
    }
}
