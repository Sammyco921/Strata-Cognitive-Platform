//! # Phase M1 — Desktop GUI State
//!
//! GUI-only state structures with zero runtime dependencies.
//!
//! ## Rules
//!
//! - No imports from runtime, platform, agent, or control layers
//! - Trivially constructible — no external setup required
//! - All data is real user/runtime content

/// M8: Onboarding progress for first-time users.
#[derive(Debug, Clone, PartialEq)]
pub enum OnboardingState {
    NotStarted,
    Step1Intro,
    Step2Examples,
    Step3FirstExecution,
    Completed,
}

/// M8: A preset example task shown during onboarding.
#[derive(Debug, Clone)]
pub struct ExampleTask {
    pub label: &'static str,
    pub description: &'static str,
    pub prompt: &'static str,
}

/// A configurable model provider (OpenAI / Anthropic / Ollama).
///
/// Holds the user-entered connection settings plus the last connection
/// result. Pure GUI state — no runtime dependencies.
#[derive(Debug, Clone)]
pub struct ModelProviderConfig {
    pub id: &'static str,
    pub label: &'static str,
    pub enabled: bool,
    pub api_key: String,
    pub base_url: String,
    pub model: String,
    pub connected: bool,
    pub status: String,
}

impl ModelProviderConfig {
    pub fn new(id: &'static str, label: &'static str, base_url: &str, model: &str) -> Self {
        ModelProviderConfig {
            id,
            label,
            enabled: false,
            api_key: String::new(),
            base_url: base_url.to_string(),
            model: model.to_string(),
            connected: false,
            status: "Not configured".to_string(),
        }
    }
}

/// Default provider set, in display order.
pub fn default_providers() -> Vec<ModelProviderConfig> {
    vec![
        ModelProviderConfig::new("openai", "OpenAI", "https://api.openai.com/v1/chat/completions", "gpt-4o-mini"),
        ModelProviderConfig::new("anthropic", "Anthropic", "https://api.anthropic.com/v1/messages", "claude-3-5-sonnet-latest"),
        ModelProviderConfig::new("ollama", "Ollama", "http://localhost:11434/api/generate", "llama3.2"),
    ]
}

/// The currently visible screen in the center panel.
#[derive(Debug, Clone, PartialEq)]
pub enum Screen {
    Home,
    Conversation,
    ControlSurface,
    Login,
    Onboarding,
}

/// Tab selection within the Settings modal.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SettingsTab {
    General,
    Models,
    Permissions,
    Memory,
    About,
}

impl SettingsTab {
    pub fn label(&self) -> &'static str {
        match self {
            SettingsTab::General => "General",
            SettingsTab::Models => "Models",
            SettingsTab::Permissions => "Permissions",
            SettingsTab::Memory => "Memory",
            SettingsTab::About => "About",
        }
    }
}

/// M7: Tab selection within the unified Control Surface dashboard.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DashboardTab {
    Dashboard,
    Settings,
    Memory,
    Activity,
    Models,
}

/// Returns the three preset examples for first-time onboarding.
pub fn preset_example_tasks() -> Vec<ExampleTask> {
    vec![
        ExampleTask {
            label: "Check system status",
            description: "View CPU, memory, and disk usage",
            prompt: "Check my system status",
        },
        ExampleTask {
            label: "List running applications",
            description: "See what's currently running on your computer",
            prompt: "List running applications",
        },
        ExampleTask {
            label: "Show battery and memory usage",
            description: "Check battery level and memory consumption",
            prompt: "Show battery and memory usage",
        },
    ]
}

impl DashboardTab {
    pub fn label(&self) -> &'static str {
        match self {
            DashboardTab::Dashboard => "Dashboard",
            DashboardTab::Settings => "Settings",
            DashboardTab::Memory => "Memory",
            DashboardTab::Activity => "Activity",
            DashboardTab::Models => "Models",
        }
    }

    pub fn icon(&self) -> &'static str {
        // SF Symbol names (never emoji). The GUI draws these via gui::icons;
        // the strings are non-empty so the contract test can assert presence.
        match self {
            DashboardTab::Dashboard => "square.grid.2x2",
            DashboardTab::Settings => "gearshape",
            DashboardTab::Memory => "brain",
            DashboardTab::Activity => "chart.bar.xaxis",
            DashboardTab::Models => "cube",
        }
    }
}

