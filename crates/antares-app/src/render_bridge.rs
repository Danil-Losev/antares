//! Swappable [`RenderSceneBuilder`] strategies (Cached local-mesh + model matrix vs. Immediate rebuild),
//! 3D gizmo / snap guide / clash overlay packing, Ghost Context isolation, and exact `f64` 3D ray-picking.

use std::collections::HashMap;

use antares_domain::{PanelId, SceneReader};
use antares_geom::{Mesh3D, Point3, PrismTriangulator, Triangulator, Vec3};
use antares_render::{
    Camera3D, EdgeLine, PickId, RenderMesh, RenderScene, RenderVertex, isometry_to_mat4_f32,
};
use antares_tools::{AxisConstraint, GizmoSegment, SnapGuide, SnapGuideKind};
use slotmap::Key;

/// Per-frame visual overlay context passed into [`RenderSceneBuilder::build`].
pub struct RenderBuildContext<'a> {
    /// Currently selected panels (primary + multi-selection).
    pub selected_panels: &'a [PanelId],
    /// Panels currently involved in static [`antares_domain::HardClash`]es.
    pub clashing_panels: &'a [PanelId],
    /// World-space clash focus points to mark with 3D crosshairs.
    pub clash_points: &'a [Point3],
    /// When inside an isolated Cluster Editor session, lists the editable cluster's panels.
    pub isolated_panels: Option<&'a [PanelId]>,
    /// Whether non-cluster panels should be rendered as translucent ghost wireframes in isolation mode.
    pub show_ghost: bool,
    /// Active 3D gizmo axis handles from [`antares_tools::TransformManipulator`].
    pub gizmo_segments: &'a [GizmoSegment],
    /// Live 3D snapping guides from [`antares_tools::SnapEngine`].
    pub snap_guides: &'a [SnapGuide],
}

/// Swappable strategy trait for translating [`SceneReader`] into [`RenderScene`] IR.
pub trait RenderSceneBuilder: Send + Sync {
    /// Strategy display name.
    fn name(&self) -> &'static str;

    /// Builds a [`RenderScene`] frame packet.
    fn build(&mut self, scene: &dyn SceneReader, ctx: &RenderBuildContext<'_>) -> RenderScene;
}

/// Strategy A (Primary): caches local `Mesh3D` per `(PanelId, geometry_revision)` and updates
/// only `model_matrix` during movement or animation.
#[derive(Default)]
pub struct CachedLocalMeshBuilder {
    cache: HashMap<PanelId, (u64, Mesh3D)>,
}

impl RenderSceneBuilder for CachedLocalMeshBuilder {
    fn name(&self) -> &'static str {
        "Cached Local Mesh + Matrix"
    }

    fn build(&mut self, scene: &dyn SceneReader, ctx: &RenderBuildContext<'_>) -> RenderScene {
        let mut meshes = Vec::with_capacity(scene.panels().len());
        let mut edge_lines = Vec::new();
        let catalog = scene.catalog();

        for (panel_id, panel) in scene.panels() {
            let is_ghost = ctx
                .isolated_panels
                .is_some_and(|allowed| !allowed.contains(&panel_id));
            if is_ghost && !ctx.show_ghost {
                continue;
            }

            let Ok(thickness) = panel.thickness_mm(catalog) else {
                continue;
            };

            let needs_rebuild = self
                .cache
                .get(&panel_id)
                .is_none_or(|(rev, _)| *rev != panel.geometry_revision);

            if needs_rebuild {
                let poly = panel.to_polygon_with_holes();
                if let Ok(mesh3d) = PrismTriangulator.extrude_panel(&poly, thickness) {
                    self.cache.insert(panel_id, (panel.geometry_revision, mesh3d));
                }
            }

            if let Some((_, mesh3d)) = self.cache.get(&panel_id) {
                if is_ghost {
                    // Render ghost context as subtle translucent wireframe outlines
                    let ghost_col = [0.48, 0.56, 0.70, 0.28];
                    for &[a, b] in &mesh3d.edge_lines {
                        edge_lines.push(EdgeLine {
                            start: panel.transform * a,
                            end: panel.transform * b,
                            color: ghost_col,
                        });
                    }
                } else {
                    let is_clash = ctx.clashing_panels.contains(&panel_id);
                    let color = if is_clash {
                        [0.92, 0.28, 0.28, 1.0]
                    } else {
                        panel_color_for_material(scene, panel.material)
                    };
                    meshes.push(pack_render_mesh(
                        panel_id,
                        panel.geometry_revision,
                        mesh3d,
                        &panel.transform,
                        color,
                        ctx.selected_panels.contains(&panel_id),
                    ));
                }
            }
        }

        self.cache.retain(|id, _| scene.panels().contains_key(*id));
        let mut overlay_lines = Vec::new();
        append_overlays(&mut overlay_lines, ctx);

        RenderScene {
            meshes,
            edge_lines,
            overlay_lines,
            collision_overlays: Vec::new(),
        }
    }
}

