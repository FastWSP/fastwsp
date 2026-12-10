//! `oracle`: budget; free gates; evaluate, keeps, report; fresh batches with replacement; two modes, exact re-score.
//!
//! Planned capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - ORACLE-BUDGET budget: `oracle::Budget`
//! - ORACLE-FREE-GATES free gates: `oracle::Aim::evaluate (refusals)`
//! - ORACLE-HOST evaluate, keeps, report: `oracle::Aim::evaluate, Host::keeps, Host::report`
//! - ORACLE-BATCH fresh batches with replacement: `oracle::Batch`
//! - ORACLE-RESCORE two modes, exact re-score: `oracle::rescore_exact`
//!
//! Nothing here is implemented yet.
