//! Isolated `wgpu` 3D/2D rendering kernel for the Antares Furniture CAD system.
//!
//! Consumes only the decoupled [`RenderScene`] Intermediate Representation (IR),
//! converting `f64` world geometry to GPU-packed `f32` buffers at the final upload boundary.
//! Zero dependencies on `antares-domain`, `antares-engine`, or `egui`.

pub mod camera;
pub mod error;
pub mod ir;
pub mod renderer;

pub use camera::{Camera3D, ProjectionMode, ViewPreset};
pub use error::RenderError;
pub use ir::{
    CollisionOverlay, EdgeLine, LineVertex, PickId, RenderMesh, RenderScene, RenderVertex,
    isometry_to_mat4_f32,
};
pub use renderer::AntaresRenderer;
