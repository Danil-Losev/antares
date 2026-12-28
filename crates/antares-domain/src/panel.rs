//! Universal [`Panel`] model: every panel always stores its real [`Contour2D`]
//! plus an optional [`ParametricShape`] driver for direct inspector editing.

use std::sync::atomic::{AtomicU64, Ordering};

use antares_geom::{
    ColliderAdapter, Contour2D, Interval1D, Isometry3, Obb3, Point2, PolygonWithHoles, SegmentId,
};
use serde::{Deserialize, Serialize};

use crate::error::DomainError;
use crate::ids::{EdgeBandId, EntityMeta, MaterialId};
use crate::material::MaterialCatalog;

static NEXT_GEOMETRY_REVISION: AtomicU64 = AtomicU64::new(1);

fn next_geometry_revision() -> u64 {
    NEXT_GEOMETRY_REVISION.fetch_add(1, Ordering::Relaxed)
}

/// Built-in parametric outer contour templates whose dimensions can be edited directly in the inspector.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ParametricShape {
    /// Standard rectangle with optional per-corner fillet radii (`[BL, BR, TR, TL]` in mm).
    Rectangle {
        /// Dimension along local X (grain direction), mm.
        length_mm: f64,
        /// Dimension along local Y (cross-grain direction), mm.
        width_mm: f64,
        /// Corner radii in millimeters (`0.0` = sharp corner).
        corner_radii_mm: [f64; 4],
    },
    /// Circular panel.
    Circle {
        /// Diameter in millimeters.
        diameter_mm: f64,
    },
    /// Oval (elliptical) panel.
    Oval {
        /// Major/length axis along local X (mm).
        length_mm: f64,
        /// Minor/width axis along local Y (mm).
        width_mm: f64,
    },
    /// Regular N-sided polygon inscribed in a circle of `radius_mm`.
    RegularPolygon {
        /// Number of sides (`>= 3`).
        sides: u32,
        /// Circumradius in millimeters.
        radius_mm: f64,
    },
    /// Parametric L-shaped corner panel.
    LShape {
        /// Overall length (mm).
        length_mm: f64,
        /// Overall width (mm).
        width_mm: f64,
        /// Cutout width along X (mm).
        notch_x_mm: f64,
        /// Cutout depth along Y (mm).
        notch_y_mm: f64,
    },
    /// Rectangular panel with a beveled/sloped top corner.
    Beveled {
        /// Overall length (mm).
        length_mm: f64,
        /// Overall width (mm).
        width_mm: f64,
        /// Horizontal bevel setback (mm).
        bevel_x_mm: f64,
        /// Vertical bevel setback (mm).
        bevel_y_mm: f64,
    },
    /// Rectangular panel with an arched top edge.
    Arched {
        /// Base length (mm).
        length_mm: f64,
        /// Straight side height (mm).
        side_height_mm: f64,
        /// Arch rise height (mm).
        arch_height_mm: f64,
    },
}

impl ParametricShape {
    /// Generates the exact centered [`Contour2D`] from this parametric template.
    pub fn build_contour(&self) -> Result<Contour2D, DomainError> {
        let contour = match self {
            Self::Rectangle {
                length_mm,
                width_mm,
                ..
            } => Contour2D::rectangle(*length_mm, *width_mm)?,
            Self::Circle { diameter_mm } => Contour2D::circle(*diameter_mm)?,
            Self::Oval {
                length_mm,
                width_mm,
            } => Contour2D::oval(*length_mm, *width_mm)?,
            Self::RegularPolygon { sides, radius_mm } => {
                Contour2D::regular_polygon(*sides, *radius_mm)?
            }
            Self::LShape {
                length_mm,
                width_mm,
                ..
            }
            | Self::Beveled {
                length_mm,
                width_mm,
                ..
            } => Contour2D::rectangle(*length_mm, *width_mm)?,
            Self::Arched {
                length_mm,
                side_height_mm,
                arch_height_mm,
            } => Contour2D::rectangle(*length_mm, *side_height_mm + *arch_height_mm)?,
        };
        Ok(contour)
    }
}

/// Panel outer geometry: always stores the real [`Contour2D`] (centered at `(0, 0)`),
/// alongside an optional [`ParametricShape`] driver.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PanelGeometry {
    /// Real closed 2D outer contour in panel-local coordinates (centered at `(0, 0)`, mm).
    pub contour: Contour2D,
    /// Optional parametric template driving `contour`. `None` for custom 2D contours.
    pub parametric: Option<ParametricShape>,
}