/// Strategy B (Reference/Debug): immediately extrudes all panels without caching.
#[derive(Default)]
pub struct ImmediateRebuildBuilder;

impl RenderSceneBuilder for ImmediateRebuildBuilder {
    fn name(&self) -> &'static str {
        "Immediate Rebuild"
    }

    fn build(&mut self, scene: &dyn SceneReader, ctx: &RenderBuildContext<'_>) -> RenderScene {
        let mut meshes = Vec::with_capacity(scene.panels().len());
        let mut edge_lines = Vec::new();
        let catalog = scene.catalog();
        for (panel_id, panel) in scene.panels() {
            let is_ghost = ctx
                .isolated_panels
                .is_some_and(|allowed| !allowed.contains(&panel_id));
            if is_ghost && !ctx.show_ghost {
                continue;
            }

            let Ok(thickness) = panel.thickness_mm(catalog) else {
                continue;
            };
            let poly = panel.to_polygon_with_holes();
            if let Ok(mesh3d) = PrismTriangulator.extrude_panel(&poly, thickness) {
                if is_ghost {
                    let ghost_col = [0.48, 0.56, 0.70, 0.28];
                    for &[a, b] in &mesh3d.edge_lines {
                        edge_lines.push(EdgeLine {
                            start: panel.transform * a,
                            end: panel.transform * b,
                            color: ghost_col,
                        });
                    }
                } else {
                    let is_clash = ctx.clashing_panels.contains(&panel_id);
                    let color = if is_clash {
                        [0.92, 0.28, 0.28, 1.0]
                    } else {
                        panel_color_for_material(scene, panel.material)
                    };
                    meshes.push(pack_render_mesh(
                        panel_id,
                        panel.geometry_revision,
                        &mesh3d,
                        &panel.transform,
                        color,
                        ctx.selected_panels.contains(&panel_id),
                    ));
                }
            }
        }
        let mut overlay_lines = Vec::new();
        append_overlays(&mut overlay_lines, ctx);
        RenderScene {
            meshes,
            edge_lines,
            overlay_lines,
            collision_overlays: Vec::new(),
        }
    }
}

/// Casts an exact `f64` picking ray through normalized viewport coordinates `(u, v)`
/// and returns the closest hit [`PanelId`] (respecting cluster isolation when active).
#[must_use]
pub fn pick_panel(
    camera: &Camera3D,
    u: f64,
    v: f64,
    aspect: f64,
    scene: &dyn SceneReader,
    isolated_panels: Option<&[PanelId]>,
) -> Option<PanelId> {
    let ray = camera.pick_ray(u, v, aspect);
    let catalog = scene.catalog();
    let mut best: Option<(PanelId, f64)> = None;

    for (panel_id, panel) in scene.panels() {
        if isolated_panels.is_some_and(|allowed| !allowed.contains(&panel_id)) {
            continue;
        }
        let Some(obb) = panel.obb(catalog) else {
            continue;
        };
        if let Some(t) = ray.intersect_obb(&obb)
            && best.is_none_or(|(_, best_t)| t < best_t)
        {
            best = Some((panel_id, t));
        }
    }
    best.map(|(id, _)| id)
}

