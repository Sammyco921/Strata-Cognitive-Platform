// Strata Platform — UI Layer
//
// Minimal terminal-based UI for interacting with Strata.
// This is a pure rendering layer — NO system logic, NO state mutation.
//
// Architecture:
//   UiApp (orchestrator)
//     ├── state.rs — UiState (UI-local only)
//     └── components/
//           ├── chat.rs — Chat transcript
//           ├── session_sidebar.rs — Session list
//           ├── trace_inspector.rs — Trace detail view
//           └── snapshot_viewer.rs — Raw snapshot JSON viewer
//
// Contract:
// - All components are pure functions: snapshot → String
// - UiApp holds ONLY UiState + ExternalApi reference
// - All interpretation flows through ModelEngine
// - UI can be deleted without affecting kernel/platform correctness

pub mod app;
pub mod state;
pub mod components;

pub use app::UiApp;
pub use state::{ChatEntry, ChatRole, UiState, ViewMode};
