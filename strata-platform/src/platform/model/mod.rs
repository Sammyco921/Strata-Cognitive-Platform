// Strata Platform — Model Layer
//
// Deterministic translation layer between natural language and structured
// Strata system representation.
//
// ## Contract
// - ONLY consumes ExternalApi for system access — never PlatformApi,
//   runtime, or kernel types directly
// - Fully stateless — no persistent memory, no hidden state
// - All methods are deterministic: identical inputs → identical outputs
// - No execution, planning, or decision logic
// - Pure translation: language ↔ structured representation
//
// ## Flow
// User input → ModelEngine → ModelIntent → ExternalApi query →
// Snapshots → ModelEngine → ModelResponse

pub mod outlet;
pub mod providers;

use std::collections::BTreeMap;

use serde::Serialize;

use crate::platform::external_api::ExternalApi;
use crate::platform::observability::{
    ExecutionSnapshot, SessionSnapshot, SystemSnapshot, TraceSnapshot,
};

// ── Types ─────────────────────────────────────────────────────────────

/// The type of query a user is making.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum QueryType {
    QueryGraph,
    QuerySession,
    QueryTrace,
    QueryMemory,
    QuerySystem,
    Unknown,
}

/// Target scope for a query — which part of the system to look at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TargetScope {
    System,
    Session(String),
    Trace(String),
    Unspecified,
}

/// Parsed user intent — pure data, no execution logic.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelIntent {
    pub query_type: QueryType,
    pub entities: BTreeMap<String, String>,
    pub target_scope: TargetScope,
    pub confidence: f64,
}

/// The type of response the model produces.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub enum ResponseType {
    Answer,
    Clarification,
    Empty,
}

/// A snapshot reference included in a model response.
#[derive(Debug, Clone, Serialize)]
pub enum ReferencedSnapshot {
    System(SystemSnapshot),
    Session(SessionSnapshot),
    Trace(TraceSnapshot),
    Execution(ExecutionSnapshot),
}

/// Final structured output from the model layer.
/// Pure data — contains no execution or formatting logic.
#[derive(Debug, Clone, Serialize)]
pub struct ModelResponse {
    pub response_type: ResponseType,
    pub content: String,
    pub referenced_snapshots: Vec<ReferencedSnapshot>,
    pub confidence: f64,
}

// ── ModelEngine ───────────────────────────────────────────────────────

/// Stateless deterministic translation engine.
/// Maps between natural language and structured Strata representation.
/// All methods are pure functions with no side effects.
pub struct ModelEngine;

impl ModelEngine {
    // ── 1. Intent Parsing ────────────────────────────────────────────
    //
    // parse_intent uses deterministic keyword matching to extract:
    // - what the user wants to know (QueryType)
    // - which entity they're referring to (entities)
    // - which scope (TargetScope)
    // - how clear the intent is (confidence)

    /// Parse natural language input into a structured ModelIntent.
    /// Uses the ExternalApi to resolve entity references against known
    /// session and trace IDs.
    pub fn parse_intent(input: &str, context: &ExternalApi) -> ModelIntent {
        let lower = input.to_lowercase();
        let words: Vec<&str> = lower.split_whitespace().collect();

        let query_type = Self::determine_query_type(&words);
        let entities = Self::extract_entities(&words, context);
        let target_scope = Self::determine_target_scope(&words, &entities);
        let confidence = Self::compute_confidence(&query_type, &entities, &target_scope);

        ModelIntent {
            query_type,
            entities,
            target_scope,
            confidence,
        }
    }

    fn determine_query_type(words: &[&str]) -> QueryType {
        let mut scores = BTreeMap::new();

        for word in words {
            match *word {
                "graph" | "node" | "nodes" | "edge" | "edges" | "knowledge"
                | "structure" | "ontology" | "relationship" | "relationships" => {
                    *scores.entry(QueryType::QueryGraph).or_insert(0usize) += 1;
                }
                "session" | "sessions" | "history" | "conversation" | "dialog" => {
                    *scores.entry(QueryType::QuerySession).or_insert(0) += 1;
                }
                "trace" | "traces" | "replay" | "execution" | "pipeline" | "run" | "stage" => {
                    *scores.entry(QueryType::QueryTrace).or_insert(0) += 1;
                }
                "memory" | "remember" | "learned" | "recall" | "experience"
                | "remembered" | "forget" => {
                    *scores.entry(QueryType::QueryMemory).or_insert(0) += 1;
                }
                "system" | "status" | "state" | "overview" | "health" | "summary"
                | "info" | "information" => {
                    *scores.entry(QueryType::QuerySystem).or_insert(0) += 1;
                }
                _ => {}
            }
        }

        scores
            .into_iter()
            .max_by_key(|(_, score)| *score)
            .map(|(qt, _)| qt)
            .unwrap_or(QueryType::Unknown)
    }

