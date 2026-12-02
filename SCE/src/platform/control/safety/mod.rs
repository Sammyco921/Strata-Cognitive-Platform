//! # Phase J3 — Reliability + Safety Hardening Layer
//!
//! Wrapping, containment, and validation layers around existing execution.
//!
//! ## Modules
//!
//! - `execution_guard` — deterministic safety constraints before tool execution
//! - `failure_zone` — isolated failure capture without pipeline corruption
//! - `retry_policy` — deterministic retry decisions for transient failures
//! - `event_integrity` — validate correctness and completeness of event history

pub mod event_integrity;
pub mod execution_guard;
pub mod failure_zone;
pub mod retry_policy;
