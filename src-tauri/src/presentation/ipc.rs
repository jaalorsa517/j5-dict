#[cfg(unix)]
mod unix_ipc {
    use std::io::{BufRead, BufReader, Write};
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::path::PathBuf;
    use std::thread;

    use tauri::{AppHandle, Manager};

    use crate::domain::entities::DictationMode;
    use crate::presentation::windows::open_settings_window;
    use crate::presentation::AppContainer;

    fn socket_path() -> PathBuf {
        if let Ok(runtime_dir) = std::env::var("XDG_RUNTIME_DIR") {
            let trimmed = runtime_dir.trim();
            if !trimmed.is_empty() {
                return PathBuf::from(trimmed).join("j5-dict.sock");
            }
        }
        let user = std::env::var("USER").unwrap_or_else(|_| "local".into());
        std::env::temp_dir().join(format!("j5-dict-{user}.sock"))
    }

    fn parse_cli_action() -> Option<&'static str> {
        let mut args = std::env::args().skip(1);
        match args.next()?.as_str() {
            "--toggle" => Some("toggle"),
            "--toggle-fast" => Some("toggle_fast"),
            "--toggle-ai" => Some("toggle_ai"),
            "--start-fast" => Some("start_fast"),
            "--start-ai" => Some("start_ai"),
            "--stop" => Some("stop"),
            "--cancel" => Some("cancel"),
            "--settings" => Some("settings"),
            _ => None,
        }
    }

    /// Si se invoca `j5-dict --toggle-fast` (ideal para atajos globales en Wayland KDE/GNOME/Hyprland en Manjaro)
    /// o si ya hay una instancia residente activa, envía el comando por Unix Socket en <1 ms y devuelve `true`.
    pub fn try_forward_to_running_instance() -> bool {
        let explicit_action = parse_cli_action();
        let sock = socket_path();

        if let Ok(mut stream) = UnixStream::connect(&sock) {
            let cmd = explicit_action.unwrap_or("settings");
            let _ = writeln!(stream, "{cmd}");
            let _ = stream.flush();
            return true;
        }

        if let Some(action) = explicit_action {
            eprintln!(
                "[j5-dict] No hay una instancia residente activa para ejecutar '{action}'. Inicia `j5-dict` primero."
            );
            return true;
        }

        false
    }

    pub fn start_ipc_listener(app: &AppHandle) {
        let sock = socket_path();
        let _ = std::fs::remove_file(&sock);

        let listener = match UnixListener::bind(&sock) {
            Ok(l) => l,
            Err(err) => {
                log::warn!("[j5-dict] No se pudo abrir socket IPC {:?}: {err}", sock);
                return;
            }
        };

        let _ = std::fs::set_permissions(&sock, std::fs::Permissions::from_mode(0o600));
        let handle = app.clone();

        thread::spawn(move || {
            for incoming in listener.incoming().flatten() {
                let mut reader = BufReader::new(incoming);
                let mut line = String::new();
                if reader.read_line(&mut line).is_err() {
                    continue;
                }
                let action = line.trim();
                let dictation = handle.state::<AppContainer>().dictation.clone();
                let app_ref = handle.clone();

                match action {
                    "toggle" => {
                        tauri::async_runtime::spawn(async move {
                            let _ = dictation.toggle_dictation(None).await;
                        });
                    }
                    "toggle_fast" => {
                        tauri::async_runtime::spawn(async move {
                            let _ = dictation
                                .toggle_dictation(Some(DictationMode::FastLiteral))
                                .await;
                        });
                    }
                    "toggle_ai" => {
                        tauri::async_runtime::spawn(async move {
                            let _ = dictation
                                .toggle_dictation(Some(DictationMode::AiPolished))
                                .await;
                        });
                    }
                    "start_fast" => {
                        tauri::async_runtime::spawn(async move {
                            let _ = dictation
                                .start_dictation(Some(DictationMode::FastLiteral))
                                .await;
                        });
                    }
                    "start_ai" => {
                        tauri::async_runtime::spawn(async move {
                            let _ = dictation
                                .start_dictation(Some(DictationMode::AiPolished))
                                .await;
                        });
                    }
                    "stop" => {
                        tauri::async_runtime::spawn(async move {
                            let _ = dictation.finish_dictation().await;
                        });
                    }
                    "cancel" => {
                        dictation.cancel_dictation();
                    }
                    "settings" => {
                        let _ = handle.run_on_main_thread(move || {
                            open_settings_window(&app_ref);
                        });
                    }
                    _ => {}
                }
            }
        });
    }
}

#[cfg(unix)]
pub use unix_ipc::{start_ipc_listener, try_forward_to_running_instance};

#[cfg(not(unix))]
pub fn try_forward_to_running_instance() -> bool {
    false
}

#[cfg(not(unix))]
pub fn start_ipc_listener(_app: &tauri::AppHandle) {}
