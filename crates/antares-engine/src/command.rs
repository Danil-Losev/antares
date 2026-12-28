//! Command pattern (`CadCommand`) — the sole authorized mutation path for [`Scene`].

use antares_domain::{
    Cluster, ClusterId, DerivedSceneState, DimensionLock, EntityMeta, MaterialId, Panel,
    PanelGrain, PanelId, ParametricShape, Scene,
};
use antares_geom::{Contour2D, Isometry3, Vec3};

use crate::error::EngineError;
use crate::solver::{apply_cluster_resize, apply_cluster_stretch};

/// Execution phase for interactive drag/edit transactions (`Preview -> Commit` coalescing).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandPhase {
    /// Intermediate frame during mouse drag (updates live preview without adding a history step).
    Preview,
    /// Finalized user action (commits a single history entry).
    Commit,
}

/// Abstract command contract for mutating a [`Scene`].
///
/// No per-command `undo()` is required because [`crate::HistoryManager`] stores Memento snapshots.
pub trait CadCommand: Send + Sync {
    /// Human-readable label shown on the bottom history timeline.
    fn label(&self) -> &str;

    /// Applies the command to `scene`.
    fn execute(&self, scene: &mut Scene) -> Result<(), EngineError>;
}

/// Inserts a new [`Panel`] into the scene.
#[derive(Debug, Clone)]
pub struct AddPanelCommand {
    /// Panel to insert.
    pub panel: Panel,
}

impl CadCommand for AddPanelCommand {
    fn label(&self) -> &str {
        "Add Panel"
    }

    fn execute(&self, scene: &mut Scene) -> Result<(), EngineError> {
        scene.insert_panel(self.panel.clone());
        Ok(())
    }
}

/// Updates the world transform (`Z-up` isometry) of an existing [`Panel`].
#[derive(Debug, Clone)]
pub struct MovePanelCommand {
    /// Target panel handle.
    pub panel_id: PanelId,
    /// New world transform (`f64` isometry).
    pub new_transform: Isometry3,
}

impl CadCommand for MovePanelCommand {
    fn label(&self) -> &str {
        "Move Panel"
    }

    fn execute(&self, scene: &mut Scene) -> Result<(), EngineError> {
        let panel = scene
            .panel_mut(self.panel_id)
            .ok_or_else(|| EngineError::CommandRejected("panel not found".to_owned()))?;
        panel.transform = self.new_transform;
        Ok(())
    }
}

/// Updates parametric dimensions of a panel (only allowed while `geometry.is_parametric()`).
#[derive(Debug, Clone)]
pub struct ResizePanelCommand {
    /// Target panel handle.
    pub panel_id: PanelId,
    /// Updated parametric shape.
    pub new_shape: ParametricShape,
}

impl CadCommand for ResizePanelCommand {
    fn label(&self) -> &str {
        "Resize Panel"
    }

    fn execute(&self, scene: &mut Scene) -> Result<(), EngineError> {
        apply_cluster_resize(scene, self.panel_id, self.new_shape.clone())?;
        Ok(())
    }
}

/// Assigns a new sheet material to a panel (automatically updating effective board thickness).
#[derive(Debug, Clone)]
pub struct SetPanelMaterialCommand {
    /// Target panel handle.
    pub panel_id: PanelId,
    /// New sheet material handle from [`antares_domain::MaterialCatalog`].
    pub material_id: MaterialId,
}

impl CadCommand for SetPanelMaterialCommand {
    fn label(&self) -> &str {
        "Change Panel Material"
    }

    fn execute(&self, scene: &mut Scene) -> Result<(), EngineError> {
        if !scene.catalog.sheets.contains_key(self.material_id) {
            return Err(EngineError::CommandRejected(
                "sheet material not found in catalog".to_owned(),
            ));
        }
        let panel = scene
            .panel_mut(self.panel_id)
            .ok_or_else(|| EngineError::CommandRejected("panel not found".to_owned()))?;
        panel.set_material(self.material_id);
        Ok(())
    }
}

/// Assigns a new grain/texture orientation to a panel (updates max `X/Y` sheet limits).
#[derive(Debug, Clone)]
pub struct SetPanelGrainCommand {
    /// Target panel handle.
    pub panel_id: PanelId,
    /// New grain orientation (`AlongX` or `AlongY`).
    pub grain: PanelGrain,
}

impl CadCommand for SetPanelGrainCommand {
    fn label(&self) -> &str {
        "Rotate Panel Grain"
    }

    fn execute(&self, scene: &mut Scene) -> Result<(), EngineError> {
        let panel = scene
            .panel_mut(self.panel_id)
            .ok_or_else(|| EngineError::CommandRejected("panel not found".to_owned()))?;
        panel.set_grain_orientation(self.grain);
        Ok(())
    }
}

