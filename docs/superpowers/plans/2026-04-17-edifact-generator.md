# edifact-generator Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Implement the `edifact-generator` Rust crate — a thin wrapper over `edifact-mapper` that exposes PID field requirements and generates EDIFACT strings from a caller-supplied `DynamicInterchange`, rejecting any `{"__random": true}` sentinel values with an unimplemented error.

**Architecture:** A single library crate with four source files (`lib.rs`, `generator.rs`, `sentinel.rs`, `error.rs`). One small upstream change is needed in `edifact-mapper` (expose `pid_requirements()` + re-export `DynamicInterchange`) committed on a feature branch; `edifact-generator` uses path dependencies during development. All code lives on the `initial` branch of `edifact-generator`.

**Tech Stack:** Rust 1.75+, `thiserror 2`, `serde_json 1`, path deps to local `edifact_mapper` workspace crates (`edifact-mapper`, `mig-bo4e`).

---

## File Map

| File | Action | Responsibility |
|---|---|---|
| `/workspace/.project/edifact_mapper/crates/edifact-mapper/src/mapper.rs` | Modify | Add `pub fn pid_requirements()` method to `Mapper` |
| `/workspace/.project/edifact_mapper/crates/edifact-mapper/src/lib.rs` | Modify | Re-export `DynamicInterchange` |
| `/workspace/.project/edifact-generator/Cargo.toml` | Create | Crate manifest with path deps to edifact_mapper |
| `/workspace/.project/edifact-generator/src/error.rs` | Create | `GeneratorError` enum |
| `/workspace/.project/edifact-generator/src/sentinel.rs` | Create | `find_random()` recursive walker |
| `/workspace/.project/edifact-generator/src/generator.rs` | Create | `Generator` struct, `get_requirements()`, `generate()` |
| `/workspace/.project/edifact-generator/src/lib.rs` | Create | Public API surface, re-exports |

---

## Task 1: Create the `initial` branch and upstream feature branch

**Files:**
- Git operations only — no source changes yet

- [ ] **Step 1: Create `initial` branch in `edifact-generator`**

```bash
cd /workspace/.project/edifact-generator
git checkout -b initial
```

Expected: switched to new branch `initial`

- [ ] **Step 2: Create feature branch in `edifact_mapper`**

```bash
cd /workspace/.project/edifact_mapper
git checkout -b feat/expose-pid-requirements
```

Expected: switched to new branch `feat/expose-pid-requirements`

---

## Task 2: Add `pid_requirements()` to `edifact-mapper` + re-export `DynamicInterchange`

This is the only change made to the upstream `edifact_mapper` repo. It is purely additive.

**Files:**
- Modify: `/workspace/.project/edifact_mapper/crates/edifact-mapper/src/mapper.rs`
- Modify: `/workspace/.project/edifact_mapper/crates/edifact-mapper/src/lib.rs`

- [ ] **Step 1: Write the failing test in `mapper.rs`**

Open `/workspace/.project/edifact_mapper/crates/edifact-mapper/src/mapper.rs`. At the bottom of the `#[cfg(test)]` module (after the existing `data_dir()` helper and tests), add:

```rust
#[test]
fn test_pid_requirements_returns_requirements() {
    let Some(data_dir) = data_dir() else {
        return;
    };
    let mapper =
        Mapper::from_data_dir(DataDir::path(&data_dir).eager(&["FV2504"])).unwrap();

    let req = mapper
        .pid_requirements("FV2504", "UTILMD_Strom", "55001")
        .expect("pid_requirements should succeed");

    assert_eq!(req.pid, "55001");
    assert!(
        !req.entities.is_empty(),
        "55001 should have at least one entity"
    );
    assert!(
        req.entities.iter().any(|e| e.entity == "prozessdaten"),
        "55001 should have a prozessdaten entity"
    );
}
```

- [ ] **Step 2: Run test — verify it fails to compile**

```bash
cd /workspace/.project/edifact_mapper
cargo test -p edifact-mapper test_pid_requirements_returns_requirements 2>&1 | head -20
```

Expected: compile error — `no method named 'pid_requirements' found`

