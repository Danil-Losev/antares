//! Pure domain layer for the Antares Furniture CAD system.
//!
//! Models strictly typed arena IDs (`SlotMap` + `Uuid`), materials, universal [`Panel`]
//! (`PanelGeometry` with always-present `Contour2D` + optional `ParametricShape`),
//! and the `Arc`-shared [`Scene`] aggregate for fast Memento `Undo / Redo`.

pub mod cluster;
pub mod contact;
pub mod error;
pub mod ids;
pub mod material;
pub mod panel;
pub mod scene;

pub use cluster::{Cluster, DimensionLock};
pub use contact::{
    CLASH_THRESHOLD_MM, CONTACT_TOLERANCE_MM, ContactKind, DerivedSceneState,
    DisconnectedClusterPanel, EdgeCoverage, FaceContact, HardClash,
};
pub use error::DomainError;
pub use ids::{
    ClusterId, EdgeBandId, EntityMeta, HardwareId, MaterialId, PanelId, RevisionHash,
};
pub use material::{
    EdgeBandMaterial, GrainDirection, LinearMaterial, MaterialCatalog, OperationRate,
    SheetMaterial,
};
pub use panel::{
    Cutout, CutoutKind, EdgeAssignment, EdgeInterval, EdgePolicy, Panel, PanelGeometry, PanelGrain,
    ParametricShape,
};
pub use scene::{Scene, SceneReader};
