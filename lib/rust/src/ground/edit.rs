//! `edit`: edits as short programs; difference of two networks; projection edit.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - EDIT-PROGRAM edits as short programs: [`Edit`], [`apply`], [`Source`], implemented
//! - EDIT-DIFF difference of two networks: [`diff`], implemented
//! - EDIT-PROJECT projection edit: [`project_out`], implemented
//!
//! An edit is a program of the one grammar without an `arch` line (see [`crate::ground::text`]).
//! It is applied whole or not at all: one statement that does not apply to the network refuses
//! the edit, and every such statement is reported.

use crate::ground::net::Network;
use crate::ground::num::Rational;
use crate::ground::text::{self, Base, Index, Op, Statement, Target, Value};
use crate::Error;
use std::fmt;
use std::str::FromStr;

/// An edit: statements of the one grammar, each with the line it was read from.
///
/// # Example
///
/// ```
/// use fastwsp::ground::edit::{apply, Edit};
/// use fastwsp::ground::net::forward;
/// use fastwsp::ground::num::Rational;
/// use fastwsp::ground::text::parse;
///
/// // The XOR network without its biases computes a + b on bits: the edit sets them.
/// let net = parse("arch 2-2-1 relu linear\nL1.W[:, :] = [1, 1, 1, 1]\nL2.W[:, :] = [1, -2]")?;
/// let edit = Edit::parse("L1.b[:] = [0, -1]")?;
/// assert_eq!(edit.len(), 1); // one statement
/// let xor = apply(&net, &edit)?;
/// let r = Rational::integer;
/// assert_eq!(forward(&xor, &[r(1), r(1)])?, [r(0)]);
/// # Ok::<(), fastwsp::Error>(())
/// ```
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
/// # Example
///
/// ```
/// use fastwsp::ground::{edit, text};
/// let net = text::parse("arch 1-1 linear\nL1.W[0, 0] = 2")?;
/// let doubled = edit::apply(&net, "L1.W[:, :] *= 2\nL1.b[0] = 1/2")?;
/// assert_eq!(text::render(&doubled, text::Layout::Dense, text::Digits::Exact),
///            "arch 1-1 linear\nL1.W[:, :] = [4]\nL1.b[:] = [1/2]");
/// # Ok::<(), fastwsp::Error>(())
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
///
/// # Example
///
/// ```
/// use fastwsp::ground::edit::{apply, diff};
/// use fastwsp::ground::text::parse;
///
/// let a = parse("arch 2-1 linear\nL1.W[:, :] = [1, 2]\nL1.b[:] = [0]")?;
/// let b = parse("arch 2-1 linear\nL1.W[:, :] = [1, 5]\nL1.b[:] = [-1]")?;
/// let d = diff(&a, &b)?;
/// assert_eq!(d.len(), 2);
/// assert_eq!(apply(&a, &d)?, b);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn diff(a: &Network<Rational>, b: &Network<Rational>) -> Result<Edit, Error> {
    if !a.same_shape(b) {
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

/// The edit that removes the direction `d` from the columns `J` of a layer's `W` (NB §7.1):
///
/// $$W'_{:,j} = \Bigl(I - \frac{d\,d^{\top}}{d^{\top} d}\Bigr) W_{:,j}, \qquad j \in J$$
///
/// It is exact: dividing by `dᵀd` stands in for normalizing `d`, so no square root is taken. The
/// edit writes one statement `L<k>.W[:, j] = [...]` for each column it changes, in column order,
/// so it changes at most rows × |J| weights (NB §1.4). `d` must have one entry for each row and
/// must not be zero; every column must exist. Repeated columns count once.
///
/// # Example
///
/// ```
/// use fastwsp::ground::{edit, text};
/// use fastwsp::ground::num::Rational;
/// let net = text::parse("arch 2-3 linear\nL1.W[:, :] = [3, 1, 0, 1, 0, 1]")?;
/// let d: Vec<Rational> = [1, 2, 2].map(Rational::integer).to_vec();
/// let e = edit::project_out(&net, "L1", &d, &[0])?;
/// assert_eq!(e.to_string(), "L1.W[:, 0] = [8/3, -2/3, -2/3]");
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn project_out(
    net: &Network<Rational>,
    layer: &str,
    d: &[Rational],
    columns: &[usize],
) -> Result<Edit, Error> {
    let refuse = |reason: String| Error::OutsideDomain {
        operation: "the projection edit",
        reason,
    };
    let i = net
        .layer_index(layer)
        .ok_or_else(|| refuse(format!("there is no layer {layer}")))?;
    let l = &net.layers()[i];
    if d.len() != l.rows() {
        return Err(refuse(format!(
            "d has {} entries and {layer} has {} rows",
            d.len(),
            l.rows()
        )));
    }
    let dd = d
        .iter()
        .try_fold(Rational::ZERO, |s, v| s.checked_add(&v.checked_mul(v)?))?;
    if dd == Rational::ZERO {
        return Err(refuse("d is zero, so it names no direction".into()));
    }
    let mut js = columns.to_vec();
    js.sort_unstable();
    js.dedup();
    if let Some(&j) = js.iter().find(|&&j| j >= l.cols()) {
        return Err(refuse(format!("column {j} is outside 0..{}", l.cols() - 1)));
    }
    let mut statements = Vec::new();
    for j in js {
        let w: Vec<Rational> = (0..l.rows()).map(|r| *l.w(r, j)).collect();
        let dw = d.iter().zip(&w).try_fold(Rational::ZERO, |s, (a, b)| {
            s.checked_add(&a.checked_mul(b)?)
        })?;
        if dw == Rational::ZERO {
            continue;
        }
        let c = dw.checked_div(&dd)?;
        let new = w
            .iter()
            .zip(d)
            .map(|(wi, di)| wi.checked_sub(&c.checked_mul(di)?))
            .collect::<Result<Vec<_>, _>>()?;
        statements.push((
            statements.len() + 1,
            Statement {
                layer: layer.to_string(),
                target: Target::W(Index::Span(None, None), Index::At(j)),
                op: Op::Set,
                value: Value::List(new),
            },
        ));
    }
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

    /// `apply(a, diff(a, b)) = b` (G5), over seeded pairs of one architecture, and with weights at
    /// i128's ends; `diff(a, a)` is empty and applies to `a`.
    #[test]
    fn a_diff_applied_gives_the_other_network() {
        use crate::ground::seed::Seed;
        for s in 0..40 {
            let widths: &[usize] = if s % 2 == 0 {
                &[3, 4, 2]
            } else {
                &[2, 5, 3, 1]
            };
            let a = Network::random(widths, Seed(2 * s), None, None, None).unwrap();
            let b = Network::random(widths, Seed(2 * s + 1), None, None, None).unwrap();
            let d = diff(&a, &b).unwrap();
            assert_eq!(apply(&a, d.to_string().as_str()).unwrap(), b, "seed {s}");
            assert_eq!(
                apply(&b, diff(&b, &a).unwrap().to_string().as_str()).unwrap(),
                a
            );
            assert!(diff(&a, &a).unwrap().is_empty());
            assert_eq!(apply(&a, &diff(&a, &a).unwrap()).unwrap(), a);
        }
        let ends = [i128::MIN, i128::MAX, -1, 1];
        let a = Network::random(
            &[2, 3, 1],
            Seed(5),
            Some(&ends),
            Some(&[1, i128::MAX]),
            None,
        )
        .unwrap();
        let b = Network::random(
            &[2, 3, 1],
            Seed(6),
            Some(&ends),
            Some(&[1, i128::MAX]),
            None,
        )
        .unwrap();
        let d = diff(&a, &b).unwrap();
        assert_eq!(apply(&a, &d).unwrap(), b);
        assert_eq!(apply(&a, d.to_string().as_str()).unwrap(), b);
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
    fn the_projection_vectors() {
        let net = parse("arch 2-3 linear\nL1.W[:, :] = [3, 1, 0, 1, 0, 1]").unwrap();
        let ints = |v: &[i128]| v.iter().map(|&n| Rational::integer(n)).collect::<Vec<_>>();
        let out = apply(
            &net,
            &project_out(&net, "L1", &ints(&[1, 2, 2]), &[0]).unwrap(),
        )
        .unwrap();
        let l = &out.layers()[0];
        assert_eq!(
            (l.w(0, 0), l.w(1, 0), l.w(2, 0)),
            (&q(8, 3), &q(-2, 3), &q(-2, 3))
        );
        assert_eq!(
            (l.w(0, 1), l.w(1, 1), l.w(2, 1)),
            (&q(1, 1), &q(1, 1), &q(1, 1))
        );
        let ones = parse("arch 2-3 linear\nL1.W[:, :] = 1").unwrap();
        let e = project_out(&ones, "L1", &ints(&[1, 1, 1]), &[0, 1, 1]).unwrap();
        assert_eq!(e.len(), 2);
        assert!(apply(&ones, &e).unwrap().layers()[0]
            .w_all()
            .iter()
            .all(|v| *v == Rational::ZERO));
        // The column already orthogonal to d is left alone, and the result is orthogonal to d.
        let e = project_out(&net, "L1", &ints(&[0, 1, -1]), &[0, 1]).unwrap();
        assert!(e.is_empty());
        for (d, cols, why) in [
            (ints(&[0, 0, 0]), vec![0], "zero"),
            (ints(&[1, 2]), vec![0], "entries"),
            (ints(&[1, 2, 2]), vec![2], "column"),
        ] {
            let err = project_out(&net, "L1", &d, &cols).unwrap_err();
            assert_eq!(err.name(), "OutsideDomain", "{why}");
        }
        assert_eq!(
            project_out(&net, "L2", &ints(&[1, 2, 2]), &[0])
                .unwrap_err()
                .name(),
            "OutsideDomain"
        );
    }

    #[test]
    fn the_size_law_of_the_two_layer_projection() {
        let net = parse("arch 64-1024-1024 relu linear\nL1.W[:, :] = 1\nL2.W[:, :] = 1").unwrap();
        let d = vec![Rational::ONE; 1024];
        let cols: Vec<usize> = (0..64).collect();
        let one = apply(&net, &project_out(&net, "L1", &d, &cols).unwrap()).unwrap();
        let two = apply(&one, &project_out(&one, "L2", &d, &cols).unwrap()).unwrap();
        assert_eq!(diff(&net, &two).unwrap().len(), 131_072);
    }

    #[test]
    fn overflow_in_an_edit_is_refused_and_nothing_applies() {
        let a =
            parse("arch 1-1 linear\nL1.W[0, 0] = 170141183460469231731687303715884105727").unwrap();
        assert_eq!(apply(&a, "L1.W[0, 0] += 1").unwrap_err().name(), "Overflow");
    }
}
