# System Contracts v0.16.5

## Status: FROZEN

---

### Section 1 — Kernel State Boundaries

**(See RELEASE.md for full kernel documentation.)**

The kernel partitions state into three explicit compartments:

1. **event_state (GraphState)** — Fully reconstructible from the event log
2. **config_state (ConfigState)** — Immutable runtime configuration
3. **derived_views (DerivedViews)** — Ephemeral, must not persist
   unless converted to events

**Hard invariant:** All persistent state transitions MUST originate from events.

---

### Section 2 — Event Replay Determinism

- Events are ordered by `(logical_seq, id)`
- Timestamps are informational only and MUST NOT affect replay
- Replay is idempotent: replaying the same events always produces the same state
- Same events in different orders produce the same final state after sorting

---

### Section 3 — ABI Compatibility

**(See `src/abi/` for full ABI documentation.)**

All serializable types embed an ABI version and schema ID. Cross-module
communication is validated against frozen schemas.

---

### Section 4 — ModelOutlet Routing Rules

#### 4.1 Provider Selection

Selection follows a strict deterministic pipeline:

1. **Capability match** (if profile present): Resolve required tier from profile
   using these rules in order:
   - Latency budget < 200ms → prefer Light
   - Reasoning depth >= 7 → escalate one tier
   - Tool support required → minimum Medium (hard constraint, applied last)
2. **Exact tier match**: Select from providers at the resolved tier
3. **Upward fallback**: If no exact match, try higher tiers
4. **Downward fallback**: If escalation_allowed, try Medium → Light
5. **Default (no profile)**: All enabled providers sorted by (priority desc, id asc)

#### 4.2 ProviderSelector Trait

```rust
pub trait ProviderSelector: Debug + Send + Sync {
    fn select(&self, request: &ModelRequest) -> Option<String>;
}
```

`Send + Sync` is required so that `ModelRouter` can be stored behind `Arc`
in shared service state.

#### 4.3 CanonicalModelResponse

```rust
pub struct CanonicalModelResponse {
    pub content: String,
    pub provider_id: String,
    pub metadata: ResponseMetadata,
}
```

`metadata` includes:
- `provider_id: String`
- `latency_ms: u64`
- `selected_tier: Option<CapabilityTier>` — observable routing outcome
- `routing_reason: Option<String>` — deterministic explanation label

#### 4.4 ModelOutlet

- `ModelOutlet::new` accepts `Arc<ProviderManager>` and `Box<dyn ProviderSelector>`
- `route()` delegates to the router — the outlet does NOT interpret profiles
- No LLM logic, heuristic randomness, or dynamic learning

---

### Section 5 — ProviderManager

#### 5.1 Ownership & Lifespan

- `ProviderManager` is the sole owner of provider state
- Stored behind `Arc<ProviderManager>` for shared access
- Mutated during initialization (via `ProviderConfigStore::apply_to`)
- Read-only after initialization for routing (behind `Arc`)

#### 5.2 Priority System

- Priorities are `u32` values, stored in `BTreeMap<String, u32>`
- Higher priority = earlier in selection order
- Tie-breaking: alphabetical by provider `id` (BTreeMap ordering)
- Priority can be updated dynamically via `set_priority()`

#### 5.3 Capability Matching

- `meets_capability(id, tier)` checks `supported_tier >= tier`
- `list_enabled_at_tier(tier)` matches exact tier
- `list_enabled_for_tier(tier)` matches tier and above

#### 5.4 Health

Health is purely observational:

```rust
pub struct ProviderHealth {
    pub status: HealthStatus,  // Ok | Degraded | Down
    pub latency_ms: u64,
    pub last_checked: String,
}
```

- Health MUST NOT affect routing or provider selection
- Health is set via `set_health()` for inspection only

#### 5.5 Isolation

- ProviderManager MUST NOT import PlatformApi, CommandApi, Runtime, or Kernel
- ProviderManager has no dependency on any cognition module
- All provider operations are deterministic, pure functions of their inputs

---

### Section 6 — Capability Tiering

#### 6.1 Tiers

| Tier | Light | Medium | Heavy |
|------|-------|--------|-------|
| Purpose | Fast inference, routing, fallback | Default reasoning, tool selection | Complex reasoning, planning |
| Context Window | 4K (Small) | 16K (Medium) | 64K (Large) |
| Reasoning Strength | 3/10 | 6/10 | 10/10 |
| Tool Support | No | Yes | Yes |

#### 6.2 CapabilityProfile

Profiles are constructed by factory functions or manually:

```rust
pub struct CapabilityProfile {
    pub tier: CapabilityTier,
    pub latency_budget_ms: u64,
    pub reasoning_depth: u8,        // 1–10
    pub tool_support: bool,
    pub context_window_class: ContextWindowClass,  // Small | Medium | Large
    pub escalation_allowed: bool,
}
```

---

### Section 7 — Integration Chain

The fully deterministic provider chain:

```
ProviderConfigStore → ProviderManager → ModelRouter → ModelOutlet
```

1. **ProviderConfigStore** loads/filters configurations
2. **ProviderManager** registers providers with capabilities and priorities
3. **ModelRouter** selects a provider based on the request's CapabilityProfile
4. **ModelOutlet** produces a CanonicalModelResponse via the selected provider

All steps are fully deterministic: identical configuration + identical request
→ identical response across 100+ runs.

---

### Section 8 — Constraints (DO NOT VIOLATE)

- ❌ No LLM logic introduced in routing
- ❌ No heuristic randomness
- ❌ No dynamic learning or scoring models
- ❌ No network-based provider discovery
- ❌ No breaking changes to ModelOutlet public API
- ❌ No breaking changes to CanonicalModelResponse core fields
- ❌ No breaking changes to frozen ABI versions
