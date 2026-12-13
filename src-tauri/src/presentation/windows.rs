use tauri::{AppHandle, LogicalPosition, LogicalSize, Manager, WebviewUrl, WebviewWindowBuilder};

use crate::infrastructure::platform::configure_overlay_window;

pub const SETTINGS_WINDOW_LABEL: &str = "settings";
pub const OVERLAY_WINDOW_LABEL: &str = "overlay";

const OVERLAY_WIDTH: f64 = 310.0;
const OVERLAY_HEIGHT: f64 = 60.0;
const OVERLAY_BOTTOM_MARGIN: f64 = 56.0;

pub fn ensure_overlay_window(app: &AppHandle) {
    if app.get_webview_window(OVERLAY_WINDOW_LABEL).is_some() {
        return;
    }

    // En Linux X11/GTK mantener `resizable(true)` evita que WebKitGTK colapse la ventana transparente
    // al ocultar y volver a mostrar.
    #[cfg(target_os = "linux")]
    let resizable = true;
    #[cfg(not(target_os = "linux"))]
    let resizable = false;

    let builder = WebviewWindowBuilder::new(
        app,
        OVERLAY_WINDOW_LABEL,
        WebviewUrl::App("overlay.html".into()),
    )
    .title("j5-dict overlay")
    .inner_size(OVERLAY_WIDTH, OVERLAY_HEIGHT)
    .resizable(resizable)
    .maximizable(false)
    .minimizable(false)
    .closable(false)
    .decorations(false)
    .transparent(true)
    .shadow(false)
    .always_on_top(true)
    .skip_taskbar(true)
    .focusable(false)
    .focused(false)
    .visible(false);

    if let Ok(window) = builder.build() {
        position_overlay_bottom_center(app, &window);
        #[cfg(not(target_os = "linux"))]
        configure_overlay_window(&window);
    }
}

fn position_overlay_bottom_center(app: &AppHandle, window: &tauri::WebviewWindow) {
    let _ = window.set_size(LogicalSize::new(OVERLAY_WIDTH, OVERLAY_HEIGHT));

    let monitor = app
        .primary_monitor()
        .ok()
        .flatten()
        .or_else(|| app.available_monitors().ok().and_then(|m| m.into_iter().next()));

    if let Some(monitor) = monitor {
        let scale = monitor.scale_factor();
        let mon_x = monitor.position().x as f64 / scale;
        let mon_y = monitor.position().y as f64 / scale;
        let mon_w = monitor.size().width as f64 / scale;
        let mon_h = monitor.size().height as f64 / scale;

        let x = mon_x + (mon_w - OVERLAY_WIDTH) / 2.0;
        let y = mon_y + mon_h - OVERLAY_HEIGHT - OVERLAY_BOTTOM_MARGIN;
        let _ = window.set_position(LogicalPosition::new(x, y));
    }
}

pub fn show_overlay(app: &AppHandle) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        ensure_overlay_window(&handle);
        if let Some(win) = handle.get_webview_window(OVERLAY_WINDOW_LABEL) {
            position_overlay_bottom_center(&handle, &win);
            let _ = win.show();
            configure_overlay_window(&win);
            let _ = win.set_always_on_top(true);
        }
    });
}

pub fn hide_overlay(app: &AppHandle) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(win) = handle.get_webview_window(OVERLAY_WINDOW_LABEL) {
            let _ = win.hide();
        }
    });
}

pub fn open_settings_window(app: &AppHandle) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(existing) = handle.get_webview_window(SETTINGS_WINDOW_LABEL) {
            #[cfg(target_os = "macos")]
            let _ = handle.show();
            let _ = existing.unminimize();
            let _ = existing.show();
            let _ = existing.set_focus();
            return;
        }

        let builder = WebviewWindowBuilder::new(
            &handle,
            SETTINGS_WINDOW_LABEL,
            WebviewUrl::App("index.html".into()),
        )
        .title("j5-dict — Configuración & Vocabulario IA")
        .inner_size(1000.0, 720.0)
        .min_inner_size(840.0, 600.0)
        .center()
        .visible(true)
        .focused(true);

        let built = if let Ok(icon) =
            tauri::image::Image::from_bytes(include_bytes!("../../icons/128x128.png"))
        {
            builder.icon(icon).and_then(|b| b.build())
        } else {
            builder.build()
        };

        match built {
            Ok(win) => {
                let win_clone = win.clone();
                win.on_window_event(move |event| {
                    if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                        // Ocultar en lugar de destruir para poder reabrirla al instante desde tray/Dock
                        api.prevent_close();
                        let _ = win_clone.hide();
                    }
                });
                let _ = win.show();
                let _ = win.set_focus();
            }
            Err(err) => {
                log::error!("[j5-dict] No se pudo crear la ventana de ajustes: {err}");
            }
        }
    });
}

/// En Linux (especialmente Wayland en KDE Plasma y GNOME), el compositor obtiene el icono
/// de la ventana y barra de tareas desde los archivos `.desktop` y `hicolor` en `~/.local/share`.
#[cfg(target_os = "linux")]
pub fn ensure_linux_desktop_icon() {
    let Ok(home) = std::env::var("HOME") else {
        return;
    };
    let data_home = std::env::var("XDG_DATA_HOME")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from(home).join(".local/share"));

    let icon_128_dir = data_home.join("icons/hicolor/128x128/apps");
    let icon_256_dir = data_home.join("icons/hicolor/256x256/apps");
    let apps_dir = data_home.join("applications");

    let _ = std::fs::create_dir_all(&icon_128_dir);
    let _ = std::fs::create_dir_all(&icon_256_dir);
    let _ = std::fs::create_dir_all(&apps_dir);

    let icon_128_path = icon_128_dir.join("j5-dict.png");
    let icon_256_path = icon_256_dir.join("j5-dict.png");
    let _ = std::fs::write(&icon_128_path, include_bytes!("../../icons/128x128.png"));
    let _ = std::fs::write(&icon_256_path, include_bytes!("../../icons/128x128@2x.png"));

    let exe_path = std::env::current_exe()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|_| "j5-dict".into());

    let desktop_entry = format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=j5-dict\n\
         Comment=Dictado por voz con IA compatible con API OpenAI\n\
         Exec=\"{exe_path}\"\n\
         Icon={}\n\
         Terminal=false\n\
         Categories=Utility;Audio;\n\
         StartupWMClass=j5-dict\n",
        icon_128_path.to_string_lossy()
    );

    let _ = std::fs::write(apps_dir.join("j5-dict.desktop"), &desktop_entry);
    let _ = std::fs::write(
        apps_dir.join("com.j5.dict.desktop"),
        format!("{desktop_entry}NoDisplay=true\n"),
    );
}

#[cfg(not(target_os = "linux"))]
pub fn ensure_linux_desktop_icon() {}
