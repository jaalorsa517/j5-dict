#[cfg(windows)]
pub mod windows;

#[cfg(target_os = "linux")]
pub mod linux;

#[cfg(not(any(windows, target_os = "linux")))]
pub mod fallback;

#[cfg(windows)]
pub use windows::{
    configure_overlay_window, install_right_alt_ptt_hook,
    Win32ContextAdapter as PlatformContextAdapter,
    Win32HybridTextInjector as PlatformTextInjectorAdapter,
};

#[cfg(target_os = "linux")]
pub use linux::{
    configure_overlay_window, install_right_alt_ptt_hook, linux_environment_summary,
    LinuxContextAdapter as PlatformContextAdapter,
    LinuxHybridTextInjector as PlatformTextInjectorAdapter,
};

#[cfg(not(target_os = "linux"))]
pub fn linux_environment_summary() -> serde_json::Value {
    #[cfg(windows)]
    {
        serde_json::json!({
            "os": "windows",
            "session_type": "Win32",
            "desktop": "Windows",
            "auto_paste_ready": true,
            "tools": {}
        })
    }
    #[cfg(not(windows))]
    {
        serde_json::json!({
            "os": std::env::consts::OS,
            "session_type": "Desktop",
            "desktop": std::env::consts::OS,
            "auto_paste_ready": false,
            "tools": {}
        })
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
pub use fallback::{
    configure_overlay_window, install_right_alt_ptt_hook,
    FallbackContextAdapter as PlatformContextAdapter,
    FallbackTextInjector as PlatformTextInjectorAdapter,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LowLevelPttEvent {
    Pressed,
    Released,
}
