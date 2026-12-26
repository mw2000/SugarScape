use thiserror::Error;

/// Why the engine refused an input. A refused call leaves the state unchanged.
#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub enum Error {
    /// The configuration is outside the documented limits.
    #[error("invalid configuration: {0}")]
    Config(&'static str),
    /// The bytes are not a canonical snapshot of a reachable state.
    #[error("invalid snapshot: {0}")]
    Snapshot(&'static str),
    /// The step input is outside the model.
    #[error("invalid step: {0}")]
    Step(&'static str),
    /// The world cannot take this change while it runs.
    #[error("invalid intervention: {0}")]
    Intervention(&'static str),
}
