use crate::domain::entities::VocabularyTerm;

/// Filtra los términos activos aplicables a las categorías del perfil (más `"global"`).
pub fn filter_terms_for_categories<'a>(
    terms: &'a [VocabularyTerm],
    allowed_categories: &[String],
) -> Vec<&'a VocabularyTerm> {
    let allow_all = allowed_categories.is_empty()
        || allowed_categories
            .iter()
            .any(|c| c.eq_ignore_ascii_case("*"));

    let mut filtered: Vec<&VocabularyTerm> = terms
        .iter()
        .filter(|term| {
            if !term.enabled {
                return false;
            }
            if allow_all || term.category.eq_ignore_ascii_case("global") {
                return true;
            }
            allowed_categories
                .iter()
                .any(|cat| cat.eq_ignore_ascii_case(&term.category))
        })
        .collect();

    // Orden determinista: mayor prioridad primero, luego alfabético
    filtered.sort_by(|a, b| {
        b.priority
            .cmp(&a.priority)
            .then_with(|| a.canonical.cmp(&b.canonical))
    });
    filtered
}

/// Construye un prompt compacto para el decodificador STT (< 180 tokens en Whisper/Qwen3-ASR)
/// evitando alucinaciones o desbordamiento de la ventana de 224 tokens de Whisper.
pub fn build_stt_glossary_prompt(
    terms: &[VocabularyTerm],
    allowed_categories: &[String],
    max_terms: usize,
    max_chars: usize,
) -> String {
    let selected = filter_terms_for_categories(terms, allowed_categories);
    if selected.is_empty() || max_terms == 0 {
        return String::new();
    }

    let prefix = "Glosario: ";
    let mut items: Vec<&str> = Vec::with_capacity(max_terms.min(selected.len()));
    let mut current_len = prefix.len() + 1;

    for term in selected.into_iter().take(max_terms) {
        let word = term.canonical.trim();
        if word.is_empty() {
            continue;
        }
        let added_len = if items.is_empty() {
            word.len()
        } else {
            word.len() + 2
        };
        if current_len + added_len > max_chars {
            break;
        }
        items.push(word);
        current_len += added_len;
    }

    if items.is_empty() {
        String::new()
    } else {
        format!("{prefix}{}.", items.join(", "))
    }
}

/// Construye un System Prompt 100% determinista e invariante entre peticiones
/// para maximizar el acierto de KV Prefix Cache (~97%) en oMLX.
pub fn build_static_llm_system_prompt(terms: &[VocabularyTerm], style_prompt: &str) -> String {
    let mut active_terms: Vec<&VocabularyTerm> = terms.iter().filter(|t| t.enabled).collect();
    // Orden estrictamente alfabético para que el prefijo de tokens en oMLX sea idéntico
    active_terms.sort_by(|a, b| a.canonical.cmp(&b.canonical));

    let mut prompt = String::from(
        "Eres el motor de post-procesamiento de dictado por voz de j5-dict.\n\
         REGLAS ESTRICTAS:\n\
         1. Corrige ÚNICAMENTE errores fonéticos de términos del diccionario personal, puntuación, mayúsculas y muletillas evidentes.\n\
         2. NO agregues saludos, explicaciones, comillas envolventes ni cambies la intención del hablante.\n\
         3. Devuelve EXCLUSIVAMENTE el texto final listo para insertar en el cursor.\n",
    );

    let trimmed_style = style_prompt.trim();
    if !trimmed_style.is_empty() {
        prompt.push_str("\nESTILO DEL PERFIL ACTIVO:\n");
        prompt.push_str(trimmed_style);
        prompt.push('\n');
    }

    if !active_terms.is_empty() {
        prompt.push_str("\nDICCIONARIO PERSONAL CANÓNICO:\n");
        for term in active_terms {
            if term.phonetic_aliases.is_empty() {
                prompt.push_str(&format!("- {}\n", term.canonical));
            } else {
                prompt.push_str(&format!(
                    "- {} (variantes fonéticas: {})\n",
                    term.canonical,
                    term.phonetic_aliases.join(", ")
                ));
            }
        }
    }

    prompt
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_terms() -> Vec<VocabularyTerm> {
        vec![
            VocabularyTerm {
                id: 1,
                canonical: "LiteLLM".into(),
                phonetic_aliases: vec!["light llm".into()],
                category: "tech".into(),
                priority: 10,
                enabled: true,
            },
            VocabularyTerm {
                id: 2,
                canonical: "Langfuse".into(),
                phonetic_aliases: vec!["landfuse".into()],
                category: "tech".into(),
                priority: 9,
                enabled: true,
            },
            VocabularyTerm {
                id: 3,
                canonical: "j5-dict".into(),
                phonetic_aliases: vec![],
                category: "global".into(),
                priority: 10,
                enabled: true,
            },
            VocabularyTerm {
                id: 4,
                canonical: "Inactivo".into(),
                phonetic_aliases: vec![],
                category: "tech".into(),
                priority: 10,
                enabled: false,
            },
        ]
    }

    #[test]
    fn stt_glossary_prioritizes_and_includes_global() {
        let terms = sample_terms();
        let prompt = build_stt_glossary_prompt(&terms, &["tech".into()], 10, 500);
        assert_eq!(prompt, "Glosario: LiteLLM, j5-dict, Langfuse.");
    }

    #[test]
    fn stt_glossary_respects_max_chars_budget() {
        let terms = sample_terms();
        let prompt = build_stt_glossary_prompt(&terms, &["tech".into()], 10, 28);
        assert_eq!(prompt, "Glosario: LiteLLM, j5-dict.");
    }

    #[test]
    fn static_llm_system_prompt_is_deterministic_regardless_of_input_order() {
        let t1 = sample_terms();
        let mut t2 = sample_terms();
        t2.reverse();
        assert_eq!(
            build_static_llm_system_prompt(&t1, "Conciso"),
            build_static_llm_system_prompt(&t2, "Conciso")
        );
    }
}
