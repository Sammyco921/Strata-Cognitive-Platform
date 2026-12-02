//! # UI Adapter — Phase K (Stub)
//!
//! Placeholder for a future GUI adapter.
//! Currently returns no inputs.

use crate::runtime::adapters::Adapter;
use crate::runtime::RuntimeEvent;

pub struct UiAdapter;

impl UiAdapter {
    pub fn new() -> Self {
        UiAdapter
    }
}

impl Adapter for UiAdapter {
    fn name(&self) -> &str {
        "ui"
    }

    fn poll_input(&mut self) -> Option<RuntimeEvent> {
        // Stub: no UI adapter implementation yet.
        None
    }
}
