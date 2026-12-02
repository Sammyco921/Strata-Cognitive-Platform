//! # Phase M11 — Debug Trace Mode (Development Only)
//!
//! Lightweight request tracing across the bridge → runtime → response path.
//! Enabled at runtime via the `STRATA_DEBUG_TRACE` environment variable.
//! Has zero impact on production UX when not enabled.
//!
//! ## Usage
//!
//! ```sh
//! STRATA_DEBUG_TRACE=1 strata --swift
//! ```
//!
//! ## Rules
//!
//! - MUST NOT affect production UX
//! - MUST NOT introduce latency
//! - MUST NOT modify execution semantics
//! - Output goes to stderr only

use std::sync::atomic::{AtomicBool, Ordering};

static ENABLED: AtomicBool = AtomicBool::new(false);

/// Initialize the debug tracer. Call once at startup.
/// Checks the `STRATA_DEBUG_TRACE` environment variable.
pub fn init() {
    if std::env::var("STRATA_DEBUG_TRACE").is_ok() {
        ENABLED.store(true, Ordering::Relaxed);
        eprintln!("[Strata Bridge] Debug trace mode enabled (STRATA_DEBUG_TRACE)");
    }
}

/// Emit a trace line if debug trace mode is enabled.
/// Output goes to stderr. No-op when disabled.
pub fn trace(msg: impl std::fmt::Display) {
    if ENABLED.load(Ordering::Relaxed) {
        eprintln!("[TRACE] {}", msg);
    }
}
