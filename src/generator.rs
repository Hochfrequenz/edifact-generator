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
