//! Core scene engine for the Antares Furniture CAD system.
//!
//! Implements:
//! - Linear Memento [`HistoryManager`] with `cursor` for O(1) timeline jumping and `Preview -> Commit` coalescing
//! - Nested transaction [`SessionStack`] (`Main3D -> ClusterEdit -> Sketch2D`) with atomic commit squashing
//! - [`CadCommand`] bus (sole authorized mutation path for [`antares_domain::Scene`])
//! - Top-level [`Engine`] facade

pub mod command;
pub mod engine;
pub mod error;
pub mod history;
pub mod session;
pub mod solver;

pub use command::{
    AddPanelCommand, AddToClusterCommand, CadCommand, ClonePanelCommand, CommandPhase,
    CreateClusterCommand, DeletePanelCommand, DetachFromClusterCommand, MoveClusterRigidCommand,
    MovePanelCommand, ResizePanelCommand, SetDimensionLockCommand, SetPanelCustomContourCommand,
    SetPanelGrainCommand, SetPanelMaterialCommand, StretchPanelCommand, UngroupClusterCommand,
};
pub use engine::Engine;
pub use error::EngineError;
pub use history::{HistoryEntry, HistoryManager};
pub use session::{EditSession, SessionKind, SessionStack};
