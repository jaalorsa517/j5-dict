use strsim::levenshtein;

use crate::domain::entities::VocabularyTerm;

#[derive(Debug, Clone)]
struct CompiledCandidate {
    canonical: String,
    normalized_key: String,
    phonetic_key: String,
    is_explicit_alias: bool,
}

/// Normaliza una palabra o n-grama eliminando puntuación y convirtiendo a minúsculas.
fn normalize_key(raw: &str) -> String {
    raw.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(|c| c.to_lowercase())
        .collect()
}

/// Genera un esqueleto fonético bilingüe (Español + jerga técnica en Inglés)
/// para capturar confusiones típicas de STT ("Light LLM" -> "LiteLLM", "Landfuse" -> "Langfuse", "Rost" -> "Rust").
pub fn bilingual_phonetic_skeleton(normalized: &str) -> String {
    if normalized.is_empty() {
        return String::new();
    }

    let s = normalized
        .replace("light", "lait")
        .replace("lite", "lait")
        .replace("laite", "lait")
        .replace("landf", "langf")
        .replace("lanf", "langf")
        .replace("fruse", "fuse")
        .replace("fius", "fuse")
        .replace("mock", "mok")
        .replace("moc", "mok")
        .replace("rost", "rust")
        .replace("ph", "f")
        .replace("qu", "k")
        .replace("ck", "k")
        .replace("ll", "y")
        .replace("ch", "x");

    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(chars.len());
    let mut prev: Option<char> = None;

    for idx in 0..chars.len() {
        let c = chars[idx];
        let next = chars.get(idx + 1).copied();
        let folded = match c {
            'h' => continue, // h muda en español
            'v' => 'b',
            'z' => 's',
            'c' if matches!(next, Some('e' | 'i')) => 's',
            'c' => 'k',
            'g' if matches!(next, Some('e' | 'i')) => 'j',
            'y' if next.is_none() => 'i',
            other => other,
        };

        if prev != Some(folded) {
            out.push(folded);
            prev = Some(folded);
        }
    }

    out
}

/// Separa prefijo y sufijo de puntuación sin romper caracteres UTF-8 multibyte (`¿`, `¡`, `«`, etc.).
fn split_outer_punctuation(token: &str) -> (&str, &str, &str) {
    let start = token
        .char_indices()
        .find(|(_, c)| c.is_alphanumeric())
        .map(|(i, _)| i)
        .unwrap_or(token.len());

    if start == token.len() {
        return (token, "", "");
    }

    let end = token
        .char_indices()
        .rev()
        .find(|(_, c)| c.is_alphanumeric())
        .map(|(i, c)| i + c.len_utf8())
        .unwrap_or(start);

    (&token[..start], &token[start..end], &token[end..])
}

/// Compila el diccionario activo en claves normalizadas y fonéticas.
fn compile_candidates(terms: &[VocabularyTerm]) -> Vec<CompiledCandidate> {
    let mut compiled = Vec::new();
    for term in terms.iter().filter(|t| t.enabled) {
        let canonical = term.canonical.trim();
        if canonical.is_empty() {
            continue;
        }
        let norm = normalize_key(canonical);
        if !norm.is_empty() {
            compiled.push(CompiledCandidate {
                canonical: canonical.to_string(),
                phonetic_key: bilingual_phonetic_skeleton(&norm),
                normalized_key: norm,
                is_explicit_alias: false,
            });
        }
        for alias in &term.phonetic_aliases {
            let alias_norm = normalize_key(alias);
            if !alias_norm.is_empty() {
                compiled.push(CompiledCandidate {
                    canonical: canonical.to_string(),
                    phonetic_key: bilingual_phonetic_skeleton(&alias_norm),
                    normalized_key: alias_norm,
                    is_explicit_alias: true,
                });
            }
        }
    }
    compiled
}

fn is_spanish_connector(norm_word: &str) -> bool {
    matches!(
        norm_word,
        "y" | "e"
            | "o"
            | "u"
            | "a"
            | "de"
            | "del"
            | "al"
            | "el"
            | "la"
            | "los"
            | "las"
            | "un"
            | "una"
            | "en"
            | "con"
            | "sin"
            | "por"
            | "para"
            | "que"
            | "es"
            | "se"
            | "mi"
            | "tu"
            | "su"
    )
}

fn score_ngram(
    ngram_norm: &str,
    ngram_phonetic: &str,
    has_connector_edge: bool,
    candidates: &[CompiledCandidate],
    threshold: f64,
) -> Option<(String, f64)> {
    if ngram_norm.is_empty() || ngram_norm.chars().count() > 60 {
        return None;
    }
    // Evitar alterar palabras muy cortas de uso común en español ("el", "la", "en", "con")
    // salvo que coincidan exactamente con un alias explícito definido por el usuario.
    let ngram_len = ngram_norm.chars().count();

    let mut best: Option<(&str, f64)> = None;

    for cand in candidates {
        if ngram_norm == cand.normalized_key {
            let exact_score = if cand.is_explicit_alias { 0.0 } else { 0.001 };
            return Some((cand.canonical.clone(), exact_score));
        }

        // Un n-grama difuso nunca debe absorber conjunciones o preposiciones en sus bordes ("y Landfuse", "o Landfruse")
        if has_connector_edge || ngram_len < 4 {
            continue;
        }

        let cand_len = cand.normalized_key.chars().count();
        let max_len = ngram_len.max(cand_len) as f64;
        let len_diff = ngram_len.abs_diff(cand_len) as f64;
        let max_allowed_diff = (max_len * 0.25).max(2.0);
        if len_diff > max_allowed_diff {
            continue;
        }

        let raw_dist = levenshtein(ngram_norm, &cand.normalized_key) as f64 / max_len;
        let phonetic_equal = !ngram_phonetic.is_empty() && ngram_phonetic == cand.phonetic_key;

        let combined_score = if phonetic_equal {
            raw_dist * 0.30
        } else {
            raw_dist
        };

        if combined_score <= threshold
            && best
                .as_ref()
                .is_none_or(|(_, best_score)| combined_score < *best_score)
        {
            best = Some((&cand.canonical, combined_score));
        }
    }

    best.map(|(word, score)| (word.to_string(), score))
}

