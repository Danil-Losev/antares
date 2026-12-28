//! Aggregate [`Scene`] holding `Arc`-shared typed arenas for fast Memento `Undo / Redo`.

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use slotmap::SlotMap;

use crate::cluster::Cluster;
use crate::ids::{ClusterId, EntityMeta, PanelId};
use crate::material::MaterialCatalog;
use crate::panel::{EdgePolicy, Panel};

/// Read-only view of the scene (Interface Segregation Principle).
pub trait SceneReader {
    /// Retrieves a panel by its typed handle.
    fn panel(&self, id: PanelId) -> Option<&Panel>;
    /// Iterates over all panels in the scene (`Arc`-shared).
    fn panels(&self) -> &SlotMap<PanelId, Arc<Panel>>;
    /// Retrieves a cluster by its typed handle.
    fn cluster(&self, id: ClusterId) -> Option<&Cluster>;
    /// Iterates over all clusters in the scene (`Arc`-shared).
    fn clusters(&self) -> &SlotMap<ClusterId, Arc<Cluster>>;
    /// Returns the project's embedded material catalog.
    fn catalog(&self) -> &MaterialCatalog;
    /// Returns the active edge-banding technological policy.
    fn edge_policy(&self) -> EdgePolicy;
}

/// Complete serializable state of an Antares furniture project (Working Copy or Snapshot).
///
/// Panels and clusters are wrapped in [`Arc`] so Memento snapshots in `Undo / Redo` share
/// unchanged entities in O(1) memory via Copy-on-Write (`Arc::make_mut`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Scene {
    /// Global project identity and provenance metadata.
    pub meta: EntityMeta,
    /// Project title.
    pub name: String,
    /// Arena of all panels (`Arc`-shared for fast Memento cloning).
    pub panels: SlotMap<PanelId, Arc<Panel>>,
    /// Arena of all assembly clusters (`Arc`-shared for fast Memento cloning).
    #[serde(default)]
    pub clusters: SlotMap<ClusterId, Arc<Cluster>>,
    /// Project-embedded materials, edge bands, and operation rates.
    pub catalog: MaterialCatalog,
    /// Active edge-banding policy for partially covered edges.
    pub edge_policy: EdgePolicy,
    /// Edge-banding trim allowance per end in millimeters (e.g., `25.0..30.0` mm).
    pub edge_trim_allowance_mm: f64,
}

