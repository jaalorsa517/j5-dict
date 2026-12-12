use std::path::Path;
use std::sync::Mutex;

use rusqlite::{params, Connection};

use crate::application::ports::{AppError, StoragePort};
use crate::domain::entities::{
    AppProfile, DictationMode, DictationRecord, LanConnectionSettings, NewVocabularyTerm,
    VocabularyTerm,
};

pub struct SqliteStorageAdapter {
    conn: Mutex<Connection>,
}

impl SqliteStorageAdapter {
    pub fn open(db_path: &Path) -> Result<Self, AppError> {
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| AppError::Storage(format!("Error creando carpeta de datos: {e}")))?;
        }
        let conn = Connection::open(db_path)
            .map_err(|e| AppError::Storage(format!("Error abriendo SQLite: {e}")))?;

        let adapter = Self {
            conn: Mutex::new(conn),
        };
        adapter.migrate_and_seed()?;
        Ok(adapter)
    }

    fn migrate_and_seed(&self) -> Result<(), AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Storage("Mutex SQLite bloqueado".into()))?;

        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA foreign_keys = ON;

             CREATE TABLE IF NOT EXISTS settings (
                 id INTEGER PRIMARY KEY CHECK (id = 1),
                 payload_json TEXT NOT NULL
             );

             CREATE TABLE IF NOT EXISTS vocabulary_terms (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 canonical TEXT NOT NULL UNIQUE COLLATE NOCASE,
                 phonetic_aliases_json TEXT NOT NULL DEFAULT '[]',
                 category TEXT NOT NULL DEFAULT 'global',
                 priority INTEGER NOT NULL DEFAULT 8,
                 enabled INTEGER NOT NULL DEFAULT 1
             );

             CREATE TABLE IF NOT EXISTS app_profiles (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 name TEXT NOT NULL,
                 exe_pattern TEXT NOT NULL,
                 default_mode TEXT NOT NULL DEFAULT 'fast_literal',
                 categories_json TEXT NOT NULL DEFAULT '[\"*\"]',
                 style_prompt TEXT NOT NULL DEFAULT '',
                 enabled INTEGER NOT NULL DEFAULT 1
             );

             CREATE TABLE IF NOT EXISTS dictation_history (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 created_at TEXT NOT NULL,
                 target_exe TEXT NOT NULL,
                 profile_name TEXT NOT NULL,
                 mode TEXT NOT NULL,
                 audio_duration_ms INTEGER NOT NULL,
                 stt_latency_ms INTEGER NOT NULL,
                 llm_latency_ms INTEGER NOT NULL,
                 raw_text TEXT NOT NULL,
                 final_text TEXT NOT NULL
             );",
        )
        .map_err(|e| AppError::Storage(format!("Fallo en migración SQLite: {e}")))?;

        let term_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM vocabulary_terms", [], |r| r.get(0))
            .unwrap_or(0);

        if term_count == 0 {
            let defaults: &[(&str, &[&str], &str, u8)] = &[
                ("j5-dict", &["jota cinco dict", "j5 dict"], "global", 10),
                (
                    "LiteLLM",
                    &["light llm", "lightllm", "laite ele ele eme"],
                    "tech",
                    10,
                ),
                ("Langfuse", &["landfuse", "landfruse", "lanfius"], "tech", 9),
                ("CosmosMock", &["cosmos mock", "cosmos moc"], "tech", 9),
                ("oMLX", &["omlx", "o mlx", "open mlx"], "tech", 10),
                ("Rust", &["rost", "rasti"], "tech", 9),
                ("Tauri", &["tauri", "taury"], "tech", 9),
                ("TypeScript", &["type script", "taipscript"], "tech", 8),
                ("PostgreSQL", &["postgres", "post grass"], "tech", 8),
            ];

            for (canonical, aliases, category, priority) in defaults {
                let aliases_json = serde_json::to_string(aliases).unwrap_or_else(|_| "[]".into());
                let _ = conn.execute(
                    "INSERT INTO vocabulary_terms (canonical, phonetic_aliases_json, category, priority, enabled)
                     VALUES (?1, ?2, ?3, ?4, 1)",
                    params![canonical, aliases_json, category, priority],
                );
            }
        }

        let profile_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM app_profiles", [], |r| r.get(0))
            .unwrap_or(0);

        if profile_count == 0 {
            let _ = conn.execute(
                "INSERT INTO app_profiles (name, exe_pattern, default_mode, categories_json, style_prompt, enabled)
                 VALUES (?1, ?2, ?3, ?4, ?5, 1)",
                params![
                    "Código & Terminal",
                    "(?i)^(code|code-oss|codium|cursor|zed|devenv|windowsterminal|powershell|pwsh|cmd|konsole|yakuake|gnome-terminal-server|xfce4-terminal|kitty|foot|ghostty|wezterm-gui|alacritty)(\\.exe)?$",
                    "fast_literal",
                    "[\"tech\",\"global\"]",
                    "Respeta exactamente nombres técnicos en inglés, camelCase y comandos sin añadir punto final innecesario."
                ],
            );
            let _ = conn.execute(
                "INSERT INTO app_profiles (name, exe_pattern, default_mode, categories_json, style_prompt, enabled)
                 VALUES (?1, ?2, ?3, ?4, ?5, 1)",
                params![
                    "Mensajería & Correo",
                    "(?i)^(ms-teams|teams|teams-for-linux|slack|outlook|olk|thunderbird|telegram-desktop|discord)(\\.exe)?$",
                    "ai_polished",
                    "[\"*\"]",
                    "Elimina muletillas y aplica puntuación natural y clara en español."
                ],
            );
        }

        Ok(())
    }
}

