# Design Spec: edifact-generator

**Date:** 2026-04-17
**Status:** Approved
**Repo:** `Hochfrequenz/edifact-generator`

---

## Overview

`edifact-generator` is a Rust crate that enables callers — including a future web frontend — to generate valid EDIFACT messages for the German energy market. It builds on top of `edifact-mapper` (from `Hochfrequenz/edifact_mapper`) and adds no transformation logic of its own. Its sole responsibilities are:

1. Exposing the field requirements for a given format version / variant / PID as `PidRequirements`
2. Accepting a caller-constructed `MessageTree` (a concrete, populated value tree) and producing an EDIFACT string by delegating to `edifact-mapper`

---

## Goals

- Thin wrapper — no EDIFACT logic lives here; all serialisation is delegated to `edifact-mapper`
- Fully serialisable public API — all types `Serialize + Deserialize`, suitable for JSON over HTTP
- Support for "generate randomly" markers at leaf values — generators are **not** implemented yet; passing a `Random` field returns an error
- Generic across all format versions, variants, and PIDs supported by `edifact-mapper`
- Structured for a future frontend that renders a dynamic form from `PidRequirements` and submits a `MessageTree`

## Non-Goals

- No random value generators in this iteration
- No CLI or HTTP server in this iteration (single library crate)
- No validation beyond "no Random values present" — full AHB validation is `edifact-mapper`'s responsibility
- No support for multi-message interchanges in the first iteration (one message per `generate()` call)

---

## Dependency Strategy

`edifact-mapper` is added as a **regular Git crate dependency** in `Cargo.toml`:

```toml
[dependencies]
edifact-mapper = { git = "https://github.com/Hochfrequenz/edifact_mapper" }
mig-bo4e = { git = "https://github.com/Hochfrequenz/edifact_mapper" }
```

No submodule, no path dependency. The compiled crate provides `PidRequirements`, `EntityRequirement`, `FieldRequirement`, `EntityScope`, `CodeValue`, `Mapper`, `DataDir`, and `to_edifact_struct()` — everything needed. YAML/TOML mapping files are compiled into the binary via `edifact-mapper`'s data bundle mechanism; `edifact-generator` never reads them directly.

`mig-bo4e` is added separately to access `PidRequirements` and related types directly for re-export.

---

## Crate Structure

Single crate at workspace root:

```
edifact-generator/
├── Cargo.toml
├── README.MD
└── src/
    ├── lib.rs          ← public API, re-exports
    ├── types.rs        ← FieldValue, EntityInstance, MessageTree
    ├── generator.rs    ← Generator struct, get_requirements(), generate()
    ├── reconstruct.rs  ← MessageTree → DynamicInterchange reconstruction
    └── error.rs        ← GeneratorError
```

A Cargo workspace can be introduced later if a CLI or server crate is added.

---

## Public Types

### `FieldValue`

The value a single field in the message tree can hold:

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "value")]
pub enum FieldValue {
    /// Field intentionally left blank (valid for optional fields).
    Empty,
    /// A concrete, caller-supplied value.
    Fixed(serde_json::Value),
    /// Placeholder: this field should be randomly generated.
    /// Passing a `MessageTree` containing `Random` to `generate()` returns
    /// `GeneratorError::RandomNotImplemented`.
    Random,
}
```

### `EntityInstance`

One concrete occurrence of an entity (e.g. one `Marktlokation`, one `Marktteilnehmer`). Carries all routing metadata needed by `generate()` to place its field values in the correct position of the `DynamicInterchange` JSON tree without any additional lookups.

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntityInstance {
    /// camelCase entity key, e.g. `"marktlokation"`, `"marktteilnehmer"`.
    pub entity: String,

    /// Whether this instance belongs to message-level or transaction-level stammdaten.
    pub scope: EntityScope,

    /// Which transaction this instance belongs to.
    /// Must be `0` for `scope = Message`. For `scope = Transaction`, identifies
    /// the transaction index within the interchange (0-based).
    pub transaction_index: usize,

    /// Field values for this instance, keyed by camelCase BO4E field name
    /// (e.g. `"marktlokationsId"`, `"marktrolle"`).
    /// Keys correspond to `FieldRequirement.bo4e_name` in `PidRequirements`.
    pub fields: HashMap<String, FieldValue>,
}
```

**Notes on missing information during implementation:** If `generate()` requires additional routing metadata (e.g. `map_key` for BTreeMap-keyed entities such as `marktteilnehmer[MS]`, or `is_companion` to route companion fields separately), those fields must be added to `EntityInstance`. They can be derived from `PidRequirements` at `MessageTree` construction time by the caller/frontend, which already has `PidRequirements` in scope.

### `MessageTree`

