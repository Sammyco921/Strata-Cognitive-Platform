# Strata Platform — API Versioning Policy

## Status: FROZEN (v0.13)

## Version Constants

| Constant | Value | Module | Purpose |
|----------|-------|--------|---------|
| `SCHEMA_VERSION` | 1 | `observability/types.rs` | Snapshot schema version |
| `API_VERSION` | 1 | `external_api/mod.rs` | ExternalApi contract version |
| `COMMAND_API_VERSION` | 1 | `command/types.rs` | CommandApi contract version |
| `OUTLET_VERSION` | 1 | `model/outlet/types.rs` | ModelOutlet contract version |

## Versioning Rules

### When to bump a version constant

A version MUST be bumped when ANY of the following occur:

1. **Field changes** — Adding, removing, renaming, or changing the type of
   any field in a frozen struct or enum
2. **Method signature changes** — Adding, removing, or changing parameters
   or return types of frozen methods
3. **Behavioral changes** — Changing the deterministic behavior or contract
   of any frozen method
4. **Schema changes** — Any change to serialization format that would break
   deserialization of previously-serialized data

### When NOT to bump

Version MUST NOT be bumped for:

1. **Bug fixes** that preserve existing behavior
2. **Performance improvements** that preserve output
3. **Documentation changes**
4. **Test additions** that do not affect the API contract
5. **Refactoring** that preserves public API surface
6. **Adding optional configuration** that does not change default behavior

## Version Bump Procedure

When a version bump is required:

1. Document the reason in the commit message
2. Update the version constant
3. Update all freeze tests that assert `== OLD_VERSION`
4. Update all consumers that depend on the old version
5. Run full 100-run determinism audit
6. Update this document

## Immutable Schemas

The following schemas are declared immutable for the v1 contract line.
Any change requires a version bump to v2:

- `SystemSnapshot` — all 12 fields
- `SessionSnapshot` — all 11 fields
- `TraceSnapshot` — all 10 fields
- `ExecutionSnapshot` — all 8 fields
- `MemorySummary` — all 4 fields
- `GoalSummary` — both fields
- `CanonicalModelResponse` — all 5 fields
- `ModelRequest` — all 4 fields
- `CommandRequest` — all 3 variants
- `CommandResult` — all 3 fields

## Test Enforcement

Every version constant has a corresponding freeze test:

```
test_schema_version_is_frozen_at_1        → SCHEMA_VERSION
test_api_version_is_1                     → API_VERSION
test_command_api_version_is_frozen_at_1   → COMMAND_API_VERSION
test_outlet_version_is_frozen_at_1        → OUTLET_VERSION
```

These tests MUST pass before any release. If a freeze test fails,
the version bump MUST be intentional, documented, and coordinated
across all affected components.

## Compatibility Guarantee

The Strata Platform guarantees:

- v1.x consumers can read v1.x snapshots
- v1.x snapshots can be deserialized by v1.x consumers
- v1.x ExternalApi calls work identically across all v1.x versions
- v1.x CommandApi calls produce identical results across all v1.x versions

Changes that break these guarantees require a major version bump.
