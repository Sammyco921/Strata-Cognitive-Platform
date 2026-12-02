# ModelOutlet Specification v0.16.5

## Status: FROZEN

### 1. Purpose

ModelOutlet provides a deterministic abstraction for model provider selection
and routing. It is the sole entry point for LLM inference requests within the
Strata platform.

### 2. Component Architecture

```
ProviderConfigStore → ProviderManager → ModelRouter → ModelOutlet
                        ↑                        ↑
                   ProviderSummary          CapabilityProfile
```

### 3. ProviderManager

`ProviderManager` is the central registry for all model providers.

**Fields:**
- `providers: BTreeMap<String, ProviderSummary>` — id-indexed provider registry
- `priorities: BTreeMap<String, u32>` — priority values for deterministic ordering

**Key Operations:**
- `register(summary, priority)` — add a provider with its priority
- `get(id)` — retrieve a provider summary
- `get_priority(id)` — retrieve a provider's priority
- `set_priority(id, priority)` — update priority dynamically
- `set_enabled(id, enabled)` — enable/disable a provider
- `is_enabled(id)` — check if provider is enabled
- `meets_capability(id, tier)` — check if provider meets a capability tier
- `list_enabled_sorted()` — return all enabled providers sorted by (priority desc, id asc)
- `list_enabled_for_tier(tier)` — return enabled providers meeting tier, sorted
- `list_enabled_at_tier(tier)` — return enabled providers at exact tier, sorted
- `set_health(id, health)` — set health (observational only, does not affect routing)

### 4. CapabilityTier

Three deterministic compute tiers:

| Tier | Purpose |
|------|---------|
| Light | Fast inference, routing, simple synthesis, fallback decisions |
| Medium | Default reasoning, tool selection, structured responses |
| Heavy | Complex reasoning, planning, recovery, ambiguity resolution |

Tier ordering: `Light < Medium < Heavy`

**Operations:**
- `escalate()` — Light→Medium, Medium→Heavy, Heavy→Heavy
- `deescalate()` — Light→Light, Medium→Light, Heavy→Medium

### 5. CapabilityProfile

Describes the compute requirements for a request:

- `tier: CapabilityTier` — desired tier
- `latency_budget_ms: u64` — maximum acceptable latency
- `reasoning_depth: u8` — required reasoning depth (1–10)
- `tool_support: bool` — whether tool calling is required
- `context_window_class: Small | Medium | Large` — context window requirement
- `escalation_allowed: bool` — whether to fall back to lower tiers

Factory functions: `light()`, `medium()`, `heavy()`

### 6. ProviderCapabilities

Describes what a provider can do:

- `supported_tier: CapabilityTier` — the provider's tier classification
- `max_context_window: u64` — maximum context window size
- `reasoning_strength_score: u8` — deterministic reasoning strength (0–10)
- `tool_call_support: bool` — whether the provider supports tool calling

Factory functions: `light()`, `medium()`, `heavy()`

### 7. ModelRouter — Tier-Aware Routing

**Input:**
- `ModelRequest` (query + optional `CapabilityProfile`)
- `ProviderManager` (for provider lookup)

**Deterministic Routing Rules (in order):**

1. If the request has a `CapabilityProfile`, use it to determine the required tier
2. Apply profile-based tier resolution:
   - Latency budget < 200ms → prefer Light tier
   - Reasoning depth >= 7 → escalate one tier
   - Tool support required → minimum Medium tier (hard constraint, applied last)
3. Select providers by exact tier match first
4. If no exact match, try higher tiers (upward fallback)
5. If `escalation_allowed` and still no match, try lower tiers (downward fallback)
6. Within each tier selection: enabled only, priority descending, id ascending tiebreak
7. If no profile: use default priority ordering across all enabled providers

**Output:**
- `provider_id: String` — the selected provider
- `selected_tier: Option<CapabilityTier>` — the resolved tier (for traceability)
- `routing_reason: Option<String>` — human-readable routing explanation

### 8. ModelOutlet

`ModelOutlet` is the public API for model inference.

```rust
impl ModelOutlet {
    pub fn new(provider_manager: Arc<ProviderManager>, router: Box<dyn ProviderSelector>) -> Self;
    pub fn route(&self, request: ModelRequest) -> Result<CanonicalModelResponse, OutletError>;
}
```

`route()` does NOT interpret capability profiles — it delegates to the router
and returns whatever the router selects. The outlet is a pass-through.

### 9. OutletError

```rust
pub enum OutletError {
    NoProviderAvailable(String),
    RouterFailed(String),
}
```

### 10. CanonicalModelResponse

```rust
pub struct CanonicalModelResponse {
    pub content: String,
    pub provider_id: String,
    pub metadata: ResponseMetadata,
}

pub struct ResponseMetadata {
    pub provider_id: String,
    pub latency_ms: u64,
    pub selected_tier: Option<CapabilityTier>,
    pub routing_reason: Option<String>,
}
```

### 11. ProviderSelector Trait

```rust
pub trait ProviderSelector: Debug + Send + Sync {
    fn select(&self, request: &ModelRequest) -> Option<String>;
}
```

`ModelRouter` is the canonical implementation. Custom implementations are
permitted but MUST be deterministic.

### 12. ProviderConfigStore

Reads provider configurations and applies them to a `ProviderManager`.

```rust
pub struct ProviderConfig {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    pub priority: u32,
    pub capabilities: ProviderCapabilities,
}
```

### 13. Constraints

- ❌ Providers MUST NOT import PlatformApi, CommandApi, Runtime, or Kernel
- ❌ Health status MUST NOT influence routing
- ❌ No LLM logic, heuristic randomness, dynamic learning, or network-based discovery
- ❌ No breaking changes to ModelOutlet, CanonicalModelResponse core fields
- ✅ Routing is fully deterministic: identical inputs → identical outputs
- ✅ Providers at different tiers are interchangeable via fallback chain

### 14. Determinism Guarantees

- 100-run consistency tests for each tier
- Identical request → identical provider selection
- Identical capability profile → identical tier selection
- Escalation logic deterministic under all confidence thresholds
- Priority + BTreeMap id tiebreaking ensures stable ordering
