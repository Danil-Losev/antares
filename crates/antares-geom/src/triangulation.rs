//! 2D triangulation and 3D prism extrusion for furniture panels (`f64`, local center `(0, 0, 0)`).

use serde::{Deserialize, Serialize};

use crate::contour::PolygonWithHoles;
use crate::error::GeomError;
use crate::math::{Point2, Point3, Vec3};
use crate::scalar::EPSILON;

/// Triangulated 2D mesh in panel-local coordinates (`f64`, mm).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Mesh2D {
    /// Vertex positions (mm).
    pub vertices: Vec<Point2>,
    /// Triangle index triples.
    pub indices: Vec<[u32; 3]>,
}

/// Triangulated 3D mesh in panel-local `f64` coordinates (before GPU `f32` packing).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Mesh3D {
    /// Vertex positions (mm).
    pub vertices: Vec<Point3>,
    /// Per-vertex outward unit normals.
    pub normals: Vec<Vec3>,
    /// UV coordinates aligned with panel grain direction (in meters for consistent tiling).
    pub uvs: Vec<[f64; 2]>,
    /// Triangle index triples (CCW outward).
    pub indices: Vec<[u32; 3]>,
    /// Crisp wireframe contour edge segments for CAD edge overlay rendering.
    pub edge_lines: Vec<[Point3; 2]>,
}

/// Strategy trait for triangulating 2D polygons with holes and extruding panels.
pub trait Triangulator: Send + Sync {
    /// Triangulates a 2D polygon with optional internal cutouts.
    fn triangulate_2d(&self, poly: &PolygonWithHoles) -> Result<Mesh2D, GeomError>;

    /// Extrudes a 2D polygon along local `Z` by `thickness` (mm), centered on `Z = 0`.
    fn extrude_panel(&self, poly: &PolygonWithHoles, thickness: f64) -> Result<Mesh3D, GeomError>;
}

/// Baseline ear-clipping prism triangulator for Slice 1 (rectangles, circles, ovals, polygons).
#[derive(Debug, Default)]
pub struct PrismTriangulator;

impl Triangulator for PrismTriangulator {
    fn triangulate_2d(&self, poly: &PolygonWithHoles) -> Result<Mesh2D, GeomError> {
        let mut pts = poly.outer.to_polyline(0.25);
        if pts.len() < 3 {
            return Err(GeomError::UnclosedContour(pts.len()));
        }
        if signed_area_2d(&pts) < 0.0 {
            pts.reverse();
        }
        let indices = ear_clip_2d(&pts)?;
        Ok(Mesh2D {
            vertices: pts,
            indices,
        })
    }

    fn extrude_panel(&self, poly: &PolygonWithHoles, thickness: f64) -> Result<Mesh3D, GeomError> {
        if !thickness.is_finite() || thickness <= EPSILON {
            return Err(GeomError::InvalidDimension {
                name: "thickness",
                value: thickness,
            });
        }
        let mesh2d = self.triangulate_2d(poly)?;
        let n = mesh2d.vertices.len();
        let hz = thickness * 0.5;

        let mut vertices = Vec::with_capacity(n * 6);
        let mut normals = Vec::with_capacity(n * 6);
        let mut uvs = Vec::with_capacity(n * 6);
        let mut indices = Vec::with_capacity(mesh2d.indices.len() * 2 + n * 2);
        let mut edge_lines = Vec::with_capacity(n * 3);

        // 1. Top cap (+Z, front face)
        let top_base = 0_u32;
        for p in &mesh2d.vertices {
            vertices.push(Point3::new(p.x, p.y, hz));
            normals.push(Vec3::z());
            uvs.push([p.x / 1000.0, p.y / 1000.0]);
        }
        for &[a, b, c] in &mesh2d.indices {
            indices.push([top_base + a, top_base + b, top_base + c]);
        }

        // 2. Bottom cap (-Z, back face, reversed winding)
        let bot_base = u32::try_from(vertices.len()).unwrap_or(u32::MAX);
        for p in &mesh2d.vertices {
            vertices.push(Point3::new(p.x, p.y, -hz));
            normals.push(-Vec3::z());
            uvs.push([p.x / 1000.0, p.y / 1000.0]);
        }
        for &[a, b, c] in &mesh2d.indices {
            indices.push([bot_base + a, bot_base + c, bot_base + b]);
        }

        // 3. Side walls + crisp CAD perimeter edges
        for i in 0..n {
            let p0 = mesh2d.vertices[i];
            let p1 = mesh2d.vertices[(i + 1) % n];
            let edge = p1 - p0;
            let seg_len = edge.norm();
            if seg_len <= EPSILON {
                continue;
            }
            let normal = Vec3::new(edge.y / seg_len, -edge.x / seg_len, 0.0);

            let v0 = Point3::new(p0.x, p0.y, -hz);
            let v1 = Point3::new(p1.x, p1.y, -hz);
            let v2 = Point3::new(p1.x, p1.y, hz);
            let v3 = Point3::new(p0.x, p0.y, hz);

            let base = u32::try_from(vertices.len()).unwrap_or(u32::MAX);
            vertices.extend_from_slice(&[v0, v1, v2, v3]);
            normals.extend_from_slice(&[normal, normal, normal, normal]);
            uvs.extend_from_slice(&[
                [0.0, 0.0],
                [seg_len / 1000.0, 0.0],
                [seg_len / 1000.0, thickness / 1000.0],
                [0.0, thickness / 1000.0],
            ]);
            indices.push([base, base + 1, base + 2]);
            indices.push([base, base + 2, base + 3]);

            edge_lines.push([v3, v2]);
            edge_lines.push([v0, v1]);
            edge_lines.push([v0, v3]);
        }

        Ok(Mesh3D {
            vertices,
            normals,
            uvs,
            indices,
            edge_lines,
        })
    }
}

