//! `shrink`: remove dead units; merge proportional duplicates; remove units nobody listens to; remove identity layers.
//!
//! Planned capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - SHRINK-001 remove dead units: `shrink::drop_dead`
//! - SHRINK-002 merge proportional duplicates: `shrink::merge_duplicates`
//! - SHRINK-003 remove units nobody listens to: `shrink::drop_unheard`
//! - SHRINK-004 remove identity layers: `shrink::drop_identity_layers`
//!
//! Nothing here is implemented yet.
