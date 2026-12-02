// Strata Platform — ModelOutlet Execution Boundary Layer
//
// The single gateway for all model execution in the Strata Platform.
// ALL model execution MUST route through ModelOutlet. No provider,
// UI, or service layer may call a model provider directly.
//
// ## Modules
// - `types`      — ModelRequest (input), CanonicalModelResponse (output), metadata
// - `registry`   — ProviderRegistry + ModelProvider trait
// - `router`     — ModelRouter for deterministic provider selection
// - `normalize`  — Normalization of provider output to canonical format
// - `outlet`     — ModelOutlet orchestration (single entry point)
//
// ## Architecture
// ```text
// ModelRequest
//      │
//      ▼
// ModelOutlet::execute(request)
//      │
//      ├── 1. ModelRouter::route(request, registry) → provider_id
//      ├── 2. ProviderRegistry::get(provider_id) → ModelProvider
//      ├── 3. ModelProvider::execute(request) → raw output
//      ├── 4. normalize::to_canonical(raw, provider_id, metadata, request) →
//      │      CanonicalModelResponse
//      │
//      ▼
// CanonicalModelResponse (ONLY output type)
// ```

pub mod normalize;
pub mod outlet;
pub mod registry;
pub mod router;
pub mod types;

pub use normalize::normalize_to_canonical;
pub use outlet::ModelOutlet;
pub use registry::{ModelProvider, ProviderRegistry};
pub use router::{ModelRouter, ProviderSelector};
pub use types::{
    CanonicalModelResponse, CapabilityRequirement, ExecutionContext, ModelMetadata,
    ModelOutletError, ModelRequest, ModelStructuredOutput, SessionMetadata,
};
