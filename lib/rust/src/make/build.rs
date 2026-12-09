//! `build`: step on an integer form; AND, OR, NOT, XOR; parity with n units; priority weights and priority layer; rule-list compiler; piecewise-linear curves; saturating soft steps; symmetric-function compiler; truth-table compiler; recipes: networks written by code.
//!
//! Planned capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - BUILD-001 step on an integer form: `build::step`
//! - BUILD-002 AND, OR, NOT, XOR: `build::conj, disj, neg, xor`
//! - BUILD-003 parity with n units: `build::parity`
//! - BUILD-004 priority weights and priority layer: `build::priority, build::priority_layer`
//! - BUILD-005 rule-list compiler: `build::compile_rules`
//! - BUILD-006 piecewise-linear curves: `build::curve`
//! - BUILD-007 saturating soft steps: `build::soft_step`
//! - BUILD-008 symmetric-function compiler: `build::compile_symmetric`
//! - BUILD-009 truth-table compiler: `build::compile_truth_table`
//! - BUILD-010 recipes: networks written by code: `build::Recipe, build::realize`
//!
//! Nothing here is implemented yet.
