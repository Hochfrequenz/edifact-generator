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