/// Replaces a panel's outer contour with a custom 2D contour (clears parametric driver).
#[derive(Debug, Clone)]
pub struct SetPanelCustomContourCommand {
    /// Target panel handle.
    pub panel_id: PanelId,
    /// New custom outer contour.
    pub contour: Contour2D,
}

impl CadCommand for SetPanelCustomContourCommand {
    fn label(&self) -> &str {
        "Edit Panel 2D Contour"
    }

    fn execute(&self, scene: &mut Scene) -> Result<(), EngineError> {
        let panel = scene
            .panel_mut(self.panel_id)
            .ok_or_else(|| EngineError::CommandRejected("panel not found".to_owned()))?;
        panel.set_custom_contour(self.contour.clone());
        Ok(())
    }
}

/// Deletes a panel from the scene.
#[derive(Debug, Clone)]
pub struct DeletePanelCommand {
    /// Target panel handle.
    pub panel_id: PanelId,
}

impl CadCommand for DeletePanelCommand {
    fn label(&self) -> &str {
        "Delete Panel"
    }

    fn execute(&self, scene: &mut Scene) -> Result<(), EngineError> {
        scene
            .panels
            .remove(self.panel_id)
            .ok_or_else(|| EngineError::CommandRejected("panel not found".to_owned()))?;
        let cluster_ids: Vec<ClusterId> = scene.clusters.keys().collect();
        let mut affected = Vec::new();
        for cid in cluster_ids {
            if let Some(cluster) = scene.cluster_mut(cid)
                && cluster.remove_panel(self.panel_id)
            {
                affected.push(cid);
            }
        }
        for cid in affected {
            reconcile_cluster_connectivity(scene, cid);
        }
        Ok(())
    }
}

/// Groups a set of panels into a new [`Cluster`] assembly.
///
/// Rejects disconnected sets of panels (all panels must form a single connected component
/// through direct or transitive physical contacts).
#[derive(Debug, Clone)]
pub struct CreateClusterCommand {
    /// Display name for the new cluster.
    pub label: String,
    /// Panels to include in the cluster.
    pub panels: Vec<PanelId>,
    /// Optional parent cluster (for nested sub-assemblies).
    pub parent: Option<ClusterId>,
}

impl CadCommand for CreateClusterCommand {
    fn label(&self) -> &str {
        "Create Cluster"
    }

    fn execute(&self, scene: &mut Scene) -> Result<(), EngineError> {
        if self.panels.is_empty() {
            return Err(EngineError::CommandRejected(
                "Нельзя создать пустой кластер".to_owned(),
            ));
        }
        if self.panels.len() >= 2 {
            let derived = DerivedSceneState::compute(scene);
            let comps = derived.connected_components(&self.panels);
            if comps.len() > 1 {
                return Err(EngineError::CommandRejected(
                    "Нельзя объединить в кластер несвязанные детали — они должны касаться друг друга напрямую или через соседние детали.".to_owned(),
                ));
            }
        }
        // Detach panels from any previous direct parent cluster first.
        let existing_clusters: Vec<ClusterId> = scene.clusters.keys().collect();
        for cid in existing_clusters {
            if let Some(c) = scene.cluster_mut(cid) {
                for &pid in &self.panels {
                    c.remove_panel(pid);
                }
            }
        }
        let mut cluster = Cluster::new(self.label.clone(), self.panels.clone());
        cluster.parent = self.parent;
        let new_cid = scene.insert_cluster(cluster);
        if let Some(parent_id) = self.parent
            && let Some(parent) = scene.cluster_mut(parent_id)
        {
            parent.children.push(new_cid);
        }
        Ok(())
    }
}

/// Dissolves a [`Cluster`] without deleting its member panels.
#[derive(Debug, Clone)]
pub struct UngroupClusterCommand {
    /// Target cluster to dissolve.
    pub cluster_id: ClusterId,
}

impl CadCommand for UngroupClusterCommand {
    fn label(&self) -> &str {
        "Ungroup Cluster"
    }

    fn execute(&self, scene: &mut Scene) -> Result<(), EngineError> {
        let removed = scene
            .clusters
            .remove(self.cluster_id)
            .ok_or_else(|| EngineError::CommandRejected("cluster not found".to_owned()))?;
        if let Some(parent_id) = removed.parent
            && let Some(parent) = scene.cluster_mut(parent_id)
        {
            parent.children.retain(|id| *id != self.cluster_id);
        }
        for &child_id in &removed.children {
            if let Some(child) = scene.cluster_mut(child_id) {
                child.parent = removed.parent;
            }
        }
        Ok(())
    }
}

