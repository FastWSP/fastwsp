//! `bound`: interval propagation; linear relaxation, back-substituted; complete bound by branch and bound; decision safety under rounding; unit status: dead, active, unstable.
//!
//! Planned capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - BOUND-INTERVAL interval propagation: `bound::interval`
//! - BOUND-LINEAR-RELAXATION linear relaxation, back-substituted: `bound::linear`
//! - BOUND-BRANCH-AND-BOUND complete bound by branch and bound: `bound::complete`
//! - BOUND-SAFE-DECISION decision safety under rounding: `bound::decision_safe`
//! - BOUND-UNIT-STATUS unit status: dead, active, unstable: `bound::unit_status`
//!
//! Nothing here is implemented yet.
