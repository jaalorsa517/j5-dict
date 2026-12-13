use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::thread;
use std::time::Duration;

use enigo::{Direction, Enigo, Key, Keyboard, Settings as EnigoSettings};

use crate::application::ports::{
    ActiveContextPort, AppError, InjectionOutcome, TextInjectorPort,
};
use crate::domain::entities::ActiveWindowContext;
use crate::infrastructure::platform::LowLevelPttEvent;

static PASTE_LOCK: Mutex<()> = Mutex::new(());

fn is_wayland() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some()
        || std::env::var("XDG_SESSION_TYPE")
            .map(|v| v.eq_ignore_ascii_case("wayland"))
            .unwrap_or(false)
}

fn desktop_lower() -> String {
    std::env::var("XDG_CURRENT_DESKTOP")
        .unwrap_or_default()
        .to_ascii_lowercase()
}

fn command_exists(bin: &str) -> bool {
    Command::new("which")
        .arg(bin)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

pub fn linux_environment_summary() -> serde_json::Value {
    let wayland = is_wayland();
    let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_else(|_| "Desconocido".into());
    let has_wl_copy = command_exists("wl-copy");
    let has_xdotool = command_exists("xdotool");
    let has_dotool = command_exists("dotool");
    let has_ydotool = command_exists("ydotool");
    let has_wtype = command_exists("wtype");
    let has_xprop = command_exists("xprop");
    let has_notify = command_exists("notify-send");

    let auto_paste_ready = if wayland {
        has_dotool || has_ydotool || (!desktop_lower().contains("kde") && !desktop_lower().contains("gnome") && has_wtype)
    } else {
        true // X11 siempre cuenta con enigo (x11rb) nativo + xdotool opcional
    };

    serde_json::json!({
        "os": "linux",
        "session_type": if wayland { "Wayland" } else { "X11" },
        "desktop": desktop,
        "auto_paste_ready": auto_paste_ready,
        "tools": {
            "wl_copy": has_wl_copy,
            "xdotool": has_xdotool,
            "dotool": has_dotool,
            "ydotool": has_ydotool,
            "wtype": has_wtype,
            "xprop": has_xprop,
            "enigo_x11rb": !wayland,
            "notify_send": has_notify,
        }
    })
}

fn notify_clipboard_fallback(text_preview: &str) {
    if !command_exists("notify-send") {
        return;
    }
    let clean: String = text_preview.chars().take(90).collect();
    let _ = Command::new("notify-send")
        .args([
            "-a",
            "j5-dict",
            "-t",
            "2600",
            "j5-dict: Listo (Ctrl+V para pegar)",
            &clean,
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}

fn resolve_process_name_from_pid(pid: u32) -> Option<String> {
    if pid == 0 {
        return None;
    }
    if let Ok(exe_target) = std::fs::read_link(format!("/proc/{pid}/exe")) {
        if let Some(name) = exe_target.file_name().and_then(|n| n.to_str()) {
            let cleaned = name.trim_end_matches(" (deleted)").trim();
            if !cleaned.is_empty() {
                return Some(cleaned.to_string());
            }
        }
    }
    if let Ok(comm) = std::fs::read_to_string(format!("/proc/{pid}/comm")) {
        let trimmed = comm.trim();
        if !trimmed.is_empty() {
            return Some(trimmed.to_string());
        }
    }
    None
}

pub struct LinuxContextAdapter;

impl LinuxContextAdapter {
    pub fn new() -> Self {
        Self
    }

    fn try_hyprland() -> Option<ActiveWindowContext> {
        std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE")?;
        let out = Command::new("hyprctl")
            .args(["activewindow", "-j"])
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        let val: serde_json::Value = serde_json::from_slice(&out.stdout).ok()?;
        let pid = val.get("pid").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
        let title = val
            .get("title")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let class = val
            .get("class")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let proc_name = resolve_process_name_from_pid(pid).unwrap_or(class);
        if proc_name.is_empty() && title.is_empty() {
            return None;
        }
        Some(ActiveWindowContext {
            is_terminal: ActiveWindowContext::classify_terminal_exe(&proc_name),
            process_name: proc_name,
            window_title: title,
            is_elevated: false,
        })
    }

    fn try_kdotool() -> Option<ActiveWindowContext> {
        if !desktop_lower().contains("kde") || !command_exists("kdotool") {
            return None;
        }
        let win_out = Command::new("kdotool").arg("getactivewindow").output().ok()?;
        if !win_out.status.success() {
            return None;
        }
        let wid = String::from_utf8_lossy(&win_out.stdout).trim().to_string();
        if wid.is_empty() {
            return None;
        }
        let pid_out = Command::new("kdotool")
            .args(["getwindowpid", &wid])
            .output()
            .ok();
        let pid = pid_out
            .and_then(|o| String::from_utf8_lossy(&o.stdout).trim().parse::<u32>().ok())
            .unwrap_or(0);
        let title = Command::new("kdotool")
            .args(["getwindowname", &wid])
            .output()
            .ok()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .unwrap_or_default();

        let proc_name = resolve_process_name_from_pid(pid).unwrap_or_default();
        if proc_name.is_empty() && title.is_empty() {
            return None;
        }
        Some(ActiveWindowContext {
            is_terminal: ActiveWindowContext::classify_terminal_exe(&proc_name),
            process_name: proc_name,
            window_title: title,
            is_elevated: false,
        })
    }

    fn try_xprop() -> Option<ActiveWindowContext> {
        std::env::var_os("DISPLAY")?;
        if !command_exists("xprop") {
            return None;
        }

        let root_out = Command::new("xprop")
            .args(["-root", "_NET_ACTIVE_WINDOW"])
            .output()
            .ok()?;
        if !root_out.status.success() {
            return None;
        }
        let root_str = String::from_utf8_lossy(&root_out.stdout);
        let wid = root_str
            .split('#')
            .nth(1)?
            .split(',')
            .next()?
            .trim();
        if wid.is_empty() || wid == "0x0" {
            return None;
        }

        let prop_out = Command::new("xprop")
            .args(["-id", wid, "_NET_WM_PID", "_NET_WM_NAME", "WM_CLASS"])
            .output()
            .ok()?;
        if !prop_out.status.success() {
            return None;
        }

        let props = String::from_utf8_lossy(&prop_out.stdout);
        let mut pid = 0u32;
        let mut title = String::new();
        let mut wm_class = String::new();

        for line in props.lines() {
            if let Some(rest) = line.strip_prefix("_NET_WM_PID(CARDINAL) =") {
                pid = rest.trim().parse::<u32>().unwrap_or(0);
            } else if line.starts_with("_NET_WM_NAME(") {
                if let Some((_, val)) = line.split_once('=') {
                    title = val.trim().trim_matches('"').to_string();
                }
            } else if line.starts_with("WM_CLASS(") {
                if let Some((_, val)) = line.split_once('=') {
                    wm_class = val
                        .split(',')
                        .next()
                        .unwrap_or("")
                        .trim()
                        .trim_matches('"')
                        .to_string();
                }
            }
        }

        let proc_name = resolve_process_name_from_pid(pid).unwrap_or_else(|| {
            Path::new(&wm_class)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(&wm_class)
                .to_string()
        });

        if proc_name.is_empty() && title.is_empty() {
            return None;
        }

        Some(ActiveWindowContext {
            is_terminal: ActiveWindowContext::classify_terminal_exe(&proc_name),
            process_name: proc_name,
            window_title: title,
            is_elevated: false,
        })
    }
}

impl Default for LinuxContextAdapter {
    fn default() -> Self {
        Self::new()
    }
}

impl ActiveContextPort for LinuxContextAdapter {
    fn snapshot_active_window(&self) -> ActiveWindowContext {
        Self::try_hyprland()
            .or_else(Self::try_kdotool)
            .or_else(Self::try_xprop)
            .unwrap_or_else(ActiveWindowContext::unknown)
    }
}

pub struct LinuxHybridTextInjector {
    clipboard_holder: Mutex<Option<arboard::Clipboard>>,
}

impl LinuxHybridTextInjector {
    pub fn new() -> Self {
        Self {
            clipboard_holder: Mutex::new(arboard::Clipboard::new().ok()),
        }
    }

    fn read_clipboard(&self, wayland_wl_copy: bool) -> Option<String> {
        if wayland_wl_copy && command_exists("wl-paste") {
            let out = Command::new("wl-paste")
                .arg("--no-newline")
                .stderr(Stdio::null())
                .output()
                .ok()?;
            if out.status.success() {
                let txt = String::from_utf8_lossy(&out.stdout).to_string();
                if !txt.is_empty() {
                    return Some(txt);
                }
            }
            return None;
        }

        let mut guard = self.clipboard_holder.lock().ok()?;
        if guard.is_none() {
            *guard = arboard::Clipboard::new().ok();
        }
        guard
            .as_mut()
            .and_then(|cb| cb.get_text().ok())
            .filter(|t| !t.is_empty())
    }

    fn write_clipboard(&self, text: &str, wayland_wl_copy: bool) -> Result<(), AppError> {
        if wayland_wl_copy {
            let mut child = Command::new("wl-copy")
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .map_err(|e| AppError::Injection(format!("Error lanzando wl-copy: {e}")))?;

            if let Some(mut stdin) = child.stdin.take() {
                stdin
                    .write_all(text.as_bytes())
                    .map_err(|e| AppError::Injection(format!("Error escribiendo a wl-copy: {e}")))?;
            }
            let status = child
                .wait()
                .map_err(|e| AppError::Injection(format!("Error esperando wl-copy: {e}")))?;
            if status.success() {
                return Ok(());
            }
        }

        let mut guard = self
            .clipboard_holder
            .lock()
            .map_err(|_| AppError::Injection("Mutex de portapapeles Linux bloqueado".into()))?;
        if guard.is_none() {
            *guard = arboard::Clipboard::new().ok();
        }
        if let Some(cb) = guard.as_mut() {
            cb.set_text(text.to_string()).map_err(|e| {
                AppError::Injection(format!("No se pudo escribir al portapapeles X11/Wayland: {e}"))
            })?;
            return Ok(());
        }

        Err(AppError::Injection(
            "No hay backend de portapapeles disponible (instala wl-clipboard o xclip en Manjaro)"
                .into(),
        ))
    }

    fn clear_clipboard(&self, wayland_wl_copy: bool) {
        if wayland_wl_copy {
            let _ = Command::new("wl-copy")
                .arg("--clear")
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
            return;
        }
        if let Ok(mut guard) = self.clipboard_holder.lock() {
            if let Some(cb) = guard.as_mut() {
                let _ = cb.clear();
            }
        }
    }

    fn try_paste_via_wtype(use_shift: bool) -> bool {
        let mut cmd = Command::new("wtype");
        if use_shift {
            cmd.args(["-M", "ctrl", "-M", "shift", "-k", "v", "-m", "shift", "-m", "ctrl"]);
        } else {
            cmd.args(["-M", "ctrl", "-k", "v", "-m", "ctrl"]);
        }
        cmd.stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }

    fn try_paste_via_dotool(use_shift: bool) -> bool {
        let Ok(mut child) = Command::new("dotool")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        else {
            return false;
        };
        let chord = if use_shift {
            "key ctrl+shift+v\n"
        } else {
            "key ctrl+v\n"
        };
        if let Some(mut stdin) = child.stdin.take() {
            if stdin.write_all(chord.as_bytes()).is_err() {
                return false;
            }
        }
        child.wait().map(|s| s.success()).unwrap_or(false)
    }

    fn try_paste_via_ydotool(use_shift: bool) -> bool {
        let args: &[&str] = if use_shift {
            &["key", "29:1", "42:1", "47:1", "47:0", "42:0", "29:0"]
        } else {
            &["key", "29:1", "47:1", "47:0", "29:0"]
        };
        Command::new("ydotool")
            .args(args)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }

    fn has_x11_focused_window() -> bool {
        Command::new("xdotool")
            .arg("getwindowfocus")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }

    fn try_paste_via_xdotool(use_shift: bool) -> bool {
        let combo = if use_shift { "ctrl+shift+v" } else { "ctrl+v" };
        Command::new("xdotool")
            .args(["key", "--clearmodifiers", combo])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }

    /// Pegado puro en Rust usando `enigo` + `x11rb` (funciona en X11/XWayland sin requerir `xdotool`).
    fn try_paste_via_enigo_x11(use_shift: bool) -> bool {
        if std::env::var_os("DISPLAY").is_none() {
            return false;
        }
        let Ok(mut enigo) = Enigo::new(&EnigoSettings::default()) else {
            return false;
        };
        if enigo.key(Key::Control, Direction::Press).is_err() {
            return false;
        }
        if use_shift && enigo.key(Key::Shift, Direction::Press).is_err() {
            let _ = enigo.key(Key::Control, Direction::Release);
            return false;
        }
        let click_ok = enigo.key(Key::Unicode('v'), Direction::Click).is_ok();
        thread::sleep(Duration::from_millis(60));
        if use_shift {
            let _ = enigo.key(Key::Shift, Direction::Release);
        }
        let _ = enigo.key(Key::Control, Direction::Release);
        click_ok
    }

    fn trigger_linux_paste_chord(wayland: bool, use_shift: bool) -> bool {
        let de = desktop_lower();
        let is_kde_or_gnome = de.contains("kde") || de.contains("gnome");

        if wayland {
            if !is_kde_or_gnome && command_exists("wtype") && Self::try_paste_via_wtype(use_shift) {
                return true;
            }
            if command_exists("dotool") && Self::try_paste_via_dotool(use_shift) {
                return true;
            }
            if command_exists("ydotool") && Self::try_paste_via_ydotool(use_shift) {
                return true;
            }
            if command_exists("xdotool")
                && Self::has_x11_focused_window()
                && Self::try_paste_via_xdotool(use_shift)
            {
                return true;
            }
            false
        } else {
            if command_exists("xdotool") && Self::try_paste_via_xdotool(use_shift) {
                return true;
            }
            if Self::try_paste_via_enigo_x11(use_shift) {
                return true;
            }
            if command_exists("dotool") && Self::try_paste_via_dotool(use_shift) {
                return true;
            }
            if command_exists("ydotool") && Self::try_paste_via_ydotool(use_shift) {
                return true;
            }
            false
        }
    }
}

impl Default for LinuxHybridTextInjector {
    fn default() -> Self {
        Self::new()
    }
}

impl TextInjectorPort for LinuxHybridTextInjector {
    fn inject_text(
        &self,
        text: &str,
        target: &ActiveWindowContext,
    ) -> Result<InjectionOutcome, AppError> {
        if text.is_empty() {
            return Ok(InjectionOutcome::InjectedDirect);
        }

        let _guard = PASTE_LOCK
            .lock()
            .map_err(|_| AppError::Injection("Mutex de pegado Linux bloqueado".into()))?;

        let wayland = is_wayland();
        let use_wl_copy = wayland && command_exists("wl-copy");

        let previous_text = self.read_clipboard(use_wl_copy);
        self.write_clipboard(text, use_wl_copy)?;

        thread::sleep(Duration::from_millis(30));

        let pasted = Self::trigger_linux_paste_chord(wayland, target.is_terminal);
        if !pasted {
            notify_clipboard_fallback(text);
            return Ok(InjectionOutcome::CopiedOnlyFallback);
        }

        thread::sleep(Duration::from_millis(190));
        match previous_text {
            Some(prev) => {
                let _ = self.write_clipboard(&prev, use_wl_copy);
            }
            None => {
                self.clear_clipboard(use_wl_copy);
            }
        }

        Ok(InjectionOutcome::PastedViaClipboard)
    }
}

pub fn configure_overlay_window(window: &tauri::WebviewWindow) {
    let _ = window.set_focusable(false);
    let _ = window.set_always_on_top(true);
    let _ = window.set_visible_on_all_workspaces(true);
    // Nota: NO llamar `set_ignore_cursor_events(true)` en Linux/GTK con tao 0.38:
    // tao hace `window.window().unwrap()` en el event loop GTK y entra en panic si el
    // GdkWindow aún no está realizado (ventana oculta o Wayland), cerrando el canal de
    // eventos de ventanas para toda la app.
}

pub fn install_right_alt_ptt_hook<F>(_on_event: F)
where
    F: Fn(LowLevelPttEvent) + Send + Sync + 'static,
{
    // En Linux X11 los atajos los maneja tauri-plugin-global-shortcut,
    // y en Wayland también se soporta IPC instantáneo vía `j5-dict --toggle-fast` / `--toggle-ai`.
}
