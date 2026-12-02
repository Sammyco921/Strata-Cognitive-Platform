# Strata Platform — System Contracts

## Status: FROZEN (v0.13)

This document defines all frozen system contracts for the Strata Platform.
No contract listed here may be modified without a documented, tested,
version-bump strategy across all affected components.

---

## 1. ExternalApi — Read Boundary

**File**: `src/platform/external_api/mod.rs`
**Version**: `API_VERSION = 1`

### Frozen Methods
| Method | Returns | Frozen Since |
|--------|---------|-------------|
| `get_system_snapshot()` | `SystemSnapshot` | v0.6 |
| `get_session_snapshot(id)` | `Option<SessionSnapshot>` | v0.6 |
| `get_execution_snapshot(id)` | `Option<ExecutionSnapshot>` | v0.6 |
| `get_trace_snapshot(id)` | `Option<TraceSnapshot>` | v0.6 |
| `list_sessions()` | `Vec<SessionSnapshot>` | v0.6 |
| `list_traces(session_id)` | `Vec<TraceSnapshot>` | v0.6 |
| `api_version()` | `u64` | v0.6 |

### Contract
- All methods return ONLY snapshot types — no kernel types, no formatted strings, no derived values
- All methods are deterministic: identical platform state → identical output
- ExternalApi is a READ-ONLY window — it does NOT mutate system state
- ExternalApi is the ONLY supported integration surface for reads

### Forbidden
- Adding non-snapshot return types
- Adding mutation methods
- Returning kernel types or formatted strings
- Changing the signature of any frozen method

---

## 2. CommandApi — Write Boundary

**File**: `src/platform/command/`
**Version**: `COMMAND_API_VERSION = 1`

### Frozen Types
- `CommandRequest` — exact 3-variant enum (`RunInput`, `CreateSession`, `ResumeSession`)
- `CommandResult` — exact 3-field struct (`success`, `message`, `session_id`)

### Frozen Methods
| Method | Returns | Frozen Since |
|--------|---------|-------------|
| `run(input)` | `()` | v0.10 |
| `create_session(id)` | `()` | v0.10 |
| `resume_session(id)` | `bool` | v0.10 |
| `execute(request)` | `CommandResult` | v0.11 |

### Contract
- Pure execution boundary — no interpretation, reasoning, or formatting
- Delegates directly to PlatformApi methods (no logic duplication)
- ExternalApi remains the only read surface
- CommandApi MUST NOT generate snapshots, format output, or derive state

### Forbidden
- Adding new command variants without version bump
- Reading system state directly (must use `external()`)
- Adding non-trivial logic beyond delegation

---

## 3. ModelEngine — Translation Layer

**File**: `src/platform/model/mod.rs`

### Frozen Methods
| Method | Frozen Since |
|--------|-------------|
| `parse_intent(input, context)` | v0.7 |
| `interpret_system_snapshot(snap)` | v0.7 |
| `interpret_session_snapshot(snap)` | v0.7 |
| `interpret_execution_snapshot(snap)` | v0.7 |
| `interpret_trace_snapshot(snap)` | v0.7 |
| `generate_clarification(intent, context)` | v0.7 |
| `synthesize_response(intent, snapshots)` | v0.7 |

### Contract
- ONLY consumes ExternalApi — never PlatformApi, runtime, or kernel types
- Fully stateless — no persistent memory, no hidden state
- All methods are deterministic: identical inputs → identical outputs
- No execution, planning, or decision logic
- Pure translation: language ↔ structured representation
- MUST NOT import or use provider types from ModelOutlet

### Forbidden
- Direct provider imports or calls
- Stateful behavior that varies between invocations
- Adding execution or decision logic

---

## 4. ModelOutlet — Execution Gateway

**File**: `src/platform/model/outlet/`
**Version**: `OUTLET_VERSION = 1`

### Frozen Types
- `ModelRequest` — exact 4-field struct (`intent`, `snapshots`, `session_metadata`, `execution_context`)
- `CanonicalModelResponse` — exact 6-field struct (`response_text`, `confidence`, `referenced_snapshots`, `provider_id`, `model_metadata`, `structured`)
- `ModelMetadata` — exact 2-field struct (`provider_version`, `latency_ms`)
- `SessionMetadata` — exact 4-field struct (`session_id`, `preferred_provider`, `trace_count`, `command_count`)
- `ExecutionContext` — exact 4-field struct (`retry_count`, `max_tokens`, `temperature`, `capability_requirement`)
- `CapabilityRequirement` — exact 4-field struct (`requires_tool_calling`, `requires_structured_output`, `requires_vision`, `min_context_window`)
- `StructuredOutput` — exact 2-variant enum (`Text`, `ToolCall`)

### Frozen Trait
- `ModelProvider` — exact 3 methods (`provider_id`, `execute`, `metadata`), with `Send + Sync` bounds
- `ProviderSelector` — exact 5 methods (`is_registered`, `is_enabled`, `get_priority`, `meets_capability`, `list_enabled_sorted`)

