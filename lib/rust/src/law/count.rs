//! `count`: parameter-count law; edit size and share; compiled-size law; written-network signature; rounding law.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - COUNT-PARAMS parameter-count law: [`params`], implemented
//! - COUNT-EDIT edit size and share: [`edit_size`], [`edit_share`], implemented
//! - COUNT-COMPILED compiled-size law: `count::compiled_size`, planned
//! - COUNT-SIGNATURE written-network signature: `count::signature`, planned
//! - COUNT-ROUNDING rounding law: `count::rounding_shift`, planned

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
/// ```
/// use corewsp::law::count::params;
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
/// ```
/// use corewsp::law::count::edit_share;
/// use corewsp::ground::num::Rational;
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ground::text::parse;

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
