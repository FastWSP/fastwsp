//! corewsp: the core of weight-space programming.
//!
//! corewsp is meant to make small feed-forward networks programmable by construction: written,
//! read, grown, repaired and measured with exact arithmetic, every refusal typed and every run
//! replayable. It is at an early stage. The crate holds its structure and its plan, the
//! [`registry`], and its first capabilities; the registry's status field says which.
//!
//! The crate is organised in seven strata. Each answers one question and may use only the
//! strata before it:
//!
//! [`ground`] → [`law`] → [`make`] → [`know`] → [`measure`] → [`search`] → [`host`]
//!
//! A Rust path such as `corewsp::make::build::compile_rules` has the Python twin
//! `corewsp.make.build.compile_rules`. The Python package does no work of its own; it carries
//! calls into this crate.
//!
//! corewsp hosts a programmer and never is one: it contains no client for a language model.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod error;
pub mod registry;

pub mod ground;
pub mod host;
pub mod know;
pub mod law;
pub mod make;
pub mod measure;
pub mod search;

pub use error::Error;
pub use registry::CAPABILITIES;

/// The version of this crate.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

// The README is the crate's page on crates.io; its Rust examples run as doctests.
#[doc = include_str!("../README.md")]
#[cfg(doctest)]
pub struct ReadmeDoctests;
