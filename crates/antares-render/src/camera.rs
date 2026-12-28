//! `Z-up` orbit/pan/zoom camera (`f64`, millimeters) with perspective & orthographic modes
//! and exact `f64` ray casting for 3D panel picking.

use std::f64::consts::FRAC_PI_2;

use antares_geom::{Point3, Ray3, Vec3};
use nalgebra as na;

/// Camera projection mode (3D perspective vs. orthographic drafting).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectionMode {
    /// Standard 3D perspective camera.
    Perspective,
    /// Orthographic projection for elevations and 2D contour editing.
    Orthographic,
}

/// Standard CAD camera orientation presets matching the `XY / XZ / YZ / 3D` plane widget.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewPreset {
    /// 3D isometric-like perspective view.
    Isometric,
    /// Top-down view onto the horizontal `XY` floor plane (`-Z` look direction).
    TopXY,
    /// Front view onto the `XZ` plane (`+Y` look direction).
    FrontXZ,
    /// Side view onto the `YZ` plane (`-X` look direction).
    RightYZ,
}

/// `Z-up` spherical orbit camera stored in `f64` millimeters.
#[derive(Debug, Clone, Copy)]
pub struct Camera3D {
    /// Orbit look-at target in world coordinates (mm).
    pub target: Point3,
    /// Distance from `target` to `eye` (mm).
    pub distance_mm: f64,
    /// Azimuth angle around world `+Z` in radians.
    pub yaw_rad: f64,
    /// Elevation angle above the `XY` floor plane in radians (`[-89° .. +89°]`).
    pub pitch_rad: f64,
    /// Vertical field of view in radians (used in [`ProjectionMode::Perspective`]).
    pub fov_y_rad: f64,
    /// Active projection mode.
    pub projection: ProjectionMode,
}

impl Default for Camera3D {
    fn default() -> Self {
        Self {
            target: Point3::new(0.0, 0.0, 350.0),
            distance_mm: 2400.0,
            yaw_rad: -0.68,
            pitch_rad: 0.48,
            fov_y_rad: 45.0_f64.to_radians(),
            projection: ProjectionMode::Perspective,
        }
    }
}

impl Camera3D {
    /// Computes the camera eye position in world coordinates (`f64`, mm).
    #[must_use]
    pub fn eye(&self) -> Point3 {
        let cp = self.pitch_rad.cos();
        let sp = self.pitch_rad.sin();
        let cy = self.yaw_rad.cos();
        let sy = self.yaw_rad.sin();
        let offset = Vec3::new(
            self.distance_mm * cp * sy,
            -self.distance_mm * cp * cy,
            self.distance_mm * sp,
        );
        self.target + offset
    }

    /// Returns orthonormal camera basis `(right, up, forward)` in `Z-up` world space.
    #[must_use]
    pub fn basis(&self) -> (Vec3, Vec3, Vec3) {
        let forward = (self.target - self.eye()).normalize();
        let world_up = Vec3::z();
        let right = forward.cross(&world_up).normalize();
        let up = right.cross(&forward).normalize();
        (right, up, forward)
    }

    /// Orbits the camera by `(delta_yaw_rad, delta_pitch_rad)` around [`Self::target`].
    pub fn orbit(&mut self, delta_yaw_rad: f64, delta_pitch_rad: f64) {
        self.yaw_rad += delta_yaw_rad;
        let limit = FRAC_PI_2 - 0.02;
        self.pitch_rad = (self.pitch_rad + delta_pitch_rad).clamp(-limit, limit);
    }

    /// Pans the camera target in screen space (`dx_px`, `dy_px` in pixels).
    pub fn pan(&mut self, dx_px: f64, dy_px: f64, viewport_height_px: f64) {
        let h = viewport_height_px.max(1.0);
        let world_per_px = (2.0 * self.distance_mm * (self.fov_y_rad * 0.5).tan()) / h;
        let (right, up, _) = self.basis();
        self.target += (-right * dx_px + up * dy_px) * world_per_px;
    }

    /// Zooms the camera by multiplying `distance_mm` by `factor` (e.g., `0.9` = zoom in).
    pub fn zoom(&mut self, factor: f64) {
        self.distance_mm = (self.distance_mm * factor).clamp(150.0, 50_000.0);
    }

    /// Switches the camera to a standard CAD [`ViewPreset`].
    pub fn set_preset(&mut self, preset: ViewPreset) {
        match preset {
            ViewPreset::Isometric => {
                self.yaw_rad = -0.68;
                self.pitch_rad = 0.48;
                self.projection = ProjectionMode::Perspective;
            }
            ViewPreset::TopXY => {
                self.yaw_rad = 0.0;
                self.pitch_rad = FRAC_PI_2 - 0.02;
                self.projection = ProjectionMode::Orthographic;
            }
            ViewPreset::FrontXZ => {
                self.yaw_rad = 0.0;
                self.pitch_rad = 0.0;
                self.projection = ProjectionMode::Orthographic;
            }
            ViewPreset::RightYZ => {
                self.yaw_rad = FRAC_PI_2;
                self.pitch_rad = 0.0;
                self.projection = ProjectionMode::Orthographic;
            }
        }
    }

