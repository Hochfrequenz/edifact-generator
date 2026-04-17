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
