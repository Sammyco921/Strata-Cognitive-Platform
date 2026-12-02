use serde::Serialize;

/// Declared capabilities of a model provider.
///
/// Informational only — used for discovery and routing decisions.
/// Must be deterministically verifiable: same provider → same capabilities.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ProviderCapabilities {
    pub tool_calling: bool,
    pub streaming: bool,
    pub structured_output: bool,
    pub vision: bool,
    pub max_context_window: u64,
}

impl ProviderCapabilities {
    pub fn basic() -> Self {
        ProviderCapabilities {
            tool_calling: false,
            streaming: false,
            structured_output: false,
            vision: false,
            max_context_window: 4096,
        }
    }

    pub fn advanced() -> Self {
        ProviderCapabilities {
            tool_calling: true,
            streaming: true,
            structured_output: true,
            vision: true,
            max_context_window: 128000,
        }
    }

    /// Ollama defaults (varies by model, this is a conservative baseline).
    pub fn ollama() -> Self {
        ProviderCapabilities {
            tool_calling: true,
            streaming: true,
            structured_output: false,
            vision: false,
            max_context_window: 8192,
        }
    }

    /// OpenAI GPT-4 class capabilities.
    pub fn openai_gpt4() -> Self {
        ProviderCapabilities {
            tool_calling: true,
            streaming: true,
            structured_output: true,
            vision: true,
            max_context_window: 128000,
        }
    }

    /// Anthropic Claude 3.5 class capabilities.
    pub fn claude_sonnet() -> Self {
        ProviderCapabilities {
            tool_calling: true,
            streaming: true,
            structured_output: true,
            vision: true,
            max_context_window: 200000,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_capabilities_basic() {
        let caps = ProviderCapabilities::basic();
        assert!(!caps.tool_calling);
        assert_eq!(caps.max_context_window, 4096);
    }

    #[test]
    fn test_capabilities_advanced() {
        let caps = ProviderCapabilities::advanced();
        assert!(caps.tool_calling);
        assert!(caps.vision);
        assert_eq!(caps.max_context_window, 128000);
    }

    #[test]
    fn test_capabilities_ollama() {
        let caps = ProviderCapabilities::ollama();
        assert!(caps.tool_calling);
        assert!(!caps.vision);
    }

    #[test]
    fn test_capabilities_serialization_deterministic() {
        let caps = ProviderCapabilities::openai_gpt4();
        let json = serde_json::to_string(&caps).unwrap();
        for _ in 0..100 {
            assert_eq!(serde_json::to_string(&caps).unwrap(), json);
        }
    }

    #[test]
    fn test_capabilities_deterministic_equality() {
        let a = ProviderCapabilities::openai_gpt4();
        let b = ProviderCapabilities::openai_gpt4();
        assert_eq!(a.max_context_window, b.max_context_window);
        assert_eq!(a.tool_calling, b.tool_calling);
        assert_eq!(a.structured_output, b.structured_output);
    }
}
