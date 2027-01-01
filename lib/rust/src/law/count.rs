//! `count`: parameter-count law; edit size and share; compiled-size law; written-network signature; rounding law.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - COUNT-PARAMS parameter-count law: [`params`], implemented
//! - COUNT-EDIT edit size and share: [`edit_size`], [`edit_share`], implemented
//! - COUNT-COMPILED compiled-size law: [`compiled_size`], [`Layout`], implemented
//! - COUNT-SIGNATURE written-network signature: [`signature`], implemented
//! - COUNT-ROUNDING rounding law: [`rounding_shift`], implemented

use crate::ground::net::Network;
use crate::ground::num::Rational;
use crate::Error;

/// The number of weights and biases of a fully connected network with these widths, input
/// first (NB §1.2):
///
/// $$P = \sum_{\ell=1}^{L} (n_{\ell-1} + 1)\, n_\ell$$
///
/// It needs at least two widths, and no width may be zero. A count past `u128` is refused.
///
/// # Example
///
/// ```
/// use fastwsp::law::count::params;
/// assert_eq!(params(&[500, 32, 32, 5]).unwrap(), 17_253);
/// ```
pub fn params(widths: &[u64]) -> Result<u128, Error> {
    if widths.len() < 2 {
        return Err(Error::OutsideDomain {
            operation: "the parameter count",
            reason: format!(
                "{} widths: a network needs an input width and at least one layer",
                widths.len()
            ),
        });
    }
    if let Some(i) = widths.iter().position(|&n| n == 0) {
        return Err(Error::OutsideDomain {
            operation: "the parameter count",
            reason: format!("width {i} is zero"),
        });
    }
    let overflow = Error::Overflow {
        operation: "the parameter count",
    };
    widths.windows(2).try_fold(0u128, |total, pair| {
        let layer = (u128::from(pair[0]) + 1)
            .checked_mul(u128::from(pair[1]))
            .ok_or(overflow.clone())?;
        total.checked_add(layer).ok_or(overflow.clone())
    })
}

/// The size of the edit from `a` to `b`: the number of weights that differ (NB §1.4),
///
/// $$\lVert \Delta \rVert_0 = \#\{\, i : \theta_i \neq \theta_{0,i} \,\}$$
///
/// The two networks must have one architecture: the same widths, activations and layer names.
///
/// # Example
///
/// ```
/// use fastwsp::ground::text::parse;
/// use fastwsp::law::count::edit_size;
///
/// let a = parse("arch 2-1 linear\nL1.W[:, :] = [1, 2]\nL1.b[:] = [0]")?;
/// let b = parse("arch 2-1 linear\nL1.W[:, :] = [1, 5]\nL1.b[:] = [-1]")?;
/// // One weight and one bias differ.
/// assert_eq!(edit_size(&a, &b)?, 2);
/// assert_eq!(edit_size(&a, &a)?, 0);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn edit_size<S: Clone + PartialEq>(a: &Network<S>, b: &Network<S>) -> Result<usize, Error> {
    if !a.same_shape(b) {
        return Err(Error::OutsideDomain {
            operation: "the edit size",
            reason: "the two networks differ in architecture".into(),
        });
    }
    Ok(a.entries()
        .zip(b.entries())
        .filter(|((_, x), (_, y))| x != y)
        .count())
}

/// The share of an edit, exactly: `changed / total` (NB §1.4, ρ = ‖Δ‖₀ / P).
///
/// `total` must be at least 1 and `changed` at most `total`.
///
/// # Example
///
/// ```
/// use fastwsp::law::count::edit_share;
/// use fastwsp::ground::num::Rational;
/// assert_eq!(edit_share(1, 57).unwrap(), Rational::new(1, 57).unwrap());
/// ```
pub fn edit_share(changed: u128, total: u128) -> Result<Rational, Error> {
    let refuse = |reason: String| Error::OutsideDomain {
        operation: "the edit share",
        reason,
    };
    if total == 0 {
        return Err(refuse("there are no weights to share".into()));
    }
    if changed > total {
        return Err(refuse(format!("{changed} changed of {total} weights")));
    }
    let overflow = || Error::Overflow {
        operation: "the edit share",
    };
    let total = i128::try_from(total).map_err(|_| overflow())?;
    let changed = i128::try_from(changed).map_err(|_| overflow())?;
    Rational::new(changed, total)
}

