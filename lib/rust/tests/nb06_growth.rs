//! The notebook's checks of NB §6, growth: one test for each, under the claim it ports.

use fastwsp::ground::net::{evaluate, forward, Mode, Network, Outputs};
use fastwsp::ground::num::Rational;
use fastwsp::ground::text::{parse, render, Digits, Layout};
use fastwsp::know::bound::{unit_status, Status};
use fastwsp::know::shrink::{
    drop_dead, drop_identity_layers, drop_unheard, drop_unheard_input, merge_duplicates,
};
use fastwsp::law::count::params;
use fastwsp::law::table::same_function;
use fastwsp::make::data::{from_rule, Points};
use fastwsp::make::grow::{
    add_identity_layer, add_near_identity_layer, add_silent_input, add_silent_unit, split_unit,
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

fn text(net: &Network<Rational>) -> String {
    render(net, Layout::Dense, Digits::Exact)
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

/// the silent unit run backwards: removing the units nothing hears gives D5 back from each of the
/// three wider networks, and leaves D5, whose every unit is heard, as it is
#[test]
fn removing_the_units_nothing_hears_gives_d5_back() -> Result<(), Error> {
    let d5 = from_rule("D5", None)?.reference;
    for incoming in [[0; 6], [1, -2, 3, 0, -1, 2], [3; 6]] {
        let wider = add_silent_unit(&d5, "L2", &incoming.map(r), &r(-3))?;
        assert_eq!(text(&drop_unheard(&wider)?), text(&d5));
    }
    assert_eq!(text(&drop_unheard(&d5)?), text(&d5));
    Ok(())
}

/// the split run backwards: merging proportional duplicates gives D5 back from each unit of L1 and
/// L2 split in two, and leaves D5, which has none, as it is
#[test]
fn merging_proportional_duplicates_gives_d5_back() -> Result<(), Error> {
    let d5 = from_rule("D5", None)?.reference;
    for (layer, units) in [("L1", 6), ("L2", 3)] {
        for unit in 0..units {
            assert_eq!(
                text(&merge_duplicates(&split_unit(&d5, layer, unit)?)?),
                text(&d5)
            );
        }
    }
    assert_eq!(text(&merge_duplicates(&d5)?), text(&d5));
    Ok(())
}

/// the identity layer run backwards: removing exact identity layers gives D5 back from either
/// deeper network, and the line back from the pair relu(x) - relu(-x)
#[test]
fn removing_exact_identity_layers_gives_the_network_back() -> Result<(), Error> {
    let d5 = from_rule("D5", None)?.reference;
    for after in ["L1", "L2"] {
        let deeper = add_identity_layer(&d5, after, false)?;
        assert_eq!(text(&drop_identity_layers(&deeper)?), text(&d5));
    }
    let line = parse(LINE)?;
    let pair = add_identity_layer(&line, "L1", true)?;
    assert_eq!(text(&drop_identity_layers(&pair)?), text(&line));
    Ok(())
}

/// an input nobody listens to: D5 reading a fourth input gives D5's outputs on all 512 states
/// whatever that input holds, and removing it gives D5 back; an input a unit hears is not removed
#[test]
fn an_input_nobody_listens_to_changes_nothing() -> Result<(), Error> {
    let table = from_rule("D5", None)?;
    let d5 = &table.reference;
    let wider = add_silent_input(d5)?;
    assert_eq!(wider.widths(), [4, 6, 3, 3]);
    let Points::Classes(points) = &table.points else {
        unreachable!("D5 has classes")
    };
    for (x, _) in points {
        for v in [r(-5), r(0), Rational::new(7, 3)?] {
            let more: Vec<Rational> = x.iter().copied().chain([v]).collect();
            assert_eq!(forward(&wider, &more)?, forward(d5, x)?);
        }
    }
    assert_eq!(text(&drop_unheard_input(&wider, 3)?), text(d5));
    assert_eq!(
        drop_unheard_input(d5, 0).unwrap_err().name(),
        "OutsideDomain"
    );
    Ok(())
}

/// units certified dead on a box are removed with no change on it: with fuel in 0..1 and load 0,
/// five of L1's six units and two of L2's three are dead, and the 3-1-1-3 network left gives D5's
/// outputs on the 16 points of the box; on the whole domain none is dead and nothing is removed
#[test]
fn units_certified_dead_on_a_box_are_removed_with_no_change_on_it() -> Result<(), Error> {
    let d5 = from_rule("D5", None)?.reference;
    let span = |lo, hi| (r(lo), r(hi));
    let small_box = [span(0, 1), span(0, 0), span(0, 7)];
    let status = unit_status(&d5, &small_box)?;
    let dead = |s: &Option<Vec<Status>>| {
        s.as_ref()
            .map(|u| u.iter().filter(|&&v| v == Status::Dead).count())
    };
    assert_eq!(
        status.iter().map(dead).collect::<Vec<_>>(),
        [Some(5), Some(2), None]
    );
    let small = drop_dead(&d5, &small_box)?;
    assert_eq!(small.widths(), [3, 1, 1, 3]);
    let ranges = |hi: [i128; 3]| hi.map(|h| (0..=h).map(r).collect::<Vec<_>>()).to_vec();
    assert!(same_function(&small, &d5, &ranges([1, 0, 7]))?);
    let whole = [span(0, 7), span(0, 7), span(0, 7)];
    assert!(unit_status(&d5, &whole)?
        .iter()
        .all(|s| dead(s).unwrap_or(0) == 0));
    assert_eq!(drop_dead(&d5, &whole)?.widths(), d5.widths());
    Ok(())
}