- [ ] **Step 3: Add `pid_requirements()` method to `Mapper`**

In `/workspace/.project/edifact_mapper/crates/edifact-mapper/src/mapper.rs`, find the `validate_pid` method (around line 153). Add the following new method **directly before** `validate_pid`:

```rust
/// Return the [`PidRequirements`] for a specific PID within a format version and variant.
///
/// Requirements describe every entity and field the PID expects, including
/// AHB status, cardinality, valid code values, and message vs transaction scope.
pub fn pid_requirements(
    &self,
    fv: &str,
    variant: &str,
    pid: &str,
) -> Result<mig_bo4e::pid_requirements::PidRequirements, MapperError> {
    self.ensure_bundle_loaded(fv)?;
    let bundles = self.bundles.lock().unwrap();
    let bundle = bundles.get(fv).unwrap();
    let vc = bundle
        .variant(variant)
        .ok_or_else(|| MapperError::VariantNotFound {
            fv: fv.to_string(),
            variant: variant.to_string(),
        })?;
    let pid_key = format!("pid_{pid}");
    vc.pid_requirements
        .get(&pid_key)
        .cloned()
        .ok_or_else(|| MapperError::PidNotFound {
            fv: fv.to_string(),
            variant: variant.to_string(),
            pid: pid.to_string(),
        })
}
```

- [ ] **Step 4: Add `DynamicInterchange` to `edifact-mapper`'s re-exports**

In `/workspace/.project/edifact_mapper/crates/edifact-mapper/src/lib.rs`, find the existing line:

```rust
pub use mig_bo4e::model::{MappedMessage, MappedTransaktion};
```

Replace it with:

```rust
pub use mig_bo4e::model::{DynamicInterchange, MappedMessage, MappedTransaktion};
```

- [ ] **Step 5: Run the test — verify it passes**

```bash
cd /workspace/.project/edifact_mapper
cargo test -p edifact-mapper test_pid_requirements_returns_requirements -- --nocapture
```

Expected: `test test_pid_requirements_returns_requirements ... ok`

- [ ] **Step 6: Lint**

```bash
cd /workspace/.project/edifact_mapper
cargo clippy -p edifact-mapper -- -D warnings
```

Expected: no warnings.

- [ ] **Step 7: Commit on the feature branch**

```bash
cd /workspace/.project/edifact_mapper
git add crates/edifact-mapper/src/mapper.rs crates/edifact-mapper/src/lib.rs
git commit -m "$(cat <<'EOF'
feat(edifact-mapper): expose pid_requirements() on Mapper + re-export DynamicInterchange

Co-Authored-By: Claude Sonnet 4.6 <noreply@anthropic.com>
EOF
)"
```

---

## Task 3: Scaffold `Cargo.toml` for `edifact-generator`

**Files:**
- Create: `/workspace/.project/edifact-generator/Cargo.toml`

- [ ] **Step 1: Create `Cargo.toml`**

Create `/workspace/.project/edifact-generator/Cargo.toml` with the following content:

```toml
[package]
name = "edifact-generator"
version = "0.1.0"
edition = "2021"
rust-version = "1.75"
license = "MIT"
repository = "https://github.com/Hochfrequenz/edifact-generator"
description = "EDIFACT message generator for the German energy market"

[dependencies]
# TODO: replace path deps with pinned git deps once feat/expose-pid-requirements
# is merged into edifact_mapper main:
#   edifact-mapper = { git = "https://github.com/Hochfrequenz/edifact_mapper", rev = "<SHA>" }
#   mig-bo4e       = { git = "https://github.com/Hochfrequenz/edifact_mapper", rev = "<SHA>" }
edifact-mapper = { path = "../edifact_mapper/crates/edifact-mapper" }
mig-bo4e       = { path = "../edifact_mapper/crates/mig-bo4e" }

serde_json = "1"
thiserror  = "2"
```

- [ ] **Step 2: Verify the crate resolves**

```bash
cd /workspace/.project/edifact-generator
cargo check 2>&1 | head -20
```