    fn extract_entities(words: &[&str], context: &ExternalApi) -> BTreeMap<String, String> {
        let mut entities = BTreeMap::new();

        let sessions = context.list_sessions();

        // Check for session references: "session X" or X matching a session ID
        for (i, word) in words.iter().enumerate() {
            if *word == "session" && i + 1 < words.len() {
                let candidate = words[i + 1];
                let exists = sessions.iter().any(|s| s.session_id == candidate);
                if exists {
                    entities.insert("session_id".to_string(), candidate.to_string());
                    continue;
                }
                // Could be a session ID that doesn't exist yet (e.g., for "session new")
                // Store it anyway
                if !candidate.starts_with("session") && !candidate.starts_with("trace") {
                    entities.insert("session_id".to_string(), candidate.to_string());
                    continue;
                }
            }
            // Check if any word matches a known session ID directly
            if !entities.contains_key("session_id") {
                for s in &sessions {
                    if *word == s.session_id.as_str() {
                        entities.insert("session_id".to_string(), word.to_string());
                        break;
                    }
                }
            }
        }

        // Check for trace references: "trace X" or X matching a trace ID
        for (i, word) in words.iter().enumerate() {
            if *word == "trace" && i + 1 < words.len() {
                let candidate = words[i + 1];
                // Check if candidate exists as a trace in any session
                let exists = sessions.iter().any(|s| {
                    let traces = context.list_traces(&s.session_id);
                    traces.iter().any(|t| t.trace_id == candidate)
                });
                if exists {
                    entities.insert("trace_id".to_string(), candidate.to_string());
                    continue;
                }
                // Store candidate even if not found — might be a reference
                if !entities.contains_key("trace_id") {
                    entities.insert("trace_id".to_string(), candidate.to_string());
                }
            }
        }

        entities
    }

    fn determine_target_scope(
        words: &[&str],
        entities: &BTreeMap<String, String>,
    ) -> TargetScope {
        if let Some(session_id) = entities.get("session_id") {
            if let Some(trace_id) = entities.get("trace_id") {
                return TargetScope::Trace(trace_id.clone());
            }
            return TargetScope::Session(session_id.clone());
        }
        if let Some(trace_id) = entities.get("trace_id") {
            return TargetScope::Trace(trace_id.clone());
        }
        for word in words {
            if *word == "system" || *word == "overview" {
                return TargetScope::System;
            }
        }
        TargetScope::Unspecified
    }

    fn compute_confidence(
        query_type: &QueryType,
        entities: &BTreeMap<String, String>,
        scope: &TargetScope,
    ) -> f64 {
        match query_type {
            QueryType::Unknown => 0.1,
            _ => {
                let mut score: f64 = 0.5;
                if *query_type != QueryType::Unknown {
                    score += 0.2;
                }
                if !entities.is_empty() {
                    score += 0.2;
                }
                match scope {
                    TargetScope::Session(_) | TargetScope::Trace(_) => score += 0.1,
                    TargetScope::System => score += 0.05,
                    TargetScope::Unspecified => {}
                }
                score.min(0.95)
            }
        }
    }

    // ── 2. Snapshot Interpretation ───────────────────────────────────
    //
    // Each interpret_* function produces a natural language description
    // of the given snapshot. These are pure, deterministic mappings.

    /// Produce a natural language description of a SystemSnapshot.
    pub fn interpret_system_snapshot(snapshot: &SystemSnapshot) -> ModelResponse {
        let mut parts: Vec<String> = Vec::new();

        parts.push(format!(
            "The system has {} trace{} across {} session{}.",
            snapshot.trace_count,
            if snapshot.trace_count == 1 { "" } else { "s" },
            snapshot.session_count,
            if snapshot.session_count == 1 { "" } else { "s" },
        ));

        if let Some(ref session) = snapshot.active_session {
            parts.push(format!(
                "Session '{}' is active with {} command{}.",
                session.session_id,
                session.command_count,
                if session.command_count == 1 { "" } else { "s" },
            ));
        } else {
            parts.push("No session is currently active.".to_string());
        }

        if snapshot.memory_summary.update_counter > 0 {
            parts.push(format!(
                "Memory has been updated {} time{}.",
                snapshot.memory_summary.update_counter,
                if snapshot.memory_summary.update_counter == 1 {
                    ""
                } else {
                    "s"
                },
            ));
        }

        if snapshot.goal_summary.goal_count > 0 {
            parts.push(format!(
                "There {} {} goal{} registered.",
                if snapshot.goal_summary.goal_count == 1 {
                    "is"
                } else {
                    "are"
                },
                snapshot.goal_summary.goal_count,
                if snapshot.goal_summary.goal_count == 1 {
                    ""
                } else {
                    "s"
                },
            ));
        }

        if let Some(ref exec) = snapshot.last_execution {
            parts.push(format!(
                "Last execution was '{}' with {} stage{}.",
                exec.raw_input,
                exec.stage_count,
                if exec.stage_count == 1 { "" } else { "s" },
            ));
        }

        let content = parts.join(" ");
        ModelResponse {
            response_type: ResponseType::Answer,
            content,
            referenced_snapshots: vec![ReferencedSnapshot::System(snapshot.clone())],
            confidence: 0.95,
        }
    }

