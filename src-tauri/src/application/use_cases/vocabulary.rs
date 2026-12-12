use std::sync::Arc;

use chrono::Utc;

use crate::application::ports::{AppError, StoragePort};
use crate::domain::entities::{
    AppProfile, DictationRecord, NewVocabularyTerm, VocabularyExportBundle, VocabularyTerm,
};

pub struct VocabularyUseCase {
    storage: Arc<dyn StoragePort>,
}

impl VocabularyUseCase {
    pub fn new(storage: Arc<dyn StoragePort>) -> Self {
        Self { storage }
    }

    pub fn list_terms(&self) -> Result<Vec<VocabularyTerm>, AppError> {
        self.storage.list_terms()
    }

    pub fn save_term(&self, mut input: NewVocabularyTerm) -> Result<VocabularyTerm, AppError> {
        input.canonical = input.canonical.trim().to_string();
        input.category = if input.category.trim().is_empty() {
            "global".into()
        } else {
            input.category.trim().to_lowercase()
        };
        input.phonetic_aliases = input
            .phonetic_aliases
            .into_iter()
            .map(|a| a.trim().to_string())
            .filter(|a| !a.is_empty())
            .collect();

        let probe = VocabularyTerm {
            id: input.id.unwrap_or(0),
            canonical: input.canonical.clone(),
            phonetic_aliases: input.phonetic_aliases.clone(),
            category: input.category.clone(),
            priority: input.priority,
            enabled: input.enabled,
        };
        probe.validate()?;
        self.storage.upsert_term(&input)
    }

    pub fn delete_term(&self, id: i64) -> Result<(), AppError> {
        self.storage.delete_term(id)
    }

    /// Aprendizaje en 1 clic desde el historial: si el término canónico ya existe le agrega el alias fonético;
    /// si no existe, lo crea con prioridad alta (9).
    pub fn learn_correction(
        &self,
        wrong_heard: &str,
        canonical: &str,
        category: &str,
    ) -> Result<VocabularyTerm, AppError> {
        let clean_canonical = canonical.trim();
        let clean_wrong = wrong_heard.trim();
        let existing = self
            .storage
            .list_terms()?
            .into_iter()
            .find(|t| t.canonical.eq_ignore_ascii_case(clean_canonical));

        if let Some(mut term) = existing {
            if !clean_wrong.is_empty()
                && !clean_wrong.eq_ignore_ascii_case(clean_canonical)
                && !term
                    .phonetic_aliases
                    .iter()
                    .any(|a| a.eq_ignore_ascii_case(clean_wrong))
            {
                term.phonetic_aliases.push(clean_wrong.to_string());
            }
            self.save_term(NewVocabularyTerm {
                id: Some(term.id),
                canonical: term.canonical,
                phonetic_aliases: term.phonetic_aliases,
                category: term.category,
                priority: term.priority,
                enabled: true,
            })
        } else {
            let aliases =
                if !clean_wrong.is_empty() && !clean_wrong.eq_ignore_ascii_case(clean_canonical) {
                    vec![clean_wrong.to_string()]
                } else {
                    vec![]
                };
            self.save_term(NewVocabularyTerm {
                id: None,
                canonical: clean_canonical.to_string(),
                phonetic_aliases: aliases,
                category: category.to_string(),
                priority: 9,
                enabled: true,
            })
        }
    }

    pub fn list_profiles(&self) -> Result<Vec<AppProfile>, AppError> {
        self.storage.list_profiles()
    }

    pub fn save_profile(&self, profile: AppProfile) -> Result<AppProfile, AppError> {
        profile.validate()?;
        self.storage.upsert_profile(&profile)
    }

    pub fn delete_profile(&self, id: i64) -> Result<(), AppError> {
        self.storage.delete_profile(id)
    }

    pub fn list_history(&self, limit: usize) -> Result<Vec<DictationRecord>, AppError> {
        self.storage.list_history(limit)
    }

    pub fn clear_history(&self) -> Result<(), AppError> {
        self.storage.clear_history()
    }

    pub fn export_json(&self) -> Result<String, AppError> {
        let bundle = VocabularyExportBundle {
            version: 1,
            exported_at: Utc::now().to_rfc3339(),
            terms: self.storage.list_terms()?,
            profiles: self.storage.list_profiles()?,
        };
        serde_json::to_string_pretty(&bundle)
            .map_err(|e| AppError::Storage(format!("Error serializando JSON: {e}")))
    }

    pub fn import_json(&self, raw_json: &str) -> Result<usize, AppError> {
        let bundle: VocabularyExportBundle = serde_json::from_str(raw_json)
            .map_err(|e| AppError::Storage(format!("JSON de vocabulario inválido: {e}")))?;

        let existing = self.storage.list_terms()?;
        let mut count = 0usize;

        for incoming in bundle.terms {
            let matched_id = existing
                .iter()
                .find(|t| t.canonical.eq_ignore_ascii_case(&incoming.canonical))
                .map(|t| t.id);

            self.save_term(NewVocabularyTerm {
                id: matched_id,
                canonical: incoming.canonical,
                phonetic_aliases: incoming.phonetic_aliases,
                category: incoming.category,
                priority: incoming.priority.clamp(1, 10),
                enabled: incoming.enabled,
            })?;
            count += 1;
        }

        for mut prof in bundle.profiles {
            prof.id = 0;
            if prof.validate().is_ok() {
                let _ = self.storage.upsert_profile(&prof);
            }
        }

        Ok(count)
    }
}