/// Authentication state for the GUI.
///
/// Tracks whether the user has logged in and which session they own.
#[derive(Debug, Clone, PartialEq)]
pub struct AuthState {
    pub authenticated: bool,
    pub user_id: String,
    pub session_id: String,
}

impl AuthState {
    pub fn new() -> Self {
        AuthState {
            authenticated: false,
            user_id: String::new(),
            session_id: String::new(),
        }
    }
}

/// Role of a message participant.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum MessageRole {
    User,
    Assistant,
}

/// A single conversation message.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Message {
    pub role: MessageRole,
    pub content: String,
    pub timestamp: String,
}

impl Message {
    pub fn user(content: &str, timestamp: &str) -> Self {
        Message {
            role: MessageRole::User,
            content: content.to_string(),
            timestamp: timestamp.to_string(),
        }
    }

    pub fn assistant(content: &str, timestamp: &str) -> Self {
        Message {
            role: MessageRole::Assistant,
            content: content.to_string(),
            timestamp: timestamp.to_string(),
        }
    }
}

/// Returns a human-readable timestamp for the current time.
pub fn now_timestamp() -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let minutes = (now / 60) % 60;
    let hours = (now / 3600) % 12;
    let ampm = if (now / 3600) % 24 >= 12 { "PM" } else { "AM" };
    let hour = if hours == 0 { 12 } else { hours };
    format!("{}:{:02} {}", hour, minutes, ampm)
}

/// A single chat session.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ChatSession {
    pub title: String,
    pub messages: Vec<Message>,
}

impl ChatSession {
    pub fn new(title: &str) -> Self {
        ChatSession {
            title: title.to_string(),
            messages: Vec::new(),
        }
    }
}

/// M9: UI-level processing state for loading/latency masking.
#[derive(Debug, Clone)]
pub struct ProcessingState {
    pub active: bool,
    pub message: String,
    pub step_index: usize,
    pub total_steps: usize,
}

impl ProcessingState {
    pub fn idle() -> Self {
        ProcessingState {
            active: false,
            message: String::new(),
            step_index: 0,
            total_steps: 0,
        }
    }

    pub fn processing(steps: usize) -> Self {
        ProcessingState {
            active: true,
            message: "Processing...".into(),
            step_index: 0,
            total_steps: steps,
        }
    }
}

/// All UI state for the desktop application.
///
/// Completely local to the GUI layer.
/// No runtime, agent, or control layer references.
#[derive(Debug)]
pub struct UiState {
    /// Which screen is currently shown in the center panel
    pub active_screen: Screen,
    /// Index into chat_sessions for the selected conversation
    pub selected_chat_index: Option<usize>,
    /// All chat sessions
    pub chat_sessions: Vec<ChatSession>,
    /// Current text in the message input field
    pub input_text: String,
    /// Settings: display name
    pub display_name: String,
    /// Settings: preferred language
    pub preferred_language: String,
    /// M6: Authentication state — login gate
    pub auth: AuthState,
    /// M7: Active tab in the unified Control Surface dashboard
    pub dashboard_tab: DashboardTab,
    /// M8: Onboarding progress for first-time users
    pub onboarding: OnboardingState,
    /// M8: Whether the conversation panel is showing a first-execution result during onboarding
    pub onboarding_first_run: bool,
    /// M8: Tracks whether the onboarding completion banner was shown
    pub onboarding_completion_shown: bool,
    /// M9: Processing state for loading/latency masking
    pub processing: ProcessingState,
    /// Whether the settings popup is visible
    pub show_settings: bool,
    /// Whether the verification (Verify) popup is visible
    pub show_verify: bool,
    /// Cached verification report; recomputed each time Verify is opened.
    pub verify_report: Option<crate::verification::VerificationReport>,
    /// Whether the policy simulator popup is visible
    pub show_policy: bool,
    /// Raw input text for the policy simulator dry-run
    pub policy_input: String,
    /// Last policy simulator outcome (None until a dry-run is performed)
    pub policy_outcome: Option<crate::cognition::policy::simulator::SimOutcome>,
    /// Active tab within the settings modal
    pub settings_tab: SettingsTab,
    /// Application theme selection
    pub theme: String,
    /// Connection status display string
    pub connection_status: String,
    /// Currently active model name
    pub active_model: String,
    /// Configured model providers (Settings → Models).
    pub providers: Vec<ModelProviderConfig>,
    /// Set when the message input should grab focus next frame.
    pub focus_input: bool,
}

