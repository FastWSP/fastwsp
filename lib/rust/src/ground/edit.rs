//! `edit`: edits as short programs; difference of two networks; projection edit.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - EDIT-PROGRAM edits as short programs: [`Edit`], [`apply`], implemented
//! - EDIT-DIFF difference of two networks: [`diff`], implemented
//! - EDIT-PROJECT projection edit: `edit::project_out`, planned
//!
//! An edit is a program of the one grammar without an `arch` line (see [`crate::ground::text`]).
//! It is applied whole or not at all: one statement that does not apply to the network refuses
//! the edit, and every such statement is reported.

use crate::ground::net::Network;
use crate::ground::num::Rational;
use crate::ground::text::{self, Base, Statement};
use crate::Error;
use std::fmt;
use std::str::FromStr;

/// An edit: statements of the one grammar, each with the line it was read from.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Edit {
    statements: Vec<(usize, Statement)>,
}

impl Edit {
    /// Reads an edit. Every line must read as a statement; where it applies is checked when the
    /// edit is applied to a network.
    pub fn parse(text: &str) -> Result<Self, Error> {
        text::statements(text).map(|statements| Self { statements })
    }

    /// Its statements, in order.
    pub fn statements(&self) -> impl Iterator<Item = &Statement> {
        self.statements.iter().map(|(_, s)| s)
    }

    /// Its number of statements.
    pub fn len(&self) -> usize {
        self.statements.len()
    }

    /// True for the edit that changes nothing.
    pub fn is_empty(&self) -> bool {
        self.statements.is_empty()
    }
}

impl FromStr for Edit {
    type Err = Error;

    fn from_str(text: &str) -> Result<Self, Error> {
        Self::parse(text)
    }
}

impl fmt::Display for Edit {
    /// The statements, one a line, joined by `\n`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, s) in self.statements().enumerate() {
            if i > 0 {
                f.write_str("\n")?;
            }
            write!(f, "{s}")?;
        }
        Ok(())
    }
}

/// An edit to apply: a text, read and checked in one pass, or an edit already read.
#[derive(Clone, Copy, Debug)]
pub enum Source<'a> {
    /// A text in the one grammar.
    Text(&'a str),
    /// An edit already read.
    Edit(&'a Edit),
}

impl<'a> From<&'a str> for Source<'a> {
    fn from(text: &'a str) -> Self {
        Self::Text(text)
    }
}

impl<'a> From<&'a Edit> for Source<'a> {
    fn from(edit: &'a Edit) -> Self {
        Self::Edit(edit)
    }
}

/// The network after the edit. Its statements apply in order, each to the result of the one
/// before.
///
/// The edit applies whole or not at all. A text that does not read, or a statement whose layer,
/// indices or count of values do not fit the network, is an [`Error::GrammarError`] listing every
/// such line; an arithmetic overflow is [`Error::Overflow`].
///
/// ```
/// use corewsp::ground::{edit, text};
/// let net = text::parse("arch 1-1 linear\nL1.W[0, 0] = 2")?;
/// let doubled = edit::apply(&net, "L1.W[:, :] *= 2\nL1.b[0] = 1/2")?;
/// assert_eq!(text::render(&doubled, text::Layout::Dense, text::Digits::Exact),
///            "arch 1-1 linear\nL1.W[:, :] = [4]\nL1.b[:] = [1/2]");
/// # Ok::<(), corewsp::Error>(())
/// ```
pub fn apply<'a>(
    net: &Network<Rational>,
    edit: impl Into<Source<'a>>,
) -> Result<Network<Rational>, Error> {
    match edit.into() {
        Source::Text(t) => text::apply_text(t, Base::Given(net)),
        Source::Edit(e) => text::apply_statements(net, &e.statements),
    }
}

