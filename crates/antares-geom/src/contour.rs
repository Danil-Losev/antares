//! 2D contour representation with line segments and circular arcs (`bulge`).
//!
//! All panel outer contours are centered at local `(0, 0)` (mm).

use std::f64::consts::PI;

use serde::{Deserialize, Serialize};

use crate::error::GeomError;
use crate::math::{Point2, Vec2};
use crate::scalar::{EPSILON, approx_zero};

/// Stable semantic identifier for a perimeter segment of a panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct SegmentId(pub u32);

/// A single directed segment of a 2D contour.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ContourSegment {
    /// Stable identifier of this segment.
    pub id: SegmentId,
    /// Start point in panel-local 2D coordinates (mm).
    pub start: Point2,
    /// End point in panel-local 2D coordinates (mm).
    pub end: Point2,
    /// Circular arc bulge factor (`tan(included_angle / 4)`).
    /// `0.0` denotes a straight line segment; positive = CCW arc, negative = CW arc.
    pub bulge: f64,
}

impl ContourSegment {
    /// Creates a straight line segment.
    #[must_use]
    pub fn line(id: SegmentId, start: Point2, end: Point2) -> Self {
        Self {
            id,
            start,
            end,
            bulge: 0.0,
        }
    }

    /// Creates a circular arc segment defined by its `bulge` factor.
    #[must_use]
    pub fn arc(id: SegmentId, start: Point2, end: Point2, bulge: f64) -> Self {
        Self {
            id,
            start,
            end,
            bulge,
        }
    }

    /// Returns `true` if the segment is straight (`|bulge| <= EPSILON`).
    #[inline]
    #[must_use]
    pub fn is_line(&self) -> bool {
        approx_zero(self.bulge)
    }

    /// Returns the arc length (or chord length for lines) in millimeters.
    #[must_use]
    pub fn length(&self) -> f64 {
        let chord = (self.end - self.start).norm();
        if self.is_line() || chord <= EPSILON {
            return chord;
        }
        let theta = 4.0 * self.bulge.abs().atan();
        let radius = chord / (2.0 * (theta * 0.5).sin());
        radius * theta
    }

    /// Samples the segment into 2D points (excluding `self.end`, so consecutive segments join cleanly).
    #[must_use]
    pub fn sample_points(&self, max_chord_error_mm: f64) -> Vec<Point2> {
        if self.is_line() {
            return vec![self.start];
        }
        let chord_vec = self.end - self.start;
        let chord = chord_vec.norm();
        if chord <= EPSILON {
            return vec![self.start];
        }
        let theta = 4.0 * self.bulge.atan();
        let half_theta = theta.abs() * 0.5;
        let radius = chord / (2.0 * half_theta.sin());
        let sagitta_tol = max_chord_error_mm.max(0.05);
        let step_angle = if radius > sagitta_tol {
            2.0 * (1.0 - sagitta_tol / radius).clamp(-1.0, 1.0).acos()
        } else {
            PI / 8.0
        };
        let steps = ((theta.abs() / step_angle.max(0.05)).ceil() as usize).clamp(4, 128);

        let mid = Point2::from((self.start.coords + self.end.coords) * 0.5);
        let perp = Vec2::new(-chord_vec.y, chord_vec.x) / chord;
        let apothem = radius * half_theta.cos();
        let sign = if self.bulge >= 0.0 { 1.0 } else { -1.0 };
        let center_sign = if self.bulge.abs() <= 1.0 { sign } else { -sign };
        let center = mid + perp * (apothem * center_sign);
        let start_angle = (self.start.y - center.y).atan2(self.start.x - center.x);

        let mut pts = Vec::with_capacity(steps);
        for i in 0..steps {
            let frac = (i as f64) / (steps as f64);
            let a = start_angle + theta * frac;
            pts.push(Point2::new(
                center.x + radius * a.cos(),
                center.y + radius * a.sin(),
            ));
        }
        pts
    }
}

/// A closed 2D contour (outer boundary or internal cutout).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Contour2D {
    /// Ordered list of segments forming a closed loop.
    pub segments: Vec<ContourSegment>,
}

impl Contour2D {
    /// Constructs a rectangular contour centered at `(0, 0)` with dimensions `length × width` (mm).
    ///
    /// Semantic segment IDs:
    /// - `0`: Bottom (`Y = -width/2`, along +X)
    /// - `1`: Right (`X = +length/2`, along +Y)
    /// - `2`: Top (`Y = +width/2`, along -X)
    /// - `3`: Left (`X = -length/2`, along -Y)
    pub fn rectangle(length: f64, width: f64) -> Result<Self, GeomError> {
        validate_positive("length", length)?;
        validate_positive("width", width)?;
        let hx = length * 0.5;
        let hy = width * 0.5;
        let p0 = Point2::new(-hx, -hy);
        let p1 = Point2::new(hx, -hy);
        let p2 = Point2::new(hx, hy);
        let p3 = Point2::new(-hx, hy);
        Ok(Self {
            segments: vec![
                ContourSegment::line(SegmentId(0), p0, p1),
                ContourSegment::line(SegmentId(1), p1, p2),
                ContourSegment::line(SegmentId(2), p2, p3),
                ContourSegment::line(SegmentId(3), p3, p0),
            ],
        })
    }

    /// Constructs a circular contour centered at `(0, 0)` as two 180° CCW arcs (`bulge = 1.0`).
    pub fn circle(diameter: f64) -> Result<Self, GeomError> {
        validate_positive("diameter", diameter)?;
        let r = diameter * 0.5;
        let left = Point2::new(-r, 0.0);
        let right = Point2::new(r, 0.0);
        Ok(Self {
            segments: vec![
                ContourSegment::arc(SegmentId(0), left, right, 1.0),
                ContourSegment::arc(SegmentId(1), right, left, 1.0),
            ],
        })
    }