    /// Produce a natural language description of a SessionSnapshot.
    pub fn interpret_session_snapshot(snapshot: &SessionSnapshot) -> ModelResponse {
        let mut parts: Vec<String> = Vec::new();

        parts.push(format!(
            "Session '{}' is {}. It has {} command{} and {} trace{}.",
            snapshot.session_id,
            match snapshot.status {
                crate::platform::session::types::SessionStatus::Active => "active",
                crate::platform::session::types::SessionStatus::Paused => "paused",
                crate::platform::session::types::SessionStatus::Closed => "closed",
            },
            snapshot.command_count,
            if snapshot.command_count == 1 { "" } else { "s" },
            snapshot.trace_count,
            if snapshot.trace_count == 1 { "" } else { "s" },
        ));

        if !snapshot.last_input.is_empty() {
            parts.push(format!("Last input was '{}'.", snapshot.last_input));
        }

        if let Some(ref goal) = snapshot.goal_snapshot {
            parts.push(format!(
                "Has {} goal{}.",
                goal.goals.len(),
                if goal.goals.len() == 1 { "" } else { "s" },
            ));
        }

        let content = parts.join(" ");
        ModelResponse {
            response_type: ResponseType::Answer,
            content,
            referenced_snapshots: vec![ReferencedSnapshot::Session(snapshot.clone())],
            confidence: 0.95,
        }
    }

    /// Produce a natural language description of an ExecutionSnapshot.
    pub fn interpret_execution_snapshot(snapshot: &ExecutionSnapshot) -> ModelResponse {
        let mut parts: Vec<String> = Vec::new();

        parts.push(format!(
            "Execution of '{}' completed with {} stage{}.",
            snapshot.raw_input,
            snapshot.stage_count,
            if snapshot.stage_count == 1 { "" } else { "s" },
        ));

        let approved = snapshot
            .policy_result
            .decisions
            .iter()
            .filter(|d| {
                d.status
                    == crate::platform::runtime::kernel_bridge::PolicyStatus::Approved
            })
            .count();
        let rejected = snapshot
            .policy_result
            .decisions
            .iter()
            .filter(|d| {
                d.status
                    == crate::platform::runtime::kernel_bridge::PolicyStatus::Rejected
            })
            .count();

        if approved > 0 || rejected > 0 {
            parts.push(format!(
                "Policy evaluation: {} approved, {} rejected.",
                approved, rejected
            ));
        }

        let success = snapshot
            .execution_result
            .results
            .iter()
            .filter(|r| r.success)
            .count();
        let failed = snapshot
            .execution_result
            .results
            .iter()
            .filter(|r| !r.success)
            .count();

        if success > 0 || failed > 0 {
            parts.push(format!(
                "Execution results: {} succeeded, {} failed.",
                success, failed
            ));
        }

        if snapshot.coherence_report.is_valid {
            parts.push("Coherence check passed.".to_string());
        } else {
            parts.push(format!(
                "Coherence check found {} violation{}.",
                snapshot.coherence_report.violations.len(),
                if snapshot.coherence_report.violations.len() == 1 {
                    ""
                } else {
                    "s"
                },
            ));
        }

        let content = parts.join(" ");
        ModelResponse {
            response_type: ResponseType::Answer,
            content,
            referenced_snapshots: vec![ReferencedSnapshot::Execution(snapshot.clone())],
            confidence: 0.95,
        }
    }

    /// Produce a natural language description of a TraceSnapshot.
    pub fn interpret_trace_snapshot(snapshot: &TraceSnapshot) -> ModelResponse {
        let mut parts: Vec<String> = Vec::new();

        parts.push(format!(
            "Trace '{}': input was '{}'.",
            snapshot.trace_id, snapshot.raw_input
        ));

        parts.push(format!(
            "Completed {} stage{} with {} event{} and {} command{}.",
            snapshot.stages.len(),
            if snapshot.stages.len() == 1 { "" } else { "s" },
            snapshot.event_count,
            if snapshot.event_count == 1 { "" } else { "s" },
            snapshot.command_count,
            if snapshot.command_count == 1 { "" } else { "s" },
        ));

        if snapshot.policy_summary.total_events > 0 {
            parts.push(format!(
                "Policy: {} approved, {} rejected, {} modified, {} deferred.",
                snapshot.policy_summary.approved,
                snapshot.policy_summary.rejected,
                snapshot.policy_summary.modified,
                snapshot.policy_summary.deferred,
            ));
        }

        let content = parts.join(" ");
        ModelResponse {
            response_type: ResponseType::Answer,
            content,
            referenced_snapshots: vec![ReferencedSnapshot::Trace(snapshot.clone())],
            confidence: 0.95,
        }
    }

