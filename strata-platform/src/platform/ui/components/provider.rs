use crate::platform::model::providers::ProviderSummary;

pub fn render_providers(summaries: &[ProviderSummary]) -> String {
    let divider = "── Providers ──────────────────────────────────────────────\n";
    let mut out = String::new();
    out.push_str(divider);

    if summaries.is_empty() {
        out.push_str("  (no providers registered)\n");
        return out;
    }

    for s in summaries {
        let status = if s.enabled { "enabled" } else { "disabled" };
        out.push_str(&format!(
            "  {}  [{}]  {}  (model: {})\n",
            s.provider_id, status, s.endpoint, s.model_name
        ));
        let caps = &s.capabilities;
        out.push_str(&format!(
            "       tools:{}  stream:{}  struct:{}  vision:{}  ctx:{}\n",
            bool_mark(caps.tool_calling),
            bool_mark(caps.streaming),
            bool_mark(caps.structured_output),
            bool_mark(caps.vision),
            caps.max_context_window,
        ));
        let h = &s.health;
        let reach = if h.reachable { "reachable" } else { "unreachable" };
        let lat = h.latency_ms.map_or("--".to_string(), |ms| format!("{}ms", ms));
        out.push_str(&format!(
            "       health: {}  latency: {}\n",
            reach, lat,
        ));
    }

    out
}

fn bool_mark(v: bool) -> &'static str {
    if v { "✓" } else { "✗" }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::model::providers::{
        ProviderCapabilities, ProviderHealth, ProviderSummary,
    };

    fn make_summary(
        id: &str,
        enabled: bool,
        model: &str,
        endpoint: &str,
        tool: bool,
        stream: bool,
        struct_out: bool,
        vision: bool,
        ctx: u64,
    ) -> ProviderSummary {
        ProviderSummary {
            provider_id: id.to_string(),
            enabled,
            model_name: model.to_string(),
            endpoint: endpoint.to_string(),
            capabilities: ProviderCapabilities {
                tool_calling: tool,
                streaming: stream,
                structured_output: struct_out,
                vision,
                max_context_window: ctx,
            },
            health: ProviderHealth::unknown(enabled),
        }
    }

    #[test]
    fn test_render_empty() {
        let out = render_providers(&[]);
        assert!(out.contains("no providers"));
    }

    #[test]
    fn test_render_single() {
        let summaries = vec![make_summary("ollama", true, "llama3", "http://localhost:11434", true, true, false, false, 8192)];
        let out = render_providers(&summaries);
        assert!(out.contains("ollama"));
        assert!(out.contains("enabled"));
        assert!(out.contains("llama3"));
        assert!(out.contains("8192"));
    }

    #[test]
    fn test_render_disabled() {
        let summaries = vec![make_summary("ollama", false, "llama3", "", true, true, false, false, 4096)];
        let out = render_providers(&summaries);
        assert!(out.contains("disabled"));
    }

    #[test]
    fn test_render_multiple() {
        let summaries = vec![
            make_summary("ollama", true, "llama3", "http://localhost:11434", true, true, false, false, 8192),
            make_summary("openai", true, "gpt-4", "https://api.openai.com/v1", true, true, true, true, 128000),
        ];
        let out = render_providers(&summaries);
        assert!(out.contains("ollama"));
        assert!(out.contains("openai"));
    }

    #[test]
    fn test_render_deterministic() {
        let summaries = vec![make_summary("test", true, "m", "", false, false, false, false, 4096)];
        let a = render_providers(&summaries);
        let b = render_providers(&summaries);
        assert_eq!(a, b);
    }
}
