//! `shrink`: remove dead units; merge proportional duplicates; remove units nobody listens to; remove identity layers.
//!
//! Planned capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - SHRINK-DEAD remove dead units: `shrink::drop_dead`
//! - SHRINK-MERGE merge proportional duplicates: `shrink::merge_duplicates`
//! - SHRINK-SILENT remove units nobody listens to: `shrink::drop_unheard`
//! - SHRINK-IDENTITY remove identity layers: `shrink::drop_identity_layers`
//!
//! Nothing here is implemented yet.