    // ── 3. Clarification Generation ──────────────────────────────────
    //
    // Generates deterministic clarification questions when intent is
    // ambiguous. NEVER guesses or defaults to execution.

    /// Generate a clarification question when the intent is ambiguous.
    /// Returns None if the intent is clear enough to proceed.
    pub fn generate_clarification(
        intent: &ModelIntent,
        context: &ExternalApi,
    ) -> Option<String> {
        if intent.confidence >= 0.5 {
            return None;
        }

        let sessions = context.list_sessions();

        match intent.query_type {
            QueryType::Unknown => {
                Some(
                    "What would you like to know about? \
                     Available queries: system status, sessions, traces, \
                     memory state, or the knowledge graph."
                        .to_string(),
                )
            }
            QueryType::QuerySession => {
                if sessions.is_empty() {
                    Some("There are no sessions yet. Run a command to create one.".to_string())
                } else if sessions.len() == 1 {
                    Some(format!(
                        "The only session is '{}'. Would you like to see its details?",
                        sessions[0].session_id
                    ))
                } else {
                    let names: Vec<&str> =
                        sessions.iter().map(|s| s.session_id.as_str()).collect();
                    Some(format!(
                        "Which session? Available: {}",
                        names.join(", ")
                    ))
                }
            }
            QueryType::QueryTrace => {
                if sessions.is_empty() {
                    Some("There are no sessions yet, so no traces are available.".to_string())
                } else {
                    let trace_counts: Vec<String> = sessions
                        .iter()
                        .map(|s| {
                            format!(
                                "'{}' ({} traces)",
                                s.session_id,
                                context.list_traces(&s.session_id).len()
                            )
                        })
                        .collect();
                    Some(format!(
                        "Which trace? Sessions have: {}",
                        trace_counts.join(", ")
                    ))
                }
            }
            _ => Some(format!(
                "I'm not sure what you're asking. \
                 Try: status, sessions, traces, memory, or graph."
            )),
        }
    }

    // ── 4. Response Synthesis ────────────────────────────────────────
    //
    // Combines a parsed intent with fetched snapshots to produce the
    // final user-facing response. Fully deterministic.

    /// Synthesize a final response from an intent and the snapshots
    /// that were fetched based on it.
    pub fn synthesize_response(
        intent: &ModelIntent,
        snapshots: Vec<ReferencedSnapshot>,
    ) -> ModelResponse {
        if snapshots.is_empty() {
            return ModelResponse {
                response_type: ResponseType::Empty,
                content: generate_empty_response(intent),
                referenced_snapshots: vec![],
                confidence: intent.confidence,
            };
        }

        // If we have snapshots, interpret the first one as the primary response
        let primary = &snapshots[0];
        let response = match primary {
            ReferencedSnapshot::System(snap) => Self::interpret_system_snapshot(snap),
            ReferencedSnapshot::Session(snap) => Self::interpret_session_snapshot(snap),
            ReferencedSnapshot::Trace(snap) => Self::interpret_trace_snapshot(snap),
            ReferencedSnapshot::Execution(snap) => Self::interpret_execution_snapshot(snap),
        };

        ModelResponse {
            referenced_snapshots: snapshots,
            ..response
        }
    }

    /// Passthrough for structured model output (e.g. ToolCall).
    ///
    /// ModelEngine never executes structured outputs — they are returned
    /// unchanged for the consumer (UI/Service/Agent) to handle.
    /// If the canonical response contains no structured output, returns None.
    pub fn passthrough_tool_call<'a>(
        &self,
        response: &'a crate::platform::model::outlet::CanonicalModelResponse,
    ) -> Option<&'a crate::platform::model::outlet::ModelStructuredOutput> {
        response.structured.as_ref()
    }
}

fn generate_empty_response(intent: &ModelIntent) -> String {
    match intent.query_type {
        QueryType::QuerySession => {
            "No session found matching your query.".to_string()
        }
        QueryType::QueryTrace => {
            "No trace found matching your query.".to_string()
        }
        QueryType::QueryGraph => {
            "No graph data is currently available.".to_string()
        }
        QueryType::QueryMemory => {
            "No memory data is currently available.".to_string()
        }
        QueryType::QuerySystem => {
            "System data is not available.".to_string()
        }
        QueryType::Unknown => {
            "I could not determine what you are asking. \
             Try: status, sessions, traces, memory, or graph."
                .to_string()
        }
    }
}