impl Scene {
    /// Creates a new empty scene with default manufacturing settings.
    #[must_use]
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            meta: EntityMeta::new_local(),
            name: name.into(),
            panels: SlotMap::with_key(),
            clusters: SlotMap::with_key(),
            catalog: MaterialCatalog::default(),
            edge_policy: EdgePolicy::MachineThroughFeed,
            edge_trim_allowance_mm: 25.0,
        }
    }

    /// Inserts a [`Panel`] wrapped in [`Arc`] and returns its typed [`PanelId`].
    pub fn insert_panel(&mut self, panel: Panel) -> PanelId {
        self.panels.insert(Arc::new(panel))
    }

    /// Returns a mutable reference to a panel using Copy-on-Write (`Arc::make_mut`).
    pub fn panel_mut(&mut self, id: PanelId) -> Option<&mut Panel> {
        self.panels.get_mut(id).map(Arc::make_mut)
    }

    /// Inserts a [`Cluster`] wrapped in [`Arc`] and returns its typed [`ClusterId`].
    pub fn insert_cluster(&mut self, cluster: Cluster) -> ClusterId {
        self.clusters.insert(Arc::new(cluster))
    }

    /// Returns a mutable reference to a cluster using Copy-on-Write (`Arc::make_mut`).
    pub fn cluster_mut(&mut self, id: ClusterId) -> Option<&mut Cluster> {
        self.clusters.get_mut(id).map(Arc::make_mut)
    }

    /// Finds the immediate cluster that directly contains `panel_id`, if any.
    #[must_use]
    pub fn cluster_of_panel(&self, panel_id: PanelId) -> Option<ClusterId> {
        self.clusters
            .iter()
            .find_map(|(cid, c)| c.panels.contains(&panel_id).then_some(cid))
    }

    /// Finds the top-level (root) ancestor cluster containing `panel_id`, if any.
    #[must_use]
    pub fn root_cluster_of_panel(&self, panel_id: PanelId) -> Option<ClusterId> {
        let mut current = self.cluster_of_panel(panel_id)?;
        let mut guard = 0usize;
        while let Some(parent) = self.clusters.get(current).and_then(|c| c.parent) {
            current = parent;
            guard += 1;
            if guard > 64 {
                break;
            }
        }
        Some(current)
    }

    /// Collects all [`PanelId`]s belonging to `cluster_id` and all its nested sub-clusters.
    #[must_use]
    pub fn collect_cluster_panels(&self, cluster_id: ClusterId) -> Vec<PanelId> {
        let mut out = Vec::new();
        let mut stack = vec![cluster_id];
        let mut visited = Vec::new();
        while let Some(cid) = stack.pop() {
            if visited.contains(&cid) {
                continue;
            }
            visited.push(cid);
            if let Some(cluster) = self.clusters.get(cid) {
                for &pid in &cluster.panels {
                    if self.panels.contains_key(pid) && !out.contains(&pid) {
                        out.push(pid);
                    }
                }
                for &child in &cluster.children {
                    stack.push(child);
                }
            }
        }
        out
    }

    /// Returns the breadcrumb path from the top-level cluster down to `cluster_id`.
    #[must_use]
    pub fn cluster_breadcrumb(&self, cluster_id: ClusterId) -> Vec<(ClusterId, String)> {
        let mut path = Vec::new();
        let mut current = Some(cluster_id);
        let mut guard = 0usize;
        while let Some(cid) = current {
            if let Some(c) = self.clusters.get(cid) {
                path.push((cid, c.label.clone()));
                current = c.parent;
            } else {
                break;
            }
            guard += 1;
            if guard > 64 {
                break;
            }
        }
        path.reverse();
        path
    }
}

impl SceneReader for Scene {
    fn panel(&self, id: PanelId) -> Option<&Panel> {
        self.panels.get(id).map(Arc::as_ref)
    }

    fn panels(&self) -> &SlotMap<PanelId, Arc<Panel>> {
        &self.panels
    }

    fn cluster(&self, id: ClusterId) -> Option<&Cluster> {
        self.clusters.get(id).map(Arc::as_ref)
    }

    fn clusters(&self) -> &SlotMap<ClusterId, Arc<Cluster>> {
        &self.clusters
    }

    fn catalog(&self) -> &MaterialCatalog {
        &self.catalog
    }

    fn edge_policy(&self) -> EdgePolicy {
        self.edge_policy
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::material::{GrainDirection, SheetMaterial};
    use antares_geom::Isometry3;

    #[test]
    fn scene_clone_shares_unchanged_panels_via_arc() {
        let mut scene = Scene::new("Cabinet");
        let mat = scene.catalog.sheets.insert(SheetMaterial {
            meta: EntityMeta::new_local(),
            name: "LDSP 18".to_owned(),
            sku: "LDSP-18".to_owned(),
            thickness_mm: 18.0,
            sheet_length_mm: 2800.0,
            sheet_width_mm: 2070.0,
            density_kg_m3: 680.0,
            grain: GrainDirection::None,
            albedo_texture_blob: None,
            price_per_sheet: 40.0,
        });
        let p1 = Panel::new_rectangle("P1", 600.0, 400.0, mat, Isometry3::identity());
        let p2 = Panel::new_rectangle("P2", 600.0, 400.0, mat, Isometry3::identity());
        assert!(p1.is_ok() && p2.is_ok());
        if let (Ok(p1), Ok(p2)) = (p1, p2) {
            let id1 = scene.insert_panel(p1);
            let id2 = scene.insert_panel(p2);

            let mut snapshot = scene.clone();
            // Mutate only id1 in snapshot
            if let Some(p) = snapshot.panel_mut(id1) {
                p.label = "P1 edited".to_owned();
            }
            // id2 is still pointer-shared between scene and snapshot!
            assert!(Arc::ptr_eq(&scene.panels[id2], &snapshot.panels[id2]));
            assert!(!Arc::ptr_eq(&scene.panels[id1], &snapshot.panels[id1]));
        }
    }
}
