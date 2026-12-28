//! Automatic geometric contact graph, static [`HardClash`] detection (`parry3d-f64`),
//! and interval-based edge-banding coverage calculation.

use antares_geom::{ColliderAdapter, Interval1D, Point3, SegmentId, Vec3};
use serde::{Deserialize, Serialize};

use crate::ids::{ClusterId, PanelId};
use crate::panel::EdgePolicy;
use crate::scene::Scene;

/// Maximum surface gap (mm) considered a valid physical contact between two panels.
pub const CONTACT_TOLERANCE_MM: f64 = 0.5;
/// Penetration depth (mm) above which two panels are flagged as a [`HardClash`].
pub const CLASH_THRESHOLD_MM: f64 = 0.25;

/// Topological type of a detected physical contact between two panels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ContactKind {
    /// Edge (torus/end) of one panel butts cleanly into the broad face (`±Z`) of another.
    EdgeToFace,
    /// Broad faces (`±Z`) of two panels lie flush against each other (e.g., double wall).
    FaceToFace,
    /// Perimeter edges of two coplanar/angled panels meet without broad-face overlap.
    EdgeToEdge,
}

/// A detected physical contact between two panels (derived automatically via `parry3d-f64`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FaceContact {
    /// First panel.
    pub panel_a: PanelId,
    /// Second panel.
    pub panel_b: PanelId,
    /// Classified contact topology.
    pub kind: ContactKind,
    /// Unit normal in world `Z-up` coordinates pointing from `panel_a` toward `panel_b`.
    pub normal_a_to_b: Vec3,
    /// Representative world-space contact point (mm).
    pub contact_point: Point3,
    /// Surface separation in mm (`0.0` = flush contact).
    pub gap_mm: f64,
}

/// Static volumetric intersection (hard collision) between two solid panels.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HardClash {
    /// First intersecting panel.
    pub panel_a: PanelId,
    /// Second intersecting panel.
    pub panel_b: PanelId,
    /// Maximum overlap depth in millimeters (`> CLASH_THRESHOLD_MM`).
    pub penetration_mm: f64,
    /// Representative world-space clash point (mm).
    pub clash_point: Point3,
    /// Unit separating normal from `panel_a` toward `panel_b`.
    pub normal_a_to_b: Vec3,
}

/// Derived edge-banding exposure along one perimeter segment of a panel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EdgeCoverage {
    /// Owner panel.
    pub panel_id: PanelId,
    /// Stable perimeter segment identifier.
    pub segment_id: SegmentId,
    /// Total geometric length of the segment (mm).
    pub total_length_mm: f64,
    /// Exposed 1D intervals not covered by any contacting panel (mm).
    pub exposed_intervals: Vec<Interval1D>,
    /// Effective edge-banding length according to the scene's [`EdgePolicy`] (mm).
    pub effective_band_length_mm: f64,
}

/// Warning emitted when a panel inside a multi-panel [`crate::Cluster`] has zero physical
/// contacts with any other panel in the same cluster (floating/disconnected part).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DisconnectedClusterPanel {
    /// Owning cluster handle.
    pub cluster_id: ClusterId,
    /// Panel that does not touch any sibling inside the cluster.
    pub panel_id: PanelId,
}

/// Complete derived topological and validation snapshot computed from a [`Scene`].
#[derive(Debug, Clone, Default)]
pub struct DerivedSceneState {
    /// All flush physical contacts between panel pairs.
    pub contacts: Vec<FaceContact>,
    /// All static volumetric intersections (`HardClash`).
    pub clashes: Vec<HardClash>,
    /// Interval-based edge coverage for all panel perimeter segments.
    pub edge_coverage: Vec<EdgeCoverage>,
    /// Panels inside a cluster that do not touch any other panel in that cluster.
    pub disconnected_cluster_panels: Vec<DisconnectedClusterPanel>,
}