Expected: error about missing `src/lib.rs` — that is expected at this stage (the manifest is valid, but source files don't exist yet).

---

## Task 4: Implement `error.rs`

**Files:**
- Create: `/workspace/.project/edifact-generator/src/error.rs`

- [ ] **Step 1: Create `src/lib.rs` stub** (required before `error.rs` can be tested)

Create `/workspace/.project/edifact-generator/src/lib.rs` with just:

```rust
pub mod error;
```

- [ ] **Step 2: Create `src/error.rs`**

Create `/workspace/.project/edifact-generator/src/error.rs`:

```rust
/// Errors returned by the `edifact-generator` crate.
#[derive(Debug, thiserror::Error)]
pub enum GeneratorError {
    /// A `{"__random": true}` sentinel was found in the interchange.
    /// Random value generators are not yet implemented.
    #[error("random value generators are not yet implemented (found sentinel at: {path})")]
    RandomNotImplemented { path: String },

    /// An error from the underlying `edifact-mapper` crate.
    #[error("mapper error: {0}")]
    Mapper(#[from] edifact_mapper::MapperError),
}
```

- [ ] **Step 3: Write tests for `GeneratorError`**

Add a `#[cfg(test)]` module at the bottom of `src/error.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_random_not_implemented_display() {
        let err = GeneratorError::RandomNotImplemented {
            path: "nachrichten[0].transaktionen[0].prozessdaten.vorgangId".to_string(),
        };
        let msg = err.to_string();
        assert!(
            msg.contains("not yet implemented"),
            "error message should mention 'not yet implemented', got: {msg}"
        );
        assert!(
            msg.contains("nachrichten[0].transaktionen[0].prozessdaten.vorgangId"),
            "error message should include the path, got: {msg}"
        );
    }

    #[test]
    fn test_mapper_error_wraps_via_from() {
        let mapper_err = edifact_mapper::MapperError::BundleNotFound {
            fv: "FV9999".to_string(),
        };
        let gen_err = GeneratorError::from(mapper_err);
        assert!(
            gen_err.to_string().contains("FV9999"),
            "wrapped error should mention FV9999"
        );
    }
}
```

- [ ] **Step 4: Run tests — verify they pass**

```bash
cd /workspace/.project/edifact-generator
cargo test error 2>&1
```

Expected: `test error::tests::test_random_not_implemented_display ... ok`  
Expected: `test error::tests::test_mapper_error_wraps_via_from ... ok`

- [ ] **Step 5: Commit**

```bash
cd /workspace/.project/edifact-generator
git add src/lib.rs src/error.rs
git commit -m "$(cat <<'EOF'
feat: add GeneratorError with RandomNotImplemented and Mapper variants

Co-Authored-By: Claude Sonnet 4.6 <noreply@anthropic.com>
EOF
)"
```

---

## Task 5: Implement `sentinel.rs`

**Files:**
- Create: `/workspace/.project/edifact-generator/src/sentinel.rs`

- [ ] **Step 1: Add module to `lib.rs`**

Edit `/workspace/.project/edifact-generator/src/lib.rs` to:

```rust
pub mod error;
pub mod sentinel;
```

- [ ] **Step 2: Create `src/sentinel.rs` with tests first**

Create `/workspace/.project/edifact-generator/src/sentinel.rs`:

```rust
/// The JSON object key used to mark a field as "to be randomly generated".
///
/// Any `serde_json::Value::Object` containing `"__random": true` at any position
/// in a `DynamicInterchange` is treated as a random sentinel by `generate()`.
pub const SENTINEL_KEY: &str = "__random";

/// Recursively walk `value` and return the dot-path of the first
/// `{"__random": true}` object found, or `None` if the tree is clean.
///
/// Path format: `"nachrichten[0].transaktionen[0].prozessdaten.vorgangId"`
pub fn find_random(value: &serde_json::Value) -> Option<String> {
    find_random_inner(value, String::new())
}

fn find_random_inner(value: &serde_json::Value, path: String) -> Option<String> {
    match value {
        serde_json::Value::Object(map) => {
            if map.get(SENTINEL_KEY) == Some(&serde_json::Value::Bool(true)) {
                return Some(if path.is_empty() {
                    SENTINEL_KEY.to_string()
                } else {
                    path
                });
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn test_sentinel_found_at_leaf() {
        let v = json!({ "a": { "__random": true } });
        assert_eq!(find_random(&v), Some("a".to_string()));
    }

    #[test]
    fn test_sentinel_found_nested() {
        let v = json!({ "outer": { "inner": { "__random": true } } });
        assert_eq!(find_random(&v), Some("outer.inner".to_string()));
    }

    #[test]
    fn test_sentinel_found_in_array() {
        let v = json!({ "items": [{ "x": 1 }, { "__random": true }] });
        assert_eq!(find_random(&v), Some("items[1]".to_string()));
    }

    #[test]
    fn test_sentinel_found_inside_array_object() {
        let v = json!({ "items": [{ "field": { "__random": true } }] });
        assert_eq!(find_random(&v), Some("items[0].field".to_string()));
    }

    #[test]
    fn test_no_sentinel_clean_tree() {
        let v = json!({ "a": "hello", "b": { "c": 42 } });
        assert_eq!(find_random(&v), None);
    }

    #[test]
    fn test_string_value_does_not_trigger() {
        // A string that looks like the key must never trigger
        let v = json!({ "a": "__random" });
        assert_eq!(find_random(&v), None);
    }

    #[test]
    fn test_random_false_does_not_trigger() {
        // {"__random": false} is not a sentinel
        let v = json!({ "a": { "__random": false } });
        assert_eq!(find_random(&v), None);
    }

    #[test]
    fn test_empty_object_does_not_trigger() {
        let v = json!({});
        assert_eq!(find_random(&v), None);
    }

    #[test]
    fn test_scalar_does_not_trigger() {
        assert_eq!(find_random(&json!(42)), None);
        assert_eq!(find_random(&json!(null)), None);
        assert_eq!(find_random(&json!(true)), None);
    }
}
```

- [ ] **Step 3: Run tests — verify all pass**

```bash
cd /workspace/.project/edifact-generator
cargo test sentinel 2>&1
```

Expected: all 9 `sentinel::tests::*` tests pass.

- [ ] **Step 4: Commit**

```bash
cd /workspace/.project/edifact-generator
git add src/lib.rs src/sentinel.rs
git commit -m "$(cat <<'EOF'
feat: add sentinel module — recursive __random walker

Co-Authored-By: Claude Sonnet 4.6 <noreply@anthropic.com>
EOF
)"
```

---

## Task 6: Implement `generator.rs`

**Files:**
- Create: `/workspace/.project/edifact-generator/src/generator.rs`

- [ ] **Step 1: Add module to `lib.rs`**

Edit `/workspace/.project/edifact-generator/src/lib.rs` to:

```rust
pub mod error;
pub mod generator;
pub mod sentinel;
```

- [ ] **Step 2: Create `src/generator.rs`**

Create `/workspace/.project/edifact-generator/src/generator.rs`:

```rust
use edifact_mapper::{DataDir, DynamicInterchange, Mapper};
use mig_bo4e::pid_requirements::PidRequirements;

use crate::error::GeneratorError;
use crate::sentinel;

/// Thin wrapper over [`edifact_mapper::Mapper`] for EDIFACT message generation.
///
/// Loads precompiled mapping data once at construction time. Exposes
/// [`get_requirements`](Generator::get_requirements) for introspecting what
/// fields a PID needs, and [`generate`](Generator::generate) for producing an
/// EDIFACT string from a populated [`DynamicInterchange`].
pub struct Generator {
    mapper: Mapper,
}

impl Generator {
    /// Construct a `Generator`, loading mapping data from `data_dir`.
    pub fn new(data_dir: DataDir) -> Result<Self, GeneratorError> {
        let mapper = Mapper::from_data_dir(data_dir)?;
        Ok(Self { mapper })
    }

    /// Return the field requirements for `(fv, variant, pid)`.
    ///
    /// The [`PidRequirements`] describes every entity and field the PID expects:
    /// AHB status (required/optional), cardinality (`is_array`), valid code values,
    /// and whether the entity is message-scoped or transaction-scoped.
    ///
    /// Use the returned value as a schema to construct a [`DynamicInterchange`]
    /// and pass it to [`generate`](Generator::generate).
    pub fn get_requirements(
        &self,
        fv: &str,
        variant: &str,
        pid: &str,
    ) -> Result<PidRequirements, GeneratorError> {
        Ok(self.mapper.pid_requirements(fv, variant, pid)?)
    }

    /// Generate an EDIFACT string from a populated [`DynamicInterchange`].
    ///
    /// Returns [`GeneratorError::RandomNotImplemented`] if any field in
    /// `interchange` contains the `{"__random": true}` sentinel object.
    /// All EDIFACT serialisation is delegated to `edifact-mapper`.
    pub fn generate(
        &self,
        fv: &str,
        variant: &str,
        pid: &str,
        interchange: DynamicInterchange,
    ) -> Result<String, GeneratorError> {
        let interchange_value = serde_json::to_value(&interchange)
            .map_err(|e| edifact_mapper::MapperError::Serialization(e.to_string()))?;

        if let Some(path) = sentinel::find_random(&interchange_value) {
            return Err(GeneratorError::RandomNotImplemented { path });
        }

        Ok(self.mapper.to_edifact_struct(&interchange, fv, variant, pid)?)
    }
}
```

- [ ] **Step 3: Write tests — add `#[cfg(test)]` module to `generator.rs`**

Append the following to the bottom of `/workspace/.project/edifact-generator/src/generator.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use edifact_mapper::DataDir;
    use mig_bo4e::model::{Interchange, Interchangedaten, Nachricht, Nachrichtendaten};
    use std::path::Path;

    fn data_dir() -> Option<std::path::PathBuf> {
        // Point at the edifact_mapper cache relative to this crate's manifest dir.
        let cache = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../edifact_mapper/cache/mappings");
        if cache.join("FV2504").exists() {
            return Some(cache);
        }
        eprintln!("Skipping test: no DataBundle files found at {}", cache.display());
        None
    }

    fn make_generator() -> Option<Generator> {
        let dd = data_dir()?;
        Some(Generator::new(DataDir::path(&dd).eager(&["FV2504"])).unwrap())
    }

    #[test]
    fn test_get_requirements_returns_entities() {
        let Some(gen) = make_generator() else { return };

        let req = gen
            .get_requirements("FV2504", "UTILMD_Strom", "55001")
            .expect("should return requirements");

        assert_eq!(req.pid, "55001");
        assert!(
            !req.entities.is_empty(),
            "PID 55001 should have at least one entity"
        );
        assert!(
            req.entities.iter().any(|e| e.entity == "prozessdaten"),
            "PID 55001 should have a 'prozessdaten' entity"
        );
    }

    #[test]
    fn test_pid_requirements_is_serializable() {
        let Some(gen) = make_generator() else { return };

        let req = gen
            .get_requirements("FV2504", "UTILMD_Strom", "55001")
            .unwrap();

        let json = serde_json::to_value(&req).expect("PidRequirements should serialize");
        let back: mig_bo4e::pid_requirements::PidRequirements =
            serde_json::from_value(json).expect("PidRequirements should deserialize");
        assert_eq!(back.pid, req.pid);
        assert_eq!(back.entities.len(), req.entities.len());
    }

    #[test]
    fn test_generate_random_sentinel_returns_error() {
        let Some(gen) = make_generator() else { return };

        let interchange: DynamicInterchange = Interchange {
            interchangedaten: Interchangedaten::default(),
            nachrichten: vec![Nachricht {
                nachrichtendaten: Nachrichtendaten {
                    unh_referenz: "00001".to_string(),
                    nachrichten_typ: "UTILMD".to_string(),
                },
                stammdaten: serde_json::json!({}),
                transaktionen: vec![serde_json::json!({
                    "prozessdaten": {
                        "vorgangId": { "__random": true }
                    }
                })],
            }],
        };

        let result = gen.generate("FV2504", "UTILMD_Strom", "55001", interchange);
        assert!(
            matches!(result, Err(GeneratorError::RandomNotImplemented { .. })),
            "expected RandomNotImplemented, got: {:?}",
            result
        );
        if let Err(GeneratorError::RandomNotImplemented { path }) = result {
            assert!(
                path.contains("vorgangId"),
                "error path should mention vorgangId, got: {path}"
            );
        }
    }

    #[test]
    fn test_generate_produces_valid_edifact() {
        let Some(gen) = make_generator() else { return };

        let interchange: DynamicInterchange = Interchange {
            interchangedaten: Interchangedaten {
                syntax_kennung: Some("UNOC".to_string()),
                absender_code: Some("9900123456789".to_string()),
                empfaenger_code: Some("9900987654321".to_string()),
                datum: Some("260417".to_string()),
                zeit: Some("1200".to_string()),
                interchange_ref: Some("00001".to_string()),
            },
            nachrichten: vec![Nachricht {
                nachrichtendaten: Nachrichtendaten {
                    unh_referenz: "00001".to_string(),
                    nachrichten_typ: "UTILMD".to_string(),
                },
                stammdaten: serde_json::json!({
                    "marktteilnehmer": [{
                        "marktrolle": "MS",
                        "rollencodenummer": "9900123456789",
                        "codepflegeCode": "293"
                    }]
                }),
                transaktionen: vec![serde_json::json!({
                    "prozessdaten": {
                        "pruefidentifikator": "55001",
                        "vorgangId": "ABC123",
                        "transaktionsgrund": "E01"
                    }
                })],
            }],
        };

        let result = gen.generate("FV2504", "UTILMD_Strom", "55001", interchange);
        assert!(result.is_ok(), "generate() failed: {:?}", result.err());

        let edifact = result.unwrap();
        assert!(!edifact.is_empty(), "EDIFACT output should not be empty");
        assert!(edifact.contains("UNB"), "should contain UNB");
        assert!(edifact.contains("UNH"), "should contain UNH");
        assert!(edifact.contains("UNT"), "should contain UNT");
        assert!(edifact.contains("UNZ"), "should contain UNZ");
    }
}
```

- [ ] **Step 4: Run all tests**

```bash
cd /workspace/.project/edifact-generator
cargo test 2>&1
```

Expected: all tests pass (sentinel tests + generator tests). Tests requiring data bundles will skip gracefully with an `eprintln!` message if no cache is present.

- [ ] **Step 5: Lint**

```bash
cd /workspace/.project/edifact-generator
cargo clippy -- -D warnings
```

Expected: no warnings.

- [ ] **Step 6: Commit**

```bash
cd /workspace/.project/edifact-generator
git add src/lib.rs src/generator.rs
git commit -m "$(cat <<'EOF'
feat: add Generator struct with get_requirements() and generate()

Co-Authored-By: Claude Sonnet 4.6 <noreply@anthropic.com>
EOF
)"
```

---

## Task 7: Wire up `lib.rs` with re-exports

**Files:**
- Modify: `/workspace/.project/edifact-generator/src/lib.rs`

- [ ] **Step 1: Replace `lib.rs` with the full public API surface**

Overwrite `/workspace/.project/edifact-generator/src/lib.rs`:

```rust
//! # edifact-generator
//!
//! Generate EDIFACT messages for the German energy market.
//!
//! ## Quick start
//!
//! ```ignore
//! use edifact_generator::{Generator, DataDir, DynamicInterchange};
//! use mig_bo4e::model::{Interchange, Interchangedaten, Nachricht, Nachrichtendaten};
//!
//! let gen = Generator::new(DataDir::auto())?;
//!
//! // 1. Inspect what fields PID 55001 needs
//! let requirements = gen.get_requirements("FV2504", "UTILMD_Strom", "55001")?;
//!
//! // 2. Build a DynamicInterchange from those requirements
//! let interchange: DynamicInterchange = Interchange { /* ... */ };
//!
//! // 3. Generate
//! let edifact = gen.generate("FV2504", "UTILMD_Strom", "55001", interchange)?;
//! ```

mod error;
mod sentinel;
pub mod generator;

pub use error::GeneratorError;
pub use generator::Generator;

// Re-export upstream types so callers need only this crate.
pub use edifact_mapper::DataDir;
pub use edifact_mapper::DynamicInterchange;
pub use mig_bo4e::pid_requirements::{
    ChildGroupInfo, CodeValue, EntityMapKeyInfo, EntityRequirement, EntityScope, FieldRequirement,
    PidRequirements,
};
```

- [ ] **Step 2: Run all tests to confirm nothing broke**

```bash
cd /workspace/.project/edifact-generator
cargo test 2>&1
```

Expected: all tests still pass.

- [ ] **Step 3: Lint**

```bash
cd /workspace/.project/edifact-generator
cargo clippy -- -D warnings
```

Expected: no warnings.

- [ ] **Step 4: Format**

```bash
cd /workspace/.project/edifact-generator
cargo fmt --all
```

- [ ] **Step 5: Commit**

```bash
cd /workspace/.project/edifact-generator
git add src/lib.rs
git commit -m "$(cat <<'EOF'
feat: wire lib.rs — public API surface and re-exports

Co-Authored-By: Claude Sonnet 4.6 <noreply@anthropic.com>
EOF
)"
```

---

## Task 8: Push and open draft PR

- [ ] **Step 1: Push `initial` branch to GitHub**

```bash
cd /workspace/.project/edifact-generator
git push -u origin initial
```

- [ ] **Step 2: Push upstream feature branch**

```bash
cd /workspace/.project/edifact_mapper
git push -u origin feat/expose-pid-requirements
```

- [ ] **Step 3: Open draft PR for `edifact-generator`**

```bash
cd /workspace/.project/edifact-generator
gh pr create \
  --title "feat: initial edifact-generator crate" \
  --draft \
  --body "$(cat <<'EOF'
