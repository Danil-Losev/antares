//! Pluggable 3D transform manipulator trait ([`TransformManipulator`]) and default
//! 3-axis CAD [`GizmoManipulator`] supporting all 4 Antares drag modes (`Stretch`, `Rigid`, `Detach`, `Clone`).

use antares_domain::{PanelId, Scene};
use antares_engine::{
    CadCommand, ClonePanelCommand, CommandPhase, DetachFromClusterCommand, MoveClusterRigidCommand,
    StretchPanelCommand,
};
use antares_geom::{Point3, Ray3, Vec3};

use crate::snap::{SnapConfig, SnapEngine, SnapGuide};

/// The 4 mandatory interactive drag modes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DragMode {
    /// LMB (no modifiers): rigid translation of the entire cluster (or free panel) so assemblies never break apart.
    RigidCluster,
    /// `Shift` + LMB: parametric 3-axis stretch of the panel and cluster.
    Stretch,
    /// `Alt` + LMB: detach the panel from its parent cluster while moving it.
    Detach,
    /// `Ctrl` + LMB (or `Ctrl+D`): spawn a free copy neatly beside the selected panel.
    CloneAndSnap,
}

impl DragMode {
    /// Russian label displayed in the bottom status bar.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::RigidCluster => "Кластер целиком (ЛКМ)",
            Self::Stretch => "Растяжение (Shift)",
            Self::Detach => "Отрыв детали (Alt)",
            Self::CloneAndSnap => "Копия рядом (Ctrl+D)",
        }
    }
}

/// Axis constraint active during a 3D drag gesture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AxisConstraint {
    /// Free movement in the horizontal `XY` plane (`Z` fixed).
    FreeXY,
    /// Constrained strictly along world `X` axis.
    AxisX,
    /// Constrained strictly along world `Y` axis.
    AxisY,
    /// Constrained strictly along world `Z` (vertical height) axis.
    AxisZ,
}

impl AxisConstraint {
    /// Returns `[x, y, z]` booleans indicating active axes.
    #[must_use]
    pub const fn active_axes(self) -> [bool; 3] {
        match self {
            Self::FreeXY => [true, true, false],
            Self::AxisX => [true, false, false],
            Self::AxisY => [false, true, false],
            Self::AxisZ => [false, false, true],
        }
    }

    /// Returns the unit world direction for a single-axis constraint.
    #[must_use]
    pub fn unit_dir(self) -> Option<Vec3> {
        match self {
            Self::FreeXY => None,
            Self::AxisX => Some(Vec3::x()),
            Self::AxisY => Some(Vec3::y()),
            Self::AxisZ => Some(Vec3::z()),
        }
    }
}

/// Pure geometric representation of one 3D gizmo axis segment for the renderer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GizmoSegment {
    /// World start point (panel center, mm).
    pub start: Point3,
    /// World end point (arrow tip, mm).
    pub end: Point3,
    /// Which axis this handle controls.
    pub axis: AxisConstraint,
    /// Whether the cursor is currently hovering over this handle.
    pub hovered: bool,
    /// Whether this handle is actively being dragged.
    pub active: bool,
}

/// Output produced by a [`TransformManipulator`] step.
#[derive(Default)]
pub struct ToolOutput {
    /// Optional command + phase (`Preview` or `Commit`) to dispatch to [`antares_engine::Engine`].
    pub command: Option<(Box<dyn CadCommand>, CommandPhase)>,
    /// Live 3D snapping guides to visualize while dragging.
    pub snap_guides: Vec<SnapGuide>,
    /// Whether the manipulator consumed the pointer event (prevents camera orbit / deselection).
    pub consumed_pointer: bool,
}

/// Pluggable 3D manipulation interface (Open/Closed Principle).
///
/// Allows swapping or adding alternative interaction styles (e.g., 3D axis [`GizmoManipulator`],
/// Blender-style `G + X/Y/Z` modal manipulator, or rotation/scale gizmos) without modifying the app core.
pub trait TransformManipulator: Send + Sync {
    /// Human-readable manipulator name.
    fn name(&self) -> &'static str;

    /// Returns 3D gizmo handles to render for the currently selected panel (oriented toward `camera_eye`).
    fn gizmo_segments(
        &self,
        scene: &Scene,
        selected: Option<PanelId>,
        camera_eye: Point3,
    ) -> Vec<GizmoSegment>;

    /// Updates hover highlight when the pointer moves without dragging.
    fn on_hover(
        &mut self,
        scene: &Scene,
        selected: Option<PanelId>,
        ray: &Ray3,
        camera_eye: Point3,
    );

