use crate::gui::bridge::RuntimeBridge;
use crate::gui::control_surface::control_surface_state::{
    ActivityEntry, ControlSurfaceState, ExecutionPreview, PermissionEvent,
};
use crate::platform::control::event::ControlEvent;
use crate::platform::control::event::ControlOutcome;
use crate::platform::control::permission::PendingRequest;

pub fn sync_control_surface(bridge: &mut RuntimeBridge, surface: &mut ControlSurfaceState) {
    let mut pending_perms: Vec<PermissionEvent> = Vec::new();
    let mut recent_events: Vec<ActivityEntry> = Vec::new();
    let mut execution_previews: Vec<ExecutionPreview> = Vec::new();

    for pending in bridge.get_pending_permissions() {
        pending_perms.push(convert_pending_to_permission_event(&pending));
    }

    for event in bridge.get_latest_execution_trace(100) {
        recent_events.push(convert_control_event_to_activity(&event));
    }

    for preview in bridge.get_execution_previews() {
        execution_previews.push(preview.clone());
    }

    surface.pending_permissions = pending_perms;
    surface.recent_events = recent_events;
    surface.execution_previews = execution_previews;
}

fn convert_pending_to_permission_event(pending: &PendingRequest) -> PermissionEvent {
    PermissionEvent {
        request_id: pending.request_id.clone(),
        tool_name: pending.action_category.clone(),
        action_category: pending.action_category.clone(),
        resource_pattern: pending.resource_pattern.clone(),
        permission_tier: pending.tier.label().to_string(),
        reason: format!(
            "{} requires {} permission on {}",
            pending.action_category,
            pending.tier.label(),
            pending.resource_pattern
        ),
        timestamp: "now".to_string(),
        granted: None,
    }
}

fn convert_control_event_to_activity(event: &ControlEvent) -> ActivityEntry {
    let event_type = event.outcome.classification_key().to_string();
    let intent_desc = format!("{:?}", event.intent);
    let tool_name = event
        .phase_trace
        .tool_name
        .clone()
        .or_else(|| event.tool_calls.first().map(|t| t.tool_name.clone()));

    let summary = match &event.outcome {
        ControlOutcome::Completed { output } => {
            let preview = if output.len() > 80 {
                format!("{}...", &output[..77])
            } else {
                output.clone()
            };
            format!("{} → {}", intent_desc, preview)
        }
        ControlOutcome::Denied { reason } => {
            format!("{} → DENIED: {:?}", intent_desc, reason)
        }
        ControlOutcome::Failed { error } => {
            format!("{} → FAILED: {}", intent_desc, error.to_message())
        }
        ControlOutcome::Distributed(outcome) => {
            format!("{} → distributed: {:?}", intent_desc, outcome)
        }
    };

    let details = match &event.outcome {
        ControlOutcome::Completed { output } => {
            format!("Intent executed successfully.\nOutput: {}", output)
        }
        ControlOutcome::Denied { reason } => {
            format!("Permission denied.\nReason: {:?}", reason)
        }
        ControlOutcome::Failed { error } => {
            format!("Execution failed.\nError: {}", error.to_message())
        }
        ControlOutcome::Distributed(outcome) => {
            format!("Distributed operation.\nOutcome: {:?}", outcome)
        }
    };

    let user_label = format!("{:?}", event.source);
    let session_label = event.id.clone();

    ActivityEntry {
        id: event.id.clone(),
        event_type,
        summary,
        details,
        outcome: event.outcome.classification_key().to_string(),
        timestamp: format!("seq:{}", event.timestamp_sequence),
        user_label,
        session_label,
        tool_name,
    }
}

pub fn preview_execution(bridge: &mut RuntimeBridge, text: &str) -> Option<ExecutionPreview> {
    bridge.preview_execution(text)
}

pub fn approve_permission(bridge: &mut RuntimeBridge, request_id: &str) {
    bridge.approve_permission(request_id);
}

pub fn deny_permission(bridge: &mut RuntimeBridge, request_id: &str) {
    bridge.deny_permission(request_id);
}
