//! Error types for the geometry kernel.

use thiserror::Error;

/// Errors produced by geometric calculations and validations.
#[derive(Debug, Error, Clone, PartialEq)]
pub enum GeomError {
    /// A contour has fewer segments than required to form a closed shape.
    #[error("contour is empty or unclosed (segments: {0})")]
    UnclosedContour(usize),

    /// A geometric dimension is non-positive or non-finite.
    #[error("invalid non-positive or non-finite dimension: {name} = {value}")]
    InvalidDimension {
        /// Name of the offending dimension.
        name: &'static str,
        /// Invalid numeric value.
        value: f64,
    },

    /// A contour self-intersects or contains degenerate zero-length segments.
    #[error("degenerate or self-intersecting geometry: {0}")]
    DegenerateGeometry(String),

    /// Offset (equidistant) computation failed or collapsed the contour.
    #[error("contour offset failed for delta {delta} mm: {reason}")]
    OffsetFailed {
        /// Requested offset distance in millimeters.
        delta: f64,
        /// Reason for failure.
        reason: String,
    },

    /// Triangulation failed on the provided polygon.
    #[error("triangulation failed: {0}")]
    TriangulationFailed(String),
}