impl StoragePort for SqliteStorageAdapter {
    fn load_settings(&self) -> Result<LanConnectionSettings, AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Storage("Mutex SQLite bloqueado".into()))?;

        let raw: Option<String> = conn
            .query_row("SELECT payload_json FROM settings WHERE id = 1", [], |r| {
                r.get(0)
            })
            .ok();

        match raw {
            Some(json) => serde_json::from_str(&json)
                .map_err(|e| AppError::Storage(format!("Settings corruptos: {e}"))),
            None => Ok(LanConnectionSettings::default()),
        }
    }

    fn save_settings(&self, settings: &LanConnectionSettings) -> Result<(), AppError> {
        let mut persisted = settings.clone();
        // Jamás guardar indicador de secreto real en SQLite; la key vive en Keyring
        persisted.has_api_key = false;
        let json = serde_json::to_string(&persisted)
            .map_err(|e| AppError::Storage(format!("Error serializando settings: {e}")))?;

        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Storage("Mutex SQLite bloqueado".into()))?;

        conn.execute(
            "INSERT INTO settings (id, payload_json) VALUES (1, ?1)
             ON CONFLICT(id) DO UPDATE SET payload_json = excluded.payload_json",
            params![json],
        )
        .map_err(|e| AppError::Storage(format!("Error guardando settings: {e}")))?;
        Ok(())
    }

    fn list_terms(&self) -> Result<Vec<VocabularyTerm>, AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Storage("Mutex SQLite bloqueado".into()))?;

        let mut stmt = conn
            .prepare(
                "SELECT id, canonical, phonetic_aliases_json, category, priority, enabled
                 FROM vocabulary_terms
                 ORDER BY priority DESC, canonical ASC",
            )
            .map_err(|e| AppError::Storage(e.to_string()))?;

        let rows = stmt
            .query_map([], |row| {
                let aliases_raw: String = row.get(2)?;
                let aliases: Vec<String> = serde_json::from_str(&aliases_raw).unwrap_or_default();
                let priority_i64: i64 = row.get(4)?;
                let enabled_i64: i64 = row.get(5)?;
                Ok(VocabularyTerm {
                    id: row.get(0)?,
                    canonical: row.get(1)?,
                    phonetic_aliases: aliases,
                    category: row.get(3)?,
                    priority: priority_i64.clamp(1, 10) as u8,
                    enabled: enabled_i64 != 0,
                })
            })
            .map_err(|e| AppError::Storage(e.to_string()))?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| AppError::Storage(e.to_string()))?);
        }
        Ok(out)
    }

    fn upsert_term(&self, term: &NewVocabularyTerm) -> Result<VocabularyTerm, AppError> {
        let aliases_json = serde_json::to_string(&term.phonetic_aliases)
            .map_err(|e| AppError::Storage(e.to_string()))?;
        let enabled_int = i32::from(term.enabled);

        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Storage("Mutex SQLite bloqueado".into()))?;

        let id = if let Some(existing_id) = term.id.filter(|&id| id > 0) {
            conn.execute(
                "UPDATE vocabulary_terms
                 SET canonical = ?1, phonetic_aliases_json = ?2, category = ?3, priority = ?4, enabled = ?5
                 WHERE id = ?6",
                params![
                    term.canonical,
                    aliases_json,
                    term.category,
                    i64::from(term.priority),
                    enabled_int,
                    existing_id
                ],
            )
            .map_err(|e| AppError::Storage(format!("Error actualizando término: {e}")))?;
            existing_id
        } else {
            conn.execute(
                "INSERT INTO vocabulary_terms (canonical, phonetic_aliases_json, category, priority, enabled)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(canonical) DO UPDATE SET
                     phonetic_aliases_json = excluded.phonetic_aliases_json,
                     category = excluded.category,
                     priority = excluded.priority,
                     enabled = excluded.enabled",
                params![
                    term.canonical,
                    aliases_json,
                    term.category,
                    i64::from(term.priority),
                    enabled_int
                ],
            )
            .map_err(|e| AppError::Storage(format!("Error insertando término: {e}")))?;

            conn.query_row(
                "SELECT id FROM vocabulary_terms WHERE canonical = ?1 COLLATE NOCASE",
                params![term.canonical],
                |r| r.get(0),
            )
            .map_err(|e| AppError::Storage(e.to_string()))?
        };

        Ok(VocabularyTerm {
            id,
            canonical: term.canonical.clone(),
            phonetic_aliases: term.phonetic_aliases.clone(),
            category: term.category.clone(),
            priority: term.priority,
            enabled: term.enabled,
        })
    }

    fn delete_term(&self, id: i64) -> Result<(), AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Storage("Mutex SQLite bloqueado".into()))?;
        conn.execute("DELETE FROM vocabulary_terms WHERE id = ?1", params![id])
            .map_err(|e| AppError::Storage(e.to_string()))?;
        Ok(())
    }

    fn list_profiles(&self) -> Result<Vec<AppProfile>, AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Storage("Mutex SQLite bloqueado".into()))?;

        let mut stmt = conn
            .prepare(
                "SELECT id, name, exe_pattern, default_mode, categories_json, style_prompt, enabled
                 FROM app_profiles
                 ORDER BY id ASC",
            )
            .map_err(|e| AppError::Storage(e.to_string()))?;

        let rows = stmt
            .query_map([], |row| {
                let mode_str: String = row.get(3)?;
                let cats_raw: String = row.get(4)?;
                let cats: Vec<String> =
                    serde_json::from_str(&cats_raw).unwrap_or_else(|_| vec!["*".into()]);
                let enabled_i64: i64 = row.get(6)?;
                Ok(AppProfile {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    exe_pattern: row.get(2)?,
                    default_mode: DictationMode::from_db(&mode_str),
                    categories: cats,
                    style_prompt: row.get(5)?,
                    enabled: enabled_i64 != 0,
                })
            })
            .map_err(|e| AppError::Storage(e.to_string()))?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| AppError::Storage(e.to_string()))?);
        }
        Ok(out)
    }

    fn upsert_profile(&self, profile: &AppProfile) -> Result<AppProfile, AppError> {
        let cats_json = serde_json::to_string(&profile.categories)
            .map_err(|e| AppError::Storage(e.to_string()))?;
        let enabled_int = i32::from(profile.enabled);

        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Storage("Mutex SQLite bloqueado".into()))?;

        let id = if profile.id > 0 {
            conn.execute(
                "UPDATE app_profiles
                 SET name = ?1, exe_pattern = ?2, default_mode = ?3, categories_json = ?4, style_prompt = ?5, enabled = ?6
                 WHERE id = ?7",
                params![
                    profile.name,
                    profile.exe_pattern,
                    profile.default_mode.as_str(),
                    cats_json,
                    profile.style_prompt,
                    enabled_int,
                    profile.id
                ],
            )
            .map_err(|e| AppError::Storage(e.to_string()))?;
            profile.id
        } else {
            conn.execute(
                "INSERT INTO app_profiles (name, exe_pattern, default_mode, categories_json, style_prompt, enabled)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    profile.name,
                    profile.exe_pattern,
                    profile.default_mode.as_str(),
                    cats_json,
                    profile.style_prompt,
                    enabled_int
                ],
            )
            .map_err(|e| AppError::Storage(e.to_string()))?;
            conn.last_insert_rowid()
        };

        let mut saved = profile.clone();
        saved.id = id;
        Ok(saved)
    }

    fn delete_profile(&self, id: i64) -> Result<(), AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Storage("Mutex SQLite bloqueado".into()))?;
        conn.execute("DELETE FROM app_profiles WHERE id = ?1", params![id])
            .map_err(|e| AppError::Storage(e.to_string()))?;
        Ok(())
    }

    fn append_history(&self, record: &DictationRecord) -> Result<DictationRecord, AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Storage("Mutex SQLite bloqueado".into()))?;

        conn.execute(
            "INSERT INTO dictation_history
             (created_at, target_exe, profile_name, mode, audio_duration_ms, stt_latency_ms, llm_latency_ms, raw_text, final_text)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                record.created_at,
                record.target_exe,
                record.profile_name,
                record.mode.as_str(),
                record.audio_duration_ms as i64,
                record.stt_latency_ms as i64,
                record.llm_latency_ms as i64,
                record.raw_text,
                record.final_text
            ],
        )
        .map_err(|e| AppError::Storage(e.to_string()))?;

        let mut saved = record.clone();
        saved.id = conn.last_insert_rowid();
        Ok(saved)
    }

    fn list_history(&self, limit: usize) -> Result<Vec<DictationRecord>, AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Storage("Mutex SQLite bloqueado".into()))?;

        let mut stmt = conn
            .prepare(
                "SELECT id, created_at, target_exe, profile_name, mode, audio_duration_ms, stt_latency_ms, llm_latency_ms, raw_text, final_text
                 FROM dictation_history
                 ORDER BY id DESC
                 LIMIT ?1",
            )
            .map_err(|e| AppError::Storage(e.to_string()))?;

        let rows = stmt
            .query_map(params![limit as i64], |row| {
                let mode_str: String = row.get(4)?;
                let dur: i64 = row.get(5)?;
                let stt_ms: i64 = row.get(6)?;
                let llm_ms: i64 = row.get(7)?;
                Ok(DictationRecord {
                    id: row.get(0)?,
                    created_at: row.get(1)?,
                    target_exe: row.get(2)?,
                    profile_name: row.get(3)?,
                    mode: DictationMode::from_db(&mode_str),
                    audio_duration_ms: dur.max(0) as u64,
                    stt_latency_ms: stt_ms.max(0) as u64,
                    llm_latency_ms: llm_ms.max(0) as u64,
                    raw_text: row.get(8)?,
                    final_text: row.get(9)?,
                })
            })
            .map_err(|e| AppError::Storage(e.to_string()))?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| AppError::Storage(e.to_string()))?);
        }
        Ok(out)
    }

    fn clear_history(&self) -> Result<(), AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Storage("Mutex SQLite bloqueado".into()))?;
        conn.execute("DELETE FROM dictation_history", [])
            .map_err(|e| AppError::Storage(e.to_string()))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seeds_defaults_and_persists_terms_and_settings() {
        let dir = tempfile::tempdir().unwrap();
        let db = SqliteStorageAdapter::open(&dir.path().join("j5-dict.db")).unwrap();

        let terms = db.list_terms().unwrap();
        assert!(terms.iter().any(|t| t.canonical == "LiteLLM"));
        assert!(terms.iter().any(|t| t.canonical == "j5-dict"));

        let profiles = db.list_profiles().unwrap();
        assert_eq!(profiles.len(), 2);

        let mut settings = db.load_settings().unwrap();
        settings.base_url = "http://192.168.1.10:8000/v1".into();
        settings.has_api_key = true;
        db.save_settings(&settings).unwrap();

        let reloaded = db.load_settings().unwrap();
        assert_eq!(reloaded.base_url, "http://192.168.1.10:8000/v1");
        assert!(!reloaded.has_api_key);
    }
}