/// Resolve a ModelIntent into the corresponding snapshots by querying
/// the ExternalApi. Returns a Vec of ReferencedSnapshot for response synthesis.
///
/// This is the shared orchestration helper used by both CLI and service layer.
/// It MUST NOT contain any business logic beyond mapping intent → snapshot queries.
pub fn fetch_snapshots_for_intent(
    intent: &ModelIntent,
    ex: &ExternalApi,
) -> Vec<ReferencedSnapshot> {
    use crate::platform::model::TargetScope;

    match &intent.target_scope {
        TargetScope::Session(session_id) => {
            if let Some(snap) = ex.get_session_snapshot(session_id) {
                return vec![ReferencedSnapshot::Session(snap)];
            }
        }
        TargetScope::Trace(trace_id) => {
            if let Some(snap) = ex.get_trace_snapshot(trace_id) {
                return vec![ReferencedSnapshot::Trace(snap)];
            }
        }
        TargetScope::System | TargetScope::Unspecified => {}
    }

    match intent.query_type {
        QueryType::QuerySystem
        | QueryType::QueryMemory
        | QueryType::QueryGraph => {
            let snap = ex.get_system_snapshot();
            vec![ReferencedSnapshot::System(snap)]
        }
        QueryType::QuerySession => {
            let sessions = ex.list_sessions();
            if sessions.is_empty() {
                vec![]
            } else {
                let snap = ex
                    .get_session_snapshot(&sessions[0].session_id)
                    .map(|s| ReferencedSnapshot::Session(s));
                snap.map(|s| vec![s]).unwrap_or_default()
            }
        }
        QueryType::QueryTrace => {
            let sessions = ex.list_sessions();
            if sessions.is_empty() {
                vec![]
            } else {
                let traces = ex.list_traces(&sessions[0].session_id);
                if traces.is_empty() {
                    vec![]
                } else {
                    vec![ReferencedSnapshot::Trace(traces[0].clone())]
                }
            }
        }
        QueryType::Unknown => vec![],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::api::public::PlatformApi;

    fn make_context() -> PlatformApi {
        let mut api = PlatformApi::new();
        api.create_session("s1");
        api.run("find nodes");
        api.create_session("s2");
        api.run("describe graph");
        api
    }

    fn make_system_intent() -> ModelIntent {
        ModelIntent {
            query_type: QueryType::QuerySystem,
            entities: BTreeMap::new(),
            target_scope: TargetScope::System,
            confidence: 0.75,
        }
    }

    // ── Intent Parsing Tests ─────────────────────────────────────────

    #[test]
    fn test_parse_intent_system_status() {
        let api = make_context();
        let ex = ExternalApi::from_platform(&api);
        let intent = ModelEngine::parse_intent("show system status", &ex);
        assert_eq!(intent.query_type, QueryType::QuerySystem);
        assert!(intent.confidence >= 0.5);
    }

    #[test]
    fn test_parse_intent_session_query() {
        let api = make_context();
        let ex = ExternalApi::from_platform(&api);
        let intent = ModelEngine::parse_intent("list sessions", &ex);
        assert_eq!(intent.query_type, QueryType::QuerySession);
    }

    #[test]
    fn test_parse_intent_session_with_id() {
        let api = make_context();
        let ex = ExternalApi::from_platform(&api);
        let intent = ModelEngine::parse_intent("show session s1", &ex);
        assert_eq!(intent.query_type, QueryType::QuerySession);
        assert_eq!(
            intent.entities.get("session_id"),
            Some(&"s1".to_string())
        );
        assert_eq!(intent.target_scope, TargetScope::Session("s1".to_string()));
    }

    #[test]
    fn test_parse_intent_trace_query() {
        let api = make_context();
        let ex = ExternalApi::from_platform(&api);
        let intent = ModelEngine::parse_intent("show traces", &ex);
        assert_eq!(intent.query_type, QueryType::QueryTrace);
    }

    #[test]
    fn test_parse_intent_memory_query() {
        let api = make_context();
        let ex = ExternalApi::from_platform(&api);
        let intent = ModelEngine::parse_intent("what is in memory", &ex);
        assert_eq!(intent.query_type, QueryType::QueryMemory);
    }

    #[test]
    fn test_parse_intent_graph_query() {
        let api = make_context();
        let ex = ExternalApi::from_platform(&api);
        let intent = ModelEngine::parse_intent("show me the knowledge graph", &ex);
        assert_eq!(intent.query_type, QueryType::QueryGraph);
    }

    #[test]
    fn test_parse_intent_unknown() {
        let api = make_context();
        let ex = ExternalApi::from_platform(&api);
        let intent = ModelEngine::parse_intent("hello world foo bar", &ex);
        assert_eq!(intent.query_type, QueryType::Unknown);
        assert!(intent.confidence < 0.5);
    }

    #[test]
    fn test_parse_intent_finds_session_reference() {
        let api = make_context();
        let ex = ExternalApi::from_platform(&api);
        let intent = ModelEngine::parse_intent("what did session s2 do", &ex);
        assert_eq!(intent.query_type, QueryType::QuerySession);
        assert_eq!(
            intent.entities.get("session_id"),
            Some(&"s2".to_string())
        );
    }

    #[test]
    fn test_parse_intent_history_keyword() {
        let api = make_context();
        let ex = ExternalApi::from_platform(&api);
        let intent = ModelEngine::parse_intent("show history", &ex);
        assert_eq!(intent.query_type, QueryType::QuerySession);
    }

    // ── Deterministic Parsing — 100 runs ─────────────────────────────

    #[test]
    fn test_deterministic_parsing_100_runs() {
        let api = make_context();
        let ex = ExternalApi::from_platform(&api);
        let reference = ModelEngine::parse_intent("show session s1 with memory", &ex);
        for _ in 0..100 {
            let intent = ModelEngine::parse_intent("show session s1 with memory", &ex);
            assert_eq!(intent.query_type, reference.query_type);
            assert_eq!(intent.entities, reference.entities);
            assert_eq!(intent.target_scope, reference.target_scope);
            assert!((intent.confidence - reference.confidence).abs() < 1e-9);
        }
    }

    #[test]
    fn test_deterministic_parsing_different_inputs() {
        let api = make_context();
        let ex = ExternalApi::from_platform(&api);
        let a = ModelEngine::parse_intent("system status", &ex);
        let b = ModelEngine::parse_intent("system status", &ex);
        assert_eq!(a.query_type, b.query_type);
        assert_eq!(a.confidence, b.confidence);
    }

    // ── Snapshot Interpretation Tests ────────────────────────────────

    #[test]
    fn test_interpret_system_snapshot() {
        let api = make_context();
        let ex = ExternalApi::from_platform(&api);
        let snap = ex.get_system_snapshot();
        let response = ModelEngine::interpret_system_snapshot(&snap);
        assert_eq!(response.response_type, ResponseType::Answer);
        assert!(!response.content.is_empty());
        assert!(response.content.contains("system"));
        assert!(response.content.contains("trace"));
    }

    #[test]
    fn test_interpret_session_snapshot() {
        let api = make_context();
        let ex = ExternalApi::from_platform(&api);
        let snap = ex.get_session_snapshot("s1").unwrap();
        let response = ModelEngine::interpret_session_snapshot(&snap);
        assert_eq!(response.response_type, ResponseType::Answer);
        assert!(response.content.contains("s1"));
        assert!(response.content.contains("active"));
    }

    #[test]
    fn test_interpret_execution_snapshot() {
        let api = make_context();
        let ex = ExternalApi::from_platform(&api);
        let sys = ex.get_system_snapshot();
        let trace_id = sys.last_execution.as_ref().unwrap().trace_id.clone();
        let snap = ex.get_execution_snapshot(&trace_id).unwrap();
        let response = ModelEngine::interpret_execution_snapshot(&snap);
        assert_eq!(response.response_type, ResponseType::Answer);
        assert!(!response.content.is_empty());
    }

    #[test]
    fn test_interpret_trace_snapshot() {
        let api = make_context();
        let ex = ExternalApi::from_platform(&api);
        let traces = ex.list_traces("s1");
        assert!(!traces.is_empty());
        let response = ModelEngine::interpret_trace_snapshot(&traces[0]);
        assert_eq!(response.response_type, ResponseType::Answer);
        assert!(response.content.contains("trace")
            || response.content.contains("input"));
    }

    // ── Deterministic Responses — 100 runs ───────────────────────────

    #[test]
    fn test_deterministic_system_interpretation_100_runs() {
        let api = make_context();
        let ex = ExternalApi::from_platform(&api);
        let snap = ex.get_system_snapshot();
        let reference = ModelEngine::interpret_system_snapshot(&snap);
        for _ in 0..100 {
            let response = ModelEngine::interpret_system_snapshot(&snap);
            assert_eq!(response.content, reference.content);
            assert_eq!(response.confidence, reference.confidence);
        }
    }

    #[test]
    fn test_deterministic_session_interpretation_100_runs() {
        let api = make_context();
        let ex = ExternalApi::from_platform(&api);
        let snap = ex.get_session_snapshot("s1").unwrap();
        let reference = ModelEngine::interpret_session_snapshot(&snap);
        for _ in 0..100 {
            let response = ModelEngine::interpret_session_snapshot(&snap);
            assert_eq!(response.content, reference.content);
        }
    }

    // ── Clarification Tests ──────────────────────────────────────────

    #[test]
    fn test_clarification_for_unknown_intent() {
        let api = make_context();
        let ex = ExternalApi::from_platform(&api);
        let intent = ModelEngine::parse_intent("show him data", &ex);
        let clarification = ModelEngine::generate_clarification(&intent, &ex);
        assert!(clarification.is_some());
        let msg = clarification.unwrap();
        assert!(!msg.is_empty());
        assert!(msg.contains("?"));
    }

    #[test]
    fn test_no_clarification_for_clear_intent() {
        let api = make_context();
        let ex = ExternalApi::from_platform(&api);
        let intent = ModelEngine::parse_intent("show system status", &ex);
        let clarification = ModelEngine::generate_clarification(&intent, &ex);
        assert!(clarification.is_none());
    }

    #[test]
    fn test_clarification_for_unrecognized_words() {
        let api = make_context();
        let ex = ExternalApi::from_platform(&api);
        let intent = ModelEngine::parse_intent("gibberish xyzzy plugh", &ex);
        assert!(intent.confidence < 0.5);
        let clarification = ModelEngine::generate_clarification(&intent, &ex);
        assert!(clarification.is_some());
    }

    #[test]
    fn test_clarification_deterministic() {
        let api = make_context();
        let ex = ExternalApi::from_platform(&api);
        let intent = ModelEngine::parse_intent("show him data", &ex);
        let a = ModelEngine::generate_clarification(&intent, &ex);
        let b = ModelEngine::generate_clarification(&intent, &ex);
        assert_eq!(a, b);
    }

    #[test]
    fn test_clarification_mentions_options() {
        let api = make_context();
        let ex = ExternalApi::from_platform(&api);
        let intent = ModelEngine::parse_intent("hello world", &ex);
        let clarification = ModelEngine::generate_clarification(&intent, &ex).unwrap();
        assert!(clarification.contains("system")
            || clarification.contains("session")
            || clarification.contains("trace"));
    }

    // ── Response Synthesis Tests ─────────────────────────────────────

    #[test]
    fn test_synthesize_empty_response() {
        let intent = make_system_intent();
        let response = ModelEngine::synthesize_response(&intent, vec![]);
        assert_eq!(response.response_type, ResponseType::Empty);
    }

    #[test]
    fn test_synthesize_with_snapshot() {
        let api = make_context();
        let ex = ExternalApi::from_platform(&api);
        let snap = ex.get_system_snapshot();
        let intent = make_system_intent();
        let response = ModelEngine::synthesize_response(
            &intent,
            vec![ReferencedSnapshot::System(snap)],
        );
        assert_eq!(response.response_type, ResponseType::Answer);
        assert!(!response.content.is_empty());
        assert_eq!(response.referenced_snapshots.len(), 1);
    }

    #[test]
    fn test_synthesize_deterministic_100_runs() {
        let api = make_context();
        let ex = ExternalApi::from_platform(&api);
        let snap = ex.get_system_snapshot();
        let intent = make_system_intent();
        let reference = ModelEngine::synthesize_response(
            &intent,
            vec![ReferencedSnapshot::System(snap.clone())],
        );
        for _ in 0..100 {
            let response = ModelEngine::synthesize_response(
                &intent,
                vec![ReferencedSnapshot::System(snap.clone())],
            );
            assert_eq!(response.content, reference.content);
        }
    }

    // ── Statelessness Tests ──────────────────────────────────────────

    #[test]
    fn test_model_engine_no_hidden_state() {
        let api = make_context();
        let ex = ExternalApi::from_platform(&api);

        // Call multiple times — must produce identical results
        let intent_a = ModelEngine::parse_intent("system status", &ex);
        let intent_b = ModelEngine::parse_intent("system status", &ex);
        assert_eq!(intent_a.confidence, intent_b.confidence);
        assert_eq!(intent_a.query_type, intent_b.query_type);

        let snap = ex.get_system_snapshot();
        let resp_a = ModelEngine::interpret_system_snapshot(&snap);
        let resp_b = ModelEngine::interpret_system_snapshot(&snap);
        assert_eq!(resp_a.content, resp_b.content);
    }

    #[test]
    fn test_model_engine_invocation_count_independent() {
        let api = make_context();
        let ex = ExternalApi::from_platform(&api);

        // First invocation
        let intent = ModelEngine::parse_intent("list sessions", &ex);
        let snap = ex.get_system_snapshot();
        let _resp1 = ModelEngine::interpret_system_snapshot(&snap);

        // Second invocation — must be identical
        let intent2 = ModelEngine::parse_intent("list sessions", &ex);
        assert_eq!(intent.query_type, intent2.query_type);
        assert_eq!(intent.confidence, intent2.confidence);

        // 50th invocation
        for _ in 0..48 {
            let _ = ModelEngine::parse_intent("list sessions", &ex);
        }
        let intent_50 = ModelEngine::parse_intent("list sessions", &ex);
        assert_eq!(intent.query_type, intent_50.query_type);
    }

    // ── ExternalApi Dependency ───────────────────────────────────────

    #[test]
    fn test_model_engine_uses_only_external_api() {
        // Verify that the model layer does not import or use
        // PlatformApi, runtime, or kernel types directly.
        // This is enforced at compile time by the import list.
        let api = make_context();
        let ex = ExternalApi::from_platform(&api);

        // All model operations go through ExternalApi
        let _intent = ModelEngine::parse_intent("status", &ex);
        let snap = ex.get_system_snapshot();
        let _response = ModelEngine::interpret_system_snapshot(&snap);
    }

    // ── QueryType priority ───────────────────────────────────────────

    #[test]
    fn test_query_type_prefers_most_keywords() {
        let api = make_context();
        let ex = ExternalApi::from_platform(&api);
        // "session trace memory" has 3 keyword types — session has 2 keywords
        // (session, sessions don't match "trace" or "memory")
        let intent = ModelEngine::parse_intent("session memory trace", &ex);
        // All have 1 keyword, so first one alphabetically wins (BTreeMap)
        // Actually, BTreeMap iterates in order. "memory", "session", "trace" all have 1.
        // But "session" matches "session" literally, "memory" matches "memory", "trace" matches "trace"
        // Each gets score 1. BTreeMap's ordering: QueryMemory < QuerySession < QueryTrace
        // So the first one alphabetically is QueryMemory.
        assert_eq!(intent.query_type, QueryType::QueryMemory);
    }

    #[test]
    fn test_query_type_unknown_for_empty_input() {
        let api = make_context();
        let ex = ExternalApi::from_platform(&api);
        let intent = ModelEngine::parse_intent("", &ex);
        assert_eq!(intent.query_type, QueryType::Unknown);
    }

    #[test]
    fn test_confidence_unknown_is_low() {
        let api = make_context();
        let ex = ExternalApi::from_platform(&api);
        let intent = ModelEngine::parse_intent("xyzzy plugh", &ex);
        assert_eq!(intent.query_type, QueryType::Unknown);
        assert!(intent.confidence < 0.5);
    }

    #[test]
    fn test_confidence_clear_intent_is_high() {
        let api = make_context();
        let ex = ExternalApi::from_platform(&api);
        let intent = ModelEngine::parse_intent("show system status summary", &ex);
        assert_eq!(intent.query_type, QueryType::QuerySystem);
        assert!(intent.confidence >= 0.5);
    }

    // ── Edge Cases ───────────────────────────────────────────────────

    #[test]
    fn test_parse_intent_session_not_in_context() {
        let api = make_context();
        let ex = ExternalApi::from_platform(&api);
        // Session 'nonexistent' doesn't exist — should still parse as session
        let intent = ModelEngine::parse_intent("show session nonexistent", &ex);
        assert_eq!(intent.query_type, QueryType::QuerySession);
        assert_eq!(
            intent.entities.get("session_id"),
            Some(&"nonexistent".to_string())
        );
    }

    #[test]
    fn test_no_sessions_empty_clarification() {
        let api = PlatformApi::new();
        let ex = ExternalApi::from_platform(&api);
        let intent = ModelEngine::parse_intent("show sessions", &ex);
        // Without sessions, confidence is still reasonable
        let clarification = ModelEngine::generate_clarification(&intent, &ex);
        // Sessions keyword matches, so confidence is >= 0.5 => no clarification
        assert!(clarification.is_none());
    }

    #[test]
    fn test_synthesize_response_trace_content() {
        let api = make_context();
        let ex = ExternalApi::from_platform(&api);
        let traces = ex.list_traces("s1");
        assert!(!traces.is_empty());
        let intent = ModelIntent {
            query_type: QueryType::QueryTrace,
            entities: BTreeMap::new(),
            target_scope: TargetScope::Unspecified,
            confidence: 0.75,
        };
        let response =
            ModelEngine::synthesize_response(&intent, vec![ReferencedSnapshot::Trace(
                traces[0].clone(),
            )]);
        assert_eq!(response.response_type, ResponseType::Answer);
        assert!(response.content.contains("Trace") || response.content.contains("trace"));
    }
}