impl Default for UiState {
    fn default() -> Self {
        UiState {
            active_screen: Screen::Home,
            selected_chat_index: None,
            input_text: String::new(),
            display_name: "User".into(),
            preferred_language: "English".into(),
            chat_sessions: vec![],
            auth: AuthState {
                authenticated: true,
                user_id: "local".into(),
                session_id: String::new(),
            },
            dashboard_tab: DashboardTab::Dashboard,
            onboarding: OnboardingState::Completed,
            onboarding_first_run: false,
            onboarding_completion_shown: false,
            processing: ProcessingState::idle(),
            show_settings: false,
            show_verify: false,
            verify_report: None,
            show_policy: false,
            policy_input: "find nodes danger:true".into(),
            policy_outcome: None,
            settings_tab: SettingsTab::General,
            theme: "Cream".into(),
            connection_status: "Connected".into(),
            active_model: "None".into(),
            providers: default_providers(),
            focus_input: false,
        }
    }
}

impl UiState {
    /// Returns a reference to the currently selected chat session, if any.
    pub fn active_chat(&self) -> Option<&ChatSession> {
        self.selected_chat_index.and_then(|i| self.chat_sessions.get(i))
    }

    /// Returns a mutable reference to the currently selected chat session.
    pub fn active_chat_mut(&mut self) -> Option<&mut ChatSession> {
        self.selected_chat_index
            .and_then(|i| self.chat_sessions.get_mut(i))
    }

    /// Select a chat by index.
    pub fn select_chat(&mut self, index: usize) {
        self.selected_chat_index = Some(index);
        self.active_screen = Screen::Conversation;
    }

    /// Create a new chat session and select it.
    pub fn new_chat(&mut self) {
        let index = self.chat_sessions.len();
        self.chat_sessions.push(ChatSession::new("New Conversation"));
        self.selected_chat_index = Some(index);
        self.active_screen = Screen::Conversation;
        self.input_text.clear();
        self.focus_input = true;
    }

    /// Navigate to a screen.
    pub fn navigate_to(&mut self, screen: Screen) {
        self.active_screen = screen;
    }

    /// Navigate to the dashboard with a specific tab selected.
    pub fn navigate_to_dashboard(&mut self, tab: DashboardTab) {
        self.active_screen = Screen::ControlSurface;
        self.dashboard_tab = tab;
    }

    /// Reset all mutable state on logout (chats, input, screen, auth).
    ///
    /// There is no login screen, so logout returns to a fresh, authenticated
    /// home session rather than a sign-in gate.
    pub fn reset_on_logout(&mut self) {
        self.chat_sessions.clear();
        self.selected_chat_index = None;
        self.input_text.clear();
        self.active_screen = Screen::Home;
        self.dashboard_tab = DashboardTab::Dashboard;
        self.auth.authenticated = true;
        self.auth.user_id = "local".into();
        self.auth.session_id.clear();
        self.onboarding = OnboardingState::Completed;
        self.onboarding_first_run = false;
        self.onboarding_completion_shown = false;
        self.processing = ProcessingState::idle();
        self.show_settings = false;
        self.show_verify = false;
        self.verify_report = None;
        self.show_policy = false;
        self.policy_outcome = None;
        self.settings_tab = SettingsTab::General;
        self.connection_status = "Connected".into();
        self.active_model = "None".into();
        self.focus_input = false;
    }
}
