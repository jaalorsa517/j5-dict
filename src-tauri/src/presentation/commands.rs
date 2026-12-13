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
pub fn clear_error(container: State<'_, AppContainer>) {
    container.ui_events.clear_error();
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

#[derive(Debug, Serialize)]
pub struct UpdateCheckResult {
    pub current_version: String,
    pub latest_version: Option<String>,
    pub update_available: bool,
    pub release_url: String,
    pub message: String,
}

#[derive(Debug, Deserialize)]
struct GithubLatestRelease {
    tag_name: String,
    html_url: Option<String>,
}

const GITHUB_LATEST_RELEASE_API: &str =
    "https://api.github.com/repos/jaalorsa517/j5-dict/releases/latest";
const GITHUB_RELEASES_PAGE: &str = "https://github.com/jaalorsa517/j5-dict/releases";
const GITHUB_REPO_PREFIX: &str = "https://github.com/jaalorsa517/j5-dict/";

fn parse_semver(raw: &str) -> Option<((u64, u64, u64), bool)> {
    let trimmed = raw.trim().trim_start_matches(['v', 'V']);
    let (core, is_prerelease) = match trimmed.split_once('-') {
        Some((c, _)) => (c, true),
        None => (trimmed, false),
    };
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    Some(((major, minor, patch), is_prerelease))
}

fn is_newer_version(current: &str, latest: &str) -> bool {
    match (parse_semver(current), parse_semver(latest)) {
        (Some((cur_ver, cur_pre)), Some((lat_ver, lat_pre))) => {
            if lat_ver != cur_ver {
                lat_ver > cur_ver
            } else {
                // Una versión estable (1.0.0) es más nueva que una prerelease (1.0.0-beta)
                cur_pre && !lat_pre
            }
        }
        _ => false,
    }
}

#[tauri::command]
pub async fn check_for_updates() -> Result<UpdateCheckResult, String> {
    let current_version = env!("CARGO_PKG_VERSION").to_string();

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(8))
        .build()
        .map_err(|e| format!("No se pudo inicializar el cliente HTTP: {e}"))?;

    let response = client
        .get(GITHUB_LATEST_RELEASE_API)
        .header(
            reqwest::header::USER_AGENT,
            format!("j5-dict/{current_version}"),
        )
        .header(reqwest::header::ACCEPT, "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| format!("No se pudo conectar con GitHub: {e}"))?;

    if response.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(UpdateCheckResult {
            current_version,
            latest_version: None,
            update_available: false,
            release_url: GITHUB_RELEASES_PAGE.to_string(),
            message: "Aún no hay versiones publicadas en GitHub Releases.".to_string(),
        });
    }

    if !response.status().is_success() {
        return Err(format!(
            "GitHub respondió con estado HTTP {}. Intenta de nuevo más tarde.",
            response.status().as_u16()
        ));
    }

    let release: GithubLatestRelease = response
        .json()
        .await
        .map_err(|e| format!("No se pudo leer la respuesta de GitHub: {e}"))?;

    let latest_clean = release
        .tag_name
        .trim()
        .trim_start_matches(['v', 'V'])
        .to_string();

    let release_url = release
        .html_url
        .filter(|u| u.starts_with(GITHUB_REPO_PREFIX))
        .unwrap_or_else(|| GITHUB_RELEASES_PAGE.to_string());

    let update_available = is_newer_version(&current_version, &latest_clean);
    let message = if update_available {
        format!("Hay una nueva versión disponible: v{latest_clean} (tienes v{current_version}).")
    } else {
        format!("Tienes la última versión instalada (v{current_version}).")
    };

    Ok(UpdateCheckResult {
        current_version,
        latest_version: Some(latest_clean),
        update_available,
        release_url,
        message,
    })
}

#[tauri::command]
pub fn exit_app(app: tauri::AppHandle) {
    app.exit(0);
}

#[tauri::command]
pub fn open_external_url(url: String) -> Result<(), String> {
    if !url.starts_with("https://") || url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err("Solo se permiten URLs https:// válidas".to_string());
    }

    #[cfg(target_os = "macos")]
    let status = std::process::Command::new("open").arg(&url).spawn();

    #[cfg(target_os = "linux")]
    let status = std::process::Command::new("xdg-open").arg(&url).spawn();

    #[cfg(target_os = "windows")]
    let status = std::process::Command::new("rundll32")
        .args(["url.dll,FileProtocolHandler", &url])
        .spawn();

    status
        .map(|_| ())
        .map_err(|e| format!("No se pudo abrir el enlace externo: {e}"))
}

#[cfg(test)]
mod tests {
    use super::is_newer_version;

    #[test]
    fn semver_comparison_detects_newer_versions() {
        assert!(is_newer_version("1.0.0", "1.0.1"));
        assert!(is_newer_version("1.0.0", "v1.1.0"));
        assert!(is_newer_version("1.0.0", "2.0.0"));
        assert!(is_newer_version("1.0.0-beta.1", "1.0.0"));

        assert!(!is_newer_version("1.0.0", "1.0.0"));
        assert!(!is_newer_version("1.0.0", "v1.0.0"));
        assert!(!is_newer_version("1.2.0", "1.1.9"));
        assert!(!is_newer_version("1.0.0", "1.0.0-rc.1"));
        assert!(!is_newer_version("1.0.0", "invalid"));
    }
}
