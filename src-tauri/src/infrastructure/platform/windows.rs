use std::ffi::c_void;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::thread;
use std::time::Duration;

use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, GlobalFree, HANDLE, HGLOBAL, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, GetClipboardSequenceNumber, OpenClipboard,
    RegisterClipboardFormatW, SetClipboardData,
};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::System::Ole::CF_UNICODETEXT;
use windows::Win32::System::Threading::{
    GetCurrentProcess, OpenProcess, OpenProcessToken, QueryFullProcessImageNameW,
    PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP,
    KEYEVENTF_UNICODE, VIRTUAL_KEY, VK_CONTROL, VK_LCONTROL, VK_LMENU, VK_LSHIFT, VK_LWIN,
    VK_MENU, VK_RCONTROL, VK_RMENU, VK_RSHIFT, VK_RWIN, VK_SHIFT, VK_V,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetForegroundWindow, GetMessageW, GetWindowLongPtrW,
    GetWindowTextW, GetWindowThreadProcessId, SetWindowLongPtrW, SetWindowPos,
    SetWindowsHookExW, TranslateMessage, GWL_EXSTYLE, HC_ACTION, HWND_TOPMOST, KBDLLHOOKSTRUCT,
    MSG, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW, WH_KEYBOARD_LL, WM_KEYDOWN,
    WM_KEYUP, WM_SYSKEYDOWN, WM_SYSKEYUP, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST,
};

use crate::application::ports::{
    ActiveContextPort, AppError, InjectionOutcome, TextInjectorPort,
};
use crate::domain::entities::ActiveWindowContext;
use crate::infrastructure::platform::LowLevelPttEvent;

const DIRECT_UNICODE_MAX_UTF16: usize = 40;
static PASTE_SERIALIZER: Mutex<()> = Mutex::new(());

fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn is_process_elevated(process_handle: HANDLE) -> bool {
    unsafe {
        let mut token = HANDLE::default();
        if OpenProcessToken(process_handle, TOKEN_QUERY, &mut token).is_err() {
            return false;
        }
        let mut elevation = TOKEN_ELEVATION::default();
        let mut ret_len = 0u32;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            Some((&mut elevation as *mut TOKEN_ELEVATION).cast::<c_void>()),
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut ret_len,
        )
        .is_ok();
        let _ = CloseHandle(token);
        ok && elevation.TokenIsElevated != 0
    }
}

fn is_self_elevated() -> bool {
    static SELF_ELEVATED: OnceLock<bool> = OnceLock::new();
    *SELF_ELEVATED.get_or_init(|| unsafe { is_process_elevated(GetCurrentProcess()) })
}

pub struct Win32ContextAdapter;

impl Win32ContextAdapter {
    pub fn new() -> Self {
        Self
    }
}

impl Default for Win32ContextAdapter {
    fn default() -> Self {
        Self::new()
    }
}

impl ActiveContextPort for Win32ContextAdapter {
    fn snapshot_active_window(&self) -> ActiveWindowContext {
        unsafe {
            let hwnd = GetForegroundWindow();
            if hwnd.0.is_null() {
                return ActiveWindowContext::unknown();
            }

            let mut title_buf = [0u16; 512];
            let title_len = GetWindowTextW(hwnd, &mut title_buf);
            let window_title = if title_len > 0 {
                String::from_utf16_lossy(&title_buf[..title_len as usize])
            } else {
                String::new()
            };

            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(std::ptr::from_mut(&mut pid)));
            if pid == 0 {
                return ActiveWindowContext {
                    process_name: String::new(),
                    window_title,
                    is_terminal: false,
                    is_elevated: false,
                };
            }

            let mut process_name = String::new();
            let mut is_elevated = false;

            if let Ok(proc_handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
                let mut path_buf = [0u16; 1024];
                let mut size = path_buf.len() as u32;
                if QueryFullProcessImageNameW(
                    proc_handle,
                    PROCESS_NAME_WIN32,
                    PWSTR(path_buf.as_mut_ptr()),
                    &mut size,
                )
                .is_ok()
                {
                    let full_path = String::from_utf16_lossy(&path_buf[..size as usize]);
                    process_name = Path::new(&full_path)
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("")
                        .to_string();
                }
                is_elevated = is_process_elevated(proc_handle);
                let _ = CloseHandle(proc_handle);
            }

            let is_terminal = ActiveWindowContext::classify_terminal_exe(&process_name);
            ActiveWindowContext {
                process_name,
                window_title,
                is_terminal,
                is_elevated,
            }
        }
    }
}

