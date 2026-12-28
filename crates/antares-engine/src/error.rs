//! Engine-level error types.

use antares_domain::DomainError;
use antares_geom::GeomError;
use thiserror::Error;

/// Errors returned by command execution, history navigation, or session management.
#[derive(Debug, Error)]
pub enum EngineError {
    /// Domain invariant violation.
    #[error("domain error: {0}")]
    Domain(#[from] DomainError),

    /// Geometry kernel error.
    #[error("geometry error: {0}")]
    Geometry(#[from] GeomError),

    /// Command cannot be applied in the current scene state.
    #[error("command rejected: {0}")]
    CommandRejected(String),

    /// Nothing available to undo or redo.
    #[error("cannot {0}: history boundary reached")]
    HistoryBoundary(&'static str),

    /// Requested timeline index is out of bounds.
    #[error("history step index {index} out of bounds (len: {len})")]
    InvalidHistoryIndex {
        /// Requested step index.
        index: usize,
        /// Current number of recorded entries.
        len: usize,
    },

    /// Attempted to pop/commit/cancel the root main assembly session.
    #[error("cannot pop or cancel the root session")]
    CannotPopRootSession,
}
