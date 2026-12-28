//! Decoupled [`RenderScene`] Intermediate Representation (IR) and `f32` GPU vertex packing.

use antares_geom::{Isometry3, Point3, Vec3};
use bytemuck::{Pod, Zeroable};

/// Opaque 64-bit entity handle passed through GPU/ray picking back to the application layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct PickId(pub u64);

/// GPU-packed shaded mesh vertex (`f32` only at the final upload boundary, Section 2.3).
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct RenderVertex {
    /// Position in panel-local millimeters cast to `f32`.
    pub position: [f32; 3],
    /// Outward surface normal.
    pub normal: [f32; 3],
    /// UV coordinates aligned with panel grain direction.
    pub uv: [f32; 2],
}

impl RenderVertex {
    /// Packs an `f64` position, normal, and UV into a GPU `f32` vertex.
    #[must_use]
    #[allow(clippy::cast_possible_truncation)]
    pub fn from_f64(pos: Point3, normal: Vec3, uv: [f64; 2]) -> Self {
        Self {
            position: [pos.x as f32, pos.y as f32, pos.z as f32],
            normal: [normal.x as f32, normal.y as f32, normal.z as f32],
            uv: [uv[0] as f32, uv[1] as f32],
        }
    }
}

/// GPU-packed colored line vertex for floor grid, axes, and crisp CAD contour edges.
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct LineVertex {
    /// World or local 3D position (`f32`).
    pub position: [f32; 3],
    /// RGBA color (`0.0..=1.0`).
    pub color: [f32; 4],
}

impl LineVertex {
    /// Packs an `f64` point and RGBA color into a [`LineVertex`].
    #[must_use]
    #[allow(clippy::cast_possible_truncation)]
    pub fn from_f64(pos: Point3, color: [f32; 4]) -> Self {
        Self {
            position: [pos.x as f32, pos.y as f32, pos.z as f32],
            color,
        }
    }
}

/// Converts an `f64` [`Isometry3`] into a column-major `f32` 4×4 model matrix for GPU shaders.
#[must_use]
#[allow(clippy::cast_possible_truncation)]
pub fn isometry_to_mat4_f32(iso: &Isometry3) -> [[f32; 4]; 4] {
    let m = iso.to_homogeneous();
    [
        [m[(0, 0)] as f32, m[(1, 0)] as f32, m[(2, 0)] as f32, m[(3, 0)] as f32],
        [m[(0, 1)] as f32, m[(1, 1)] as f32, m[(2, 1)] as f32, m[(3, 1)] as f32],
        [m[(0, 2)] as f32, m[(1, 2)] as f32, m[(2, 2)] as f32, m[(3, 2)] as f32],
        [m[(0, 3)] as f32, m[(1, 3)] as f32, m[(2, 3)] as f32, m[(3, 3)] as f32],
    ]
}

/// A single shaded 3D mesh instance in the [`RenderScene`].
///
/// Local vertices are cached on the GPU by `(pick_id, geometry_revision)`, while `model_matrix`
/// updates cheaply every frame during interactive dragging or kinematic animation.
#[derive(Debug, Clone)]
pub struct RenderMesh {
    /// Opaque handle returned when picked.
    pub pick_id: PickId,
    /// Monotonic revision of `vertices`/`indices` for GPU buffer caching.
    pub geometry_revision: u64,
    /// Column-major 4×4 model matrix (`f32`).
    pub model_matrix: [[f32; 4]; 4],
    /// Packed GPU vertices (local coordinates).
    pub vertices: Vec<RenderVertex>,
    /// Triangle indices.
    pub indices: Vec<u32>,
    /// Crisp panel-local wireframe edges transformed by `model_matrix`.
    pub local_edges: Vec<[Point3; 2]>,
    /// Base RGBA tint (`0.0..=1.0`).
    pub color: [f32; 4],
    /// Whether this mesh is currently selected (rendered with accent highlight).
    pub selected: bool,
}

/// World-space wireframe/guide/dimension line rendered over shaded faces.
#[derive(Debug, Clone, Copy)]
pub struct EdgeLine {
    /// Start point (mm, `f64`).
    pub start: Point3,
    /// End point (mm, `f64`).
    pub end: Point3,
    /// RGBA color.
    pub color: [f32; 4],
}

/// Semi-transparent 3D clash/warning highlight volume.
#[derive(Debug, Clone, Copy)]
pub struct CollisionOverlay {
    /// Focus center in world coordinates (mm).
    pub center: Point3,
    /// Highlight radius (mm).
    pub radius_mm: f64,
    /// RGBA color.
    pub color: [f32; 4],
}

/// Complete frame packet consumed by [`crate::AntaresRenderer`].
#[derive(Debug, Clone, Default)]
pub struct RenderScene {
    /// Shaded panel and hardware meshes.
    pub meshes: Vec<RenderMesh>,
    /// Extra world-space lines depth-tested against 3D geometry (ghost wireframes).
    pub edge_lines: Vec<EdgeLine>,
    /// Always-on-top X-Ray overlay lines (3D gizmo arrows, snap guides, clash crosshairs).
    pub overlay_lines: Vec<EdgeLine>,
    /// Semi-transparent collision zones from the 3-tier validator.
    pub collision_overlays: Vec<CollisionOverlay>,
}
