// Strata Platform — Command API Layer
//
// ## Architecture
// ```text
// Kernel
//  ↓
// Platform
//  ↓
//  ├── ExternalApi (read-only, snapshot queries)
//  └── CommandApi  (write-only, mutations)
//       ↓
// UI / Service Layer / Future Clients
// ```
//
// ## Contract
// - ExternalApi answers questions  (src/platform/external_api/)
// - CommandApi performs actions     (src/platform/command/)
// - Neither contains business logic beyond their assigned responsibility
// - Future consumers must never bypass these interfaces to access PlatformApi directly

pub mod api;
pub mod types;

pub use api::CommandApi;
pub use types::{CommandRequest, CommandResult};