fn signed_area_2d(pts: &[Point2]) -> f64 {
    let mut sum = 0.0;
    for i in 0..pts.len() {
        let a = pts[i];
        let b = pts[(i + 1) % pts.len()];
        sum += a.x * b.y - b.x * a.y;
    }
    sum * 0.5
}

fn cross_2d(a: Point2, b: Point2, c: Point2) -> f64 {
    (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
}

fn point_in_triangle_2d(p: Point2, a: Point2, b: Point2, c: Point2) -> bool {
    let c1 = cross_2d(a, b, p);
    let c2 = cross_2d(b, c, p);
    let c3 = cross_2d(c, a, p);
    c1 >= -EPSILON && c2 >= -EPSILON && c3 >= -EPSILON
}

fn ear_clip_2d(pts: &[Point2]) -> Result<Vec<[u32; 3]>, GeomError> {
    let mut active: Vec<usize> = (0..pts.len()).collect();
    let mut tris = Vec::with_capacity(pts.len().saturating_sub(2));
    let mut guard = pts.len() * pts.len() + 4;

    while active.len() > 3 && guard > 0 {
        guard -= 1;
        let m = active.len();
        let mut clipped = false;
        for i in 0..m {
            let prev = active[(i + m - 1) % m];
            let curr = active[i];
            let next = active[(i + 1) % m];
            let (a, b, c) = (pts[prev], pts[curr], pts[next]);
            if cross_2d(a, b, c) <= EPSILON {
                continue;
            }
            let any_inside = active.iter().any(|&idx| {
                idx != prev && idx != curr && idx != next && point_in_triangle_2d(pts[idx], a, b, c)
            });
            if !any_inside {
                tris.push([
                    u32::try_from(prev).unwrap_or(0),
                    u32::try_from(curr).unwrap_or(0),
                    u32::try_from(next).unwrap_or(0),
                ]);
                active.remove(i);
                clipped = true;
                break;
            }
        }
        if !clipped {
            return Err(GeomError::TriangulationFailed(
                "polygon could not be ear-clipped (possible self-intersection)".to_owned(),
            ));
        }
    }

    if active.len() == 3 {
        tris.push([
            u32::try_from(active[0]).unwrap_or(0),
            u32::try_from(active[1]).unwrap_or(0),
            u32::try_from(active[2]).unwrap_or(0),
        ]);
    }
    Ok(tris)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contour::Contour2D;

    #[test]
    fn extrudes_rectangle_into_valid_prism() {
        let rect = Contour2D::rectangle(800.0, 500.0);
        assert!(rect.is_ok());
        if let Ok(rect) = rect {
            let poly = PolygonWithHoles {
                outer: rect,
                holes: Vec::new(),
            };
            let mesh = PrismTriangulator.extrude_panel(&poly, 18.0);
            assert!(mesh.is_ok());
            if let Ok(mesh) = mesh {
                assert_eq!(mesh.indices.len(), 12);
                assert_eq!(mesh.vertices.len(), mesh.normals.len());
                assert_eq!(mesh.vertices.len(), mesh.uvs.len());
                assert_eq!(mesh.edge_lines.len(), 12);
            }
        }
    }
}
