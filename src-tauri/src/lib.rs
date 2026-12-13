pub mod application;
pub mod domain;
pub mod infrastructure;
pub mod presentation;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use tauri::{Manager, RunEvent};

use crate::application::use_cases::dictate::DictationUseCase;
use crate::application::use_cases::settings::SettingsUseCase;
use crate::application::use_cases::vocabulary::VocabularyUseCase;
use crate::infrastructure::audio_cpal::CpalAudioCaptureAdapter;
use crate::infrastructure::keyring_store::OsKeyringSecretAdapter;
use crate::infrastructure::omlx_client::OmlxLanAdapter;
use crate::infrastructure::platform::{PlatformContextAdapter, PlatformTextInjectorAdapter};
use crate::infrastructure::sqlite_repo::SqliteStorageAdapter;
use crate::infrastructure::vad_earshot::EarshotVadAdapter;
use crate::presentation::events::TauriUiEventAdapter;
use crate::presentation::ipc::{start_ipc_listener, try_forward_to_running_instance};
use crate::presentation::shortcuts::{install_windows_modifier_hook, reload_global_shortcuts};
use crate::presentation::tray::setup_system_tray;
use crate::presentation::windows::{
    ensure_linux_desktop_icon, ensure_overlay_window, open_settings_window,
};
use crate::presentation::AppContainer;

pub fn run() {
    if try_forward_to_running_instance() {
        return;
    }

    let _ = env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info"))
        .try_init();

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .setup(|app| {
            let handle = app.handle().clone();

            let data_dir = resolve_data_dir(app);
            let db_path = data_dir.join("j5-dict.db");

            // Composition Root (Inyección de Adaptadores en Casos de Uso Hexagonales)
            let storage = Arc::new(
                SqliteStorageAdapter::open(&db_path)
                    .map_err(|e| std::io::Error::other(e.to_string()))?,
            );
            let secrets = Arc::new(OsKeyringSecretAdapter::new());
            let omlx = Arc::new(
                OmlxLanAdapter::new().map_err(|e| std::io::Error::other(e.to_string()))?,
            );
            let audio = Arc::new(CpalAudioCaptureAdapter::new());
            let vad = Arc::new(EarshotVadAdapter::new());
            let context = Arc::new(PlatformContextAdapter::new());
            let injector = Arc::new(PlatformTextInjectorAdapter::new());

            let vocabulary_uc = Arc::new(VocabularyUseCase::new(storage.clone()));
            let settings_uc = Arc::new(SettingsUseCase::new(
                storage.clone(),
                secrets.clone(),
                omlx.clone(),
                audio.clone(),
            ));
            let initial_settings = settings_uc.get_settings().unwrap_or_default();
            let show_onboarding = !initial_settings.has_api_key;

            let events = Arc::new(TauriUiEventAdapter::new(
                handle.clone(),
                initial_settings.theme,
            ));

            let dictation_uc = Arc::new(DictationUseCase::new(
                audio.clone(),
                vad,
                omlx.clone(),
                omlx,
                context,
                injector,
                storage,
                secrets,
                events.clone(),
            ));

            app.manage(AppContainer {
                dictation: dictation_uc,
                vocabulary: vocabulary_uc,
                settings: settings_uc,
                ui_events: events,
            });

            ensure_linux_desktop_icon();
            setup_system_tray(&handle)?;
            ensure_overlay_window(&handle);
            install_windows_modifier_hook(&handle);
            start_ipc_listener(&handle);

            if let Err(err) = reload_global_shortcuts(&handle, &initial_settings) {
                log::warn!("[j5-dict] No se pudieron registrar todos los atajos iniciales: {err}");
            }

            // Si aún no hay API Key configurada (primer arranque), abrimos Ajustes automáticamente
            if show_onboarding || cfg!(debug_assertions) {
                open_settings_window(&handle);
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            presentation::commands::get_settings,
            presentation::commands::save_settings,
            presentation::commands::test_lan_connection,
            presentation::commands::list_microphones,
            presentation::commands::list_terms,
            presentation::commands::save_term,
            presentation::commands::delete_term,
            presentation::commands::learn_correction,
            presentation::commands::list_profiles,
            presentation::commands::save_profile,
            presentation::commands::delete_profile,
            presentation::commands::list_history,
            presentation::commands::clear_history,
            presentation::commands::export_vocabulary_json,
            presentation::commands::import_vocabulary_json,
            presentation::commands::get_dictation_phase,
            presentation::commands::get_dictation_snapshot,
            presentation::commands::get_environment_diagnostics,
            presentation::commands::preview_overlay,
            presentation::commands::clear_error,
            presentation::commands::toggle_dictation,
            presentation::commands::cancel_dictation,
            presentation::commands::get_app_version,
            presentation::commands::check_for_updates,
            presentation::commands::take_pending_tab,
            presentation::commands::exit_app,
            presentation::commands::open_external_url,
        ])
        .build(tauri::generate_context!())
        .expect("Fallo al construir la aplicación Tauri j5-dict");

    // Mantener el daemon vivo en la bandeja del sistema aunque el usuario cierre la ventana de Ajustes
    app.run(|_app_handle, event| match event {
        RunEvent::ExitRequested { api, code, .. } => {
            // Solo bloquear el cierre automático por "última ventana cerrada" (code == None);
            // cuando el usuario pulsa "Salir de j5-dict" en el tray (app.exit(0)), code es Some(0).
            if code.is_none() {
                api.prevent_exit();
            }
        }
        #[cfg(target_os = "macos")]
        RunEvent::Reopen { .. } => {
            open_settings_window(_app_handle);
        }
        _ => {}
    });
}

fn resolve_portable_data_dir(exe_dir: &Path) -> Option<PathBuf> {
    if !exe_dir.join("portable.flag").is_file() {
        return None;
    }
    let portable_data = exe_dir.join("data");
    std::fs::create_dir_all(&portable_data).ok()?;
    Some(portable_data)
}

fn resolve_data_dir(app: &tauri::App) -> PathBuf {
    if let Some(exe_dir) = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
    {
        if let Some(portable_dir) = resolve_portable_data_dir(&exe_dir) {
            log::info!(
                "[j5-dict] Modo portátil activo. Datos locales en: {}",
                portable_dir.display()
            );
            return portable_dir;
        }
    }

    app.path()
        .app_data_dir()
        .unwrap_or_else(|_| std::env::temp_dir().join("j5-dict"))
}

#[cfg(test)]
mod portable_tests {
    use super::resolve_portable_data_dir;

    #[test]
    fn portable_mode_uses_local_data_dir_only_when_flag_exists() {
        let dir = tempfile::tempdir().unwrap();
        assert!(resolve_portable_data_dir(dir.path()).is_none());

        std::fs::write(dir.path().join("portable.flag"), b"").unwrap();
        let resolved = resolve_portable_data_dir(dir.path()).expect("portable data dir");
        assert_eq!(resolved, dir.path().join("data"));
        assert!(resolved.is_dir());
    }
}
