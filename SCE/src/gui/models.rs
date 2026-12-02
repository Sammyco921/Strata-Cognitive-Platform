//! Real model-provider connectivity checks for Settings → Models.
//!
//! Each function performs a single blocking HTTP request with a short timeout
//! and returns `Ok(model)` on success or `Err(message)` on failure. These run
//! only in response to an explicit user action (Connect / Test), never during
//! normal rendering.

use crate::gui::state::ModelProviderConfig;

/// Verify a provider by issuing a minimal live request.
pub fn test_connection(cfg: &ModelProviderConfig) -> Result<String, String> {
    match cfg.id {
        "openai" => test_openai(cfg),
        "anthropic" => test_anthropic(cfg),
        "ollama" => test_ollama(cfg),
        other => Err(format!("unknown provider: {}", other)),
    }
}

fn test_openai(cfg: &ModelProviderConfig) -> Result<String, String> {
    if cfg.api_key.trim().is_empty() {
        return Err("API key required".into());
    }
    let body = serde_json::json!({
        "model": cfg.model,
        "max_tokens": 1,
        "messages": [{"role": "user", "content": "ping"}],
    });
    let resp = ureq::post(&cfg.base_url)
        .header("Content-Type", "application/json")
        .header("Authorization", &format!("Bearer {}", cfg.api_key.trim()))
        .send_json(&body)
        .map_err(|e| format!("OpenAI HTTP error: {}", e))?;
    let _ = resp.into_body().read_to_vec().map_err(|e| format!("read error: {}", e))?;
    Ok(cfg.model.clone())
}

fn test_anthropic(cfg: &ModelProviderConfig) -> Result<String, String> {
    if cfg.api_key.trim().is_empty() {
        return Err("API key required".into());
    }
    let body = serde_json::json!({
        "model": cfg.model,
        "max_tokens": 1,
        "messages": [{"role": "user", "content": "ping"}],
    });
    let resp = ureq::post(&cfg.base_url)
        .header("Content-Type", "application/json")
        .header("x-api-key", cfg.api_key.trim())
        .header("anthropic-version", "2023-06-01")
        .send_json(&body)
        .map_err(|e| format!("Anthropic HTTP error: {}", e))?;
    let _ = resp.into_body().read_to_vec().map_err(|e| format!("read error: {}", e))?;
    Ok(cfg.model.clone())
}

fn test_ollama(cfg: &ModelProviderConfig) -> Result<String, String> {
    let body = serde_json::json!({
        "model": cfg.model,
        "prompt": "ping",
        "stream": false,
    });
    let resp = ureq::post(&cfg.base_url)
        .header("Content-Type", "application/json")
        .send_json(&body)
        .map_err(|e| format!("Ollama HTTP error: {}", e))?;
    let _ = resp.into_body().read_to_vec().map_err(|e| format!("read error: {}", e))?;
    Ok(cfg.model.clone())
}

/// Send a free-form prompt to the configured provider and return the model's
/// reply text.
///
/// This is the **external, non-deterministic** path: it performs a live network
/// request and is therefore never routed through the kernel or included in any
/// hashed snapshot. Callers must treat the result as untrusted model output.
pub fn complete(cfg: &ModelProviderConfig, prompt: &str) -> Result<String, String> {
    match cfg.id {
        "openai" => complete_openai(cfg, prompt),
        "anthropic" => complete_anthropic(cfg, prompt),
        "ollama" => complete_ollama(cfg, prompt),
        other => Err(format!("unknown provider: {}", other)),
    }
}

fn read_body(resp: ureq::http::Response<ureq::Body>) -> Result<String, String> {
    resp.into_body()
        .read_to_string()
        .map_err(|e| format!("read error: {}", e))
}

fn complete_openai(cfg: &ModelProviderConfig, prompt: &str) -> Result<String, String> {
    if cfg.api_key.trim().is_empty() {
        return Err("API key required".into());
    }
    let body = serde_json::json!({
        "model": cfg.model,
        "messages": [{"role": "user", "content": prompt}],
    });
    let resp = ureq::post(&cfg.base_url)
        .header("Content-Type", "application/json")
        .header("Authorization", &format!("Bearer {}", cfg.api_key.trim()))
        .send_json(&body)
        .map_err(|e| format!("OpenAI HTTP error: {}", e))?;
    parse_openai(&read_body(resp)?)
}