impl DerivedSceneState {
    /// Recomputes contacts, static clashes, and interval edge coverage for the entire scene.
    #[must_use]
    pub fn compute(scene: &Scene) -> Self {
        let mut contacts = Vec::new();
        let mut clashes = Vec::new();

        // Precompute world OBBs and AABBs for fast broad-phase culling.
        let mut entries = Vec::with_capacity(scene.panels.len());
        for (id, panel) in &scene.panels {
            if let Some(obb) = panel.obb(&scene.catalog) {
                let aabb = obb.world_aabb();
                let z_axis = panel.transform.rotation * Vec3::z();
                entries.push((id, panel, obb, aabb, z_axis));
            }
        }

        let n = entries.len();
        for i in 0..n {
            let (id_a, _, ref obb_a, ref aabb_a, z_a) = entries[i];
            for j in (i + 1)..n {
                let (id_b, _, ref obb_b, ref aabb_b, z_b) = entries[j];

                // Broad-phase AABB test expanded by CONTACT_TOLERANCE_MM
                let expanded_min = aabb_a.min.coords - Vec3::repeat(CONTACT_TOLERANCE_MM);
                let expanded_max = aabb_a.max.coords + Vec3::repeat(CONTACT_TOLERANCE_MM);
                if aabb_b.max.x < expanded_min.x
                    || aabb_b.min.x > expanded_max.x
                    || aabb_b.max.y < expanded_min.y
                    || aabb_b.min.y > expanded_max.y
                    || aabb_b.max.z < expanded_min.z
                    || aabb_b.min.z > expanded_max.z
                {
                    continue;
                }

                if let Some(res) = ColliderAdapter::contact_obb(obb_a, obb_b, CONTACT_TOLERANCE_MM) {
                    let mid_pt = Point3::from((res.point_a.coords + res.point_b.coords) * 0.5);
                    if res.distance < -CLASH_THRESHOLD_MM {
                        clashes.push(HardClash {
                            panel_a: id_a,
                            panel_b: id_b,
                            penetration_mm: -res.distance,
                            clash_point: mid_pt,
                            normal_a_to_b: res.normal,
                        });
                    } else if res.distance <= CONTACT_TOLERANCE_MM {
                        let align_a = res.normal.dot(&z_a).abs();
                        let align_b = res.normal.dot(&z_b).abs();
                        let kind = if align_a > 0.9 && align_b > 0.9 {
                            ContactKind::FaceToFace
                        } else if align_a > 0.9 || align_b > 0.9 {
                            ContactKind::EdgeToFace
                        } else {
                            ContactKind::EdgeToEdge
                        };

                        contacts.push(FaceContact {
                            panel_a: id_a,
                            panel_b: id_b,
                            kind,
                            normal_a_to_b: res.normal,
                            contact_point: mid_pt,
                            gap_mm: res.distance.max(0.0),
                        });
                    }
                }
            }
        }

        // Compute interval-based edge coverage for every straight segment of every panel.
        let mut edge_coverage = Vec::new();
        for &(panel_id, panel, _, _, _) in &entries {
            let neighbors: Vec<PanelId> = contacts
                .iter()
                .filter_map(|c| {
                    if c.panel_a == panel_id {
                        Some(c.panel_b)
                    } else if c.panel_b == panel_id {
                        Some(c.panel_a)
                    } else {
                        None
                    }
                })
                .collect();

            for seg in &panel.geometry.contour.segments {
                let seg_len = seg.length();
                if seg_len <= 1e-6 {
                    continue;
                }
                let Some(full_iv) = Interval1D::new(0.0, seg_len) else {
                    continue;
                };
                let mut exposed = vec![full_iv];

                // Only subtract covered intervals on straight segments
                if seg.bulge.abs() <= 1e-6 && !neighbors.is_empty() {
                    let p0_w = panel.transform * Point3::new(seg.start.x, seg.start.y, 0.0);
                    let p1_w = panel.transform * Point3::new(seg.end.x, seg.end.y, 0.0);
                    let seg_dir = (p1_w - p0_w) / seg_len;
                    let mid_w = Point3::from((p0_w.coords + p1_w.coords) * 0.5);

                    for &other_id in &neighbors {
                        if let Some((_, _, other_obb, _, _)) =
                            entries.iter().find(|e| e.0 == other_id)
                        {
                            // Project the neighbor OBB onto the segment line if it is close to the edge
                            let local_mid = other_obb.transform.inverse_transform_point(&mid_w);
                            let dx = (local_mid.x.abs() - other_obb.half_extents.x).max(0.0);
                            let dy = (local_mid.y.abs() - other_obb.half_extents.y).max(0.0);
                            let dz = (local_mid.z.abs() - other_obb.half_extents.z).max(0.0);
                            let dist_sq = dx * dx + dy * dy + dz * dz;
                            if dist_sq <= (CONTACT_TOLERANCE_MM + 2.0).powi(2) {
                                // Project all 8 corners of neighbor OBB onto segment axis [0..seg_len]
                                let he = other_obb.half_extents;
                                let mut t_min = f64::INFINITY;
                                let mut t_max = f64::NEG_INFINITY;
                                for sx in [-1.0, 1.0] {
                                    for sy in [-1.0, 1.0] {
                                        for sz in [-1.0, 1.0] {
                                            let corner = other_obb.transform
                                                * Point3::new(sx * he.x, sy * he.y, sz * he.z);
                                            let t = (corner - p0_w).dot(&seg_dir);
                                            t_min = t_min.min(t);
                                            t_max = t_max.max(t);
                                        }
                                    }
                                }
                                if let Some(covered) = Interval1D::new(
                                    t_min.clamp(0.0, seg_len),
                                    t_max.clamp(0.0, seg_len),
                                ) && covered.len() > 1e-3
                                {
                                    let mut next_exposed = Vec::new();
                                    for iv in exposed {
                                        next_exposed.extend(iv.subtract_all(&[covered]));
                                    }
                                    exposed = next_exposed;
                                }
                            }
                        }
                    }
                }

                let exposed_sum: f64 = exposed.iter().map(Interval1D::len).sum();
                let effective_band_length_mm = match scene.edge_policy {
                    EdgePolicy::MachineThroughFeed => {
                        if exposed_sum > 0.5 {
                            seg_len
                        } else {
                            0.0
                        }
                    }
                    EdgePolicy::ExactInterval => exposed_sum,
                };

                edge_coverage.push(EdgeCoverage {
                    panel_id,
                    segment_id: seg.id,
                    total_length_mm: seg_len,
                    exposed_intervals: exposed,
                    effective_band_length_mm,
                });
            }
        }

        // Detect panels inside a multi-panel cluster that touch no other panel in the same cluster.
        let mut disconnected_cluster_panels = Vec::new();
        for (cid, _) in &scene.clusters {
            let members = scene.collect_cluster_panels(cid);
            if members.len() < 2 {
                continue;
            }
            for &pid in &members {
                let touches_sibling = contacts.iter().any(|c| {
                    (c.panel_a == pid && members.contains(&c.panel_b))
                        || (c.panel_b == pid && members.contains(&c.panel_a))
                }) || clashes.iter().any(|c| {
                    (c.panel_a == pid && members.contains(&c.panel_b))
                        || (c.panel_b == pid && members.contains(&c.panel_a))
                });
                if !touches_sibling {
                    disconnected_cluster_panels.push(DisconnectedClusterPanel {
                        cluster_id: cid,
                        panel_id: pid,
                    });
                }
            }
        }

        Self {
            contacts,
            clashes,
            edge_coverage,
            disconnected_cluster_panels,
        }
    }

