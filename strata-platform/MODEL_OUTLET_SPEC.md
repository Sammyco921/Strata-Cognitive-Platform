# ModelOutlet — Model Execution Gateway Specification

## Status: FROZEN (v0.16)

## Purpose

ModelOutlet is the **single, mandatory gateway** for all model execution
in the Strata Platform. It decouples intent interpretation (ModelEngine)
from provider-specific execution. No provider may be called outside
ModelOutlet.

## Architecture

```
┌─────────────┐
│ ModelRequest │  ← Input: intent + snapshots + metadata
└──────┬──────┘
       │
       ▼
┌──────────────────────────────────────────────────────┐
│                   ModelOutlet                          │
│                                                        │
│  1. ModelRouter::route(request, &ProviderManager)      │
│       → checks preferred/capability/priority/default   │
│                                                        │
│  2. ProviderRegistry::get(provider_id)                 │
│       → retrieves the provider implementation          │
│                                                        │
│  3. ModelProvider::execute(request)                    │
│       → executes with the provider                     │
│                                                        │
│  4. normalize::to_canonical(output, meta)              │
│       → normalizes to canonical format                 │
│                                                        │
│  ProviderManager wraps ProviderRegistry with:          │
│    - ProviderCapabilities (BTreeMap)                   │
│    - ProviderHealth (BTreeMap)                         │
│    - Priority ordering (BTreeMap)                      │
│                                                        │
└──────────────────────┬────────────────────────────────┘
                       │
                       ▼
┌──────────────────┐
│ Canonical        │  ← Output: frozen, normalized, provider-agnostic
│ ModelResponse    │
└──────────────────┘
```

## ProviderManager

ProviderManager is the config-driven registrar that wraps ProviderRegistry.
It is initialized from a ProviderConfigStore and exposes:
- `initialize_from_config(&ProviderConfigStore)` — batch registration
- `register_with_metadata(provider, caps, health, priority)` — manual registration
- `get_capabilities(id)` / `get_health(id)` / `get_priority(id)` — per-provider lookup
- `list_enabled_sorted()` — priority-ordered enabled providers
- `meets_capability(id, &CapabilityRequirement)` — capability matching
- `get_summaries()` / `get_summary(id)` — detailed inspection

ProviderManager implements `ProviderSelector` for use by ModelRouter.

## ProviderSelector Trait

```rust
pub trait ProviderSelector {
    fn is_registered(&self, id: &str) -> bool;
    fn is_enabled(&self, id: &str) -> bool;
    fn get_priority(&self, id: &str) -> u32;
    fn meets_capability(&self, id: &str, requirement: &CapabilityRequirement) -> bool;
    fn list_enabled_sorted(&self) -> Vec<String>;
}
```

ProviderManager implements this trait so the router can query provider
state without depending on the providers module directly.

## Routing Rules (Deterministic, priority order)

1. **Preferred provider** — If `session_metadata.preferred_provider` is set
   and the provider is registered AND enabled, use it.
2. **Capability match** — If `execution_context.capability_requirement` is set,
   select the highest-priority enabled provider that meets the requirement.
   If no provider meets the requirement, return None (no fallthrough).
3. **Enabled filtering** — All subsequent rules only consider enabled providers.
4. **Priority ordering** — Lower priority number = higher priority.
   Ties broken by provider_id (alphabetical).
5a. **Fallback** — If `intent.confidence < 0.5`, use the fallback provider.
5b. **Query-type route** — If a provider is registered for the specific
    `QueryType`, use it.
5c. **Default** — Use the system default provider.
5d. **First enabled** — If no other rule matched, return the first
    enabled provider by priority.

## Input: ModelRequest

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `intent` | `ModelIntent` | Yes | Parsed user intent from ModelEngine |
| `snapshots` | `Vec<ReferencedSnapshot>` | Yes | Snapshots to include in response |
| `session_metadata` | `Option<SessionMetadata>` | No | Session context for routing |
| `execution_context` | `Option<ExecutionContext>` | No | Provider-specific execution params (includes `capability_requirement`) |

## ExecutionContext (updated)

| Field | Type | Description |
|-------|------|-------------|
| `retry_count` | `u32` | Number of retry attempts |
| `max_tokens` | `Option<u32>` | Max tokens for response generation |
| `temperature` | `Option<f64>` | Temperature for response generation |
| `capability_requirement` | `Option<CapabilityRequirement>` | Minimum provider capabilities required |

