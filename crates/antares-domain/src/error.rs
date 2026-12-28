//! Domain-level error types.

use antares_geom::GeomError;
use thiserror::Error;

/// Errors raised when enforcing domain invariants.
#[derive(Debug, Error)]
pub enum DomainError {
    /// Underlying geometric validation failure.
    #[error("geometry error: {0}")]
    Geometry(#[from] GeomError),

    /// Attempted to apply parametric length/width resize to a custom 2D contour panel.
    #[error("cannot apply parametric resize to a panel with a custom 2D contour")]
    CustomContourNotParametric,

    /// Referenced entity was not found in the scene arena.
    #[error("entity not found: {0}")]
    NotFound(String),

    /// Invalid material or thickness specification.
    #[error("invalid material specification: {0}")]
    InvalidMaterial(String),
}
