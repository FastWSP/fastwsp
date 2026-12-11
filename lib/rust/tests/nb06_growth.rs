//! The notebook's checks of NB §6, growth: one test for each, under the claim it ports.

use fastwsp::ground::net::{evaluate, Mode, Network, Outputs};
use fastwsp::ground::num::Rational;
use fastwsp::ground::text::parse;
use fastwsp::law::count::params;
use fastwsp::law::table::same_function;
use fastwsp::make::data::from_rule;
use fastwsp::make::grow::{
    add_identity_layer, add_near_identity_layer, add_silent_unit, split_unit,
};
use fastwsp::Error;

/// The line `y = x`, one weight.
const LINE: &str = "arch 1-1 linear\nL1.W[:, :] = [1]";

fn r(n: i128) -> Rational {
    Rational::integer(n)
}

/// The number of weights of a network.
fn size(net: &Network<Rational>) -> Result<u128, Error> {
    let widths: Vec<u64> = net.widths().iter().map(|&w| w as u64).collect();
    params(&widths)
}

/// -3 … 3 in steps of 1/2: values on both sides of zero.
fn halves() -> Result<Vec<Vec<Rational>>, Error> {
    Ok(vec![(-6..=6)
        .map(|v| Rational::new(v, 2))
        .collect::<Result<_, _>>()?])
}

/// `grown` has `weights` weights and computes what D5's reference does on all 512 states.
fn d5_grown(
    grow: impl Fn(&Network<Rational>) -> Result<Network<Rational>, Error>,
    weights: u128,
) -> Result<(), Error> {
    let table = from_rule("D5", None)?;
    let grown = grow(&table.reference)?;
    assert_eq!(size(&grown)?, weights);
    assert!(same_function(&grown, &table.reference, &table.domain)?);
    Ok(())
}

/// one more unit with zero outgoing weights: 57 -> 67 weights, the same outputs on all 512
/// states
#[test]
fn a_silent_unit_keeps_the_function() -> Result<(), Error> {
    for incoming in [[0; 6], [1, -2, 3, 0, -1, 2], [3; 6]] {
        let incoming = incoming.map(r);
        d5_grown(|net| add_silent_unit(net, "L2", &incoming, &r(-3)), 67)?;
    }
    Ok(())
}

/// one unit split into two halves: 57 -> 67 weights, the same outputs on all 512 states
#[test]
fn a_unit_split_into_two_halves_keeps_the_function() -> Result<(), Error> {
    d5_grown(|net| split_unit(net, "L2", 1), 67)
}

/// an identity layer after the first hidden layer: 57 -> 99 weights, the same outputs on all 512
/// states
#[test]
fn an_identity_layer_after_the_first_hidden_layer_keeps_the_function() -> Result<(), Error> {
    d5_grown(|net| add_identity_layer(net, "L1", false), 99)
}

/// an identity layer after the second hidden layer: 57 -> 69 weights, the same outputs on all 512
/// states
#[test]
fn an_identity_layer_after_the_second_hidden_layer_keeps_the_function() -> Result<(), Error> {
    d5_grown(|net| add_identity_layer(net, "L2", false), 69)
}

/// where values can be negative a plain identity ReLU layer changes the function
#[test]
fn a_plain_identity_relu_layer_changes_a_function_that_goes_negative() -> Result<(), Error> {
    let line = parse(LINE)?;
    let plain = parse("arch 1-1-1 relu linear\nL1.W[:, :] = [1]\nL2.W[:, :] = [1]")?;
    assert!(!same_function(&plain, &line, &halves()?)?);
    assert!(
        matches!(
            add_identity_layer(&line, "L1", false),
            Err(Error::OutsideDomain { .. })
        ),
        "a plain identity layer was placed where values can be negative"
    );
    Ok(())
}

/// and the pair relu(x) - relu(-x) restores it, at twice the width
#[test]
fn the_pair_relu_x_minus_relu_minus_x_restores_it() -> Result<(), Error> {
    let line = parse(LINE)?;
    let pair = add_identity_layer(&line, "L1", true)?;
    assert_eq!(pair.widths(), [1, 1, 2, 1]);
    assert!(same_function(&pair, &line, &halves()?)?);
    Ok(())
}

/// tanh has no exact identity: |tanh(e x)/e - x| stays within e^2 |x|^3 / 3 (float mode, e = 0.1
/// and 0.01, |x| <= 3)
#[test]
fn a_tanh_near_identity_stays_within_e2_x3_over_3() -> Result<(), Error> {
    let line = parse(LINE)?;
    for e in [Rational::new(1, 10)?, Rational::new(1, 100)?] {
        let net = add_near_identity_layer(&line, "L1", &e)?;
        for k in -30..=30 {
            let x = Rational::new(k, 10)?;
            let Outputs::Float(out) = evaluate(&net, &[x], Mode::Float)? else {
                unreachable!("float mode gives floats")
            };
            let x_abs = x.checked_abs()?;
            let bound = e
                .checked_mul(&e)?
                .checked_mul(&x_abs.checked_mul(&x_abs)?.checked_mul(&x_abs)?)?
                .checked_div(&r(3))?;
            assert!((out[0] - x.to_f64()).abs() <= bound.to_f64() + 1e-12);
        }
    }
    Ok(())
}