## CapabilityRequirement

| Field | Type | Description |
|-------|------|-------------|
| `requires_tool_calling` | `bool` | Provider must support tool calling |
| `requires_structured_output` | `bool` | Provider must support structured output |
| `requires_vision` | `bool` | Provider must support vision/image input |
| `min_context_window` | `u64` | Minimum context window size (tokens) |

When a capability requirement is specified and no provider meets it,
the router returns None — it does NOT fall through to remaining rules.

## Output: CanonicalModelResponse

| Field | Type | Description |
|-------|------|-------------|
| `response_text` | `String` | Natural language or structured response text |
| `confidence` | `f64` | Confidence score (0.0–1.0) |
| `referenced_snapshots` | `Vec<ReferencedSnapshot>` | Snapshots included in response |
| `provider_id` | `String` | ID of the provider that generated the response |
| `model_metadata` | `ModelMetadata` | Provider version and optional latency |
| `structured` | `Option<StructuredOutput>` | Optional structured output variant |

## Provider Interface

```rust
pub trait ModelProvider: Debug + Send + Sync {
    fn provider_id(&self) -> &str;
    fn execute(&self, request: &ModelRequest)
        -> Result<CanonicalModelResponse, ModelOutletError>;
    fn metadata(&self) -> ModelMetadata;
}
```

### Provider Contract
- Providers MUST be deterministic for identical inputs
- Providers MUST NOT mutate any shared state
- The `provider_id` MUST be unique and stable across calls
- Providers MUST NOT import or call PlatformApi, CommandApi, Runtime, or Kernel
- Providers must be `Send + Sync` for use in multi-threaded service context

## ProviderCapabilities

Declared static capabilities of a model provider, used for routing decisions.

| Field | Type | Description |
|-------|------|-------------|
| `tool_calling` | `bool` | Supports function/tool calling |
| `streaming` | `bool` | Supports streaming responses |
| `structured_output` | `bool` | Supports structured JSON output |
| `vision` | `bool` | Supports vision/image input |
| `max_context_window` | `u64` | Maximum context window in tokens |

Builtin capability profiles: `basic()`, `advanced()`, `ollama()`, `openai_gpt4()`, `claude_sonnet()`.

## ProviderHealth

Observational health status — purely informational, never influences
routing or determinism.

| Field | Type | Description |
|-------|------|-------------|
| `reachable` | `bool` | Whether the provider endpoint is reachable |
| `enabled` | `bool` | Whether the provider is enabled for routing |
| `last_successful_check` | `Option<String>` | Timestamp of last successful health check |
| `latency_ms` | `Option<u64>` | Last measured latency |

## Priority

Providers are assigned a priority number (lower = higher priority).
Priority comes from `ProviderConfig.priority` (defaults to 0).
Ties are broken alphabetically by provider_id.

## ProviderSummary

| Field | Type | Description |
|-------|------|-------------|
| `provider_id` | `String` | Unique provider identifier |
| `enabled` | `bool` | Whether the provider is enabled |
| `model_name` | `String` | Model name from config |
| `endpoint` | `String` | API endpoint from config |
| `capabilities` | `ProviderCapabilities` | Declared capabilities |
| `health` | `ProviderHealth` | Observational health status |

## ProviderConfigStore → ProviderManager Flow

```
ProviderConfigStore (config source)
        │
        ▼
ProviderManager::initialize_from_config(&store)
        │
        ├── ProviderCapabilities (defaults by provider type)
        ├── ProviderHealth (unknown, enabled from config)
        ├── Priority (from config, defaults to 0)
        └── ProviderRegistry (Box<dyn ModelProvider>)
```

Unknown vendor types in the config store are silently skipped.

## Normalization

All provider outputs must pass through `normalize_to_canonical()`.
Consumers MUST NOT access raw provider output.

## Error Handling

Errors are always normalized to `CanonicalModelResponse` with:
- `confidence = 0.0`
- `response_text` describing the error
- `provider_id` set to the failing provider or `"system"`

ModelOutlet NEVER panics. All errors are returned as canonical responses.

## Boundary Enforcement

- ModelEngine MUST NOT import or call any provider type
- UI / Service layers MUST NOT bypass ModelOutlet for execution
- CommandApi MUST NOT call providers directly
- Consumer code MUST NOT access raw provider output
- Providers MUST NOT import or use PlatformApi, CommandApi, Runtime, or Kernel