    /// Returns all contacts involving `panel_id`.
    pub fn contacts_for(&self, panel_id: PanelId) -> impl Iterator<Item = &FaceContact> {
        self.contacts
            .iter()
            .filter(move |c| c.panel_a == panel_id || c.panel_b == panel_id)
    }

    /// Returns `true` if `panel_id` is currently involved in any static [`HardClash`].
    #[must_use]
    pub fn is_clashing(&self, panel_id: PanelId) -> bool {
        self.clashes
            .iter()
            .any(|c| c.panel_a == panel_id || c.panel_b == panel_id)
    }

    /// Returns `true` if `a` and `b` physically touch (`FaceContact`) or overlap (`HardClash`).
    #[must_use]
    pub fn are_touching(&self, a: PanelId, b: PanelId) -> bool {
        self.contacts
            .iter()
            .any(|c| (c.panel_a == a && c.panel_b == b) || (c.panel_a == b && c.panel_b == a))
            || self
                .clashes
                .iter()
                .any(|c| (c.panel_a == a && c.panel_b == b) || (c.panel_a == b && c.panel_b == a))
    }

    /// Splits `panels` into connected components over the physical contact graph (BFS).
    ///
    /// A valid cluster must form a single connected component (`len() == 1`).
    #[must_use]
    pub fn connected_components(&self, panels: &[PanelId]) -> Vec<Vec<PanelId>> {
        let mut visited = vec![false; panels.len()];
        let mut components = Vec::new();

        for start in 0..panels.len() {
            if visited[start] {
                continue;
            }
            visited[start] = true;
            let mut queue = vec![start];
            let mut comp = Vec::new();
            while let Some(idx) = queue.pop() {
                let cur = panels[idx];
                comp.push(cur);
                for (next_idx, &other) in panels.iter().enumerate() {
                    if !visited[next_idx] && self.are_touching(cur, other) {
                        visited[next_idx] = true;
                        queue.push(next_idx);
                    }
                }
            }
            components.push(comp);
        }
        components
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::EntityMeta;
    use crate::material::{GrainDirection, SheetMaterial};
    use crate::panel::Panel;
    use antares_geom::{Isometry3, Quat, Vec3};

    fn test_scene_with_material() -> (Scene, crate::ids::MaterialId) {
        let mut scene = Scene::new("ContactTest");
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
        (scene, mat)
    }

    #[test]
    fn detects_edge_to_face_contact_and_interval_edge_coverage() {
        let (mut scene, mat) = test_scene_with_material();
        scene.edge_policy = EdgePolicy::ExactInterval;

        // Horizontal bottom panel: 600 x 400 x 18 centered at (0, 0, 9)
        let bottom = Panel::new_rectangle(
            "Дно",
            600.0,
            400.0,
            mat,
            Isometry3::translation(0.0, 0.0, 9.0),
        );
        // Right vertical side wall: 700 (Z) x 400 (Y) x 18 (X), flush against right edge x=+300 -> center at x=309, z=350
        let rot_y90 = Quat::from_axis_angle(&Vec3::y_axis(), std::f64::consts::FRAC_PI_2);
        let right_side = Panel::new_rectangle(
            "Боковина правая",
            700.0,
            400.0,
            mat,
            Isometry3::from_parts(Vec3::new(309.0, 0.0, 350.0).into(), rot_y90),
        );

        assert!(bottom.is_ok() && right_side.is_ok());
        if let (Ok(bottom), Ok(right_side)) = (bottom, right_side) {
            let id_b = scene.insert_panel(bottom);
            let _id_r = scene.insert_panel(right_side);

            let derived = DerivedSceneState::compute(&scene);
            assert!(derived.clashes.is_empty(), "flush panels must not clash");
            assert_eq!(derived.contacts.len(), 1);
            assert_eq!(derived.contacts[0].kind, ContactKind::EdgeToFace);

            // Segment 1 (right edge of bottom panel, x = +300) should be fully covered by right_side!
            let covered_edges = derived
                .edge_coverage
                .iter()
                .filter(|e| e.panel_id == id_b && e.effective_band_length_mm < 1.0)
                .count();
            assert_eq!(covered_edges, 1);
        }
    }

    #[test]
    fn detects_hard_clash_on_overlapping_panels() {
        let (mut scene, mat) = test_scene_with_material();
        let p1 = Panel::new_rectangle("P1", 600.0, 400.0, mat, Isometry3::translation(0.0, 0.0, 9.0));
        let p2 = Panel::new_rectangle("P2", 600.0, 400.0, mat, Isometry3::translation(50.0, 0.0, 9.0));
        assert!(p1.is_ok() && p2.is_ok());
        if let (Ok(p1), Ok(p2)) = (p1, p2) {
            scene.insert_panel(p1);
            scene.insert_panel(p2);
            let derived = DerivedSceneState::compute(&scene);
            assert_eq!(derived.clashes.len(), 1);
            assert!(derived.clashes[0].penetration_mm > 10.0);
        }
    }
}
