use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};

use crate::application::ports::ServerHealthReport;
use crate::domain::entities::{
    AppProfile, DictationMode, DictationPhase, DictationRecord, LanConnectionSettings,
    NewVocabularyTerm, VocabularyTerm,
};
use crate::infrastructure::platform::linux_environment_summary;
use crate::presentation::events::DictationSnapshot;
use crate::presentation::shortcuts::{get_shortcut_statuses, reload_global_shortcuts, ShortcutStatus};
use crate::presentation::AppContainer;

#[derive(Debug, Serialize)]
pub struct EnvironmentDiagnostics {
    pub platform: serde_json::Value,
    pub shortcuts: Vec<ShortcutStatus>,
}

#[derive(Debug, Deserialize)]
pub struct SaveSettingsRequest {
    pub settings: LanConnectionSettings,
    pub new_api_key: Option<String>,
    #[serde(default)]
    pub clear_api_key: bool,
}

#[derive(Debug, Deserialize)]
pub struct TestConnectionRequest {
    pub settings: Option<LanConnectionSettings>,
    pub api_key: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct LearnCorrectionRequest {
    pub wrong_heard: String,
    pub canonical: String,
    pub category: String,
}

#[tauri::command]
pub fn get_settings(container: State<'_, AppContainer>) -> Result<LanConnectionSettings, String> {
    container
        .settings
        .get_settings()
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn save_settings(
    app: AppHandle,
    container: State<'_, AppContainer>,
    req: SaveSettingsRequest,
) -> Result<LanConnectionSettings, String> {
    let updated = container
        .settings
        .update_settings(req.settings, req.new_api_key, req.clear_api_key)
        .map_err(|e| e.to_string())?;

    container.ui_events.set_theme(updated.theme);

    if let Err(shortcut_err) = reload_global_shortcuts(&app, &updated) {
        log::warn!("[j5-dict] Aviso al recargar atajos globales: {shortcut_err}");
    }
    Ok(updated)
}

#[tauri::command]
pub fn get_environment_diagnostics() -> EnvironmentDiagnostics {
    EnvironmentDiagnostics {
        platform: linux_environment_summary(),
        shortcuts: get_shortcut_statuses(),
    }
}

#[tauri::command]
pub fn get_dictation_snapshot(container: State<'_, AppContainer>) -> DictationSnapshot {
    container.ui_events.current_snapshot()
}

#[tauri::command]
pub fn preview_overlay(container: State<'_, AppContainer>) {
    container.ui_events.preview_overlay();
}

#[tauri::command]
pub async fn test_lan_connection(
    container: State<'_, AppContainer>,
    req: TestConnectionRequest,
) -> Result<ServerHealthReport, String> {
    container
        .settings
        .test_connection(req.settings, req.api_key)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_microphones(container: State<'_, AppContainer>) -> Result<Vec<String>, String> {
    container
        .settings
        .list_microphones()
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_terms(container: State<'_, AppContainer>) -> Result<Vec<VocabularyTerm>, String> {
    container.vocabulary.list_terms().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn save_term(
    container: State<'_, AppContainer>,
    term: NewVocabularyTerm,
) -> Result<VocabularyTerm, String> {
    container
        .vocabulary
        .save_term(term)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn delete_term(container: State<'_, AppContainer>, id: i64) -> Result<(), String> {
    container
        .vocabulary
        .delete_term(id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn learn_correction(
    container: State<'_, AppContainer>,
    req: LearnCorrectionRequest,
) -> Result<VocabularyTerm, String> {
    container
        .vocabulary
        .learn_correction(&req.wrong_heard, &req.canonical, &req.category)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_profiles(container: State<'_, AppContainer>) -> Result<Vec<AppProfile>, String> {
    container
        .vocabulary
        .list_profiles()
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn save_profile(
    container: State<'_, AppContainer>,
    profile: AppProfile,
) -> Result<AppProfile, String> {
    container
        .vocabulary
        .save_profile(profile)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn delete_profile(container: State<'_, AppContainer>, id: i64) -> Result<(), String> {
    container
        .vocabulary
        .delete_profile(id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_history(
    container: State<'_, AppContainer>,
    limit: Option<usize>,
) -> Result<Vec<DictationRecord>, String> {
    container
        .vocabulary
        .list_history(limit.unwrap_or(50))
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn clear_history(container: State<'_, AppContainer>) -> Result<(), String> {
    container
        .vocabulary
        .clear_history()
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn export_vocabulary_json(container: State<'_, AppContainer>) -> Result<String, String> {
    container
        .vocabulary
        .export_json()
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn import_vocabulary_json(
    container: State<'_, AppContainer>,
    raw_json: String,
) -> Result<usize, String> {
    container
        .vocabulary
        .import_json(&raw_json)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_dictation_phase(container: State<'_, AppContainer>) -> DictationPhase {
    container.dictation.current_phase()
}

#[tauri::command]
pub async fn toggle_dictation(
    container: State<'_, AppContainer>,
    mode: Option<DictationMode>,
) -> Result<Option<DictationRecord>, String> {
    container
        .dictation
        .toggle_dictation(mode)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn cancel_dictation(container: State<'_, AppContainer>) {
    container.dictation.cancel_dictation();
}

#[tauri::command]
pub fn get_app_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

#[tauri::command]
pub fn take_pending_tab(container: State<'_, AppContainer>) -> Option<String> {
    container.ui_events.take_pending_tab()
}

#[tauri::command]
pub fn exit_app(app: tauri::AppHandle) {
    app.exit(0);
}