/// The difference from `a` to `b`: one `=` statement for each weight that differs, in the one
/// order. `apply(a, diff(a, b)) == b`, and its length is the edit size `‖Δ‖₀` (NB §1.4, §10.4).
///
/// The two networks must have one architecture: the same widths, activations and layer names.
pub fn diff(a: &Network<Rational>, b: &Network<Rational>) -> Result<Edit, Error> {
    let names = |n: &Network<Rational>| -> Vec<String> {
        n.layers().iter().map(|l| l.name().to_string()).collect()
    };
    if a.widths() != b.widths() || a.acts() != b.acts() || names(a) != names(b) {
        return Err(Error::OutsideDomain {
            operation: "a difference",
            reason: "the two networks differ in architecture".into(),
        });
    }
    let statements = a
        .entries()
        .zip(b.entries())
        .filter(|((_, x), (_, y))| x != y)
        .map(|(_, (at, y))| Statement::set(&at, *y))
        .enumerate()
        .map(|(i, s)| (i + 1, s))
        .collect();
    Ok(Edit { statements })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ground::text::{parse, render, Digits, Layout};

    const N0: &str = "arch 3-4-4-2 relu relu linear\n\
        L1.W[:, :] = [1, -1/2, 3/4, -3/2, 1, 1/4, 1/2, 2, -1, -1/4, -3/4, 3/2]\n\
        L1.b[:] = [1/2, -1, 1/4, 0]\n\
        L2.W[:, :] = [3/4, -1, 1/2, 1, -1/2, 3/2, -3/4, 1/4, 1, 1/4, -2, -1/2, -1, 1/2, 1, -3/2]\n\
        L2.b[:] = [-1/4, 1/2, 0, 3/4]\n\
        L3.W[:, :] = [1, -3/4, 1/2, -1, -1/2, 1, -1/4, 3/2]\n\
        L3.b[:] = [0, 1/4]";

    fn q(n: i128, d: i128) -> Rational {
        Rational::new(n, d).unwrap()
    }

    #[test]
    fn the_negation_edit_on_n0() {
        let n0 = parse(N0).unwrap();
        let program = "L2.W[0, :] *= -7/3\nL2.b[0] *= -7/3\nL3.W[:, 0] *= -3/7";
        let edited = apply(&n0, program).unwrap();
        let l2 = &edited.layers()[1];
        assert_eq!(&l2.w_all()[..4], [q(-7, 4), q(7, 3), q(-7, 6), q(-7, 3)]);
        assert_eq!(l2.b(0), &q(7, 12));
        let l3 = &edited.layers()[2];
        assert_eq!((l3.w(0, 0), l3.w(1, 0)), (&q(-3, 7), &q(3, 14)));
        let d = diff(&n0, &edited).unwrap();
        assert_eq!(d.len(), 7);
        assert_eq!(apply(&n0, &d).unwrap(), edited);
        let read: Edit = program.parse().unwrap();
        assert_eq!(apply(&n0, &read).unwrap(), edited);
        assert_eq!(read.to_string(), program);
    }

    #[test]
    fn the_lengths_of_n0() {
        let n0 = parse(N0).unwrap();
        assert_eq!(render(&n0, Layout::Dense, Digits::Exact), N0);
        assert_eq!(N0.len(), 318);
        assert_eq!(render(&n0, Layout::Sparse, Digits::Exact).len(), 729);
        assert_eq!(
            parse(&render(&n0, Layout::Sparse, Digits::Exact)).unwrap(),
            n0
        );
    }

    #[test]
    fn a_diff_is_one_statement_for_each_weight_that_differs() {
        let a = parse("arch 2-2 linear\nL1.W[:, :] = [1, 2, 3, 4]").unwrap();
        let b = apply(&a, "L1.W[1, :] = [3, 0]\nL1.b[0] = 1/2").unwrap();
        let d = diff(&a, &b).unwrap();
        assert_eq!(d.to_string(), "L1.W[1, 1] = 0\nL1.b[0] = 1/2");
        assert!(diff(&a, &a).unwrap().is_empty());
        let other = parse("arch 2-2 relu").unwrap();
        assert_eq!(diff(&a, &other).unwrap_err().name(), "OutsideDomain");
    }

    #[test]
    fn an_edit_read_alone_is_checked_when_applied() {
        let a = parse("arch 2-2 linear").unwrap();
        let e = Edit::parse("L1.b[0] = 1\nL2.b[0] = 1").unwrap();
        match apply(&a, &e).unwrap_err() {
            Error::GrammarError { errors } => {
                assert_eq!(errors, [(2, "there is no layer L2".to_string())])
            }
            other => panic!("{other}"),
        }
        assert_eq!(
            Edit::parse("arch 1-1 linear").unwrap_err().name(),
            "GrammarError"
        );
    }

    #[test]
    fn overflow_in_an_edit_is_refused_and_nothing_applies() {
        let a =
            parse("arch 1-1 linear\nL1.W[0, 0] = 170141183460469231731687303715884105727").unwrap();
        assert_eq!(apply(&a, "L1.W[0, 0] += 1").unwrap_err().name(), "Overflow");
    }
}