/// Adds an existing panel into a target [`Cluster`].
#[derive(Debug, Clone)]
pub struct AddToClusterCommand {
    /// Target cluster handle.
    pub cluster_id: ClusterId,
    /// Panel to add.
    pub panel_id: PanelId,
}

impl CadCommand for AddToClusterCommand {
    fn label(&self) -> &str {
        "Add Panel to Cluster"
    }

    fn execute(&self, scene: &mut Scene) -> Result<(), EngineError> {
        if !scene.panels.contains_key(self.panel_id) {
            return Err(EngineError::CommandRejected("panel not found".to_owned()));
        }
        let members = scene.collect_cluster_panels(self.cluster_id);
        if !scene.clusters.contains_key(self.cluster_id) {
            return Err(EngineError::CommandRejected("cluster not found".to_owned()));
        }
        if !members.is_empty() && !members.contains(&self.panel_id) {
            let derived = DerivedSceneState::compute(scene);
            let touches = members.iter().any(|&m| derived.are_touching(self.panel_id, m));
            if !touches {
                return Err(EngineError::CommandRejected(
                    "Нельзя добавить панель в кластер: она не касается ни одной его детали."
                        .to_owned(),
                ));
            }
        }
        let existing: Vec<ClusterId> = scene.clusters.keys().collect();
        let mut affected = Vec::new();
        for cid in existing {
            if cid != self.cluster_id
                && let Some(c) = scene.cluster_mut(cid)
                && c.remove_panel(self.panel_id)
            {
                affected.push(cid);
            }
        }
        if let Some(target) = scene.cluster_mut(self.cluster_id) {
            target.add_panel(self.panel_id);
        }
        for cid in affected {
            reconcile_cluster_connectivity(scene, cid);
        }
        Ok(())
    }
}

/// Detaches a panel from its parent cluster (`Alt` + LMB mode).
#[derive(Debug, Clone)]
pub struct DetachFromClusterCommand {
    /// Panel to detach.
    pub panel_id: PanelId,
    /// Optional translation applied during the detach drag (world `Z-up`, mm).
    pub delta: Vec3,
}

impl CadCommand for DetachFromClusterCommand {
    fn label(&self) -> &str {
        "Detach Panel"
    }

    fn execute(&self, scene: &mut Scene) -> Result<(), EngineError> {
        let cluster_ids: Vec<ClusterId> = scene.clusters.keys().collect();
        let mut affected = Vec::new();
        for cid in cluster_ids {
            if let Some(c) = scene.cluster_mut(cid)
                && c.remove_panel(self.panel_id)
            {
                affected.push(cid);
            }
        }
        if self.delta.norm_squared() > 1e-12 {
            let panel = scene
                .panel_mut(self.panel_id)
                .ok_or_else(|| EngineError::CommandRejected("panel not found".to_owned()))?;
            panel.transform = Isometry3::from_parts(
                (panel.transform.translation.vector + self.delta).into(),
                panel.transform.rotation,
            );
        }
        for cid in affected {
            reconcile_cluster_connectivity(scene, cid);
        }
        Ok(())
    }
}

/// Checks if removing/detaching a panel split `cluster_id` into disconnected islands.
///
/// - Empty clusters are removed.
/// - If split into `>= 2` connected components: the largest component (`>= 2` panels) stays
///   in `cluster_id`, every other component with `>= 2` panels becomes a new cluster, and
///   isolated single panels become free panels.
fn reconcile_cluster_connectivity(scene: &mut Scene, cluster_id: ClusterId) {
    let Some((orig_label, orig_parent, panels)) = scene
        .clusters
        .get(cluster_id)
        .map(|c| (c.label.clone(), c.parent, c.panels.clone()))
    else {
        return;
    };

    if panels.is_empty() {
        scene.clusters.remove(cluster_id);
        return;
    }
    if panels.len() == 1 {
        // Single leftover panel cannot form a multi-panel cluster -> dissolve to free panel
        scene.clusters.remove(cluster_id);
        return;
    }

    let derived = DerivedSceneState::compute(scene);
    let mut comps = derived.connected_components(&panels);
    if comps.len() <= 1 {
        return;
    }

    // Sort largest component first
    comps.sort_by_key(|c| std::cmp::Reverse(c.len()));

    // First component stays in original cluster if it has >= 2 panels; otherwise dissolve original
    if comps[0].len() >= 2 {
        let keep = comps[0].clone();
        if let Some(c) = scene.cluster_mut(cluster_id) {
            c.panels = keep.clone();
            c.locks.retain(|(pid, _)| keep.contains(pid));
        }
    } else {
        scene.clusters.remove(cluster_id);
    }

    // Any additional components with >= 2 panels become independent clusters
    let mut part_idx = 2usize;
    for comp in comps.into_iter().skip(1) {
        if comp.len() >= 2 {
            let mut sub = Cluster::new(format!("{orig_label}_часть_{part_idx}"), comp);
            sub.parent = orig_parent;
            let new_cid = scene.insert_cluster(sub);
            if let Some(pid) = orig_parent
                && let Some(parent) = scene.cluster_mut(pid)
            {
                parent.children.push(new_cid);
            }
            part_idx += 1;
        }
    }
}

