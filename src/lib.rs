//! EDIFACT message generator for the German energy market.
//!
//! # Quick start
//!
//! ```rust,no_run
//! use edifact_generator::{Generator, DataDir};
//!
//! let generator = Generator::new(DataDir::auto())?;
//! let pids = generator.list_pids()?;
//! let requirements = generator.get_requirements("FV2504", "UTILMD_Strom", "55001")?;
//! # Ok::<(), edifact_generator::GeneratorError>(())
//! ```

pub mod error;
pub mod generator;
mod sentinel;

pub use crate::error::GeneratorError;
pub use crate::generator::{Generator, PidInfo};

// Re-exports from edifact_mapper for consumers that build DynamicInterchange
pub use edifact_mapper::{DataDir, DynamicInterchange, MapperError};

// Re-export PidRequirements types so mako_hive doesn't need a direct mig_bo4e dep
pub use mig_bo4e::pid_requirements::{
    ChildGroupInfo, CodeValue, EntityMapKeyInfo, EntityMapKeyValue, EntityRequirement, EntityScope,
    FieldRequirement, PidRequirements,
};