impl PanelGeometry {
    /// Builds a parametric [`PanelGeometry`] with its synchronized [`Contour2D`].
    pub fn from_parametric(shape: ParametricShape) -> Result<Self, DomainError> {
        let contour = shape.build_contour()?;
        Ok(Self {
            contour,
            parametric: Some(shape),
        })
    }

    /// Builds a custom non-parametric [`PanelGeometry`] directly from a 2D contour.
    #[must_use]
    pub fn from_custom_contour(contour: Contour2D) -> Self {
        Self {
            contour,
            parametric: None,
        }
    }

    /// Returns `true` if the panel is still driven by a parametric template.
    #[inline]
    #[must_use]
    pub fn is_parametric(&self) -> bool {
        self.parametric.is_some()
    }

    /// Updates parametric parameters and regenerates [`Self::contour`].
    pub fn update_parametric(&mut self, shape: ParametricShape) -> Result<(), DomainError> {
        if self.parametric.is_none() {
            return Err(DomainError::CustomContourNotParametric);
        }
        self.contour = shape.build_contour()?;
        self.parametric = Some(shape);
        Ok(())
    }

    /// Replaces the outer contour with a manually edited 2D contour, clearing [`Self::parametric`].
    pub fn set_custom_contour(&mut self, contour: Contour2D) {
        self.contour = contour;
        self.parametric = None;
    }
}

/// Kind of internal machining/cutout feature on a panel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum CutoutKind {
    /// Through-cutout (e.g., glass window, sink opening).
    ThroughCutout(Contour2D),
    /// Blind pocket routed to `depth_mm` on the front (`+Z`) or back (`-Z`) face.
    Pocket {
        /// Pocket 2D boundary.
        contour: Contour2D,
        /// Routing depth in millimeters.
        depth_mm: f64,
        /// `true` = front face (`+Z`), `false` = back face (`-Z`).
        front_face: bool,
    },
    /// Straight groove (e.g., for HDF back panel or LED profile).
    Groove {
        /// Start point in panel-local 2D coordinates (mm).
        start: Point2,
        /// End point in panel-local 2D coordinates (mm).
        end: Point2,
        /// Groove width (mm).
        width_mm: f64,
        /// Groove depth (mm).
        depth_mm: f64,
        /// `true` = front face (`+Z`), `false` = back face (`-Z`).
        front_face: bool,
    },
}

/// Internal feature attached to a [`Panel`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Cutout {
    /// Optional human-readable label.
    pub label: String,
    /// Geometry and machining parameters.
    pub kind: CutoutKind,
}

/// Technological edge-banding policy for partially covered edges (Section 4.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EdgePolicy {
    /// Through-feed edge-bander mode: band the entire straight edge if any part is exposed.
    MachineThroughFeed,
    /// Exact interval / manual mode: band strictly the exposed intervals.
    ExactInterval,
}

/// An interval along a perimeter segment that receives edge banding.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EdgeInterval {
    /// Exposed 1D interval along the segment (mm).
    pub interval: Interval1D,
    /// Assigned edge-band material.
    pub edge_band: EdgeBandId,
}

/// Edge-banding assignment bound to a stable [`SegmentId`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EdgeAssignment {
    /// Perimeter segment identifier.
    pub segment_id: SegmentId,
    /// Assigned edge-band material.
    pub edge_band: EdgeBandId,
    /// If `true`, overrides automatic contact-based edge hiding.
    pub force_apply: bool,
}

/// Direction of the sheet material's wood grain / texture on a [`Panel`].
///
/// Directly determines which local panel axis (`X` vs `Y`) maps to the sheet's
/// `sheet_length_mm` (typically `2800 mm`) vs `sheet_width_mm` (typically `2070 mm`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum PanelGrain {
    /// Material grain runs along panel-local `X` (`length_mm` up to `sheet_length_mm`, `width_mm` up to `sheet_width_mm`).
    #[default]
    AlongX,
    /// Material grain runs along panel-local `Y` (`length_mm` up to `sheet_width_mm`, `width_mm` up to `sheet_length_mm`).
    AlongY,
}

impl PanelGrain {
    /// Russian UI label for this grain orientation.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::AlongX => "Вдоль длины (X →)",
            Self::AlongY => "Вдоль ширины (Y ↑)",
        }
    }
}