    /// Constructs an oval (ellipse) contour centered at `(0, 0)` approximated with smooth segments.
    pub fn oval(length: f64, width: f64) -> Result<Self, GeomError> {
        validate_positive("length", length)?;
        validate_positive("width", width)?;
        let rx = length * 0.5;
        let ry = width * 0.5;
        let count: u32 = 48;
        let mut segments = Vec::with_capacity(count as usize);
        for i in 0..count {
            let a0 = 2.0 * PI * f64::from(i) / f64::from(count);
            let a1 = 2.0 * PI * f64::from((i + 1) % count) / f64::from(count);
            let p0 = Point2::new(rx * a0.cos(), ry * a0.sin());
            let p1 = Point2::new(rx * a1.cos(), ry * a1.sin());
            segments.push(ContourSegment::line(SegmentId(i), p0, p1));
        }
        Ok(Self { segments })
    }

    /// Constructs a regular N-sided polygon centered at `(0, 0)`.
    pub fn regular_polygon(sides: u32, radius: f64) -> Result<Self, GeomError> {
        if sides < 3 {
            return Err(GeomError::InvalidDimension {
                name: "sides",
                value: f64::from(sides),
            });
        }
        validate_positive("radius", radius)?;
        let mut segments = Vec::with_capacity(sides as usize);
        for i in 0..sides {
            let a0 = 2.0 * PI * f64::from(i) / f64::from(sides);
            let a1 = 2.0 * PI * f64::from((i + 1) % sides) / f64::from(sides);
            let p0 = Point2::new(radius * a0.cos(), radius * a0.sin());
            let p1 = Point2::new(radius * a1.cos(), radius * a1.sin());
            segments.push(ContourSegment::line(SegmentId(i), p0, p1));
        }
        Ok(Self { segments })
    }

    /// Tessellates the contour into a closed 2D polyline (mm).
    #[must_use]
    pub fn to_polyline(&self, max_chord_error_mm: f64) -> Vec<Point2> {
        let mut pts = Vec::with_capacity(self.segments.len() * 2);
        for seg in &self.segments {
            pts.extend(seg.sample_points(max_chord_error_mm));
        }
        pts
    }

    /// Total perimeter length in millimeters.
    #[must_use]
    pub fn perimeter(&self) -> f64 {
        self.segments.iter().map(ContourSegment::length).sum()
    }

    /// Signed area of the tessellated contour in mm² (positive = CCW, negative = CW).
    #[must_use]
    pub fn signed_area(&self) -> f64 {
        let pts = self.to_polyline(0.25);
        if pts.len() < 3 {
            return 0.0;
        }
        let mut sum = 0.0;
        for i in 0..pts.len() {
            let a = pts[i];
            let b = pts[(i + 1) % pts.len()];
            sum += a.x * b.y - b.x * a.y;
        }
        sum * 0.5
    }

    /// Axis-aligned 2D bounding box `(min, max)` of the contour in millimeters.
    #[must_use]
    pub fn bounds_2d(&self) -> Option<(Point2, Point2)> {
        let pts = self.to_polyline(0.25);
        let first = *pts.first()?;
        let mut min = first;
        let mut max = first;
        for p in pts {
            min.x = min.x.min(p.x);
            min.y = min.y.min(p.y);
            max.x = max.x.max(p.x);
            max.y = max.y.max(p.y);
        }
        Some((min, max))
    }

    /// Computes an equidistant offset of the contour by `delta` mm (positive = outward, negative = inward).
    pub fn offset(&self, delta: f64) -> Result<Self, GeomError> {
        if self.segments.is_empty() {
            return Err(GeomError::UnclosedContour(0));
        }
        if approx_zero(delta) {
            return Ok(self.clone());
        }
        Err(GeomError::OffsetFailed {
            delta,
            reason: "general contour offset solver scheduled for Slice 3".to_owned(),
        })
    }
}

fn validate_positive(name: &'static str, value: f64) -> Result<(), GeomError> {
    if !value.is_finite() || value <= EPSILON {
        Err(GeomError::InvalidDimension { name, value })
    } else {
        Ok(())
    }
}

/// A 2D polygon composed of one outer boundary and zero or more internal holes (cutouts).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PolygonWithHoles {
    /// Outer boundary contour (CCW).
    pub outer: Contour2D,
    /// Internal through-cutout contours (CW).
    pub holes: Vec<Contour2D>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scalar::approx_eq;

    #[test]
    fn rectangle_perimeter_and_area() {
        let rect = Contour2D::rectangle(800.0, 400.0);
        assert!(rect.is_ok());
        if let Ok(rect) = rect {
            assert!(approx_eq(rect.perimeter(), 2400.0));
            assert!(approx_eq(rect.signed_area(), 320_000.0));
        }
    }

    #[test]
    fn circle_perimeter_and_bounds() {
        let c = Contour2D::circle(200.0);
        assert!(c.is_ok());
        if let Ok(c) = c {
            assert!((c.perimeter() - 200.0 * PI).abs() < 1e-4);
            if let Some((min, max)) = c.bounds_2d() {
                assert!((max.x - min.x - 200.0).abs() < 1.0);
                assert!((max.y - min.y - 200.0).abs() < 1.0);
            }
        }
    }

    #[test]
    fn oval_bounds_match_axes() {
        let o = Contour2D::oval(600.0, 300.0);
        assert!(o.is_ok());
        if let Ok(o) = o
            && let Some((min, max)) = o.bounds_2d()
        {
            assert!((max.x - min.x - 600.0).abs() < 1.0);
            assert!((max.y - min.y - 300.0).abs() < 1.0);
        }
    }
}
