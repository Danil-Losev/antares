//! Core 2D/3D linear algebra primitives in `f64` (millimeters & radians, `Z-up` world).

use nalgebra as na;
use serde::{Deserialize, Serialize};

use crate::scalar::EPSILON;

/// 2D point in millimeters (`f64`).
pub type Point2 = na::Point2<f64>;
/// 3D point in millimeters (`f64`).
pub type Point3 = na::Point3<f64>;
/// 2D vector in millimeters (`f64`).
pub type Vec2 = na::Vector2<f64>;
/// 3D vector in millimeters (`f64`).
pub type Vec3 = na::Vector3<f64>;
/// Unit quaternion representing 3D orientation without gimbal lock (`f64`).
pub type Quat = na::UnitQuaternion<f64>;
/// Rigid 3D transformation (translation in mm + unit quaternion rotation).
pub type Isometry3 = na::Isometry3<f64>;

/// An oriented 3D plane defined by an origin point and a unit normal vector.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Plane3D {
    /// A point lying on the plane (mm).
    pub origin: Point3,
    /// Unit normal vector of the plane.
    pub normal: Vec3,
}

impl Plane3D {
    /// Constructs a plane by normalizing `normal`. Returns `None` if `normal` is near zero.
    #[must_use]
    pub fn new(origin: Point3, normal: Vec3) -> Option<Self> {
        let len = normal.norm();
        if len > EPSILON {
            Some(Self {
                origin,
                normal: normal / len,
            })
        } else {
            None
        }
    }

    /// Signed distance from `point` to the plane in millimeters.
    #[inline]
    #[must_use]
    pub fn signed_distance(&self, point: &Point3) -> f64 {
        (point - self.origin).dot(&self.normal)
    }
}

/// Axis-aligned 3D bounding box (`f64`, millimeters).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Aabb3 {
    /// Minimum corner coordinates.
    pub min: Point3,
    /// Maximum corner coordinates.
    pub max: Point3,
}

impl Aabb3 {
    /// Creates an AABB from minimum and maximum corners.
    #[must_use]
    pub fn new(min: Point3, max: Point3) -> Self {
        Self { min, max }
    }

    /// Returns the dimensions (`dx, dy, dz`) of the bounding box in millimeters.
    #[inline]
    #[must_use]
    pub fn extents(&self) -> Vec3 {
        self.max - self.min
    }

    /// Returns `true` if `self` overlaps `other` within [`EPSILON`].
    #[must_use]
    pub fn intersects(&self, other: &Self) -> bool {
        self.min.x <= other.max.x + EPSILON
            && self.max.x >= other.min.x - EPSILON
            && self.min.y <= other.max.y + EPSILON
            && self.max.y >= other.min.y - EPSILON
            && self.min.z <= other.max.z + EPSILON
            && self.max.z >= other.min.z - EPSILON
    }
}

/// Oriented 3D bounding box (`f64`, millimeters) centered at `transform.translation`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Obb3 {
    /// World transform of the box center.
    pub transform: Isometry3,
    /// Half-extents along local X, Y, Z axes (mm).
    pub half_extents: Vec3,
}

impl Obb3 {
    /// Computes the tight world-space axis-aligned bounding box ([`Aabb3`]) enclosing this OBB.
    #[must_use]
    pub fn world_aabb(&self) -> Aabb3 {
        let rot = self.transform.rotation.to_rotation_matrix();
        let m = rot.matrix();
        let he = self.half_extents;
        let rx = m[(0, 0)].abs() * he.x + m[(0, 1)].abs() * he.y + m[(0, 2)].abs() * he.z;
        let ry = m[(1, 0)].abs() * he.x + m[(1, 1)].abs() * he.y + m[(1, 2)].abs() * he.z;
        let rz = m[(2, 0)].abs() * he.x + m[(2, 1)].abs() * he.y + m[(2, 2)].abs() * he.z;
        let c = self.transform.translation.vector;
        let r = Vec3::new(rx, ry, rz);
        Aabb3::new(Point3::from(c - r), Point3::from(c + r))
    }
}

/// 3D ray for picking and intersection queries.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Ray3 {
    /// Ray origin (mm).
    pub origin: Point3,
    /// Unit ray direction.
    pub direction: Vec3,
}

impl Ray3 {
    /// Evaluates the point along the ray at distance `t` (`origin + direction * t`).
    #[inline]
    #[must_use]
    pub fn point_at(&self, t: f64) -> Point3 {
        self.origin + self.direction * t
    }

    /// Intersects `self` with an [`Obb3`], returning the positive hit distance `t` (mm) if hit.
    #[must_use]
    pub fn intersect_obb(&self, obb: &Obb3) -> Option<f64> {
        let inv = obb.transform.inverse();
        let local_origin = inv.transform_point(&self.origin);
        let local_dir = inv.transform_vector(&self.direction);
        let mut t_min = 0.0_f64;
        let mut t_max = f64::INFINITY;

        for axis in 0..3 {
            let half = obb.half_extents[axis];
            let o = local_origin[axis];
            let d = local_dir[axis];
            if d.abs() <= EPSILON {
                if o < -half || o > half {
                    return None;
                }
            } else {
                let inv_d = 1.0 / d;
                let mut t1 = (-half - o) * inv_d;
                let mut t2 = (half - o) * inv_d;
                if t1 > t2 {
                    std::mem::swap(&mut t1, &mut t2);
                }
                t_min = t_min.max(t1);
                t_max = t_max.min(t2);
                if t_min > t_max {
                    return None;
                }
            }
        }
        if t_max >= 0.0 { Some(t_min) } else { None }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scalar::approx_eq;

    #[test]
    fn ray_hits_centered_obb() {
        let obb = Obb3 {
            transform: Isometry3::translation(0.0, 0.0, 0.0),
            half_extents: Vec3::new(400.0, 250.0, 9.0),
        };
        let ray = Ray3 {
            origin: Point3::new(0.0, 0.0, 500.0),
            direction: Vec3::new(0.0, 0.0, -1.0),
        };
        let hit = ray.intersect_obb(&obb);
        assert!(hit.is_some());
        if let Some(t) = hit {
            assert!(approx_eq(t, 491.0));
        }
    }
}