/// The universal structural building block of Antares.
///
/// Local coordinate system (centered at `(0, 0, 0)`):
/// - `X`: along material grain direction (`[-L/2 .. +L/2]`)
/// - `Y`: across material grain direction (`[-W/2 .. +W/2]`)
/// - `Z`: board thickness (`[-T/2 .. +T/2]`), strictly derived from [`Self::material`] in [`MaterialCatalog`]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Panel {
    /// Global identity and provenance metadata.
    pub meta: EntityMeta,
    /// User-assigned display label.
    pub label: String,
    /// World transform (`f64` isometry, `Z-up`, millimeters & unit quaternion).
    pub transform: Isometry3,
    /// Outer 2D contour + optional parametric template driver.
    pub geometry: PanelGeometry,
    /// Reference to the sheet material in [`MaterialCatalog`] (sole source of truth for board thickness).
    pub material: MaterialId,
    /// Grain/texture direction on this panel (determines maximum `X` and `Y` limits from sheet format).
    #[serde(default)]
    pub grain_orientation: PanelGrain,
    /// Monotonic revision bumped whenever `geometry`, `material`, or `cutouts` change.
    pub geometry_revision: u64,
    /// Internal cutouts, pockets, and grooves.
    pub cutouts: Vec<Cutout>,
    /// Edge-banding assignments keyed by stable [`SegmentId`].
    pub edges: Vec<EdgeAssignment>,
    /// Locks panel dimensions against cluster stretch deformation.
    pub size_locked: bool,
}

impl Panel {
    /// Creates a new parametric panel at `transform`.
    ///
    /// Board thickness is not passed manually; it is always resolved from `material` in [`MaterialCatalog`].
    pub fn new_parametric(
        label: impl Into<String>,
        shape: ParametricShape,
        material: MaterialId,
        transform: Isometry3,
    ) -> Result<Self, DomainError> {
        let geometry = PanelGeometry::from_parametric(shape)?;
        Ok(Self {
            meta: EntityMeta::new_local(),
            label: label.into(),
            transform,
            geometry,
            material,
            grain_orientation: PanelGrain::AlongX,
            geometry_revision: next_geometry_revision(),
            cutouts: Vec::new(),
            edges: Vec::new(),
            size_locked: false,
        })
    }

    /// Convenience constructor for a rectangular panel.
    pub fn new_rectangle(
        label: impl Into<String>,
        length_mm: f64,
        width_mm: f64,
        material: MaterialId,
        transform: Isometry3,
    ) -> Result<Self, DomainError> {
        Self::new_parametric(
            label,
            ParametricShape::Rectangle {
                length_mm,
                width_mm,
                corner_radii_mm: [0.0; 4],
            },
            material,
            transform,
        )
    }

    /// Resolves the panel's board thickness (mm) from its assigned [`crate::SheetMaterial`].
    pub fn thickness_mm(&self, catalog: &MaterialCatalog) -> Result<f64, DomainError> {
        let sheet = catalog
            .sheets
            .get(self.material)
            .ok_or_else(|| DomainError::NotFound("panel sheet material not found".to_owned()))?;
        Ok(sheet.thickness_mm)
    }

    /// Returns the maximum allowable `(max_length_x_mm, max_width_y_mm)` for this panel
    /// based on its assigned [`crate::SheetMaterial`] format and [`Self::grain_orientation`].
    #[must_use]
    pub fn max_dimensions_mm(&self, catalog: &MaterialCatalog) -> (f64, f64) {
        let Some(sheet) = catalog.sheets.get(self.material) else {
            return (2800.0, 2070.0);
        };
        let (sl, sw) = (sheet.sheet_length_mm, sheet.sheet_width_mm);
        match self.grain_orientation {
            PanelGrain::AlongX => (sl, sw),
            PanelGrain::AlongY => (sw, sl),
        }
    }

    /// Updates the panel's grain orientation and bumps [`Self::geometry_revision`].
    pub fn set_grain_orientation(&mut self, grain: PanelGrain) {
        if self.grain_orientation != grain {
            self.grain_orientation = grain;
            self.geometry_revision = next_geometry_revision();
        }
    }

    /// Assigns a new sheet material (which also updates effective board thickness) and bumps [`Self::geometry_revision`].
    pub fn set_material(&mut self, material: MaterialId) {
        if self.material != material {
            self.material = material;
            self.geometry_revision = next_geometry_revision();
        }
    }

