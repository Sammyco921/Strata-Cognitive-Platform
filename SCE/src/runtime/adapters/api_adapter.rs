//! # API Adapter — Phase K (Stub)
//!
//! Placeholder for HTTP API adapter.
//! Currently returns no inputs.

use crate::runtime::adapters::Adapter;
use crate::runtime::RuntimeEvent;

pub struct ApiAdapter;

impl ApiAdapter {
    pub fn new() -> Self {
        ApiAdapter
    }
}

impl Adapter for ApiAdapter {
    fn name(&self) -> &str {
        "api"
    }

    fn poll_input(&mut self) -> Option<RuntimeEvent> {
        // Stub: no API adapter implementation yet.
        None
    }
}
