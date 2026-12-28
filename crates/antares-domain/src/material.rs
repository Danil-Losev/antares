//! Sheet materials, edge banding, linear profiles, and production operation rates.

use serde::{Deserialize, Serialize};
use slotmap::SlotMap;

use crate::ids::{EdgeBandId, EntityMeta, MaterialId, RevisionHash};

/// Texture grain orientation policy for nesting and rendering.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GrainDirection {
    /// Strict grain along local X axis; 90-degree rotation forbidden during nesting.
    AlongLength,
    /// Strict grain along local Y axis; 90-degree rotation forbidden during nesting.
    AlongWidth,
    /// Solid/untextured decor; 90-degree rotation permitted.
    None,
}

/// Sheet material definition (LDSP, MDF, HDF, plywood, glass, etc.).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SheetMaterial {
    /// Global identity and revision metadata.
    pub meta: EntityMeta,
    /// Human-readable material name.
    pub name: String,
    /// Manufacturer SKU / article code.
    pub sku: String,
    /// Nominal board thickness in millimeters (`f64`).
    pub thickness_mm: f64,
    /// Standard factory sheet length in millimeters.
    pub sheet_length_mm: f64,
    /// Standard factory sheet width in millimeters.
    pub sheet_width_mm: f64,
    /// Material density in kg/m³ (used for furniture mass and door hinge load calculation).
    pub density_kg_m3: f64,
    /// Texture grain orientation rule.
    pub grain: GrainDirection,
    /// Optional BLAKE3 hash of the PBR albedo texture stored in CAS.
    pub albedo_texture_blob: Option<RevisionHash>,
    /// Price per full sheet in project currency.
    pub price_per_sheet: f64,
}

/// Edge-banding tape material (PVC, ABS, melamine, veneer).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EdgeBandMaterial {
    /// Global identity and revision metadata.
    pub meta: EntityMeta,
    /// Human-readable edge band name.
    pub name: String,
    /// Manufacturer SKU.
    pub sku: String,
    /// Tape width in millimeters.
    pub width_mm: f64,
    /// Tape thickness in millimeters.
    pub thickness_mm: f64,
    /// Price per linear meter.
    pub price_per_meter: f64,
}

/// Linear/profile material (wardrobe rods, mounting rails, aluminum/LED profiles).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LinearMaterial {
    /// Global identity and revision metadata.
    pub meta: EntityMeta,
    /// Human-readable profile name.
    pub name: String,
    /// Manufacturer SKU.
    pub sku: String,
    /// Standard factory bar length in millimeters.
    pub bar_length_mm: f64,
    /// Maximum unsupported span in millimeters before sagging.
    pub max_span_mm: f64,
    /// Price per linear meter.
    pub price_per_meter: f64,
}

/// Unit cost rate for a manufacturing operation (sawing, edge-banding, drilling, routing).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OperationRate {
    /// Operation code.
    pub code: String,
    /// Display label.
    pub label: String,
    /// Unit of measurement (`"m"`, `"pcs"`, `"m2"`).
    pub unit: String,
    /// Cost per unit.
    pub rate: f64,
}

/// Embedded project catalog of materials, edge bands, and manufacturing rates.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MaterialCatalog {
    /// Available sheet materials.
    pub sheets: SlotMap<MaterialId, SheetMaterial>,
    /// Available edge-banding materials.
    pub edge_bands: SlotMap<EdgeBandId, EdgeBandMaterial>,
    /// Linear/profile materials.
    pub linear_materials: Vec<LinearMaterial>,
    /// Manufacturing operation cost rates.
    pub operation_rates: Vec<OperationRate>,
}