pub struct Win32HybridTextInjector;

impl Win32HybridTextInjector {
    pub fn new() -> Self {
        Self
    }

    /// Libera cualquier tecla modificadora presionada por el atajo antes de inyectar texto o Ctrl+V.
    unsafe fn release_held_modifiers() {
        let modifiers = [
            VK_MENU,
            VK_LMENU,
            VK_RMENU,
            VK_CONTROL,
            VK_LCONTROL,
            VK_RCONTROL,
            VK_SHIFT,
            VK_LSHIFT,
            VK_RSHIFT,
            VK_LWIN,
            VK_RWIN,
        ];
        let mut releases = Vec::new();
        for vk in modifiers {
            if (GetAsyncKeyState(i32::from(vk.0)) as u16 & 0x8000) != 0 {
                releases.push(Self::vk_input(vk, true));
            }
        }
        if !releases.is_empty() {
            let _ = SendInput(&releases, std::mem::size_of::<INPUT>() as i32);
            thread::sleep(Duration::from_millis(12));
        }
    }

    fn vk_input(vk: VIRTUAL_KEY, key_up: bool) -> INPUT {
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk,
                    wScan: 0,
                    dwFlags: if key_up {
                        KEYEVENTF_KEYUP
                    } else {
                        Default::default()
                    },
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        }
    }

    fn unicode_input(unit: u16, key_up: bool) -> INPUT {
        let flags = if key_up {
            KEYEVENTF_UNICODE | KEYEVENTF_KEYUP
        } else {
            KEYEVENTF_UNICODE
        };
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VIRTUAL_KEY(0),
                    wScan: unit,
                    dwFlags: flags,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        }
    }

    unsafe fn send_direct_unicode(utf16_units: &[u16]) -> Result<(), AppError> {
        Self::release_held_modifiers();
        let mut inputs = Vec::with_capacity(utf16_units.len() * 2);
        for &unit in utf16_units {
            inputs.push(Self::unicode_input(unit, false));
            inputs.push(Self::unicode_input(unit, true));
        }
        let sent = SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
        if sent == 0 {
            return Err(AppError::Injection(
                "Win32 SendInput devolvió 0 eventos inyectados".into(),
            ));
        }
        Ok(())
    }

    unsafe fn read_current_clipboard_unicode() -> Option<Vec<u16>> {
        if OpenClipboard(None).is_err() {
            return None;
        }
        let mut saved = None;
        if let Ok(handle) = GetClipboardData(u32::from(CF_UNICODETEXT.0)) {
            let hg = HGLOBAL(handle.0);
            let ptr = GlobalLock(hg) as *const u16;
            if !ptr.is_null() {
                let mut len = 0usize;
                while *ptr.add(len) != 0 && len < 2_000_000 {
                    len += 1;
                }
                let slice = std::slice::from_raw_parts(ptr, len + 1);
                saved = Some(slice.to_vec());
                let _ = GlobalUnlock(hg);
            }
        }
        let _ = CloseClipboard();
        saved
    }

    unsafe fn write_clipboard_concealed(wide_null: &[u16], conceal_from_history: bool) -> Result<u32, AppError> {
        // Reintento breve por si otra app tiene abierto el portapapeles unos milisegundos
        let mut opened = false;
        for _ in 0..8 {
            if OpenClipboard(None).is_ok() {
                opened = true;
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        if !opened {
            return Err(AppError::Injection(
                "No se pudo abrir el portapapeles de Windows".into(),
            ));
        }

        let write_res = (|| -> Result<(), AppError> {
            EmptyClipboard()
                .map_err(|e| AppError::Injection(format!("EmptyClipboard falló: {e}")))?;

            if conceal_from_history {
                // Evita contaminar el historial Win+V, sincronización Cloud y monitores de terceros
                for (fmt_name, val) in [
                    ("ExcludeClipboardContentFromMonitorProcessing", 1u32),
                    ("CanIncludeInClipboardHistory", 0u32),
                    ("CanUploadToCloudClipboard", 0u32),
                ] {
                    let wide_name = to_wide_null(fmt_name);
                    let fmt_id = RegisterClipboardFormatW(PCWSTR(wide_name.as_ptr()));
                    if fmt_id != 0 {
                        if let Ok(hg) = GlobalAlloc(GMEM_MOVEABLE, std::mem::size_of::<u32>()) {
                            let ptr = GlobalLock(hg) as *mut u32;
                            if !ptr.is_null() {
                                *ptr = val;
                                let _ = GlobalUnlock(hg);
                                if SetClipboardData(fmt_id, Some(HANDLE(hg.0))).is_err() {
                                    let _ = GlobalFree(Some(hg));
                                }
                            } else {
                                let _ = GlobalFree(Some(hg));
                            }
                        }
                    }
                }
            }

            let byte_len = wide_null.len() * std::mem::size_of::<u16>();
            let hg = GlobalAlloc(GMEM_MOVEABLE, byte_len)
                .map_err(|e| AppError::Injection(format!("GlobalAlloc falló: {e}")))?;
            let ptr = GlobalLock(hg) as *mut u16;
            if ptr.is_null() {
                let _ = GlobalFree(Some(hg));
                return Err(AppError::Injection("GlobalLock devolvió puntero nulo".into()));
            }
            std::ptr::copy_nonoverlapping(wide_null.as_ptr(), ptr, wide_null.len());
            let _ = GlobalUnlock(hg);

            if let Err(e) = SetClipboardData(u32::from(CF_UNICODETEXT.0), Some(HANDLE(hg.0))) {
                let _ = GlobalFree(Some(hg));
                return Err(AppError::Injection(format!("SetClipboardData falló: {e}")));
            }
            Ok(())
        })();

        let _ = CloseClipboard();
        write_res?;
        Ok(GetClipboardSequenceNumber())
    }

    unsafe fn send_paste_chord(use_ctrl_shift_v: bool) -> Result<(), AppError> {
        Self::release_held_modifiers();

        let mut down = vec![Self::vk_input(VK_CONTROL, false)];
        if use_ctrl_shift_v {
            down.push(Self::vk_input(VK_SHIFT, false));
        }
        down.push(Self::vk_input(VK_V, false));
        down.push(Self::vk_input(VK_V, true));

        let sent = SendInput(&down, std::mem::size_of::<INPUT>() as i32);
        thread::sleep(Duration::from_millis(65));

        let mut up = Vec::new();
        if use_ctrl_shift_v {
            up.push(Self::vk_input(VK_SHIFT, true));
        }
        up.push(Self::vk_input(VK_CONTROL, true));
        let _ = SendInput(&up, std::mem::size_of::<INPUT>() as i32);

        if sent == 0 {
            return Err(AppError::Injection(
                "No se pudo enviar el atajo de pegado (SendInput = 0)".into(),
            ));
        }
        Ok(())
    }
}

impl Default for Win32HybridTextInjector {
    fn default() -> Self {
        Self::new()
    }
}

impl TextInjectorPort for Win32HybridTextInjector {
    fn inject_text(
        &self,
        text: &str,
        target: &ActiveWindowContext,
    ) -> Result<InjectionOutcome, AppError> {
        if text.is_empty() {
            return Ok(InjectionOutcome::InjectedDirect);
        }

        let _guard = PASTE_SERIALIZER
            .lock()
            .map_err(|_| AppError::Injection("Mutex de pegado bloqueado".into()))?;

        // Si la ventana destino corre como Administrador y nosotros no, UIPI bloquea SendInput:
        // dejamos el texto listo en el portapapeles y avisamos explícitamente al usuario.
        if target.is_elevated && !is_self_elevated() {
            let wide = to_wide_null(text);
            unsafe {
                Self::write_clipboard_concealed(&wide, false)?;
            }
            return Ok(InjectionOutcome::CopiedOnlyElevatedTarget);
        }

        let utf16: Vec<u16> = text.encode_utf16().collect();
        let has_newlines = text.contains('\n') || text.contains('\r');

        // Ruta 1: Inyección Unicode directa atómica para frases cortas (no toca el portapapeles)
        if !target.is_terminal && !has_newlines && utf16.len() <= DIRECT_UNICODE_MAX_UTF16 {
            unsafe {
                if Self::send_direct_unicode(&utf16).is_ok() {
                    return Ok(InjectionOutcome::InjectedDirect);
                }
            }
        }

        // Ruta 2: Portapapeles transaccional oculto de Win+V + restauración protegida por SequenceNumber
        unsafe {
            let previous_clip = Self::read_current_clipboard_unicode();
            let mut wide_null = utf16;
            wide_null.push(0);

            let published_seq = Self::write_clipboard_concealed(&wide_null, true)?;
            thread::sleep(Duration::from_millis(20));

            let paste_res = Self::send_paste_chord(target.is_terminal);

            // Restauración asíncrona verificando que el usuario no haya copiado algo nuevo mientras tanto
            thread::spawn(move || {
                thread::sleep(Duration::from_millis(190));
                if GetClipboardSequenceNumber() == published_seq {
                    match previous_clip {
                        Some(prev) => {
                            let _ = Self::write_clipboard_concealed(&prev, false);
                        }
                        None => {
                            if OpenClipboard(None).is_ok() {
                                let _ = EmptyClipboard();
                                let _ = CloseClipboard();
                            }
                        }
                    }
                }
            });

            paste_res?;
        }

        Ok(InjectionOutcome::PastedViaClipboard)
    }
}

/// Configura estilos Win32 en el Pill Overlay para que nunca robe el foco ni aparezca en Alt+Tab.
pub fn configure_overlay_window(window: &tauri::WebviewWindow) {
    let win_clone = window.clone();
    let _ = window.run_on_main_thread(move || {
        if let Ok(raw_hwnd) = win_clone.hwnd() {
            let hwnd = HWND(raw_hwnd.0 as *mut c_void);
            unsafe {
                let current = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
                let updated = current
                    | (WS_EX_NOACTIVATE.0 as isize)
                    | (WS_EX_TOOLWINDOW.0 as isize)
                    | (WS_EX_TOPMOST.0 as isize)
                    | (WS_EX_LAYERED.0 as isize);
                SetWindowLongPtrW(hwnd, GWL_EXSTYLE, updated);
                let _ = SetWindowPos(
                    hwnd,
                    Some(HWND_TOPMOST),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
            }
        }
    });
}

static RIGHT_ALT_DOWN: AtomicBool = AtomicBool::new(false);
static PTT_CALLBACK: OnceLock<Box<dyn Fn(LowLevelPttEvent) + Send + Sync>> = OnceLock::new();

unsafe extern "system" fn low_level_kbd_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 && lparam.0 != 0 {
        let kb = &*(lparam.0 as *const KBDLLHOOKSTRUCT);
        if kb.vkCode == u32::from(VK_RMENU.0) {
            let msg = wparam.0 as u32;
            if msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN {
                if !RIGHT_ALT_DOWN.swap(true, Ordering::SeqCst) {
                    if let Some(cb) = PTT_CALLBACK.get() {
                        cb(LowLevelPttEvent::Pressed);
                    }
                }
            } else if (msg == WM_KEYUP || msg == WM_SYSKEYUP)
                && RIGHT_ALT_DOWN.swap(false, Ordering::SeqCst)
            {
                if let Some(cb) = PTT_CALLBACK.get() {
                    cb(LowLevelPttEvent::Released);
                }
            }
        }
    }
    CallNextHookEx(None, code, wparam, lparam)
}

/// Instala un hook `WH_KEYBOARD_LL` en un hilo dedicado con `GetMessageW` para soportar
/// Push-to-Talk manteniendo `Right Alt` (además de los atajos configurables de Tauri).
pub fn install_right_alt_ptt_hook<F>(on_event: F)
where
    F: Fn(LowLevelPttEvent) + Send + Sync + 'static,
{
    if PTT_CALLBACK.set(Box::new(on_event)).is_err() {
        return;
    }

    thread::spawn(|| unsafe {
        if let Ok(_hook) = SetWindowsHookExW(WH_KEYBOARD_LL, Some(low_level_kbd_proc), None, 0) {
            let mut msg = MSG::default();
            while GetMessageW(std::ptr::from_mut(&mut msg), None, 0, 0).0 > 0 {
                let _ = TranslateMessage(std::ptr::from_ref(&msg));
                DispatchMessageW(std::ptr::from_ref(&msg));
            }
        }
    });
}