/// Aplica correcciones deterministas de vocabulario personal sobre la transcripción (< 1 ms).
/// Evalúa n-gramas de hasta 4 palabras respetando fronteras de puntuación interna.
pub fn apply_vocabulary_corrections(
    text: &str,
    terms: &[VocabularyTerm],
    fuzzy_threshold: f64,
) -> String {
    if text.trim().is_empty() || terms.is_empty() {
        return text.to_string();
    }

    let candidates = compile_candidates(terms);
    if candidates.is_empty() {
        return text.to_string();
    }

    let words: Vec<&str> = text.split_whitespace().collect();
    let mut output: Vec<String> = Vec::with_capacity(words.len());
    let mut idx = 0;

    while idx < words.len() {
        let max_window = 4.min(words.len() - idx);
        let mut best_match: Option<(usize, String, f64)> = None;

        for n in (1..=max_window).rev() {
            let slice = &words[idx..idx + n];

            // No cruzar signos de puntuación intermedios (ej. "Light LLM, hola" se corta en la coma)
            if slice[..n.saturating_sub(1)]
                .iter()
                .any(|w| !split_outer_punctuation(w).2.is_empty())
            {
                continue;
            }

            let first_norm = normalize_key(slice[0]);
            let last_norm = normalize_key(slice[n - 1]);
            let has_connector_edge =
                n > 1 && (is_spanish_connector(&first_norm) || is_spanish_connector(&last_norm));

            let joined_norm: String = slice.iter().map(|w| normalize_key(w)).collect();
            let joined_phonetic = bilingual_phonetic_skeleton(&joined_norm);

            if let Some((canonical, score)) = score_ngram(
                &joined_norm,
                &joined_phonetic,
                has_connector_edge,
                &candidates,
                fuzzy_threshold,
            ) {
                let prefer = best_match.as_ref().is_none_or(|(best_n, _, best_score)| {
                    score < *best_score || ((score - *best_score).abs() < 1e-6 && n > *best_n)
                });
                if prefer {
                    best_match = Some((n, canonical, score));
                }
            }
        }

        if let Some((n, canonical, _)) = best_match {
            let first_prefix = split_outer_punctuation(words[idx]).0;
            let last_suffix = split_outer_punctuation(words[idx + n - 1]).2;
            output.push(format!("{first_prefix}{canonical}{last_suffix}"));
            idx += n;
        } else {
            output.push(words[idx].to_string());
            idx += 1;
        }
    }

    output.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_dictionary() -> Vec<VocabularyTerm> {
        vec![
            VocabularyTerm {
                id: 1,
                canonical: "LiteLLM".into(),
                phonetic_aliases: vec!["laite ele ele eme".into()],
                category: "tech".into(),
                priority: 10,
                enabled: true,
            },
            VocabularyTerm {
                id: 2,
                canonical: "Langfuse".into(),
                phonetic_aliases: vec!["landfruse".into()],
                category: "tech".into(),
                priority: 9,
                enabled: true,
            },
            VocabularyTerm {
                id: 3,
                canonical: "CosmosMock".into(),
                phonetic_aliases: vec![],
                category: "tech".into(),
                priority: 9,
                enabled: true,
            },
            VocabularyTerm {
                id: 4,
                canonical: "Rust".into(),
                phonetic_aliases: vec!["rost".into()],
                category: "tech".into(),
                priority: 8,
                enabled: true,
            },
            VocabularyTerm {
                id: 5,
                canonical: "Tauri".into(),
                phonetic_aliases: vec![],
                category: "tech".into(),
                priority: 8,
                enabled: true,
            },
        ]
    }

    #[test]
    fn fixes_real_raw_whisper_and_qwen_misrecognitions() {
        let terms = test_dictionary();
        let raw = "Hola, estoy probando el dictado con inteligencia artificial en Light LLM, Landfuse y Cosmos Mock desde la red local con Rost y Tauri.";
        let fixed = apply_vocabulary_corrections(raw, &terms, 0.24);
        assert_eq!(
            fixed,
            "Hola, estoy probando el dictado con inteligencia artificial en LiteLLM, Langfuse y CosmosMock desde la red local con Rust y Tauri."
        );
    }

    #[test]
    fn fixes_multiword_explicit_alias_and_preserves_spanish_punctuation() {
        let terms = test_dictionary();
        let raw = "¿Usamos laite ele ele eme o Landfruse?";
        let fixed = apply_vocabulary_corrections(raw, &terms, 0.24);
        assert_eq!(fixed, "¿Usamos LiteLLM o Langfuse?");
    }

    #[test]
    fn does_not_cross_comma_boundaries_or_corrupt_ordinary_words() {
        let terms = test_dictionary();
        let raw = "En Light LLM, cada prueba local corre muy rápido.";
        let fixed = apply_vocabulary_corrections(raw, &terms, 0.24);
        assert_eq!(fixed, "En LiteLLM, cada prueba local corre muy rápido.");
    }
}