/// Sets or clears a [`DimensionLock`] on a panel inside a cluster.
#[derive(Debug, Clone)]
pub struct SetDimensionLockCommand {
    /// Target cluster.
    pub cluster_id: ClusterId,
    /// Target panel.
    pub panel_id: PanelId,
    /// Lock mode (`None` removes the lock).
    pub lock: Option<DimensionLock>,
}

impl CadCommand for SetDimensionLockCommand {
    fn label(&self) -> &str {
        "Set Dimension Lock"
    }

    fn execute(&self, scene: &mut Scene) -> Result<(), EngineError> {
        let cluster = scene
            .cluster_mut(self.cluster_id)
            .ok_or_else(|| EngineError::CommandRejected("cluster not found".to_owned()))?;
        cluster.set_lock(self.panel_id, self.lock);
        Ok(())
    }
}

/// Translates an entire [`Cluster`] (and nested sub-clusters) rigidly (`Shift` + LMB mode).
#[derive(Debug, Clone)]
pub struct MoveClusterRigidCommand {
    /// Target cluster handle.
    pub cluster_id: ClusterId,
    /// World-space translation delta (mm, `Z-up`).
    pub delta: Vec3,
}

impl CadCommand for MoveClusterRigidCommand {
    fn label(&self) -> &str {
        "Move Cluster"
    }

    fn execute(&self, scene: &mut Scene) -> Result<(), EngineError> {
        if !scene.clusters.contains_key(self.cluster_id) {
            return Err(EngineError::CommandRejected("cluster not found".to_owned()));
        }
        let panels = scene.collect_cluster_panels(self.cluster_id);
        for pid in panels {
            if let Some(p) = scene.panel_mut(pid) {
                p.transform = Isometry3::from_parts(
                    (p.transform.translation.vector + self.delta).into(),
                    p.transform.rotation,
                );
            }
        }
        Ok(())
    }
}

/// Moves a panel and automatically stretches contacting parametric panels in its cluster (LMB `Stretch` mode).
#[derive(Debug, Clone)]
pub struct StretchPanelCommand {
    /// Driven panel handle.
    pub panel_id: PanelId,
    /// World-space translation delta (mm, `Z-up`).
    pub delta: Vec3,
}

impl CadCommand for StretchPanelCommand {
    fn label(&self) -> &str {
        "Stretch Panel / Cluster"
    }

    fn execute(&self, scene: &mut Scene) -> Result<(), EngineError> {
        if !scene.panels.contains_key(self.panel_id) {
            return Err(EngineError::CommandRejected("panel not found".to_owned()));
        }
        apply_cluster_stretch(scene, self.panel_id, self.delta);
        Ok(())
    }
}

/// Clones a panel at a translated offset (`Ctrl` + LMB `Clone & Snap` mode).
#[derive(Debug, Clone)]
pub struct ClonePanelCommand {
    /// Panel to duplicate.
    pub source_panel_id: PanelId,
    /// World-space translation offset from the source panel (mm, `Z-up`).
    pub delta: Vec3,
    /// If `true` and source belongs to a cluster, add the clone to the same cluster.
    pub attach_to_same_cluster: bool,
}

impl CadCommand for ClonePanelCommand {
    fn label(&self) -> &str {
        "Clone Panel"
    }

    fn execute(&self, scene: &mut Scene) -> Result<(), EngineError> {
        let source = scene
            .panels
            .get(self.source_panel_id)
            .ok_or_else(|| EngineError::CommandRejected("source panel not found".to_owned()))?;
        let mut cloned = (**source).clone();
        cloned.meta = EntityMeta::new_local();
        cloned.label = format!("{} (копия)", cloned.label);
        cloned.transform = Isometry3::from_parts(
            (cloned.transform.translation.vector + self.delta).into(),
            cloned.transform.rotation,
        );
        let source_cluster = if self.attach_to_same_cluster {
            scene.cluster_of_panel(self.source_panel_id)
        } else {
            None
        };
        let new_id = scene.insert_panel(cloned);
        if let Some(cid) = source_cluster
            && let Some(c) = scene.cluster_mut(cid)
        {
            c.add_panel(new_id);
        }
        Ok(())
    }
}