The complete concrete message: a flat list of all entity instances across all scopes and transactions.

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MessageTree {
    pub instances: Vec<EntityInstance>,
}
```

`generate()` groups instances by `(scope, transaction_index)` and entity name to reconstruct the `DynamicInterchange` stammdaten JSON.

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
    /// Callers (e.g. a frontend) use this as the schema to construct a `MessageTree`.
    pub fn get_requirements(
        &self,
        fv: &str,
        variant: &str,
        pid: &str,
    ) -> Result<PidRequirements, GeneratorError>;

    /// Generate an EDIFACT string from a populated `MessageTree`.
    ///
    /// Returns `GeneratorError::RandomNotImplemented` if any field in `tree`
    /// contains `FieldValue::Random`.
    ///
    /// All EDIFACT serialisation is delegated to `edifact-mapper`.
    pub fn generate(
        &self,
        fv: &str,
        variant: &str,
        pid: &str,
        tree: MessageTree,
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
pub use edifact_mapper::DataDir;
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

### Step 1 — Guard: no `Random` values

Scan all `EntityInstance::fields` values. If any is `FieldValue::Random`, return:

```rust
Err(GeneratorError::RandomNotImplemented {
    entity: instance.entity.clone(),
    field: field_name.clone(),
})
```

### Step 2 — Reconstruct `DynamicInterchange` JSON

Group `MessageTree::instances` by `scope`:

- `EntityScope::Message` → contribute to `message_stammdaten: serde_json::Value`
- `EntityScope::Transaction` grouped further by `transaction_index` → contribute to `tx_stammdaten: Vec<serde_json::Value>`

Within each group, for each `EntityInstance`:

1. Build a `serde_json::Map` of `{ field_name: value }` from `fields`, skipping `FieldValue::Empty` entries.
2. Insert into the stammdaten object under the entity key:
   - **Non-array entity** (`PidRequirements` says `is_array = false`): insert directly as an object — `stammdaten["prozessdaten"] = { ... }`
   - **Map-keyed entity** (`map_key` present, e.g. `marktteilnehmer[MS]`): insert under the map key — `stammdaten["marktteilnehmer"]["MS"] = { ... }`
   - **Plain array entity** (`is_array = true`, no `map_key`): append to an array — `stammdaten["marktlokation"] = [{ ... }, { ... }]`

Entity cardinality (`is_array`, `map_key`) is looked up from `PidRequirements` at this step. If it turns out the caller also needs to carry these on `EntityInstance` to avoid the lookup, they are added as fields per the "missing information" policy stated in the `EntityInstance` definition above.

### Step 3 — Build `DynamicInterchange`

```rust
let interchange = DynamicInterchange {
    interchangedaten: Interchangedaten::default(),
    nachrichten: vec![Nachricht {
        nachrichtendaten: Nachrichtendaten {
            unh_referenz: "00001".to_string(),
            nachrichten_typ: variant_to_message_type(variant), // e.g. "UTILMD"
        },
        stammdaten: message_stammdaten,
        transaktionen: tx_stammdaten,
    }],
};
```

Envelope fields (`UNB` sender/receiver) are left as defaults. A future iteration can expose them as special `EntityInstance` entries (entity `"interchangedaten"`, scope `Message`).

### Step 4 — Delegate

```rust
self.mapper.to_edifact_struct(&interchange, fv, variant, pid)
    .map_err(GeneratorError::from)
```

---

## Error Type

```rust
#[derive(Debug, thiserror::Error)]
pub enum GeneratorError {
    #[error("random value generators are not yet implemented (entity: {entity}, field: {field})")]
    RandomNotImplemented { entity: String, field: String },

    #[error("mapper error: {0}")]
    Mapper(#[from] edifact_mapper::MapperError),
}
```

---

## Required Change to `edifact-mapper`

One additive change to `Hochfrequenz/edifact_mapper`:

- Add `pub fn pid_requirements(&self, fv, variant, pid) -> Result<PidRequirements, MapperError>` to `Mapper` in `crates/edifact-mapper/src/mapper.rs`

This should be contributed back to `edifact_mapper` as a PR alongside or before the `edifact-generator` implementation.

---

## Testing

| Test | Description |
|------|-------------|
| `test_get_requirements_returns_entities` | `get_requirements("FV2504", "UTILMD_Strom", "55001")` returns non-empty `PidRequirements` with known entities |
| `test_generate_random_field_returns_error` | A `MessageTree` with one `Random` field returns `RandomNotImplemented` |
| `test_generate_empty_tree_returns_error` | Passing an empty `MessageTree` for a PID with required fields surfaces a mapper-level error |
| `test_pid_requirements_is_serializable` | `serde_json::to_value(&requirements)` round-trips without loss |
| `test_message_tree_is_serializable` | `serde_json::to_value(&tree)` round-trips without loss |
| `test_generate_produces_valid_edifact` | Fill all required fields for PID 55001 with `Fixed` values → `generate()` returns a string parseable by `edifact_parser` |

---

## Open Questions

1. **`edifact-mapper` version pinning** — pin to a specific commit SHA or a published crates.io version? Recommend SHA until a tagged release is available.
2. **Envelope fields** — sender/receiver in `Interchangedaten` are left as defaults for now. Should these be exposed as a top-level parameter on `generate()` (simple struct) or as special `EntityInstance` entries (more uniform)? Deferred to next iteration.
3. **Multi-message interchanges** — currently one message per `generate()` call. If needed, `MessageTree` can be extended with a `message_index` on `EntityInstance` without breaking changes.