fn complete_anthropic(cfg: &ModelProviderConfig, prompt: &str) -> Result<String, String> {
    if cfg.api_key.trim().is_empty() {
        return Err("API key required".into());
    }
    let body = serde_json::json!({
        "model": cfg.model,
        "max_tokens": 1024,
        "messages": [{"role": "user", "content": prompt}],
    });
    let resp = ureq::post(&cfg.base_url)
        .header("Content-Type", "application/json")
        .header("x-api-key", cfg.api_key.trim())
        .header("anthropic-version", "2023-06-01")
        .send_json(&body)
        .map_err(|e| format!("Anthropic HTTP error: {}", e))?;
    parse_anthropic(&read_body(resp)?)
}

fn complete_ollama(cfg: &ModelProviderConfig, prompt: &str) -> Result<String, String> {
    let body = serde_json::json!({
        "model": cfg.model,
        "prompt": prompt,
        "stream": false,
    });
    let resp = ureq::post(&cfg.base_url)
        .header("Content-Type", "application/json")
        .send_json(&body)
        .map_err(|e| format!("Ollama HTTP error: {}", e))?;
    parse_ollama(&read_body(resp)?)
}

/// Extract the assistant text from an OpenAI chat-completions response body.
fn parse_openai(text: &str) -> Result<String, String> {
    let v: serde_json::Value = serde_json::from_str(text).map_err(|e| format!("parse error: {}", e))?;
    v.pointer("/choices/0/message/content")
        .and_then(|c| c.as_str())
        .map(|s| s.to_string())
        .ok_or_else(|| "no content in OpenAI response".to_string())
}

/// Extract the assistant text from an Anthropic messages response body.
fn parse_anthropic(text: &str) -> Result<String, String> {
    let v: serde_json::Value = serde_json::from_str(text).map_err(|e| format!("parse error: {}", e))?;
    v.pointer("/content/0/text")
        .and_then(|c| c.as_str())
        .map(|s| s.to_string())
        .ok_or_else(|| "no content in Anthropic response".to_string())
}

/// Extract the reply text from an Ollama generate response body.
fn parse_ollama(text: &str) -> Result<String, String> {
    let v: serde_json::Value = serde_json::from_str(text).map_err(|e| format!("parse error: {}", e))?;
    v.pointer("/response")
        .and_then(|c| c.as_str())
        .map(|s| s.to_string())
        .ok_or_else(|| "no response in Ollama reply".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_openai_extracts_content() {
        let body = r#"{"choices":[{"message":{"role":"assistant","content":"hello there"}}]}"#;
        assert_eq!(parse_openai(body).unwrap(), "hello there");
    }

    #[test]
    fn parse_openai_missing_content_errors() {
        let body = r#"{"choices":[{"message":{"role":"assistant"}}]}"#;
        assert!(parse_openai(body).is_err());
    }

    #[test]
    fn parse_openai_invalid_json_errors() {
        assert!(parse_openai("not json").is_err());
    }

    #[test]
    fn parse_anthropic_extracts_text() {
        let body = r#"{"content":[{"type":"text","text":"hi"}]}"#;
        assert_eq!(parse_anthropic(body).unwrap(), "hi");
    }

    #[test]
    fn parse_anthropic_missing_text_errors() {
        let body = r#"{"content":[{"type":"text"}]}"#;
        assert!(parse_anthropic(body).is_err());
    }

    #[test]
    fn parse_ollama_extracts_response() {
        let body = r#"{"model":"llama3.2","response":"pong"}"#;
        assert_eq!(parse_ollama(body).unwrap(), "pong");
    }

    #[test]
    fn parse_ollama_missing_response_errors() {
        let body = r#"{"model":"llama3.2"}"#;
        assert!(parse_ollama(body).is_err());
    }

    #[test]
    fn complete_unknown_provider_errors() {
        let cfg = ModelProviderConfig::new("other", "Other", "http://x", "m");
        assert!(complete(&cfg, "hi").is_err());
    }

    #[test]
    fn complete_openai_requires_key() {
        let cfg = ModelProviderConfig::new("openai", "OpenAI", "http://x", "m");
        assert!(complete(&cfg, "hi").is_err());
    }
}