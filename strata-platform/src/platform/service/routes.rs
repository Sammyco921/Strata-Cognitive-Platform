use std::sync::{Arc, Mutex};

use axum::extract::{Path, State};
use axum::Json;

use crate::platform::api::public::PlatformApi;
use crate::platform::command::{CommandApi, CommandRequest, CommandResult};
use crate::platform::external_api::ExternalApi;
use crate::platform::model::{
    fetch_snapshots_for_intent, ModelEngine, ModelResponse, ResponseType,
};
use crate::platform::model::outlet::types::CapabilityRequirement;
use crate::platform::model::providers::{
    ProviderCapabilities, ProviderHealth, ProviderManager, ProviderSummary,
};
use crate::platform::observability::{
    ExecutionSnapshot, SessionSnapshot, SystemSnapshot, TraceSnapshot,
};

use super::types::ChatRequest;

#[derive(Debug, Clone, serde::Deserialize)]
pub struct PolicySimulateRequest {
    pub input: String,
}

/// Shared application state: PlatformApi for core data, ProviderManager for provider inspection.
pub struct AppStateInner {
    pub api: PlatformApi,
    pub providers: ProviderManager,
    pub started_at: std::time::Instant,
}

pub type AppState = Arc<Mutex<AppStateInner>>;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct HealthResponse {
    pub status: String,
    pub uptime_secs: u64,
    pub event_count: usize,
    pub coherence_score: f64,
    pub memory_success_rate: f64,
}

// ── Health ──────────────────────────────────────────────────────────

pub async fn get_health(
    State(state): State<AppState>,
) -> Json<HealthResponse> {
    let inner = state.lock().unwrap();
    let ex = ExternalApi::from_platform(&inner.api);
    let snap = ex.get_system_snapshot();
    let uptime_secs = inner.started_at.elapsed().as_secs();

    let (event_count, coherence_score) = match snap.last_execution {
        Some(ref exec) => (
            exec.event_sequence.events.len(),
            if exec.coherence_report.is_valid { 1.0 } else { 0.0 },
        ),
        None => (0, 1.0),
    };

    let memory_success_rate = if snap.memory_summary.intent_success_rates.is_empty() {
        1.0
    } else {
        let sum: f64 = snap.memory_summary.intent_success_rates.values().sum();
        sum / snap.memory_summary.intent_success_rates.len() as f64
    };

    Json(HealthResponse {
        status: "ok".to_string(),
        uptime_secs,
        event_count,
        coherence_score,
        memory_success_rate,
    })
}

// ── System ──────────────────────────────────────────────────────────

pub async fn get_system(
    State(state): State<AppState>,
) -> Json<SystemSnapshot> {
    let inner = state.lock().unwrap();
    let ex = ExternalApi::from_platform(&inner.api);
    Json(ex.get_system_snapshot())
}

// ── Sessions ────────────────────────────────────────────────────────

pub async fn get_sessions(
    State(state): State<AppState>,
) -> Json<Vec<SessionSnapshot>> {
    let inner = state.lock().unwrap();
    let ex = ExternalApi::from_platform(&inner.api);
    Json(ex.list_sessions())
}

