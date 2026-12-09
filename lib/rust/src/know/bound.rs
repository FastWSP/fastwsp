//! `bound`: interval propagation; linear relaxation, back-substituted; complete bound by branch and bound; decision safety under rounding; unit status: dead, active, unstable.
//!
//! Planned capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - BOUND-001 interval propagation: `bound::interval`
//! - BOUND-002 linear relaxation, back-substituted: `bound::linear`
//! - BOUND-003 complete bound by branch and bound: `bound::complete`
//! - BOUND-004 decision safety under rounding: `bound::decision_safe`
//! - BOUND-005 unit status: dead, active, unstable: `bound::unit_status`
//!
//! Nothing here is implemented yet.