fn append_overlays(overlay_lines: &mut Vec<EdgeLine>, ctx: &RenderBuildContext<'_>) {
    // 1. Bold always-on-top 3D Gizmo X/Y/Z axis arrows
    for seg in ctx.gizmo_segments {
        let base_color = if seg.active || seg.hovered {
            [1.0, 0.90, 0.25, 1.0]
        } else {
            match seg.axis {
                AxisConstraint::AxisX => [1.0, 0.25, 0.25, 1.0],
                AxisConstraint::AxisY => [0.20, 0.92, 0.45, 1.0],
                AxisConstraint::AxisZ => [0.25, 0.65, 1.0, 1.0],
                AxisConstraint::FreeXY => [1.0, 0.65, 0.20, 1.0],
            }
        };

        let dir = seg.end - seg.start;
        let len = dir.norm();
        if len > 1e-3 {
            let u = dir / len;
            let perp1 = if u.z.abs() < 0.9 {
                u.cross(&Vec3::z()).normalize()
            } else {
                u.cross(&Vec3::x()).normalize()
            };
            let perp2 = u.cross(&perp1).normalize();

            // Clean sleek shaft (center + 2 subtle offset lines)
            let shaft_r = (len * 0.0045).clamp(0.6, 1.8);
            let tip_base = seg.end - u * (len * 0.17);
            overlay_lines.push(EdgeLine {
                start: seg.start,
                end: seg.end,
                color: base_color,
            });
            for offset in [perp1 * shaft_r, perp2 * shaft_r] {
                overlay_lines.push(EdgeLine {
                    start: seg.start + offset,
                    end: tip_base + offset,
                    color: base_color,
                });
            }

            // Sleek 8-spoke pointed cone arrowhead + base ring
            let head_len = len * 0.18;
            let head_rad = len * 0.048;
            let base = seg.end - u * head_len;
            let mut ring_pts = [Point3::origin(); 8];
            for (k, pt) in ring_pts.iter_mut().enumerate() {
                let ang = (k as f64) * std::f64::consts::TAU / 8.0;
                let radial = perp1 * (ang.cos() * head_rad) + perp2 * (ang.sin() * head_rad);
                *pt = base + radial;
                overlay_lines.push(EdgeLine {
                    start: seg.end,
                    end: *pt,
                    color: base_color,
                });
            }
            for k in 0..8 {
                overlay_lines.push(EdgeLine {
                    start: ring_pts[k],
                    end: ring_pts[(k + 1) % 8],
                    color: base_color,
                });
            }
        }
    }

    // 2. Live 3D snapping guide lines
    for guide in ctx.snap_guides {
        let color = match guide.kind {
            SnapGuideKind::FaceFlush => [0.13, 0.95, 0.48, 1.0],
            SnapGuideKind::EdgeAlign => [0.22, 0.82, 1.0, 1.0],
        };
        overlay_lines.push(EdgeLine {
            start: guide.start,
            end: guide.end,
            color,
        });
    }

    // 3. Static clash 3D crosshairs
    let clash_color = [1.0, 0.22, 0.22, 1.0];
    let r = 28.0;
    for &p in ctx.clash_points {
        overlay_lines.push(EdgeLine {
            start: p - Vec3::new(r, 0.0, 0.0),
            end: p + Vec3::new(r, 0.0, 0.0),
            color: clash_color,
        });
        overlay_lines.push(EdgeLine {
            start: p - Vec3::new(0.0, r, 0.0),
            end: p + Vec3::new(0.0, r, 0.0),
            color: clash_color,
        });
        overlay_lines.push(EdgeLine {
            start: p - Vec3::new(0.0, 0.0, r),
            end: p + Vec3::new(0.0, 0.0, r),
            color: clash_color,
        });
    }
}

fn pack_render_mesh(
    panel_id: PanelId,
    geometry_revision: u64,
    mesh3d: &Mesh3D,
    transform: &antares_geom::Isometry3,
    color: [f32; 4],
    selected: bool,
) -> RenderMesh {
    let vertices = mesh3d
        .vertices
        .iter()
        .zip(&mesh3d.normals)
        .zip(&mesh3d.uvs)
        .map(|((&pos, &norm), &uv)| RenderVertex::from_f64(pos, norm, uv))
        .collect();
    let indices = mesh3d.indices.iter().flatten().copied().collect();

    RenderMesh {
        pick_id: PickId(panel_id.data().as_ffi()),
        geometry_revision,
        model_matrix: isometry_to_mat4_f32(transform),
        vertices,
        indices,
        local_edges: mesh3d.edge_lines.clone(),
        color,
        selected,
    }
}

fn panel_color_for_material(
    scene: &dyn SceneReader,
    material_id: antares_domain::MaterialId,
) -> [f32; 4] {
    let Some(sheet) = scene.catalog().sheets.get(material_id) else {
        return [0.78, 0.72, 0.62, 1.0];
    };
    let lower = sheet.name.to_lowercase();
    if lower.contains("дуб") || lower.contains("oak") {
        [0.74, 0.58, 0.42, 1.0]
    } else if lower.contains("графит") || lower.contains("антрацит") {
        [0.32, 0.35, 0.40, 1.0]
    } else if lower.contains("хдф") || lower.contains("hdf") {
        [0.86, 0.85, 0.82, 1.0]
    } else {
        [0.84, 0.85, 0.87, 1.0]
    }
}
