//! `build`: step on an integer form; AND, OR, NOT, XOR; parity with n units; priority weights and priority layer; rule-list compiler; piecewise-linear curves; saturating soft steps; symmetric-function compiler; truth-table compiler; recipes: networks written by code.
//!
//! Planned capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - BUILD-STEP step on an integer form: `build::step`
//! - BUILD-MCCULLOCH-PITTS AND, OR, NOT, XOR: `build::conj, disj, neg, xor`
//! - BUILD-PARITY parity with n units: `build::parity`
//! - BUILD-PRIORITY priority weights and priority layer: `build::priority, build::priority_layer`
//! - BUILD-DECISION-LIST rule-list compiler: `build::compile_rules`
//! - BUILD-PIECEWISE piecewise-linear curves: `build::curve`
//! - BUILD-SOFT-STEP saturating soft steps: `build::soft_step`
//! - BUILD-SYMMETRIC symmetric-function compiler: `build::compile_symmetric`
//! - BUILD-TRUTH-TABLE truth-table compiler: `build::compile_truth_table`
//! - BUILD-RECIPE recipes: networks written by code: `build::Recipe, build::realize`
//!
//! Nothing here is implemented yet.
