//! Rendering kernel error types.

use thiserror::Error;

/// Errors raised during GPU resource creation or frame submission.
#[derive(Debug, Error)]
pub enum RenderError {
    /// Failed to compile shader or create render pipeline.
    #[error("wgpu pipeline creation failed: {0}")]
    Pipeline(String),

    /// Surface or texture format mismatch.
    #[error("unsupported render target format")]
    UnsupportedFormat,
}
