use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter};

use crate::application::ports::{DictationUiEvent, InjectionOutcome, UiEventPort};
use crate::domain::entities::{DictationMode, DictationPhase, ThemePreference};
use crate::presentation::tray::update_tray_visual;
use crate::presentation::windows::{hide_overlay, open_settings_window, show_overlay};

pub const UI_EVENT_CHANNEL: &str = "j5://dictation-event";

#[derive(Debug, Clone, Serialize)]
pub struct DictationSnapshot {
    pub phase: DictationPhase,
    pub mode: DictationMode,
    pub profile_name: String,
    pub target_exe: String,
    pub message: String,
    pub theme: ThemePreference,
}

impl Default for DictationSnapshot {
    fn default() -> Self {
        Self {
            phase: DictationPhase::Idle,
            mode: DictationMode::FastLiteral,
            profile_name: "General".into(),
            target_exe: String::new(),
            message: "j5-dict listo".into(),
            theme: ThemePreference::System,
        }
    }
}

pub struct TauriUiEventAdapter {
    app_handle: AppHandle,
    snapshot: Mutex<DictationSnapshot>,
    last_outcome: Mutex<Option<InjectionOutcome>>,
    pending_tab: Mutex<Option<String>>,
    hide_generation: Arc<AtomicU64>,
}

impl TauriUiEventAdapter {
    pub fn new(app_handle: AppHandle, initial_theme: ThemePreference) -> Self {
        let snap = DictationSnapshot {
            theme: initial_theme,
            ..Default::default()
        };
        Self {
            app_handle,
            snapshot: Mutex::new(snap),
            last_outcome: Mutex::new(None),
            pending_tab: Mutex::new(None),
            hide_generation: Arc::new(AtomicU64::new(0)),
        }
    }

    pub fn open_tab(&self, tab_id: &str) {
        if let Ok(mut pending) = self.pending_tab.lock() {
            *pending = Some(tab_id.to_string());
        }
        open_settings_window(&self.app_handle);
        let _ = self.app_handle.emit(
            UI_EVENT_CHANNEL,
            &DictationUiEvent::NavigateTab {
                tab_id: tab_id.to_string(),
            },
        );
    }

    pub fn take_pending_tab(&self) -> Option<String> {
        self.pending_tab.lock().ok().and_then(|mut g| g.take())
    }

    pub fn current_snapshot(&self) -> DictationSnapshot {
        self.snapshot
            .lock()
            .map(|s| s.clone())
            .unwrap_or_default()
    }

    pub fn set_theme(&self, theme: ThemePreference) {
        if let Ok(mut s) = self.snapshot.lock() {
            s.theme = theme;
        }
        let _ = self
            .app_handle
            .emit(UI_EVENT_CHANNEL, &DictationUiEvent::ThemeChanged { theme });
    }

    pub fn clear_error(&self) {
        let cleared_snap = if let Ok(mut s) = self.snapshot.lock() {
            if s.phase != DictationPhase::Error {
                return;
            }
            s.phase = DictationPhase::Idle;
            s.message = "j5-dict listo".into();
            s.clone()
        } else {
            return;
        };

        update_tray_visual(
            &self.app_handle,
            DictationPhase::Idle,
            "j5-dict — Listo para dictar",
        );
        hide_overlay(&self.app_handle);
        let _ = self.app_handle.emit(
            UI_EVENT_CHANNEL,
            &DictationUiEvent::PhaseChanged {
                phase: DictationPhase::Idle,
                mode: cleared_snap.mode,
                profile_name: cleared_snap.profile_name,
                target_exe: cleared_snap.target_exe,
                message: cleared_snap.message,
            },
        );
    }

