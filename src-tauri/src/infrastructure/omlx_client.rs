use std::time::{Duration, Instant};

use async_trait::async_trait;
use reqwest::multipart::{Form, Part};
use serde::{Deserialize, Serialize};

use crate::application::ports::{
    AppError, RawSttOutput, RefinedLlmOutput, ServerHealthReport, SpeechToTextPort, TextRefinerPort,
};
use crate::domain::entities::LanConnectionSettings;

pub struct OmlxLanAdapter {
    client: reqwest::Client,
}

#[derive(Debug, Deserialize)]
struct ModelsListResponse {
    #[serde(default)]
    data: Vec<ModelEntry>,
}

#[derive(Debug, Deserialize)]
struct ModelEntry {
    id: String,
}

#[derive(Debug, Deserialize)]
struct TranscriptionResponse {
    text: String,
}

#[derive(Debug, Serialize)]
struct ChatCompletionRequest<'a> {
    model: &'a str,
    temperature: f32,
    max_tokens: u32,
    messages: [ChatMessage<'a>; 2],
}

#[derive(Debug, Serialize)]
struct ChatMessage<'a> {
    role: &'a str,
    content: &'a str,
}

#[derive(Debug, Deserialize)]
struct ChatCompletionResponse {
    choices: Vec<ChatChoice>,
}

#[derive(Debug, Deserialize)]
struct ChatChoice {
    message: ChatChoiceMessage,
}

#[derive(Debug, Deserialize)]
struct ChatChoiceMessage {
    #[serde(default)]
    content: Option<String>,
}

impl OmlxLanAdapter {
    pub fn new() -> Result<Self, AppError> {
        let client = reqwest::Client::builder()
            .pool_idle_timeout(Duration::from_secs(90))
            .tcp_keepalive(Duration::from_secs(30))
            .connect_timeout(Duration::from_secs(4))
            .timeout(Duration::from_secs(60))
            .build()
            .map_err(|e| AppError::Network(format!("No se pudo inicializar cliente HTTP: {e}")))?;

        Ok(Self { client })
    }

    fn apply_auth(
        req: reqwest::RequestBuilder,
        api_key: Option<&str>,
    ) -> reqwest::RequestBuilder {
        match api_key.map(str::trim).filter(|k| !k.is_empty()) {
            Some(token) => req.bearer_auth(token),
            None => req,
        }
    }

    fn sanitize_llm_output(raw: &str, fallback: &str) -> String {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return fallback.to_string();
        }
        let cleaned = trimmed
            .trim_start_matches("<dictado>")
            .trim_end_matches("</dictado>")
            .trim();
        if cleaned.is_empty() {
            fallback.to_string()
        } else {
            cleaned.to_string()
        }
    }
}

#[async_trait]
impl SpeechToTextPort for OmlxLanAdapter {
    async fn prewarm(
        &self,
        settings: &LanConnectionSettings,
        api_key: Option<&str>,
    ) -> Result<(), AppError> {
        let url = format!("{}/models", settings.normalized_base_url());
        let req = Self::apply_auth(self.client.get(&url).timeout(Duration::from_secs(3)), api_key);
        let _ = req.send().await;
        Ok(())
    }

    async fn transcribe(
        &self,
        settings: &LanConnectionSettings,
        api_key: Option<&str>,
        wav_bytes: &[u8],
        glossary_prompt: &str,
    ) -> Result<RawSttOutput, AppError> {
        let url = format!("{}/audio/transcriptions", settings.normalized_base_url());
        let file_part = Part::bytes(wav_bytes.to_vec())
            .file_name("dictado.wav")
            .mime_str("audio/wav")
            .map_err(|e| AppError::Network(format!("MIME inválido: {e}")))?;

        let mut form = Form::new()
            .text("model", settings.stt_model.trim().to_string())
            .part("file", file_part);

        if !settings.language.trim().is_empty() && settings.language.trim() != "auto" {
            form = form.text("language", settings.language.trim().to_string());
        }
        if !glossary_prompt.trim().is_empty() {
            form = form.text("prompt", glossary_prompt.trim().to_string());
        }

        let started = Instant::now();
        let req = Self::apply_auth(self.client.post(&url).multipart(form), api_key);
        let resp = req
            .send()
            .await
            .map_err(|e| AppError::Network(format!("Fallo conectando a oMLX STT ({url}): {e}")))?;

        let status = resp.status();
        let body = resp
            .text()
            .await
            .map_err(|e| AppError::Network(format!("Error leyendo respuesta STT: {e}")))?;

        if !status.is_success() {
            return Err(AppError::Network(format!(
                "oMLX STT respondió HTTP {}: {}",
                status.as_u16(),
                body
            )));
        }

        let parsed: TranscriptionResponse = serde_json::from_str(&body)
            .map_err(|e| AppError::Network(format!("JSON inválido de oMLX STT: {e} ({body})")))?;

        Ok(RawSttOutput {
            text: parsed.text,
            latency_ms: started.elapsed().as_millis() as u64,
        })
    }

