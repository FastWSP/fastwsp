//! `oracle`: budget; free gates; evaluate, keeps, report; fresh batches with replacement; two modes, exact re-score.
//!
//! Planned capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - ORACLE-001 budget: `oracle::Budget`
//! - ORACLE-002 free gates: `oracle::Aim::evaluate (refusals)`
//! - ORACLE-003 evaluate, keeps, report: `oracle::Aim::evaluate, Host::keeps, Host::report`
//! - ORACLE-004 fresh batches with replacement: `oracle::Batch`
//! - ORACLE-005 two modes, exact re-score: `oracle::rescore_exact`
//!
//! Nothing here is implemented yet.
