//! # Adapters — Phase K
//!
//! Input/output adapters for external systems.
//!
//! Each adapter:
//! - Converts external input → RuntimeEvent
//! - Submits to EventBus
//! - Receives RuntimeResponse from ResultRouter
//!
//! ## Rules
//!
//! Adapters MUST NOT:
//! - Execute tools
//! - Generate intents
//! - Access ControlLayer directly
//!
//! They are pure translation layers.

pub mod api_adapter;
pub mod cli_adapter;
pub mod message_adapter;
pub mod ui_adapter;

use crate::runtime::RuntimeEvent;

/// Common trait for all input/output adapters.
///
/// Each adapter converts external inputs into RuntimeEvents
/// and can display results back to the user.
pub trait Adapter {
    /// A human-readable name for this adapter.
    fn name(&self) -> &str;

    /// Poll for a single input event.
    ///
    /// Returns None if no input is available (non-blocking).
    fn poll_input(&mut self) -> Option<RuntimeEvent>;
}