## Summary

- Adds the `edifact-generator` crate — a thin wrapper over `edifact-mapper`
- `Generator::get_requirements(fv, variant, pid)` exposes `PidRequirements` for a given PID, suitable for driving a frontend form
- `Generator::generate(fv, variant, pid, interchange)` accepts a `DynamicInterchange` and produces an EDIFACT string
- `{"__random": true}` sentinel objects at any leaf position return `GeneratorError::RandomNotImplemented` (random generators deferred to a future iteration)
- `sentinel::find_random()` recursively walks any `serde_json::Value` tree to detect sentinels

## Depends on

Upstream PR in `edifact_mapper` on branch `feat/expose-pid-requirements` (adds `Mapper::pid_requirements()` + re-exports `DynamicInterchange`). Path deps in `Cargo.toml` must be replaced with pinned git deps once that PR merges.

## Test plan

- [ ] `cargo test -p edifact-mapper test_pid_requirements_returns_requirements` passes in edifact_mapper
- [ ] `cargo test` passes in edifact-generator (sentinel unit tests + generator integration tests)
- [ ] `cargo clippy -- -D warnings` clean
- [ ] `cargo fmt --all -- --check` clean

🤖 Generated with [Claude Code](https://claude.com/claude-code)
EOF
)"
```

---

## Self-Review Notes

**Spec coverage:**
- ✅ `Generator::new(DataDir)` — Task 6
- ✅ `get_requirements(fv, variant, pid) -> PidRequirements` — Task 6
- ✅ `generate(fv, variant, pid, DynamicInterchange) -> String` — Task 6
- ✅ `sentinel.rs` recursive walker — Task 5
- ✅ `GeneratorError::RandomNotImplemented` — Task 4
- ✅ `GeneratorError::Mapper(#[from] MapperError)` — Task 4
- ✅ All re-exports from spec — Task 7
- ✅ `pid_requirements()` upstream change on feature branch — Task 2
- ✅ `DynamicInterchange` re-export in upstream — Task 2
- ✅ Path deps during dev, TODO comment for git dep — Task 3
- ✅ `initial` branch + draft PR — Tasks 1 & 8
- ✅ All tests from spec testing table — Tasks 4, 5, 6
- ✅ Conventional commits + `Co-Authored-By` trailer — all commit steps
