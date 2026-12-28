//! 3D collision and contact detection adapter backed by `parry3d-f64` SAT (`Cuboid`-vs-`Cuboid`).
//!
//! Uses `parry3d_f64::query::sat` for exact `f64` OBB separation even when furniture panels
//! share coplanar faces.

use parry3d_f64::query::sat;
use parry3d_f64::shape::Cuboid;
use serde::{Deserialize, Serialize};

use crate::math::{Isometry3, Obb3, Point3, Vec3};
use crate::scalar::EPSILON;

/// Information about a penetration (hard clash) between two 3D bodies.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PenetrationInfo {
    /// Penetration depth in millimeters (positive when overlapping).
    pub depth: f64,
    /// Approximate contact/overlap point in world coordinates (mm).
    pub point: Point3,
    /// Unit separation normal pointing from body A toward body B.
    pub normal: Vec3,
}

/// Contact patch between two touching bodies (used for cluster auto-constraints).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ContactManifold {
    /// Contact point on body A (mm).
    pub point_a: Point3,
    /// Contact point on body B (mm).
    pub point_b: Point3,
    /// Unit contact normal pointing from A to B.
    pub normal: Vec3,
    /// Signed distance (`<= 0` means touching or penetrating).
    pub distance: f64,
}

/// Stateless adapter over `parry3d-f64` collision queries.
pub struct ColliderAdapter;

impl ColliderAdapter {
    /// Tests two oriented bounding boxes (`Obb3`) for contact within `prediction` tolerance (mm)
    /// using exact `parry3d-f64` Separating Axis Theorem (SAT).
    #[must_use]
    pub fn contact_obb(a: &Obb3, b: &Obb3, prediction: f64) -> Option<ContactManifold> {
        let shape_a = Cuboid::new(a.half_extents);
        let shape_b = Cuboid::new(b.half_extents);

        let pos12 = a.transform.inv_mul(&b.transform);
        let pos21 = pos12.inverse();

        let (sep_a, norm_a) =
            sat::cuboid_cuboid_find_local_separating_normal_oneway(&shape_a, &shape_b, &pos12);
        let (sep_b, norm_b) =
            sat::cuboid_cuboid_find_local_separating_normal_oneway(&shape_b, &shape_a, &pos21);
        let (sep_e, norm_e) =
            sat::cuboid_cuboid_find_local_separating_edge_twoway(&shape_a, &shape_b, &pos12);

        let mut best_sep = sep_a;
        let mut best_normal_world = a.transform.rotation * norm_a;

        if sep_b > best_sep {
            best_sep = sep_b;
            best_normal_world = -(b.transform.rotation * norm_b);
        }
        if sep_e > best_sep {
            best_sep = sep_e;
            best_normal_world = a.transform.rotation * norm_e;
        }

        if best_sep > prediction {
            return None;
        }

        let center_a = a.transform.translation.vector;
        let center_b = b.transform.translation.vector;
        let mid = Point3::from((center_a + center_b) * 0.5);

        Some(ContactManifold {
            point_a: mid,
            point_b: mid,
            normal: best_normal_world,
            distance: best_sep,
        })
    }

    /// Returns penetration details if two oriented boxes strictly overlap beyond `tolerance` (mm).
    #[must_use]
    pub fn penetration_obb(a: &Obb3, b: &Obb3, tolerance: f64) -> Option<PenetrationInfo> {
        let manifold = Self::contact_obb(a, b, EPSILON)?;
        let depth = -manifold.distance;
        if depth > tolerance {
            Some(PenetrationInfo {
                depth,
                point: Point3::from((manifold.point_a.coords + manifold.point_b.coords) * 0.5),
                normal: manifold.normal,
            })
        } else {
            None
        }
    }

    /// Helper to build an [`Obb3`] centered at `transform` from dimensions (`length, width, thickness`).
    #[must_use]
    pub fn obb_from_dims(
        transform: Isometry3,
        length: f64,
        width: f64,
        thickness: f64,
    ) -> Obb3 {
        Obb3 {
            transform,
            half_extents: Vec3::new(length * 0.5, width * 0.5, thickness * 0.5),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scalar::approx_eq;

    #[test]
    fn detects_overlapping_obbs_with_exact_sat_depth() {
        let a = ColliderAdapter::obb_from_dims(Isometry3::identity(), 100.0, 100.0, 18.0);
        let b = ColliderAdapter::obb_from_dims(
            Isometry3::translation(50.0, 0.0, 0.0),
            100.0,
            100.0,
            18.0,
        );
        let pen = ColliderAdapter::penetration_obb(&a, &b, 0.01);
        assert!(pen.is_some());
        if let Some(pen) = pen {
            assert!(approx_eq(pen.depth, 18.0));
        }
    }

    #[test]
    fn touching_obbs_are_contact_not_penetration() {
        let a = ColliderAdapter::obb_from_dims(Isometry3::identity(), 100.0, 100.0, 18.0);
        let b = ColliderAdapter::obb_from_dims(
            Isometry3::translation(100.0, 0.0, 0.0),
            100.0,
            100.0,
            18.0,
        );
        assert!(ColliderAdapter::contact_obb(&a, &b, 0.1).is_some());
        assert!(ColliderAdapter::penetration_obb(&a, &b, 0.01).is_none());
    }
}
