//! # Phase M2 — Desktop ↔ Runtime Bridge
//!
//! Wires the GUI to the runtime execution system without bypassing the pipeline.
//!
//! ## Rules
//!
//! - GUI must NEVER bypass runtime pipeline
//! - No direct tool execution from GUI
//! - No kernel, agent, or safety layer references
//! - Bridge is a pure translation layer — does NOT execute tools or generate intents
//!
//! ## Flow
//!
//! ```text
//! GUI Input → RuntimeBridge::send_user_message()
//!   → RuntimeEvent::MessageInput
//!   → StrataDaemon::handle_runtime_event()
//!   → IntentAdapter → ControlLayer → ResultRouter
//!   → RuntimeResponse → ResponseStream → GUI render
//! ```

pub mod debug_trace;
pub mod http_server;
pub mod response_stream;
pub mod runtime_bridge;
pub mod session_bridge;

pub use debug_trace::{init as init_trace, trace};
pub use http_server::serve as serve_http;
pub use response_stream::ResponseStream;
pub use runtime_bridge::RuntimeBridge;
pub use session_bridge::SessionBridge;