    /// Attempts to begin a drag gesture on pointer press. Returns `true` if captured.
    fn on_pointer_down(
        &mut self,
        scene: &Scene,
        selected: Option<PanelId>,
        ray: &Ray3,
        camera_eye: Point3,
        mode: DragMode,
    ) -> bool;

    /// Updates an active drag gesture (`CommandPhase::Preview`).
    fn on_pointer_drag(&mut self, scene: &Scene, ray: &Ray3, snap: &SnapConfig) -> ToolOutput;

    /// Finalizes an active drag gesture (`CommandPhase::Commit`).
    fn on_pointer_up(&mut self, scene: &Scene, ray: &Ray3, snap: &SnapConfig) -> ToolOutput;

    /// Cancels an active drag gesture (e.g., on `Escape`). Returns `true` if a drag was active.
    fn cancel(&mut self) -> bool;

    /// Returns `true` if a drag is currently in progress.
    fn is_dragging(&self) -> bool;

    /// Returns the active [`DragMode`] while dragging.
    fn active_mode(&self) -> Option<DragMode>;
}

#[derive(Debug, Clone)]
struct ActiveDrag {
    panel_id: PanelId,
    mode: DragMode,
    constraint: AxisConstraint,
    origin_world: Point3,
    start_hit_world: Point3,
    last_snapped_delta: Vec3,
}

/// Default CAD 3-axis (`X / Y / Z`) 3D gizmo manipulator with direct panel `XY` plane dragging.
#[derive(Debug, Default)]
pub struct GizmoManipulator {
    hovered_axis: Option<AxisConstraint>,
    drag: Option<ActiveDrag>,
}

impl GizmoManipulator {
    /// Creates a new [`GizmoManipulator`].
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    fn axis_length(origin: Point3, camera_eye: Point3) -> f64 {
        let dist = (camera_eye - origin).norm();
        (dist * 0.16).clamp(95.0, 420.0)
    }

    /// Computes `[sx, sy, sz]` (`+1.0` or `-1.0`) so each gizmo axis arrow always points toward the camera.
    fn camera_facing_signs(origin: Point3, camera_eye: Point3) -> [f64; 3] {
        let d = camera_eye - origin;
        [
            if d.x < -1.0 { -1.0 } else { 1.0 },
            if d.y < -1.0 { -1.0 } else { 1.0 },
            if d.z < -1.0 { -1.0 } else { 1.0 },
        ]
    }

    fn hit_test_gizmo(origin: Point3, ray: &Ray3, camera_eye: Point3) -> Option<AxisConstraint> {
        let len = Self::axis_length(origin, camera_eye);
        let signs = Self::camera_facing_signs(origin, camera_eye);
        let hit_radius = (len * 0.16).max(20.0);
        let mut best: Option<(f64, AxisConstraint)> = None;

        for (axis, dir) in [
            (AxisConstraint::AxisX, Vec3::x() * signs[0]),
            (AxisConstraint::AxisY, Vec3::y() * signs[1]),
            (AxisConstraint::AxisZ, Vec3::z() * signs[2]),
        ] {
            let end = origin + dir * len;
            let dist = ray_to_segment_distance(ray, origin, end);
            if dist <= hit_radius {
                let better = match best {
                    None => true,
                    Some((d, _)) => dist < d,
                };
                if better {
                    best = Some((dist, axis));
                }
            }
        }
        best.map(|(_, a)| a)
    }

    fn project_ray_onto_constraint(
        ray: &Ray3,
        origin: Point3,
        constraint: AxisConstraint,
    ) -> Option<Point3> {
        match constraint.unit_dir() {
            Some(axis_dir) => closest_point_on_line_to_ray(origin, axis_dir, ray),
            None => {
                // Intersect with horizontal Z = origin.z plane
                if ray.direction.z.abs() < 1e-6 {
                    return None;
                }
                let t = (origin.z - ray.origin.z) / ray.direction.z;
                if t > 0.0 {
                    Some(ray.point_at(t))
                } else {
                    None
                }
            }
        }
    }

