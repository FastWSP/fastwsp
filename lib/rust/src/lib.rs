//! fastwsp: weight-space programming without a training loop.
//!
//! fastwsp is meant to make small feed-forward networks programmable by construction: written,
//! read, grown, repaired and measured with exact arithmetic, every refusal typed and every run
//! replayable. Every capability in the [`registry`] is implemented. Until 1.0.0, a release that
//! changes the API is a new minor version; a patch release adds and fixes, and removes or renames
//! nothing.
//!
//! The crate is organised in seven strata. Each answers one question and may use only the
//! strata before it:
//!
//! [`ground`] → [`law`] → [`make`] → [`know`] → [`measure`] → [`search`] → [`host`]
//!
//! A Rust path such as `fastwsp::make::build::compile_rules` has the Python twin
//! `fastwsp.make.build.compile_rules`. The Python package does no work of its own; it carries
//! calls into this crate.
//!
//! fastwsp hosts a programmer and never is one: it contains no client for a language model.
//!
//! # Where to start
//!
//! Write a network as text, read it back as a rule, check what it does, and record both. Every
//! number on the way is exact.
//!
//! ```
//! use fastwsp::ground::num::Rational;
//! use fastwsp::ground::text::parse;
//! use fastwsp::know::bound::interval;
//! use fastwsp::know::read::{general, grade};
//! use fastwsp::measure::ledger::{first_break, Ledger, Record};
//!
//! // Write: output 0 is always 1; outputs 1 and 2 are relu(x0 − x1) and relu(x1 − x0).
//! let text = "arch 2-2-3 relu linear\n\
//!             L1.W[:, :] = [1, -1, -1, 1]\n\
//!             L2.W[:, :] = [0, 0, 1, 0, 0, 1]\n\
//!             L2.b[:] = [1, 0, 0]";
//! let net = parse(text)?;
//!
//! // Read: on the inputs 0 to 3, it decides as this rule list does.
//! let r = Rational::integer;
//! let domain = vec![(0..=3).map(r).collect::<Vec<_>>(); 2];
//! let reading = general(&net, &domain, 4)?.expect("a rule list of at most 4 comparisons");
//! assert_eq!(reading.to_string(), "if -x0 + x1 >= 2: 2\nelif x0 - x1 >= 2: 1\nelse: 0");
//!
//! // Check: the reading agrees at all 16 points, and no output leaves [0, 3] on the box.
//! assert_eq!(grade(&reading, &net, &domain)?, (r(1), 2));
//! let bounds = interval(&net, &[(r(0), r(3)), (r(0), r(3))])?;
//! assert!(bounds.iter().all(|(lo, hi)| *lo >= r(0) && *hi <= r(3)));
//!
//! // Record: each record is chained to the one before by its SHA-256.
//! let mut ledger = Ledger::new();
//! ledger.append(&Record::new("network", "-", &[("text", text.to_string())]))?;
//! ledger.append(&Record::new("reading", "-", &[("text", reading.to_string())]))?;
//! ledger.end()?;
//! assert_eq!(first_break(ledger.records()), None);
//! # Ok::<(), fastwsp::Error>(())
//! ```
//!
//! # One example from each stratum
//!
//! **ground**: an exact number, and a network's forward pass.
//!
//! ```
//! use fastwsp::ground::net::forward;
//! use fastwsp::ground::num::Rational;
//! use fastwsp::ground::text::parse;
//!
//! // 1/3 + 1/6 is 1/2, exactly; a sum past 128 bits is refused, never rounded.
//! assert_eq!(Rational::new(1, 3)?.checked_add(&Rational::new(1, 6)?)?, Rational::new(1, 2)?);
//! assert!(Rational::integer(i128::MAX).checked_add(&Rational::ONE).is_err());
//! let xor = parse("arch 2-2-1 relu linear\nL1.W[:, :] = [1, 1, 1, 1]\nL1.b[:] = [0, -1]\n\
//!                  L2.W[:, :] = [1, -2]\nL2.b[:] = [0]")?;
//! let r = Rational::integer;
//! assert_eq!(forward(&xor, &[r(1), r(1)])?, [r(0)]);
//! # Ok::<(), fastwsp::Error>(())
//! ```
//!
//! **law**: two settings of one function.
//!
//! ```
//! use fastwsp::ground::num::Rational;
//! use fastwsp::ground::text::parse;
//! use fastwsp::law::count::params;
//! use fastwsp::law::sym::{canonical, permute};
//! use fastwsp::law::table::same_function;
//!
//! let xor = parse("arch 2-2-1 relu linear\nL1.W[:, :] = [1, 1, 1, 1]\nL1.b[:] = [0, -1]\n\
//!                  L2.W[:, :] = [1, -2]\nL2.b[:] = [0]")?;
//! assert_eq!(params(&[2, 2, 1])?, 9);
//! // The hidden units swapped: other weights, the same function, one canonical form.
//! let swapped = permute(&xor, "L1", &[1, 0])?;
//! let bits = vec![vec![Rational::ZERO, Rational::ONE]; 2];
//! assert!(swapped != xor && same_function(&swapped, &xor, &bits)?);
//! assert_eq!(canonical(&swapped)?, canonical(&xor)?);
//! # Ok::<(), fastwsp::Error>(())
//! ```
//!
//! **make**: a network built from a specification, with no training.
//!
//! ```
//! use fastwsp::ground::net::decide;
//! use fastwsp::ground::num::Rational;
//! use fastwsp::make::build::{realize, Recipe};
//!
//! let text = r#"compile_rules("if x0 + x1 >= 12: 2\nelif x0 >= 5: 1\nelse: 0", 3, [[0, 9], [0, 9]])"#;
//! let net = realize(&Recipe::parse(text)?)?;
//! let r = Rational::integer;
//! assert_eq!(decide(&net, &[r(9), r(4)])?, 2);
//! assert_eq!(decide(&net, &[r(6), r(1)])?, 1);
//! assert_eq!(decide(&net, &[r(2), r(9)])?, 0);
//! # Ok::<(), fastwsp::Error>(())
//! ```
//!
//! **know**: what a network does, proved.
//!
//! ```
//! use fastwsp::ground::num::Rational;
//! use fastwsp::ground::text::parse;
//! use fastwsp::know::bound::{complete, interval};
//!
//! let xor = parse("arch 2-2-1 relu linear\nL1.W[:, :] = [1, 1, 1, 1]\nL1.b[:] = [0, -1]\n\
//!                  L2.W[:, :] = [1, -2]\nL2.b[:] = [0]")?;
//! let r = Rational::integer;
//! let unit_box = [(r(0), r(1)), (r(0), r(1))];
//! // Interval bounds are sound and loose; branch and bound gives the exact maximum, with its proof.
//! assert_eq!(interval(&xor, &unit_box)?, [(r(-2), r(2))]);
//! assert_eq!(complete(&xor, &unit_box, &(vec![r(1)], r(0)), 100)?.bound, r(1));
//! # Ok::<(), fastwsp::Error>(())
//! ```
//!
//! **measure**: a score under a budget, and a report part read once.
//!
//! ```
//! use fastwsp::ground::gate::Candidate;
//! use fastwsp::ground::net::Mode;
//! use fastwsp::ground::num::Rational;
//! use fastwsp::ground::seed::Seed;
//! use fastwsp::make::data::{from_rule, split};
//! use fastwsp::measure::oracle::{Budget, Host};
//!
//! let d7 = from_rule("D7", None)?;
//! let mut host = Host::new(&d7, split(&d7, Seed(1), 5)?, Budget(3), None, Mode::Exact, None, None)?;
//! let (score, gates) = host.aim().evaluate(&Candidate::from(&d7.reference.zeros_like()))?;
//! assert!(gates.is_empty() && score < Some(Rational::ONE));
//! assert_eq!(host.aim().remaining(), 2);
//! assert_eq!(host.report(&d7.reference)?, Rational::ONE);
//! assert!(host.report(&d7.reference).is_err());
//! # Ok::<(), fastwsp::Error>(())
//! ```
//!
//! **search**: a repair with nobody reasoning.
//!
//! ```
//! use fastwsp::ground::num::Rational;
//! use fastwsp::know::read::RuleList;
//! use fastwsp::law::count::Layout;
//! use fastwsp::make::build::compile_rules;
//! use fastwsp::make::fault::{plant, Fault};
//! use fastwsp::search::repair::invisible;
//!
//! let spec = RuleList::parse("if x0 >= 5: 1\nelif x0 + x1 >= 7: 2\nelse: 0", 2, 3)?;
//! let domain = vec![(0..=9).map(Rational::integer).collect::<Vec<_>>(); 2];
//! let healthy = compile_rules(spec.rules(), 0, 3, &domain, Layout::Weighted)?;
//! // Two outputs exchanged: the same numbers in other places. Enumerating the class finds it.
//! let broken = plant(&healthy, Fault::SwappedOutputs { rows: (0, 2) })?;
//! assert_eq!(invisible(&broken, &spec, &domain)?.expect("a repair").0, healthy);
//! # Ok::<(), fastwsp::Error>(())
//! ```
//!
//! **host**: a problem posed, and an answer judged.
//!
//! ```
//! use fastwsp::ground::num::Rational;
//! use fastwsp::host::task::{Reply, Task, Verdict};
//! use fastwsp::make::data::from_rule;
//!
//! let d7 = from_rule("D7", None)?;
//! // Read the network as a rule: the view holds its weights, never the rule.
//! let task = Task::read(&d7, &d7.reference)?;
//! assert!(task.view()?.iter().all(|(_, v)| !v.contains("x0 - x1")));
//! let answer = Reply::Text("if x0 - x1 >= 1: 2\nelif x0 - x1 < 0: 1\nelse: 0".into());
//! assert_eq!(task.score(&answer)?, Verdict::Read { agreement: Rational::ONE, size: 2 });
//! # Ok::<(), fastwsp::Error>(())
//! ```
#![doc = include_str!("../doc/index.md")]
#![forbid(unsafe_code)]
#![warn(missing_docs)]
// On docs.rs only: each item behind a feature is marked with the feature it needs.
#![cfg_attr(docsrs, feature(doc_cfg))]

pub mod choice;
pub mod error;
pub mod registry;

pub mod ground;
pub mod host;
pub mod know;
pub mod law;
pub mod make;
pub mod measure;
pub mod search;

pub use choice::Choice;
pub use error::Error;
pub use registry::CAPABILITIES;

/// The version of this crate.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

// The README is the crate's page on crates.io; its Rust examples run as doctests.
#[doc = include_str!("../README.md")]
#[cfg(doctest)]
pub struct ReadmeDoctests;
