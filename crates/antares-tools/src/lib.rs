//! Interactive 3D/2D CAD tools (pluggable [`TransformManipulator`], 3-axis [`GizmoManipulator`]),
//! 3D snapping ([`SnapEngine`]), and future 2D contour editor / parametric wizards.

pub mod manipulator;
pub mod snap;

pub use manipulator::{
    AxisConstraint, DragMode, GizmoManipulator, GizmoSegment, ToolOutput, TransformManipulator,
};
pub use snap::{SnapConfig, SnapEngine, SnapGuide, SnapGuideKind, SnapResult};
