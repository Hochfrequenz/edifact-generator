# Design Spec: edifact-generator

**Date:** 2026-04-17
**Status:** Approved
**Repo:** `Hochfrequenz/edifact-generator`

---

## Overview

`edifact-generator` is a Rust crate that enables callers — including a future web frontend — to generate valid EDIFACT messages for the German energy market. It builds on top of `edifact-mapper` (from `Hochfrequenz/edifact_mapper`) and adds no transformation logic of its own. Its sole responsibilities are:

1. Exposing the field requirements for a given format version / variant / PID as `PidRequirements`
2. Accepting a caller-constructed `DynamicInterchange` (with optional `__random` sentinel objects at leaf positions) and producing an EDIFACT string by delegating to `edifact-mapper`

---

## Goals

- Thin wrapper — no EDIFACT logic lives here; all serialisation is delegated to `edifact-mapper`
- Fully serialisable public API — all types `Serialize + Deserialize`, suitable for JSON over HTTP
- Support for "generate randomly" markers at leaf values via a sentinel object — generators are **not** implemented yet; a `DynamicInterchange` containing a sentinel returns an error
- Generic across all format versions, variants, and PIDs supported by `edifact-mapper`
- Structured for a future frontend that renders a dynamic form from `PidRequirements` and submits a `DynamicInterchange`

## Non-Goals

- No random value generators in this iteration
- No CLI or HTTP server in this iteration (single library crate)
- No validation beyond "no `__random` sentinels present" — full AHB validation is `edifact-mapper`'s responsibility
- No new tree/form types — `DynamicInterchange` from `edifact-mapper` is used directly

---

## Dependency Strategy

`edifact-mapper` is added as a **regular Git crate dependency** in `Cargo.toml`:

```toml
[dependencies]
edifact-mapper = { git = "https://github.com/Hochfrequenz/edifact_mapper" }
mig-bo4e = { git = "https://github.com/Hochfrequenz/edifact_mapper" }
serde_json = "1"
thiserror = "2"
```

No submodule, no path dependency. The compiled crate provides `PidRequirements`, `DynamicInterchange`, `Mapper`, `DataDir`, and `to_edifact_struct()` — everything needed. YAML/TOML mapping files are compiled into the binary via `edifact-mapper`'s data bundle mechanism; `edifact-generator` never reads them directly.

`mig-bo4e` is added separately to access `PidRequirements` and related types for re-export.

---

## Crate Structure

Single crate at workspace root:

```
edifact-generator/
├── Cargo.toml
├── README.MD
└── src/
    ├── lib.rs          ← public API, re-exports
    ├── generator.rs    ← Generator struct, get_requirements(), generate()
    ├── sentinel.rs     ← walk DynamicInterchange for __random sentinel objects
    └── error.rs        ← GeneratorError
```

A Cargo workspace can be introduced later if a CLI or server crate is added.

---

## The `__random` Sentinel

Fields that should eventually be randomly generated are represented by placing the following JSON object at any leaf position inside the `DynamicInterchange`:

```json
{ "__random": true }
```

This is a plain `serde_json::Value::Object` — no special encoding. It is safe to use alongside real field values because legitimate EDIFACT field values are always JSON strings (e.g. `"55001"`, `"DE0001234"`), never objects. There is no logical intersection between a user-entered string and the sentinel object, so accidental triggering is impossible.

`generate()` walks the entire interchange value tree before delegating to `edifact-mapper`. If any sentinel is found, it returns `GeneratorError::RandomNotImplemented` immediately. Once random generators are implemented in a future iteration, the walker will invoke the appropriate generator for each sentinel and substitute the result in-place.

---

## Public API

### `Generator`

```rust
pub struct Generator {
    mapper: edifact_mapper::Mapper,
}

impl Generator {
    /// Construct a Generator, loading mapping data from `data_dir`.
    /// Mirrors `Mapper::from_data_dir()`.
    pub fn new(data_dir: edifact_mapper::DataDir) -> Result<Self, GeneratorError>;

    /// Return the field requirements for a given (fv, variant, pid) triple.
    ///
    /// The returned `PidRequirements` describes every entity and field for the
    /// PID: which are required (AHB status), cardinality (is_array), valid code
    /// values, and whether the entity is message- or transaction-scoped.
    ///
    /// Callers (e.g. a frontend) use this as the schema to construct a
    /// `DynamicInterchange` with the appropriate structure.
    pub fn get_requirements(
        &self,
        fv: &str,
        variant: &str,
        pid: &str,
    ) -> Result<PidRequirements, GeneratorError>;

    /// Generate an EDIFACT string from a populated `DynamicInterchange`.
    ///
    /// Returns `GeneratorError::RandomNotImplemented` if any field in `interchange`
    /// contains the `{"__random": true}` sentinel object.
    ///
    /// All EDIFACT serialisation is delegated to `edifact-mapper`.
    pub fn generate(
        &self,
        fv: &str,
        variant: &str,
        pid: &str,
        interchange: DynamicInterchange,
    ) -> Result<String, GeneratorError>;
}
```

### Re-exports

The following types from `edifact-mapper` / `mig-bo4e` are re-exported so callers do not need a separate dependency:

```rust
pub use mig_bo4e::pid_requirements::{
    PidRequirements, EntityRequirement, FieldRequirement,
    EntityScope, EntityMapKeyInfo, CodeValue, ChildGroupInfo,
};
pub use edifact_mapper::{DataDir, DynamicInterchange};
```

---

## `get_requirements()` Implementation

`Mapper` in `edifact-mapper` does not currently expose `PidRequirements` through a public method. A minimal additive change is required: add

```rust
pub fn pid_requirements(
    &self,
    fv: &str,
    variant: &str,
    pid: &str,
) -> Result<PidRequirements, MapperError>
```