/// How a compiled rule list ends (NB §3.4).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Layout {
    /// Priority weights `2^(r−i+1)` straight into the outputs.
    #[default]
    Weighted,
    /// A priority layer of `r` units, then outputs with weights in {−1, 0, 1}.
    Layered,
}

impl crate::Choice for Layout {
    const OPERATION: &'static str = "a layout";
    const ALL: &'static [Self] = &[Self::Weighted, Self::Layered];
    const WORDS: &'static [&'static str] = &["weighted", "layered"];

    fn read(word: &str) -> Result<Self, crate::Error> {
        word.parse()
    }
}

impl std::str::FromStr for Layout {
    type Err = Error;

    /// `weighted` or `layered`.
    fn from_str(name: &str) -> Result<Self, Error> {
        match name {
            "weighted" => Ok(Self::Weighted),
            "layered" => Ok(Self::Layered),
            _ => Err(Error::OutsideDomain {
                operation: "a layout",
                reason: format!(
                    "there is no layout {name:?}; the layouts are \"weighted\" and \"layered\""
                ),
            }),
        }
    }
}

/// The size of the network that compiles `r` rules over `d` inputs with `λ` distinct comparisons
/// and `a` actions, computed before compiling (NB §3.5):
///
/// $$P = (d+1)\,2\lambda + (2\lambda+1)\,r + (r+1)\,a$$
///
/// which is `params([d, 2λ, r, a])`; `Layered` adds `(r+1)\,r`, giving `params([d, 2λ, r, r, a])`.
/// Every count must be at least 1.
///
/// # Example
///
/// ```
/// use fastwsp::law::count::{compiled_size, params, Layout};
///
/// // 4 rules over 2 inputs, with 3 distinct comparisons and 2 actions: widths [2, 6, 4, 2].
/// assert_eq!(compiled_size(2, 3, 4, 2, Layout::Weighted)?, params(&[2, 6, 4, 2])?);
/// assert_eq!(compiled_size(2, 3, 4, 2, Layout::Weighted)?, 56);
/// // The layered layout adds a layer of 4 units.
/// assert_eq!(compiled_size(2, 3, 4, 2, Layout::Layered)?, params(&[2, 6, 4, 4, 2])?);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn compiled_size(d: u64, lambda: u64, r: u64, a: u64, layout: Layout) -> Result<u128, Error> {
    let steps = lambda.checked_mul(2).ok_or(Error::Overflow {
        operation: "the compiled size",
    })?;
    match layout {
        Layout::Weighted => params(&[d, steps, r, a]),
        Layout::Layered => params(&[d, steps, r, r, a]),
    }
}

/// The signature of a written network (NB §9.3): the share of its weights and biases that are
/// exactly zero, and the number of distinct values among them.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::ground::text::parse;
/// use fastwsp::law::count::signature;
///
/// let xor = parse("arch 2-2-1 relu linear\nL1.W[:, :] = [1, 1, 1, 1]\nL1.b[:] = [0, -1]\n\
///                  L2.W[:, :] = [1, -2]\nL2.b[:] = [0]")?;
/// // Of its 9 weights and biases, 2 are zero, and 4 values are distinct: 1, 0, −1 and −2.
/// assert_eq!(signature(&xor)?, (Rational::new(2, 9)?, 4));
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn signature(net: &Network<Rational>) -> Result<(Rational, usize), Error> {
    let weights = net.weights();
    let zeros = weights.iter().filter(|v| **v == Rational::ZERO).count();
    let distinct: std::collections::BTreeSet<&Rational> = weights.iter().collect();
    let to = |v: usize| {
        i128::try_from(v).map_err(|_| Error::Overflow {
            operation: "the signature",
        })
    };
    Ok((
        Rational::new(to(zeros)?, to(weights.len())?)?,
        distinct.len(),
    ))
}