### Frozen Routing Rules (priority order)
1. Preferred provider (from session metadata) — must be registered AND enabled
2. Capability match — if `capability_requirement` is set, highest-priority enabled match; returns None if no match
3. Enabled filtering — only enabled providers for remaining rules
4. Priority ordering — lower number = higher priority; tiebreak by provider_id
5a. Low-confidence fallback (< 0.5)
5b. Query-type route
5c. Default provider
5d. First enabled by priority

### Contract
- ALL model execution MUST route through ModelOutlet
- No provider, UI, or service layer may call a model provider directly
- Routes deterministically based on ModelRouter rules
- All outputs are normalized to CanonicalModelResponse
- Errors are also normalized to CanonicalModelResponse (never panics)
- ModelRouter takes `&impl ProviderSelector`, not `&ProviderRegistry`

### Forbidden
- Bypassing ModelOutlet for execution
- Adding provider selection logic outside ModelRouter
- Exposing raw provider output to consumers
- Adding non-deterministic routing rules
- Capability requirements falling through to other rules when no match found

---

## 5. ProviderManager — Provider Registry & Inspection

**File**: `src/platform/model/providers/registry.rs`

### Frozen Types
- `ProviderSummary` — exact 6-field struct (`provider_id`, `enabled`, `model_name`, `endpoint`, `capabilities`, `health`)
- `ProviderCapabilities` — exact 5-field struct (`tool_calling`, `streaming`, `structured_output`, `vision`, `max_context_window`)
- `ProviderHealth` — exact 4-field struct (`reachable`, `enabled`, `last_successful_check`, `latency_ms`)
- `ProviderConfig` — exact 5-field struct (`provider_id`, `endpoint`, `model_name`, `enabled`, `priority`)
- `ProviderConfigStore` — exactly wraps `BTreeMap<String, ProviderConfig>`

### Contract
- ProviderManager is the **single** way to register and inspect providers
- Initialization from ProviderConfigStore is deterministic
- Health is purely observational — MUST NOT influence routing or determinism
- Capabilities are declared statically per vendor type (not discovered at runtime)
- Providers are stored in BTreeMap for deterministic iteration order

### Forbidden
- Providers importing or calling PlatformApi, CommandApi, Runtime, or Kernel
- Health influencing routing decisions
- Dynamic capability discovery at runtime
- Non-deterministic registration order

---

## 6. Snapshot Schema

---

## 5. Snapshot Schema

**File**: `src/platform/observability/types.rs`
**Version**: `SCHEMA_VERSION = 1`

### Frozen Snapshot Types
- `SystemSnapshot` (12 fields)
- `SessionSnapshot` (11 fields)
- `TraceSnapshot` (10 fields)
- `ExecutionSnapshot` (8 fields)
- `MemorySummary` (4 fields)
- `GoalSummary` (2 fields)
- `StageSummary` (3 fields)
- `PolicySummary` (4 fields)
- `CoherenceSummary` (2 fields)

### Contract
- All snapshots are pure data — no formatting logic, no UI concerns
- All collections use BTreeMap/BTreeSet for stable ordering
- Schema version is verified on every snapshot generation
- Serialization must be deterministic (identical fields → identical bytes)
- Field ordering must be stable across versions

### Forbidden
- Modifying field names or types without version bump
- Adding non-serializable fields
- Breaking field ordering stability

---

## 7. SnapshotConsistencyValidator

**File**: `src/platform/observability/validator.rs`

### Frozen Methods
| Method | Frozen Since |
|--------|-------------|
| `verify_system_snapshot(snap)` | v0.5 |
| `verify_session_snapshot(snap)` | v0.5 |
| `verify_execution_snapshot(snap)` | v0.5 |
| `verify_trace_snapshot(snap)` | v0.5 |
| `verify_cross_snapshot_consistency(system, session)` | v0.5 |
| `verify_schema_version_frozen(version)` | v0.5 |

### Contract
- Structural integrity verification only — no logic, no formatting
- All methods return `Vec<ValidationIssue>` — empty = valid
- Deterministic: identical snapshots → identical validation results

---

## 8. DeterminismAuditEngine

**File**: `src/platform/audit/determinism.rs`

### Frozen Methods
| Method | Frozen Since |
|--------|-------------|
| `verify(label, fn)` | v0.13 |
| `verify_json(label, fn)` | v0.13 |

### Contract
- Pure verification — never mutates system state
- Deterministic: identical function → identical results
- Failures are returned as `DeterminismResult`, never panicked (caller chooses)

---

## Mutable Components (NOT Frozen)

The following are explicitly NOT frozen and may be modified without version bump:
- Provider implementations (adapters)
- UI rendering details (ratatui layout, colors, key bindings)
- Service layer transport details (port, host, HTTP headers)
- CLI argument parsing
- Test helpers and test infrastructure
- Documentation format and content
