//! 3D snapping engine: smooth step rounding (`0.5 / 1 / 5 / 10 / 32 mm`),
//! magnetic face/edge/center alignment, and physical Collision Stop (prevents dragging panels through each other).

use antares_domain::{PanelId, Scene};
use antares_geom::{Aabb3, Point3, Vec3};

/// Active snapping and physical-stop settings controlled from the bottom status bar.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SnapConfig {
    /// Master enable switch for magnetic face/edge snapping.
    pub face_snap_enabled: bool,
    /// Step size in millimeters (`0.5`, `1.0`, `5.0`, `10.0`, or `32.0`). Default `1.0 mm` for smooth motion.
    pub grid_step_mm: f64,
    /// Magnetic attraction radius for flush face/edge alignment (mm).
    pub face_snap_tolerance_mm: f64,
    /// When `true`, prevents dragging panels through other solid panels (stops flush at `0.0 mm`).
    /// Hold `Space` while dragging to temporarily bypass.
    pub collision_stop: bool,
}

impl Default for SnapConfig {
    fn default() -> Self {
        Self {
            face_snap_enabled: true,
            grid_step_mm: 1.0,
            face_snap_tolerance_mm: 6.0,
            collision_stop: true,
        }
    }
}

/// Visual category of a snapping guide line rendered in 3D.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapGuideKind {
    /// Flush face-to-face or edge-to-face contact (`0.0 mm` gap) or physical stop.
    FaceFlush,
    /// Aligned edges or centers along an axis.
    EdgeAlign,
}

/// A 3D visual guide segment indicating where a dragged object snapped or stopped.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SnapGuide {
    /// Start point in world `Z-up` coordinates (mm).
    pub start: Point3,
    /// End point in world `Z-up` coordinates (mm).
    pub end: Point3,
    /// Visual guide classification.
    pub kind: SnapGuideKind,
}

/// Output of [`SnapEngine::snap_translation`].
#[derive(Debug, Clone, Default)]
pub struct SnapResult {
    /// Final snapped & collision-clamped world-space translation delta (mm).
    pub snapped_delta: Vec3,
    /// Visual guide lines to draw in the 3D viewport while dragging.
    pub guides: Vec<SnapGuide>,
}

/// Stateless 3D snapping and physical collision-stop solver.
pub struct SnapEngine;