to `edifact-mapper`'s `Mapper`. This reads the precompiled `VariantCache` and returns the already-built `PidRequirements` for the given key. The change is purely additive and does not affect existing consumers.

`get_requirements()` in `edifact-generator` then delegates directly:

```rust
pub fn get_requirements(&self, fv: &str, variant: &str, pid: &str)
    -> Result<PidRequirements, GeneratorError>
{
    Ok(self.mapper.pid_requirements(fv, variant, pid)?)
}
```

---

## `generate()` Implementation

### Step 1 — Walk for `__random` sentinels

Delegate to `sentinel::find_random(interchange.as_value())`. This function recursively walks any `serde_json::Value` and returns `Some((path, value))` for the first encountered sentinel object `{"__random": true}`. If found, return:

```rust
Err(GeneratorError::RandomNotImplemented { path })
```

where `path` is a dot-separated string describing the location in the tree (e.g. `"nachrichten[0].transaktionen[0].prozessdaten.vorgangId"`), useful for debugging.

### Step 2 — Delegate

No reconstruction required. Pass the interchange directly:

```rust
self.mapper.to_edifact_struct(&interchange, fv, variant, pid)
    .map_err(GeneratorError::from)
```

---

## `sentinel` Module

```rust
// src/sentinel.rs

/// Sentinel value that marks a field as "to be randomly generated".
pub const SENTINEL_KEY: &str = "__random";

/// Recursively walk `value`, returning the dot-path of the first
/// `{"__random": true}` object found, or `None` if the tree is clean.
pub fn find_random(value: &serde_json::Value) -> Option<String> {
    find_random_inner(value, String::new())
}

fn find_random_inner(value: &serde_json::Value, path: String) -> Option<String> {
    match value {
        serde_json::Value::Object(map) => {
            if map.get(SENTINEL_KEY) == Some(&serde_json::Value::Bool(true)) {
                return Some(if path.is_empty() { SENTINEL_KEY.to_string() } else { path });
            }
            for (key, child) in map {
                let child_path = if path.is_empty() {
                    key.clone()
                } else {
                    format!("{path}.{key}")
                };
                if let Some(found) = find_random_inner(child, child_path) {
                    return Some(found);
                }
            }
            None
        }
        serde_json::Value::Array(arr) => {
            for (i, child) in arr.iter().enumerate() {
                let child_path = format!("{path}[{i}]");
                if let Some(found) = find_random_inner(child, child_path) {
                    return Some(found);
                }
            }
            None
        }
        _ => None,
    }
}
```

---

## Error Type

```rust
#[derive(Debug, thiserror::Error)]
pub enum GeneratorError {
    /// A `{"__random": true}` sentinel was found at `path` in the interchange.
    /// Random value generators are not yet implemented.
    #[error("random value generators are not yet implemented (found sentinel at: {path})")]
    RandomNotImplemented { path: String },

    #[error("mapper error: {0}")]
    Mapper(#[from] edifact_mapper::MapperError),
}
```

---

## Required Change to `edifact-mapper`

One additive change to `Hochfrequenz/edifact_mapper`:

- Add `pub fn pid_requirements(&self, fv, variant, pid) -> Result<PidRequirements, MapperError>` to `Mapper` in `crates/edifact-mapper/src/mapper.rs`

### Branch & local path dependency workflow

1. Make the change on a **feature branch** in the local `.project/edifact_mapper` repo (e.g. `feat/expose-pid-requirements`).
2. During development and testing of `edifact-generator`, override the Git dependency with a **local path dependency** in `Cargo.toml` so the branch is picked up immediately without publishing:

```toml
[dependencies]
edifact-mapper = { path = "../edifact_mapper/crates/edifact-mapper" }
mig-bo4e       = { path = "../edifact_mapper/crates/mig-bo4e" }
```

3. Once the `edifact_mapper` PR is merged (later, not for this session), replace the path overrides with the pinned Git dependency (SHA or tag) and remove the local override. Write this as TODO comment inside the toml.

The path override must **not** be committed to `main` in `edifact-generator` — it is a local development convenience only.

---

## Testing

| Test                                          | Description                                                                                                                 |
| --------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------- |
| `test_get_requirements_returns_entities`      | `get_requirements("FV2504", "UTILMD_Strom", "55001")` returns non-empty `PidRequirements` with known entities               |
| `test_sentinel_found_in_leaf`                 | `find_random(json!({"a": {"__random": true}}))` returns `Some("a")`                                                         |
| `test_sentinel_found_in_array`                | `find_random` detects a sentinel inside a nested array element                                                              |
| `test_sentinel_not_triggered_by_string`       | `find_random(json!({"a": "__random"}))` returns `None` — string values never trigger                                        |
| `test_generate_random_sentinel_returns_error` | A `DynamicInterchange` with a `{"__random": true}` leaf returns `RandomNotImplemented`                                      |
| `test_pid_requirements_is_serializable`       | `serde_json::to_value(&requirements)` round-trips without loss                                                              |
| `test_generate_produces_valid_edifact`        | A `DynamicInterchange` with all required fields for PID 55001 → `generate()` returns a string parseable by `edifact_parser` |

---

## Open Questions

1. **`edifact-mapper` version pinning** — pin to a specific commit SHA or a published crates.io version? Recommend SHA until a tagged release is available.
2. **Envelope fields** — `Interchangedaten` (UNB sender/receiver) is already part of `DynamicInterchange` and can be populated directly by the caller. No special handling needed.
3. **Multi-message interchanges** — `DynamicInterchange` already supports multiple `nachrichten`. `generate()` passes it through as-is; multi-message support is therefore implicit.
