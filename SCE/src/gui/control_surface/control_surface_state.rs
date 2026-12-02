#[derive(Debug, Clone, PartialEq)]
pub enum PermissionMode {
    AutoSafe,
    AskOnRisk,
    Manual,
}

impl PermissionMode {
    pub fn label(&self) -> &'static str {
        match self {
            PermissionMode::AutoSafe => "Automatic",
            PermissionMode::AskOnRisk => "Ask on Risk",
            PermissionMode::Manual => "Manual",
        }
    }
}

#[derive(Debug, Clone)]
pub struct EventId(pub String);

#[derive(Debug, Clone)]
pub struct PermissionEvent {
    pub request_id: String,
    pub tool_name: String,
    pub action_category: String,
    pub resource_pattern: String,
    pub permission_tier: String,
    pub reason: String,
    pub timestamp: String,
    pub granted: Option<bool>,
}

#[derive(Debug, Clone)]
pub struct ExecutionPreview {
    pub intent: String,
    pub capability_match: Option<String>,
    pub task_graph_summary: Vec<String>,
    pub risk_flags: Vec<String>,
    pub estimated_steps: usize,
    pub permission_tier: String,
}

#[derive(Debug, Clone)]
pub struct ActivityEntry {
    pub id: String,
    pub event_type: String,
    pub summary: String,
    pub details: String,
    pub outcome: String,
    pub timestamp: String,
    pub user_label: String,
    pub session_label: String,
    pub tool_name: Option<String>,
}

#[derive(Debug, Clone)]
pub enum ActivityFilter {
    All,
    User(String),
    Session(String),
    Tool(String),
    Status(String),
}

impl ActivityFilter {
    pub fn label(&self) -> &str {
        match self {
            ActivityFilter::All => "All Activity",
            ActivityFilter::User(u) => u,
            ActivityFilter::Session(s) => s,
            ActivityFilter::Tool(t) => t,
            ActivityFilter::Status(s) => s,
        }
    }

    pub fn matches(&self, entry: &ActivityEntry) -> bool {
        match self {
            ActivityFilter::All => true,
            ActivityFilter::User(u) => entry.user_label.contains(u),
            ActivityFilter::Session(s) => entry.session_label.contains(s),
            ActivityFilter::Tool(t) => entry.tool_name.as_deref().map_or(false, |n| n.contains(t)),
            ActivityFilter::Status(s) => entry.outcome.contains(s),
        }
    }
}

#[derive(Debug, Clone)]
pub struct PendingExecution {
    pub text: String,
    pub preview: ExecutionPreview,
}

#[derive(Debug)]
pub struct ControlSurfaceState {
    pub pending_permissions: Vec<PermissionEvent>,
    pub recent_events: Vec<ActivityEntry>,
    pub execution_previews: Vec<ExecutionPreview>,
    pub selected_event: Option<EventId>,
    pub permission_mode: PermissionMode,
    pub activity_filter: ActivityFilter,
    pub auto_follow: bool,
    pub pending_execution: Option<PendingExecution>,
    pub granted_permissions: Vec<PermissionEvent>,
    pub denied_permissions: Vec<PermissionEvent>,
    pub filter_text: String,
}

impl Default for ControlSurfaceState {
    fn default() -> Self {
        ControlSurfaceState {
            pending_permissions: Vec::new(),
            recent_events: Vec::new(),
            execution_previews: Vec::new(),
            selected_event: None,
            permission_mode: PermissionMode::AutoSafe,
            activity_filter: ActivityFilter::All,
            auto_follow: true,
            pending_execution: None,
            granted_permissions: Vec::new(),
            denied_permissions: Vec::new(),
            filter_text: String::new(),
        }
    }
}

impl ControlSurfaceState {
    pub fn filtered_events(&self) -> Vec<&ActivityEntry> {
        if let ActivityFilter::All = &self.activity_filter {
            if self.filter_text.is_empty() {
                return self.recent_events.iter().collect();
            }
        }
        self.recent_events
            .iter()
            .filter(|e| self.activity_filter.matches(e))
            .filter(|e| {
                self.filter_text.is_empty()
                    || e.summary.to_lowercase().contains(&self.filter_text.to_lowercase())
                    || e.details.to_lowercase().contains(&self.filter_text.to_lowercase())
            })
            .collect()
    }
}