    pub fn preview_overlay(&self) {
        let gen = self.hide_generation.fetch_add(1, Ordering::SeqCst) + 1;
        let snap = self.current_snapshot();
        let _ = self.app_handle.emit(
            UI_EVENT_CHANNEL,
            &DictationUiEvent::PhaseChanged {
                phase: DictationPhase::Recording,
                mode: snap.mode,
                profile_name: "Vista previa".into(),
                target_exe: String::new(),
                message: "Pill flotante activa".into(),
            },
        );
        show_overlay(&self.app_handle);

        let handle = self.app_handle.clone();
        let gen_ref = self.hide_generation.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(Duration::from_millis(2400)).await;
            if gen_ref.load(Ordering::SeqCst) != gen {
                return;
            }
            let _ = handle.emit(
                UI_EVENT_CHANNEL,
                &DictationUiEvent::PhaseChanged {
                    phase: DictationPhase::Idle,
                    mode: snap.mode,
                    profile_name: snap.profile_name,
                    target_exe: String::new(),
                    message: "j5-dict listo".into(),
                },
            );
            hide_overlay(&handle);
        });
    }
}

impl UiEventPort for TauriUiEventAdapter {
    fn emit(&self, event: DictationUiEvent) {
        match &event {
            DictationUiEvent::DictationCompleted { outcome, .. } => {
                if let Ok(mut guard) = self.last_outcome.lock() {
                    *guard = Some(*outcome);
                }
            }
            DictationUiEvent::ThemeChanged { theme } => {
                if let Ok(mut snap) = self.snapshot.lock() {
                    snap.theme = *theme;
                }
            }
            DictationUiEvent::PhaseChanged {
                phase,
                mode,
                profile_name,
                target_exe,
                message,
            } => {
                if let Ok(mut snap) = self.snapshot.lock() {
                    snap.phase = *phase;
                    snap.mode = *mode;
                    snap.profile_name = profile_name.clone();
                    snap.target_exe = target_exe.clone();
                    snap.message = message.clone();
                }

                let gen = self.hide_generation.fetch_add(1, Ordering::SeqCst) + 1;
                match phase {
                    DictationPhase::Recording => {
                        update_tray_visual(
                            &self.app_handle,
                            *phase,
                            "j5-dict — GRABANDO voz...",
                        );
                        show_overlay(&self.app_handle);
                    }
                    DictationPhase::Transcribing
                    | DictationPhase::Refining
                    | DictationPhase::Injecting => {
                        update_tray_visual(
                            &self.app_handle,
                            *phase,
                            &format!("j5-dict — {message}"),
                        );
                        show_overlay(&self.app_handle);
                    }
                    DictationPhase::Idle => {
                        update_tray_visual(
                            &self.app_handle,
                            *phase,
                            "j5-dict — Listo para dictar",
                        );
                        let last = self.last_outcome.lock().ok().and_then(|mut g| g.take());
                        let keep_ms = match last {
                            Some(
                                InjectionOutcome::CopiedOnlyFallback
                                | InjectionOutcome::CopiedOnlyElevatedTarget,
                            ) => 2800,
                            _ => 850,
                        };
                        let handle = self.app_handle.clone();
                        let gen_ref = self.hide_generation.clone();
                        tauri::async_runtime::spawn(async move {
                            tokio::time::sleep(Duration::from_millis(keep_ms)).await;
                            if gen_ref.load(Ordering::SeqCst) == gen {
                                hide_overlay(&handle);
                            }
                        });
                    }
                    DictationPhase::Error => {
                        update_tray_visual(
                            &self.app_handle,
                            *phase,
                            &format!("j5-dict — Error: {message}"),
                        );
                        show_overlay(&self.app_handle);
                        let handle = self.app_handle.clone();
                        let gen_ref = self.hide_generation.clone();
                        tauri::async_runtime::spawn(async move {
                            tokio::time::sleep(Duration::from_millis(3200)).await;
                            if gen_ref.load(Ordering::SeqCst) == gen {
                                hide_overlay(&handle);
                            }
                        });
                    }
                }
            }
            DictationUiEvent::AudioSpectrum { .. } | DictationUiEvent::NavigateTab { .. } => {}
        }

        let _ = self.app_handle.emit(UI_EVENT_CHANNEL, &event);
    }
}