    fn build_command(
        scene: &Scene,
        drag: &ActiveDrag,
        delta: Vec3,
    ) -> Box<dyn CadCommand> {
        match drag.mode {
            DragMode::Stretch => Box::new(StretchPanelCommand {
                panel_id: drag.panel_id,
                delta,
            }),
            DragMode::RigidCluster => {
                if let Some(cid) = scene.root_cluster_of_panel(drag.panel_id) {
                    Box::new(MoveClusterRigidCommand {
                        cluster_id: cid,
                        delta,
                    })
                } else {
                    Box::new(StretchPanelCommand {
                        panel_id: drag.panel_id,
                        delta,
                    })
                }
            }
            DragMode::Detach => Box::new(DetachFromClusterCommand {
                panel_id: drag.panel_id,
                delta,
            }),
            DragMode::CloneAndSnap => Box::new(ClonePanelCommand {
                source_panel_id: drag.panel_id,
                delta,
                attach_to_same_cluster: false,
            }),
        }
    }

    fn moving_panel_set(scene: &Scene, drag: &ActiveDrag) -> Vec<PanelId> {
        match drag.mode {
            DragMode::RigidCluster => {
                if let Some(cid) = scene.root_cluster_of_panel(drag.panel_id) {
                    scene.collect_cluster_panels(cid)
                } else {
                    vec![drag.panel_id]
                }
            }
            DragMode::Stretch | DragMode::Detach | DragMode::CloneAndSnap => vec![drag.panel_id],
        }
    }

    fn ignore_collision_set(scene: &Scene, drag: &ActiveDrag) -> Vec<PanelId> {
        match drag.mode {
            DragMode::Stretch | DragMode::CloneAndSnap => {
                if let Some(cid) = scene.cluster_of_panel(drag.panel_id) {
                    scene.collect_cluster_panels(cid)
                } else {
                    Vec::new()
                }
            }
            DragMode::RigidCluster | DragMode::Detach => Vec::new(),
        }
    }
}

impl TransformManipulator for GizmoManipulator {
    fn name(&self) -> &'static str {
        "3D-Гизмо (X/Y/Z)"
    }

    fn gizmo_segments(
        &self,
        scene: &Scene,
        selected: Option<PanelId>,
        camera_eye: Point3,
    ) -> Vec<GizmoSegment> {
        let Some(pid) = selected else {
            return Vec::new();
        };
        let Some(panel) = scene.panels.get(pid) else {
            return Vec::new();
        };
        let origin = Point3::from(panel.transform.translation.vector);
        let len = Self::axis_length(origin, camera_eye);
        let signs = Self::camera_facing_signs(origin, camera_eye);
        let active_axis = self.drag.as_ref().map(|d| d.constraint);

        [
            (AxisConstraint::AxisX, Vec3::x() * signs[0]),
            (AxisConstraint::AxisY, Vec3::y() * signs[1]),
            (AxisConstraint::AxisZ, Vec3::z() * signs[2]),
        ]
        .into_iter()
        .map(|(axis, dir)| GizmoSegment {
            start: origin,
            end: origin + dir * len,
            axis,
            hovered: self.hovered_axis == Some(axis),
            active: active_axis == Some(axis),
        })
        .collect()
    }

    fn on_hover(
        &mut self,
        scene: &Scene,
        selected: Option<PanelId>,
        ray: &Ray3,
        camera_eye: Point3,
    ) {
        if self.drag.is_some() {
            return;
        }
        self.hovered_axis = selected
            .and_then(|pid| scene.panels.get(pid))
            .and_then(|panel| {
                let origin = Point3::from(panel.transform.translation.vector);
                Self::hit_test_gizmo(origin, ray, camera_eye)
            });
    }

    fn on_pointer_down(
        &mut self,
        scene: &Scene,
        selected: Option<PanelId>,
        ray: &Ray3,
        camera_eye: Point3,
        mode: DragMode,
    ) -> bool {
        let Some(pid) = selected else {
            return false;
        };
        let Some(panel) = scene.panels.get(pid) else {
            return false;
        };
        let origin = Point3::from(panel.transform.translation.vector);

        // Only drag via explicit 3D gizmo axis handles (`X / Y / Z`); direct freehand panel drag is disabled.
        if let Some(axis) = Self::hit_test_gizmo(origin, ray, camera_eye)
            && let Some(start_hit) = Self::project_ray_onto_constraint(ray, origin, axis)
        {
            self.hovered_axis = Some(axis);
            self.drag = Some(ActiveDrag {
                panel_id: pid,
                mode,
                constraint: axis,
                origin_world: origin,
                start_hit_world: start_hit,
                last_snapped_delta: Vec3::zeros(),
            });
            return true;
        }

        false
    }

    fn on_pointer_drag(&mut self, scene: &Scene, ray: &Ray3, snap: &SnapConfig) -> ToolOutput {
        let Some(ref mut drag) = self.drag else {
            return ToolOutput::default();
        };

        let Some(curr_hit) =
            Self::project_ray_onto_constraint(ray, drag.origin_world, drag.constraint)
        else {
            return ToolOutput {
                consumed_pointer: true,
                ..Default::default()
            };
        };

        let raw_delta = curr_hit - drag.start_hit_world;
        let moving = Self::moving_panel_set(scene, drag);
        let ignore = Self::ignore_collision_set(scene, drag);
        // For smooth lag-free cloning, disable aggressive magnetic face snap while pulling a clone out
        let mut effective_snap = *snap;
        if drag.mode == DragMode::CloneAndSnap {
            effective_snap.face_snap_enabled = false;
            effective_snap.collision_stop = false;
        }
        let snap_res = SnapEngine::snap_translation(
            scene,
            &moving,
            &ignore,
            raw_delta,
            drag.constraint.active_axes(),
            &effective_snap,
        );
        drag.last_snapped_delta = snap_res.snapped_delta;

        let cmd = Self::build_command(scene, drag, snap_res.snapped_delta);
        ToolOutput {
            command: Some((cmd, CommandPhase::Preview)),
            snap_guides: snap_res.guides,
            consumed_pointer: true,
        }
    }

    fn on_pointer_up(&mut self, scene: &Scene, ray: &Ray3, snap: &SnapConfig) -> ToolOutput {
        let Some(mut drag) = self.drag.take() else {
            return ToolOutput::default();
        };

        if let Some(curr_hit) =
            Self::project_ray_onto_constraint(ray, drag.origin_world, drag.constraint)
        {
            let raw_delta = curr_hit - drag.start_hit_world;
            let moving = Self::moving_panel_set(scene, &drag);
            let ignore = Self::ignore_collision_set(scene, &drag);
            let snap_res = SnapEngine::snap_translation(
                scene,
                &moving,
                &ignore,
                raw_delta,
                drag.constraint.active_axes(),
                snap,
            );
            drag.last_snapped_delta = snap_res.snapped_delta;
        }

        if drag.last_snapped_delta.norm_squared() < 1e-6 {
            return ToolOutput {
                consumed_pointer: true,
                ..Default::default()
            };
        }

        let cmd = Self::build_command(scene, &drag, drag.last_snapped_delta);
        ToolOutput {
            command: Some((cmd, CommandPhase::Commit)),
            snap_guides: Vec::new(),
            consumed_pointer: true,
        }
    }

    fn cancel(&mut self) -> bool {
        self.drag.take().is_some()
    }

    fn is_dragging(&self) -> bool {
        self.drag.is_some()
    }

    fn active_mode(&self) -> Option<DragMode> {
        self.drag.as_ref().map(|d| d.mode)
    }
}