/// How far rounding a unit's weights can move it (NB §9.4). Rounded to `decimals` places, each
/// weight and the bias moves by at most `δ = 1/(2·10^decimals)`, so "a unit with inputs x then
/// moves by at most δ(‖x‖₁ + 1)":
///
/// $$\text{shift}(x) = \delta\,(\lVert x\rVert_1 + 1), \qquad \delta = \tfrac{1}{2}\,10^{-\text{decimals}}$$
///
/// The bound holds under either tie rule, and it is reached: weights and bias all `δ` from their
/// rounded values, in the direction of the input's signs. Exact; past 38 decimals `δ` leaves the
/// 128-bit range and is refused with `Overflow`.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::law::count::rounding_shift;
/// let x: Vec<Rational> = [1, -2, 3].into_iter().map(Rational::integer).collect();
/// assert_eq!(rounding_shift(&x, 3).unwrap(), Rational::new(7, 2000).unwrap());
/// ```
pub fn rounding_shift(x: &[Rational], decimals: u32) -> Result<Rational, Error> {
    let op = "the rounding law";
    let half_step = 10i128
        .checked_pow(decimals)
        .and_then(|p| p.checked_mul(2))
        .ok_or(Error::Overflow { operation: op })?;
    let norm = x
        .iter()
        .try_fold(Rational::ONE, |s, v| s.checked_add(&v.checked_abs()?))?;
    norm.checked_div(&Rational::integer(half_step))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ground::net::forward;
    use crate::ground::text::parse;
    use crate::ground::text::{render, Digits, Layout as TextLayout};

    fn q(n: i128, d: i128) -> Rational {
        Rational::new(n, d).unwrap()
    }

    #[test]
    fn the_rounding_shift_is_delta_times_the_norm_plus_one() {
        let ints = |v: &[i128]| v.iter().map(|&n| Rational::integer(n)).collect::<Vec<_>>();
        assert_eq!(rounding_shift(&ints(&[1, -2, 3]), 3).unwrap(), q(7, 2000));
        assert_eq!(rounding_shift(&[], 3).unwrap(), q(1, 2000));
        assert_eq!(rounding_shift(&[q(1, 2), q(-1, 4)], 2).unwrap(), q(7, 800));
        assert_eq!(rounding_shift(&ints(&[7]), 0).unwrap(), q(4, 1));
        assert_eq!(rounding_shift(&[q(1, 3); 3], 1).unwrap(), q(1, 10));
        assert!(matches!(
            rounding_shift(&[], 39),
            Err(Error::Overflow { .. })
        ));
    }

    #[test]
    fn the_rounding_shift_is_reached_and_holds() {
        // Every weight exactly δ from its rounded value, at x = [3, 4]: the unit moves by the bound.
        let tight =
            parse("arch 2-1 linear\nL1.W[:, :] = [1/2000, 1/2000]\nL1.b[:] = [1/2000]").unwrap();
        let rounded = parse(&render(&tight, TextLayout::Dense, Digits::Fixed(3))).unwrap();
        let x = [Rational::integer(3), Rational::integer(4)];
        let moved = forward(&rounded, &x).unwrap()[0]
            .checked_sub(&forward(&tight, &x).unwrap()[0])
            .unwrap();
        assert_eq!(moved, q(1, 250));
        assert_eq!(moved, rounding_shift(&x, 3).unwrap());
        // Below the bound: at worst 28/33 of it over (-3..3)^3.
        let unit =
            parse("arch 3-1 linear\nL1.W[:, :] = [1/3, -2/7, 5/11]\nL1.b[:] = [1/6]").unwrap();
        let rounded = parse(&render(&unit, TextLayout::Dense, Digits::Fixed(3))).unwrap();
        assert_eq!(
            rounded.weights(),
            vec![q(333, 1000), q(-143, 500), q(91, 200), q(167, 1000)]
        );
        let range: Vec<Rational> = (-3..=3).map(Rational::integer).collect();
        let mut worst = Rational::ZERO;
        for x in crate::ground::net::grid(&vec![range; 3], 3).unwrap() {
            let shift = forward(&rounded, &x).unwrap()[0]
                .checked_sub(&forward(&unit, &x).unwrap()[0])
                .unwrap()
                .checked_abs()
                .unwrap();
            let ratio = shift.checked_div(&rounding_shift(&x, 3).unwrap()).unwrap();
            worst = worst.max(ratio);
        }
        assert_eq!(worst, q(28, 33));
    }

    #[test]
    fn edit_size_counts_the_weights_that_differ() {
        let a = parse("arch 2-2 linear\nL1.W[:, :] = [1, 2, 3, 4]").unwrap();
        let b = parse("arch 2-2 linear\nL1.W[:, :] = [1, 0, 3, 5]\nL1.b[1] = 1").unwrap();
        assert_eq!(edit_size(&a, &b).unwrap(), 3);
        assert_eq!(edit_size(&a, &a).unwrap(), 0);
        let c = parse("arch 2-2 relu").unwrap();
        assert_eq!(edit_size(&a, &c).unwrap_err().name(), "OutsideDomain");
    }

    #[test]
    fn the_compiled_size_law() {
        let shapes = [
            (1, 1, 1, 2),
            (1, 2, 1, 2),
            (2, 2, 1, 2),
            (3, 3, 3, 3),
            (2, 3, 1, 2),
            (2, 2, 2, 3),
        ];
        let size = |l| -> Vec<u128> {
            shapes
                .iter()
                .map(|&(d, x, r, a)| compiled_size(d, x, r, a, l).unwrap())
                .collect()
        };
        assert_eq!(size(Layout::Weighted), [11, 17, 21, 57, 29, 31]);
        assert_eq!(size(Layout::Layered), [13, 19, 23, 69, 31, 37]);
        assert_eq!(
            compiled_size(0, 1, 1, 1, Layout::Weighted)
                .unwrap_err()
                .name(),
            "OutsideDomain"
        );
    }

    #[test]
    fn the_signatures_of_d1_and_n0() {
        let d1 = parse(
            "arch 1-2-1-2 relu relu linear\nL1.W[:, :] = [1, 1]\nL1.b[:] = [-10, -11]\n\
                        L2.W[:, :] = [1, -1]\nL3.W[:, :] = [0, 2]\nL3.b[:] = [1, 0]",
        )
        .unwrap();
        assert_eq!(signature(&d1).unwrap(), (Rational::new(3, 11).unwrap(), 6));
        let n0 = parse(
            "arch 3-4-4-2 relu relu linear\n\
             L1.W[:, :] = [1, -1/2, 3/4, -3/2, 1, 1/4, 1/2, 2, -1, -1/4, -3/4, 3/2]\n\
             L1.b[:] = [1/2, -1, 1/4, 0]\n\
             L2.W[:, :] = [3/4, -1, 1/2, 1, -1/2, 3/2, -3/4, 1/4, 1, 1/4, -2, -1/2, -1, 1/2, 1, -3/2]\n\
             L2.b[:] = [-1/4, 1/2, 0, 3/4]\n\
             L3.W[:, :] = [1, -3/4, 1/2, -1, -1/2, 1, -1/4, 3/2]\nL3.b[:] = [0, 1/4]",
        )
        .unwrap();
        assert_eq!(signature(&n0).unwrap(), (Rational::new(3, 46).unwrap(), 13));
    }

    #[test]
    fn edit_share_is_exact_and_bounded() {
        let pct = |c, t| edit_share(c, t).unwrap();
        // 2 layers × 64 columns × 1,024 rows of 0.8 billion weights: 64/390,625, or 0.016%.
        assert_eq!(
            pct(131_072, 800_000_000),
            Rational::new(64, 390_625).unwrap()
        );
        assert_eq!(pct(6_073, 171_664), Rational::new(6_073, 171_664).unwrap());
        assert_eq!(pct(0, 5), Rational::ZERO);
        assert_eq!(edit_share(1, 0).unwrap_err().name(), "OutsideDomain");
        assert_eq!(edit_share(6, 5).unwrap_err().name(), "OutsideDomain");
        assert_eq!(edit_share(1, u128::MAX).unwrap_err().name(), "Overflow");
    }

    #[test]
    fn the_law_on_its_smallest_cases() {
        // One unit on one input: a weight and a bias.
        assert_eq!(params(&[1, 1]).unwrap(), 2);
        // 2-3-1: (2+1)·3 + (3+1)·1 = 13.
        assert_eq!(params(&[2, 3, 1]).unwrap(), 13);
    }

    #[test]
    fn the_law_is_additive_over_layers() {
        let widths = [679, 128, 128, 128, 128, 128, 128, 16];
        let by_layer: u128 = widths.windows(2).map(|w| params(w).unwrap()).sum();
        assert_eq!(params(&widths).unwrap(), by_layer);
        assert_eq!(by_layer, 171_664);
    }

    #[test]
    fn fewer_than_two_widths_or_a_zero_width_are_refused() {
        for bad in [&[][..], &[5][..], &[3, 0, 2][..]] {
            assert_eq!(params(bad).unwrap_err().name(), "OutsideDomain");
        }
    }

    #[test]
    fn a_count_past_u128_is_refused() {
        assert_eq!(
            params(&[u64::MAX, u64::MAX, u64::MAX]).unwrap_err().name(),
            "Overflow"
        );
    }
}
