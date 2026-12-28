//! Floating-point tolerances (`f64`) and 1D interval algebra.

use serde::{Deserialize, Serialize};

/// Linear tolerance in millimeters (`1e-6` mm = 1 nanometer).
pub const EPSILON: f64 = 1e-6;

/// Angular tolerance in radians.
pub const ANGLE_EPSILON: f64 = 1e-7;

/// Returns `true` if `a` and `b` are within [`EPSILON`].
#[inline]
#[must_use]
pub fn approx_eq(a: f64, b: f64) -> bool {
    (a - b).abs() <= EPSILON
}

/// Returns `true` if `value` is within [`EPSILON`] of zero.
#[inline]
#[must_use]
pub fn approx_zero(value: f64) -> bool {
    value.abs() <= EPSILON
}

/// A closed 1D interval `[start, end]` in millimeters, used for partial edge banding
/// and contact overlap calculations.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Interval1D {
    /// Start coordinate along the edge (mm).
    pub start: f64,
    /// End coordinate along the edge (mm), always `>= start`.
    pub end: f64,
}

impl Interval1D {
    /// Creates a normalized 1D interval if `end > start + EPSILON`.
    #[must_use]
    pub fn new(start: f64, end: f64) -> Option<Self> {
        if start.is_finite() && end.is_finite() && end - start > EPSILON {
            Some(Self { start, end })
        } else {
            None
        }
    }

    /// Length of the interval in millimeters.
    #[inline]
    #[must_use]
    pub fn len(&self) -> f64 {
        (self.end - self.start).max(0.0)
    }

    /// Returns `true` if the interval has zero effective length.
    #[inline]
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() <= EPSILON
    }

    /// Subtracts `covered` intervals from `self`, returning the remaining uncovered intervals
    /// sorted in ascending order.
    #[must_use]
    pub fn subtract_all(&self, covered: &[Self]) -> Vec<Self> {
        let mut remaining = vec![*self];
        for cut in covered {
            let mut next = Vec::with_capacity(remaining.len() + 1);
            for seg in remaining {
                if cut.end <= seg.start + EPSILON || cut.start >= seg.end - EPSILON {
                    next.push(seg);
                } else {
                    if cut.start > seg.start + EPSILON
                        && let Some(left) = Self::new(seg.start, cut.start)
                    {
                        next.push(left);
                    }
                    if cut.end < seg.end - EPSILON
                        && let Some(right) = Self::new(cut.end, seg.end)
                    {
                        next.push(right);
                    }
                }
            }
            remaining = next;
        }
        remaining
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subtract_middle_interval() {
        let full = Interval1D::new(0.0, 600.0);
        assert!(full.is_some());
        if let Some(full) = full
            && let Some(cut) = Interval1D::new(200.0, 400.0)
        {
            let parts = full.subtract_all(&[cut]);
            assert_eq!(parts.len(), 2);
            assert!(approx_eq(parts[0].start, 0.0));
            assert!(approx_eq(parts[0].end, 200.0));
            assert!(approx_eq(parts[1].start, 400.0));
            assert!(approx_eq(parts[1].end, 600.0));
        }
    }
}
