//! Strictly typed arena identifiers (`SlotMap` keys) and global entity metadata (`UUID` + `BLAKE3`).

use serde::{Deserialize, Serialize};
use slotmap::new_key_type;
use uuid::Uuid;

new_key_type! {
    /// Typed arena handle for a [`crate::Panel`] inside a [`crate::Scene`].
    pub struct PanelId;
    /// Typed arena handle for a cluster assembly.
    pub struct ClusterId;
    /// Typed arena handle for a placed hardware instance.
    pub struct HardwareId;
    /// Typed handle for a sheet material in [`crate::MaterialCatalog`].
    pub struct MaterialId;
    /// Typed handle for an edge-banding material in [`crate::MaterialCatalog`].
    pub struct EdgeBandId;
}

/// 32-byte BLAKE3 content/revision hash used for deduplication and cloud sync diffing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct RevisionHash(pub [u8; 32]);

/// Global identity and provenance metadata attached to projects, materials, and entities.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EntityMeta {
    /// Globally unique identifier stable across snapshots and cloud sync.
    pub uuid: Uuid,
    /// Namespace of origin (e.g., `"local"`, `"egger"`, `"blum"`).
    pub origin_namespace: String,
    /// Optional author identifier.
    pub author_id: Option<String>,
    /// BLAKE3 revision hash of the entity state.
    pub revision_hash: RevisionHash,
    /// Unix timestamp (seconds, UTC) of the last modification.
    pub updated_at: i64,
}

impl EntityMeta {
    /// Creates fresh metadata for a newly created local entity.
    #[must_use]
    pub fn new_local() -> Self {
        Self {
            uuid: Uuid::new_v4(),
            origin_namespace: "local".to_owned(),
            author_id: None,
            revision_hash: RevisionHash::default(),
            updated_at: 0,
        }
    }
}
