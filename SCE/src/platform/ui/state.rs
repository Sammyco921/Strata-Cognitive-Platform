use crate::platform::model::capability::tier::CapabilityTier;

/// UI interaction modes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UiMode {
    Chat,
    Debug,
    Control,
}

impl UiMode {
    pub fn label(&self) -> &'static str {
        match self {
            UiMode::Chat => "chat",
            UiMode::Debug => "debug",
            UiMode::Control => "control",
        }
    }

    pub fn all() -> Vec<UiMode> {
        vec![UiMode::Chat, UiMode::Debug, UiMode::Control]
    }
}

/// User-selectable model preference.
///
/// Passed as a constraint to the ModelRouter — does NOT override
/// deterministic routing logic.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModelPreference {
    Auto,
    Ollama,
    OpenAI,
    Claude,
}

impl ModelPreference {
    pub fn label(&self) -> &'static str {
        match self {
            ModelPreference::Auto => "auto",
            ModelPreference::Ollama => "ollama",
            ModelPreference::OpenAI => "openai",
            ModelPreference::Claude => "claude",
        }
    }

    pub fn all() -> Vec<ModelPreference> {
        vec![
            ModelPreference::Auto,
            ModelPreference::Ollama,
            ModelPreference::OpenAI,
            ModelPreference::Claude,
        ]
    }
}

/// Complete UI state.
///
/// Owned by UiShell. All state is deterministic — no real-time
/// clocks, no random values, no external state.
#[derive(Debug, Clone)]
pub struct UiShellState {
    pub active_session_id: Option<String>,
    pub ui_mode: UiMode,
    pub selected_model: ModelPreference,
    pub selected_tier: CapabilityTier,
    pub chat_history: Vec<crate::platform::ui::message::UiMessage>,
    pub debug_visibility: bool,
}

impl UiShellState {
    pub fn new() -> Self {
        UiShellState {
            active_session_id: None,
            ui_mode: UiMode::Chat,
            selected_model: ModelPreference::Auto,
            selected_tier: CapabilityTier::Light,
            chat_history: Vec::new(),
            debug_visibility: false,
        }
    }

    pub fn toggle_mode(&mut self) {
        self.ui_mode = match self.ui_mode {
            UiMode::Chat => UiMode::Debug,
            UiMode::Debug => UiMode::Control,
            UiMode::Control => UiMode::Chat,
        };
    }

    pub fn set_mode(&mut self, mode: UiMode) {
        self.ui_mode = mode;
    }

    pub fn set_model(&mut self, model: ModelPreference) {
        self.selected_model = model;
    }

    pub fn set_tier(&mut self, tier: CapabilityTier) {
        self.selected_tier = tier;
    }

    pub fn toggle_debug(&mut self) {
        self.debug_visibility = !self.debug_visibility;
    }

    pub fn active_session_label(&self) -> String {
        self.active_session_id
            .clone()
            .unwrap_or_else(|| "none".to_string())
    }
}

impl Default for UiShellState {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_state_creation() {
        let state = UiShellState::new();
        assert_eq!(state.ui_mode, UiMode::Chat);
        assert_eq!(state.selected_model, ModelPreference::Auto);
        assert!(!state.debug_visibility);
        assert!(state.active_session_id.is_none());
    }

    #[test]
    fn test_toggle_debug() {
        let mut state = UiShellState::new();
        assert!(!state.debug_visibility);
        state.toggle_debug();
        assert!(state.debug_visibility);
        state.toggle_debug();
        assert!(!state.debug_visibility);
    }

    #[test]
    fn test_toggle_mode_cycles() {
        let mut state = UiShellState::new();
        assert_eq!(state.ui_mode, UiMode::Chat);
        state.toggle_mode();
        assert_eq!(state.ui_mode, UiMode::Debug);
        state.toggle_mode();
        assert_eq!(state.ui_mode, UiMode::Control);
        state.toggle_mode();
        assert_eq!(state.ui_mode, UiMode::Chat);
    }

    #[test]
    fn test_set_model() {
        let mut state = UiShellState::new();
        state.set_model(ModelPreference::OpenAI);
        assert_eq!(state.selected_model, ModelPreference::OpenAI);
    }

    #[test]
    fn test_set_tier() {
        let mut state = UiShellState::new();
        state.set_tier(CapabilityTier::Heavy);
        assert_eq!(state.selected_tier, CapabilityTier::Heavy);
    }

    #[test]
    fn test_model_labels() {
        assert_eq!(ModelPreference::Auto.label(), "auto");
        assert_eq!(ModelPreference::Ollama.label(), "ollama");
        assert_eq!(ModelPreference::OpenAI.label(), "openai");
        assert_eq!(ModelPreference::Claude.label(), "claude");
    }

    #[test]
    fn test_100_run_state_determinism() {
        let first = UiShellState::new();
        for _ in 0..100 {
            let s = UiShellState::new();
            assert_eq!(s.ui_mode, first.ui_mode);
            assert_eq!(s.selected_model, first.selected_model);
            assert_eq!(s.selected_tier, first.selected_tier);
            assert_eq!(s.debug_visibility, first.debug_visibility);
        }
    }
}