/// Shortest Euclidean distance from a 3D ray to a finite line segment `[a, b]`.
fn ray_to_segment_distance(ray: &Ray3, a: Point3, b: Point3) -> f64 {
    let u = ray.direction;
    let v = b - a;
    let w = ray.origin - a;
    let a_dot = u.dot(&u);
    let b_dot = u.dot(&v);
    let c_dot = v.dot(&v);
    let d_dot = u.dot(&w);
    let e_dot = v.dot(&w);
    let denom = a_dot * c_dot - b_dot * b_dot;

    let (s_ray, t_seg) = if denom.abs() < 1e-10 {
        (0.0_f64, (e_dot / c_dot.max(1e-10)).clamp(0.0, 1.0))
    } else {
        let s = ((b_dot * e_dot - c_dot * d_dot) / denom).max(0.0);
        let t = ((a_dot * e_dot - b_dot * d_dot) / denom).clamp(0.0, 1.0);
        (s, t)
    };

    let p_ray = ray.origin + u * s_ray;
    let p_seg = a + v * t_seg;
    (p_ray - p_seg).norm()
}

/// Closest point on the infinite line `(line_origin + t * line_dir)` to `ray`.
fn closest_point_on_line_to_ray(
    line_origin: Point3,
    line_dir: Vec3,
    ray: &Ray3,
) -> Option<Point3> {
    let u = line_dir;
    let v = ray.direction;
    let w0 = line_origin - ray.origin;
    let a = u.dot(&u);
    let b = u.dot(&v);
    let c = v.dot(&v);
    let d = u.dot(&w0);
    let e = v.dot(&w0);
    let denom = a * c - b * b;
    if denom.abs() < 1e-8 {
        return None;
    }
    let s = (b * e - c * d) / denom;
    Some(line_origin + u * s)
}