pub async fn get_session(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Json<Option<SessionSnapshot>> {
    let inner = state.lock().unwrap();
    let ex = ExternalApi::from_platform(&inner.api);
    Json(ex.get_session_snapshot(&id))
}

// ── Session portability ─────────────────────────────────────────────

pub async fn get_session_export(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Json<Option<crate::platform::session::portable::SessionBundle>> {
    let inner = state.lock().unwrap();
    Json(inner.api.export_session(&id))
}

pub async fn post_session_import(
    State(state): State<AppState>,
    Json(bundle): Json<crate::platform::session::portable::SessionBundle>,
) -> Json<Result<String, String>> {
    let mut inner = state.lock().unwrap();
    let id = bundle.session.id.clone();
    match inner.api.import_session(bundle) {
        Ok(()) => Json(Ok(id)),
        Err(e) => Json(Err(e)),
    }
}

// ── Traces ──────────────────────────────────────────────────────────

pub async fn get_trace(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Json<Option<TraceSnapshot>> {
    let inner = state.lock().unwrap();
    let ex = ExternalApi::from_platform(&inner.api);
    Json(ex.get_trace_snapshot(&id))
}

pub async fn get_session_traces(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Json<Vec<TraceSnapshot>> {
    let inner = state.lock().unwrap();
    let ex = ExternalApi::from_platform(&inner.api);
    Json(ex.list_traces(&id))
}

// ── Execution ───────────────────────────────────────────────────────

pub async fn get_execution(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Json<Option<ExecutionSnapshot>> {
    let inner = state.lock().unwrap();
    let ex = ExternalApi::from_platform(&inner.api);
    Json(ex.get_execution_snapshot(&id))
}

// ── Chat ────────────────────────────────────────────────────────────

pub async fn post_chat(
    State(state): State<AppState>,
    Json(req): Json<ChatRequest>,
) -> Json<ModelResponse> {
    let inner = state.lock().unwrap();
    let ex = ExternalApi::from_platform(&inner.api);
    let intent = ModelEngine::parse_intent(&req.input, &ex);
    if let Some(clarification) = ModelEngine::generate_clarification(&intent, &ex) {
        return Json(ModelResponse {
            response_type: ResponseType::Clarification,
            content: clarification,
            referenced_snapshots: vec![],
            confidence: intent.confidence,
        });
    }
    let snapshots = fetch_snapshots_for_intent(&intent, &ex);
    let response = ModelEngine::synthesize_response(&intent, snapshots);
    Json(response)
}

// ── Command ─────────────────────────────────────────────────────────

pub async fn post_command(
    State(state): State<AppState>,
    Json(req): Json<CommandRequest>,
) -> Json<CommandResult> {
    let mut inner = state.lock().unwrap();
    let mut cmd = CommandApi::from_platform(&mut inner.api);
    Json(cmd.execute(&req))
}

// ── Policy (governance) ─────────────────────────────────────────────

pub async fn post_policy_simulate(
    State(state): State<AppState>,
    Json(req): Json<PolicySimulateRequest>,
) -> Json<crate::platform::runtime::kernel_bridge::SimOutcome> {
    let inner = state.lock().unwrap();
    Json(inner.api.simulate_policy(&req.input))
}

pub async fn get_policy_rules(
    State(state): State<AppState>,
) -> Json<Vec<crate::platform::runtime::kernel_bridge::PolicyRule>> {
    let inner = state.lock().unwrap();
    Json(inner.api.policy_rules())
}

pub async fn post_policy_reload(
    State(state): State<AppState>,
) -> Json<usize> {
    let inner = state.lock().unwrap();
    Json(inner.api.policy_rules().len())
}

// ── Provider inspection (read-only) ──────────────────────────────

pub async fn get_providers(
    State(state): State<AppState>,
) -> Json<Vec<ProviderSummary>> {
    let inner = state.lock().unwrap();
    Json(inner.providers.get_summaries())
}

pub async fn get_provider(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Json<Option<ProviderSummary>> {
    let inner = state.lock().unwrap();
    Json(inner.providers.get_summary(&id))
}

pub async fn get_provider_capabilities(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Json<Option<ProviderCapabilities>> {
    let inner = state.lock().unwrap();
    Json(inner.providers.get_capabilities(&id).cloned())
}

pub async fn get_provider_health(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Json<Option<ProviderHealth>> {
    let inner = state.lock().unwrap();
    Json(inner.providers.get_health(&id).cloned())
}

pub async fn get_provider_capability_check(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(req): Json<CapabilityRequirement>,
) -> Json<bool> {
    let inner = state.lock().unwrap();
    Json(inner.providers.meets_capability(&id, &req))
}
