//! # Message Adapter — Phase K (Stub)
//!
//! Placeholder for Telegram/Discord/SMS abstraction.
//! Currently returns no inputs.

use crate::runtime::adapters::Adapter;
use crate::runtime::RuntimeEvent;

pub struct MessageAdapter;

impl MessageAdapter {
    pub fn new() -> Self {
        MessageAdapter
    }
}

impl Adapter for MessageAdapter {
    fn name(&self) -> &str {
        "message"
    }

    fn poll_input(&mut self) -> Option<RuntimeEvent> {
        // Stub: no messaging adapter implementation yet.
        None
    }
}
