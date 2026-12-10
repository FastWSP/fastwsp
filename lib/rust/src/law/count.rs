//! `count`: parameter-count law; edit size and share; compiled-size law; written-network signature; rounding law.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - COUNT-PARAMS parameter-count law: [`params`], implemented
//! - COUNT-EDIT edit size and share: `count::edit_size, count::edit_share`, planned
//! - COUNT-COMPILED compiled-size law: `count::compiled_size`, planned
//! - COUNT-SIGNATURE written-network signature: `count::signature`, planned
//! - COUNT-ROUNDING rounding law: `count::rounding_shift`, planned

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

#[cfg(test)]
mod tests {
    use super::params;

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