    /// Frames a 3D bounding box `(min, max)` comfortably inside the viewport ("Показать всё").
    pub fn fit_bounds(&mut self, min: Point3, max: Point3) {
        self.target = Point3::from((min.coords + max.coords) * 0.5);
        let radius = ((max - min).norm() * 0.5).max(200.0);
        self.distance_mm = (radius / (self.fov_y_rad * 0.5).sin()) * 1.35;
    }

    /// Builds the `f32` column-major `View * Projection` matrix for `wgpu` (`Z` in `[0, 1]`).
    #[must_use]
    #[allow(clippy::cast_possible_truncation)]
    pub fn view_proj_matrix_f32(&self, aspect: f32) -> [[f32; 4]; 4] {
        let aspect = f64::from(aspect.max(0.01));
        let view = na::Matrix4::look_at_rh(&self.eye(), &self.target, &Vec3::z());
        let near = (self.distance_mm * 0.01).clamp(5.0, 50.0);
        let far = (self.distance_mm * 25.0).max(60_000.0);

        // OpenGL-style projection mapped to wgpu [0, 1] depth range.
        let opengl_to_wgpu = na::Matrix4::new(
            1.0, 0.0, 0.0, 0.0,
            0.0, 1.0, 0.0, 0.0,
            0.0, 0.0, 0.5, 0.5,
            0.0, 0.0, 0.0, 1.0,
        );

        let proj_gl = match self.projection {
            ProjectionMode::Perspective => {
                na::Perspective3::new(aspect, self.fov_y_rad, near, far).to_homogeneous()
            }
            ProjectionMode::Orthographic => {
                let half_h = self.distance_mm * (self.fov_y_rad * 0.5).tan();
                let half_w = half_h * aspect;
                na::Orthographic3::new(-half_w, half_w, -half_h, half_h, near, far)
                    .to_homogeneous()
            }
        };

        let vp = opengl_to_wgpu * proj_gl * view;
        [
            [vp[(0, 0)] as f32, vp[(1, 0)] as f32, vp[(2, 0)] as f32, vp[(3, 0)] as f32],
            [vp[(0, 1)] as f32, vp[(1, 1)] as f32, vp[(2, 1)] as f32, vp[(3, 1)] as f32],
            [vp[(0, 2)] as f32, vp[(1, 2)] as f32, vp[(2, 2)] as f32, vp[(3, 2)] as f32],
            [vp[(0, 3)] as f32, vp[(1, 3)] as f32, vp[(2, 3)] as f32, vp[(3, 3)] as f32],
        ]
    }

    /// Computes an exact `f64` world-space picking ray for normalized viewport coordinates
    /// `u, v ∈ [0.0, 1.0]` (`(0, 0)` = top-left, `(1, 1)` = bottom-right).
    #[must_use]
    pub fn pick_ray(&self, u: f64, v: f64, aspect: f64) -> Ray3 {
        let ndc_x = u * 2.0 - 1.0;
        let ndc_y = 1.0 - v * 2.0;
        let (right, up, forward) = self.basis();
        let tan_half = (self.fov_y_rad * 0.5).tan();

        match self.projection {
            ProjectionMode::Perspective => {
                let dir = (forward + right * (ndc_x * tan_half * aspect) + up * (ndc_y * tan_half))
                    .normalize();
                Ray3 {
                    origin: self.eye(),
                    direction: dir,
                }
            }
            ProjectionMode::Orthographic => {
                let half_h = self.distance_mm * tan_half;
                let half_w = half_h * aspect;
                let origin = self.eye() + right * (ndc_x * half_w) + up * (ndc_y * half_h);
                Ray3 {
                    origin,
                    direction: forward,
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use antares_geom::approx_eq;

    #[test]
    fn center_pick_ray_points_directly_at_target() {
        let cam = Camera3D::default();
        let ray = cam.pick_ray(0.5, 0.5, 16.0 / 9.0);
        let to_target = (cam.target - ray.origin).normalize();
        assert!(approx_eq(ray.direction.dot(&to_target), 1.0));
    }

    #[test]
    fn top_preset_looks_down_z_axis() {
        let mut cam = Camera3D::default();
        cam.set_preset(ViewPreset::TopXY);
        assert!(cam.eye().z > cam.target.z);
        assert_eq!(cam.projection, ProjectionMode::Orthographic);
    }
}
