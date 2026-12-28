//! Computational geometry kernel (`f64`) for the Antares Furniture CAD system.
//!
//! - Units: millimeters (`f64`) and radians (`f64`)
//! - World coordinates: `Z-up` (`XY` horizontal floor, `Z` vertical height)
//! - Panel-local coordinates: centered at `(0, 0, 0)`

pub mod collision;
pub mod contour;
pub mod error;
pub mod math;
pub mod scalar;
pub mod triangulation;

pub use collision::{ColliderAdapter, ContactManifold, PenetrationInfo};
pub use contour::{Contour2D, ContourSegment, PolygonWithHoles, SegmentId};
pub use error::GeomError;
pub use math::{Aabb3, Isometry3, Obb3, Plane3D, Point2, Point3, Quat, Ray3, Vec2, Vec3};
pub use scalar::{ANGLE_EPSILON, EPSILON, Interval1D, approx_eq, approx_zero};
pub use triangulation::{Mesh2D, Mesh3D, PrismTriangulator, Triangulator};