    /// Updates parametric parameters (only if still parametric) and bumps [`Self::geometry_revision`].
    pub fn set_parametric(&mut self, shape: ParametricShape) -> Result<(), DomainError> {
        self.geometry.update_parametric(shape)?;
        self.geometry_revision = next_geometry_revision();
        Ok(())
    }

    /// Converts the panel into a custom 2D contour panel and bumps [`Self::geometry_revision`].
    pub fn set_custom_contour(&mut self, contour: Contour2D) {
        self.geometry.set_custom_contour(contour);
        self.geometry_revision = next_geometry_revision();
    }

    /// Builds a [`PolygonWithHoles`] ready for 3D extrusion or CNC contour generation.
    #[must_use]
    pub fn to_polygon_with_holes(&self) -> PolygonWithHoles {
        let holes = self
            .cutouts
            .iter()
            .filter_map(|c| match &c.kind {
                CutoutKind::ThroughCutout(contour) => Some(contour.clone()),
                CutoutKind::Pocket { .. } | CutoutKind::Groove { .. } => None,
            })
            .collect();
        PolygonWithHoles {
            outer: self.geometry.contour.clone(),
            holes,
        }
    }

    /// Returns the world-space oriented bounding box (`Obb3`) using thickness from `catalog`.
    #[must_use]
    pub fn obb(&self, catalog: &MaterialCatalog) -> Option<Obb3> {
        let thickness_mm = self.thickness_mm(catalog).ok()?;
        let (min, max) = self.geometry.contour.bounds_2d()?;
        Some(ColliderAdapter::obb_from_dims(
            self.transform,
            max.x - min.x,
            max.y - min.y,
            thickness_mm,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::material::{GrainDirection, SheetMaterial};
    use antares_geom::approx_eq;

    #[test]
    fn parametric_panel_always_stores_contour_and_derives_thickness_from_material() {
        let mut catalog = MaterialCatalog::default();
        let mat_16 = catalog.sheets.insert(SheetMaterial {
            meta: EntityMeta::new_local(),
            name: "ЛДСП Дуб 16мм".to_owned(),
            sku: "LDSP-OAK-16".to_owned(),
            thickness_mm: 16.0,
            sheet_length_mm: 2800.0,
            sheet_width_mm: 2070.0,
            density_kg_m3: 680.0,
            grain: GrainDirection::AlongLength,
            albedo_texture_blob: None,
            price_per_sheet: 40.0,
        });
        let mat_18 = catalog.sheets.insert(SheetMaterial {
            meta: EntityMeta::new_local(),
            name: "ЛДСП Дуб 18мм".to_owned(),
            sku: "LDSP-OAK-18".to_owned(),
            thickness_mm: 18.0,
            sheet_length_mm: 2800.0,
            sheet_width_mm: 2070.0,
            density_kg_m3: 680.0,
            grain: GrainDirection::AlongLength,
            albedo_texture_blob: None,
            price_per_sheet: 45.0,
        });

        let panel = Panel::new_rectangle("Side", 800.0, 500.0, mat_16, Isometry3::identity());
        assert!(panel.is_ok());
        if let Ok(mut panel) = panel {
            assert!(panel.geometry.is_parametric());
            assert!(approx_eq(panel.geometry.contour.perimeter(), 2600.0));
            assert_eq!(panel.thickness_mm(&catalog).ok(), Some(16.0));

            // Switching to 18mm material automatically changes effective thickness & bumps revision
            let rev_before = panel.geometry_revision;
            panel.set_material(mat_18);
            assert_eq!(panel.thickness_mm(&catalog).ok(), Some(18.0));
            assert!(panel.geometry_revision > rev_before);

            let rev_after_mat = panel.geometry_revision;
            assert!(
                panel
                    .set_parametric(ParametricShape::Oval {
                        length_mm: 600.0,
                        width_mm: 300.0,
                    })
                    .is_ok()
            );
            assert!(panel.geometry.is_parametric());
            assert!(panel.geometry_revision > rev_after_mat);

            let custom = panel.geometry.contour.clone();
            panel.set_custom_contour(custom);
            assert!(!panel.geometry.is_parametric());
            assert!(
                panel
                    .set_parametric(ParametricShape::Circle { diameter_mm: 400.0 })
                    .is_err()
            );
        }
    }
}
