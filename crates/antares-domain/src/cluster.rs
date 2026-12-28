//! Hierarchical [`Cluster`] assembly model and per-panel [`DimensionLock`] constraints.

use serde::{Deserialize, Serialize};

use crate::ids::{ClusterId, EntityMeta, PanelId};

/// Constraint that prevents automatic parametric stretching of a panel inside a cluster.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DimensionLock {
    /// Lock local X (`length_mm`) during cluster stretching.
    LockLength,
    /// Lock local Y (`width_mm`) during cluster stretching.
    LockWidth,
    /// Lock both length and width (panel moves rigidly without resizing).
    LockBoth,
    /// Lock panel completely in place (neither stretches nor translates during parent stretch).
    LockFixed,
}

/// Hierarchical assembly unit grouping [`crate::Panel`]s and nested sub-clusters.
///
/// Connections between panels inside a cluster are derived automatically from the
/// geometric contact graph (`crate::contact::DerivedSceneState`), never from hardcoded
/// furniture part roles.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cluster {
    /// Global identity and provenance metadata.
    pub meta: EntityMeta,
    /// Human-readable assembly name (e.g., `"Тумба 600"`, `"Выдвижная полка 1"`).
    pub label: String,
    /// Optional parent cluster in the assembly hierarchy (`None` = top-level cluster).
    pub parent: Option<ClusterId>,
    /// Direct member panels belonging to this cluster.
    pub panels: Vec<PanelId>,
    /// Nested child clusters (e.g., a drawer cluster inside a cabinet cluster).
    pub children: Vec<ClusterId>,
    /// Optional dimension/position locks applied to specific member panels.
    pub locks: Vec<(PanelId, DimensionLock)>,
}

impl Cluster {
    /// Creates a new top-level cluster containing the given initial panels.
    #[must_use]
    pub fn new(label: impl Into<String>, panels: Vec<PanelId>) -> Self {
        Self {
            meta: EntityMeta::new_local(),
            label: label.into(),
            parent: None,
            panels,
            children: Vec::new(),
            locks: Vec::new(),
        }
    }

    /// Returns the active [`DimensionLock`] on `panel_id`, if any.
    #[must_use]
    pub fn lock_for(&self, panel_id: PanelId) -> Option<DimensionLock> {
        self.locks
            .iter()
            .find_map(|(id, lock)| (*id == panel_id).then_some(*lock))
    }

    /// Sets or clears a [`DimensionLock`] for `panel_id`.
    pub fn set_lock(&mut self, panel_id: PanelId, lock: Option<DimensionLock>) {
        self.locks.retain(|(id, _)| *id != panel_id);
        if let Some(l) = lock {
            self.locks.push((panel_id, l));
        }
    }

    /// Adds `panel_id` to this cluster if not already present.
    pub fn add_panel(&mut self, panel_id: PanelId) {
        if !self.panels.contains(&panel_id) {
            self.panels.push(panel_id);
        }
    }

    /// Removes `panel_id` (and any lock attached to it) from this cluster.
    pub fn remove_panel(&mut self, panel_id: PanelId) -> bool {
        let before = self.panels.len();
        self.panels.retain(|id| *id != panel_id);
        self.locks.retain(|(id, _)| *id != panel_id);
        self.panels.len() != before
    }
}