    async fn probe_server(
        &self,
        settings: &LanConnectionSettings,
        api_key: Option<&str>,
    ) -> Result<ServerHealthReport, AppError> {
        let url = format!("{}/models", settings.normalized_base_url());
        let started = Instant::now();
        let req = Self::apply_auth(self.client.get(&url).timeout(Duration::from_secs(5)), api_key);

        match req.send().await {
            Ok(resp) => {
                let latency_ms = started.elapsed().as_millis() as u64;
                let status = resp.status();
                let body = resp.text().await.unwrap_or_default();

                if !status.is_success() {
                    return Ok(ServerHealthReport {
                        reachable: false,
                        latency_ms,
                        available_models: vec![],
                        message: format!("HTTP {}: {}", status.as_u16(), body),
                    });
                }

                let models = serde_json::from_str::<ModelsListResponse>(&body)
                    .map(|m| m.data.into_iter().map(|d| d.id).collect::<Vec<_>>())
                    .unwrap_or_default();

                Ok(ServerHealthReport {
                    reachable: true,
                    latency_ms,
                    message: format!(
                        "Conectado a oMLX en {} ms ({} modelos disponibles)",
                        latency_ms,
                        models.len()
                    ),
                    available_models: models,
                })
            }
            Err(err) => Ok(ServerHealthReport {
                reachable: false,
                latency_ms: started.elapsed().as_millis() as u64,
                available_models: vec![],
                message: format!("Sin conexión con {url}: {err}"),
            }),
        }
    }
}

#[async_trait]
impl TextRefinerPort for OmlxLanAdapter {
    async fn refine(
        &self,
        settings: &LanConnectionSettings,
        api_key: Option<&str>,
        system_prompt: &str,
        target_exe: &str,
        raw_text: &str,
    ) -> Result<RefinedLlmOutput, AppError> {
        let url = format!("{}/chat/completions", settings.normalized_base_url());
        let user_content = if target_exe.trim().is_empty() {
            format!("<dictado>{raw_text}</dictado>")
        } else {
            format!("<app>{target_exe}</app>\n<dictado>{raw_text}</dictado>")
        };

        let payload = ChatCompletionRequest {
            model: settings.llm_model.trim(),
            temperature: 0.0,
            max_tokens: 512,
            messages: [
                ChatMessage {
                    role: "system",
                    content: system_prompt,
                },
                ChatMessage {
                    role: "user",
                    content: &user_content,
                },
            ],
        };

        let started = Instant::now();
        let req = Self::apply_auth(self.client.post(&url).json(&payload), api_key);
        let resp = req
            .send()
            .await
            .map_err(|e| AppError::Network(format!("Fallo conectando a oMLX LLM ({url}): {e}")))?;

        let status = resp.status();
        let body = resp
            .text()
            .await
            .map_err(|e| AppError::Network(format!("Error leyendo respuesta LLM: {e}")))?;

        if !status.is_success() {
            return Err(AppError::Network(format!(
                "oMLX LLM respondió HTTP {}: {}",
                status.as_u16(),
                body
            )));
        }

        let parsed: ChatCompletionResponse = serde_json::from_str(&body)
            .map_err(|e| AppError::Network(format!("JSON inválido de oMLX LLM: {e}")))?;

        let raw_content = parsed
            .choices
            .first()
            .and_then(|c| c.message.content.as_deref())
            .unwrap_or("");

        Ok(RefinedLlmOutput {
            text: Self::sanitize_llm_output(raw_content, raw_text),
            latency_ms: started.elapsed().as_millis() as u64,
        })
    }
}