impl SnapEngine {
    /// Computes the snapped (and optionally collision-stopped) world translation delta
    /// for `moving_panels` given `raw_delta`.
    ///
    /// `ignore_collision_panels` lists panels that should not block physical stop (e.g., sibling
    /// panels inside the same cluster that stretch with the driver).
    #[must_use]
    pub fn snap_translation(
        scene: &Scene,
        moving_panels: &[PanelId],
        ignore_collision_panels: &[PanelId],
        raw_delta: Vec3,
        active_axes: [bool; 3],
        config: &SnapConfig,
    ) -> SnapResult {
        if moving_panels.is_empty() {
            return SnapResult {
                snapped_delta: raw_delta,
                guides: Vec::new(),
            };
        }

        // Compute combined AABB of moving panels at their baseline positions.
        let mut moving_aabb: Option<Aabb3> = None;
        for &pid in moving_panels {
            if let Some(panel) = scene.panels.get(pid)
                && let Some(obb) = panel.obb(&scene.catalog)
            {
                let a = obb.world_aabb();
                moving_aabb = Some(match moving_aabb {
                    None => a,
                    Some(acc) => Aabb3::new(
                        Point3::new(
                            acc.min.x.min(a.min.x),
                            acc.min.y.min(a.min.y),
                            acc.min.z.min(a.min.z),
                        ),
                        Point3::new(
                            acc.max.x.max(a.max.x),
                            acc.max.y.max(a.max.y),
                            acc.max.z.max(a.max.z),
                        ),
                    ),
                });
            }
        }

        let Some(m_aabb) = moving_aabb else {
            return SnapResult {
                snapped_delta: raw_delta,
                guides: Vec::new(),
            };
        };

        // Collect static neighbor AABBs (separating snap targets and physical stop obstacles).
        let mut snap_aabbs: Vec<Aabb3> = Vec::new();
        let mut stop_aabbs: Vec<Aabb3> = Vec::new();
        for (pid, panel) in &scene.panels {
            if moving_panels.contains(&pid) {
                continue;
            }
            if let Some(obb) = panel.obb(&scene.catalog) {
                let aabb = obb.world_aabb();
                snap_aabbs.push(aabb);
                if !ignore_collision_panels.contains(&pid) {
                    stop_aabbs.push(aabb);
                }
            }
        }

        let mut delta = raw_delta;
        let mut guides = Vec::new();
        let tol = config.face_snap_tolerance_mm;

        // Pass 1: Magnetic face/edge snapping + smooth step rounding
        for axis in 0..3 {
            if !active_axes[axis] {
                delta[axis] = 0.0;
                continue;
            }

            let m_min = m_aabb.min[axis] + raw_delta[axis];
            let m_max = m_aabb.max[axis] + raw_delta[axis];

            let mut best_corr: Option<(f64, f64, SnapGuideKind, Aabb3, f64)> = None;

            if config.face_snap_enabled {
                let o1 = (axis + 1) % 3;
                let o2 = (axis + 2) % 3;
                let nearby_margin = 250.0;
                let m_o1_min = m_aabb.min[o1] + raw_delta[o1];
                let m_o1_max = m_aabb.max[o1] + raw_delta[o1];
                let m_o2_min = m_aabb.min[o2] + raw_delta[o2];
                let m_o2_max = m_aabb.max[o2] + raw_delta[o2];

                for s_aabb in &snap_aabbs {
                    // Only snap to panels that are reasonably close on the two orthogonal axes
                    if m_o1_max < s_aabb.min[o1] - nearby_margin
                        || m_o1_min > s_aabb.max[o1] + nearby_margin
                        || m_o2_max < s_aabb.min[o2] - nearby_margin
                        || m_o2_min > s_aabb.max[o2] + nearby_margin
                    {
                        continue;
                    }

                    let s_min = s_aabb.min[axis];
                    let s_max = s_aabb.max[axis];

                    let candidates = [
                        (s_min - m_max, SnapGuideKind::FaceFlush, s_min),
                        (s_max - m_min, SnapGuideKind::FaceFlush, s_max),
                        (s_min - m_min, SnapGuideKind::EdgeAlign, s_min),
                        (s_max - m_max, SnapGuideKind::EdgeAlign, s_max),
                    ];

                    for (corr, kind, target_coord) in candidates {
                        let dist = corr.abs();
                        if dist <= tol {
                            let better = match best_corr {
                                None => true,
                                Some((best_dist, _, _, _, _)) => dist < best_dist,
                            };
                            if better {
                                best_corr = Some((dist, corr, kind, *s_aabb, target_coord));
                            }
                        }
                    }
                }
            }

            if let Some((_, corr, kind, s_aabb, target_coord)) = best_corr {
                delta[axis] = raw_delta[axis] + corr;
                let mut p_start =
                    Point3::from((m_aabb.min.coords + m_aabb.max.coords) * 0.5 + delta);
                let mut p_end = Point3::from((s_aabb.min.coords + s_aabb.max.coords) * 0.5);
                p_start[axis] = target_coord;
                p_end[axis] = target_coord;
                guides.push(SnapGuide {
                    start: p_start,
                    end: p_end,
                    kind,
                });
            } else if config.grid_step_mm > 0.0 {
                let step = config.grid_step_mm;
                delta[axis] = (raw_delta[axis] / step).round() * step;
            }
        }

        // Pass 2: Physical Collision Stop — never allow dragging panels through solid neighbors
        if config.collision_stop {
            let ortho_margin = 0.5;
            for axis in 0..3 {
                if !active_axes[axis] || delta[axis].abs() < 1e-6 {
                    continue;
                }
                let o1 = (axis + 1) % 3;
                let o2 = (axis + 2) % 3;

                let cur_min_o1 = m_aabb.min[o1] + delta[o1];
                let cur_max_o1 = m_aabb.max[o1] + delta[o1];
                let cur_min_o2 = m_aabb.min[o2] + delta[o2];
                let cur_max_o2 = m_aabb.max[o2] + delta[o2];

                for s_aabb in &stop_aabbs {
                    let overlaps_o1 =
                        cur_max_o1 > s_aabb.min[o1] + ortho_margin && cur_min_o1 < s_aabb.max[o1] - ortho_margin;
                    let overlaps_o2 =
                        cur_max_o2 > s_aabb.min[o2] + ortho_margin && cur_min_o2 < s_aabb.max[o2] - ortho_margin;
                    if !(overlaps_o1 && overlaps_o2) {
                        continue;
                    }

                    if delta[axis] > 0.0 && s_aabb.min[axis] >= m_aabb.max[axis] - ortho_margin {
                        let max_dx = (s_aabb.min[axis] - m_aabb.max[axis]).max(0.0);
                        if delta[axis] > max_dx {
                            delta[axis] = max_dx;
                            let mut p_start = Point3::from(
                                (m_aabb.min.coords + m_aabb.max.coords) * 0.5 + delta,
                            );
                            let mut p_end =
                                Point3::from((s_aabb.min.coords + s_aabb.max.coords) * 0.5);
                            p_start[axis] = s_aabb.min[axis];
                            p_end[axis] = s_aabb.min[axis];
                            guides.push(SnapGuide {
                                start: p_start,
                                end: p_end,
                                kind: SnapGuideKind::FaceFlush,
                            });
                        }
                    } else if delta[axis] < 0.0 && s_aabb.max[axis] <= m_aabb.min[axis] + ortho_margin {
                        let min_dx = (s_aabb.max[axis] - m_aabb.min[axis]).min(0.0);
                        if delta[axis] < min_dx {
                            delta[axis] = min_dx;
                            let mut p_start = Point3::from(
                                (m_aabb.min.coords + m_aabb.max.coords) * 0.5 + delta,
                            );
                            let mut p_end =
                                Point3::from((s_aabb.min.coords + s_aabb.max.coords) * 0.5);
                            p_start[axis] = s_aabb.max[axis];
                            p_end[axis] = s_aabb.max[axis];
                            guides.push(SnapGuide {
                                start: p_start,
                                end: p_end,
                                kind: SnapGuideKind::FaceFlush,
                            });
                        }
                    }
                }
            }
        }

        SnapResult {
            snapped_delta: delta,
            guides,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use antares_domain::{EntityMeta, GrainDirection, Panel, SheetMaterial};
    use antares_geom::Isometry3;

    #[test]
    fn snaps_moving_panel_flush_and_stops_physically_at_obstacle() {
        let mut scene = Scene::new("SnapTest");
        let mat = scene.catalog.sheets.insert(SheetMaterial {
            meta: EntityMeta::new_local(),
            name: "LDSP 18".to_owned(),
            sku: "LDSP-18".to_owned(),
            thickness_mm: 18.0,
            sheet_length_mm: 2800.0,
            sheet_width_mm: 2070.0,
            density_kg_m3: 680.0,
            grain: GrainDirection::None,
            albedo_texture_blob: None,
            price_per_sheet: 40.0,
        });
        // Static panel occupies x in [-300, +300]
        let p_static = Panel::new_rectangle(
            "Static",
            600.0,
            400.0,
            mat,
            Isometry3::translation(0.0, 0.0, 9.0),
        );
        // Moving panel occupies x in [500, 1100] (center 800, half=300)
        let p_move = Panel::new_rectangle(
            "Move",
            600.0,
            400.0,
            mat,
            Isometry3::translation(800.0, 0.0, 9.0),
        );
        assert!(p_static.is_ok() && p_move.is_ok());
        if let (Ok(p_static), Ok(p_move)) = (p_static, p_move) {
            scene.insert_panel(p_static);
            let move_id = scene.insert_panel(p_move);

            // 1. Magnetic snap: -195 mm snaps flush to -200 mm
            let res = SnapEngine::snap_translation(
                &scene,
                &[move_id],
                &[],
                Vec3::new(-195.0, 0.0, 0.0),
                [true, false, false],
                &SnapConfig::default(),
            );
            assert!((res.snapped_delta.x - (-200.0)).abs() < 1e-6);

            // 2. Physical Collision Stop: trying to drag -450 mm through static panel stops flush at -200 mm!
            let stopped = SnapEngine::snap_translation(
                &scene,
                &[move_id],
                &[],
                Vec3::new(-450.0, 0.0, 0.0),
                [true, false, false],
                &SnapConfig::default(),
            );
            assert!((stopped.snapped_delta.x - (-200.0)).abs() < 1e-6);
        }
    }
}
