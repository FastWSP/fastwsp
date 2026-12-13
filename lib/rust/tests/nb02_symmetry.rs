//! The notebook's checks of NB §2, symmetry: one test for each, under the claim it ports.
//!
//! A check that draws from a seed is a public function of the seed, `…_under`: its test runs it
//! under the notebook's seed, and `seeds.rs` under seeds 0 … 99.

use fastwsp::ground::edit::apply;
use fastwsp::ground::net::{evaluate, forward, grid, scaled, Mode, Network, Outputs};
use fastwsp::ground::num::{float_error, Rational};
use fastwsp::ground::seed::Seed;
use fastwsp::ground::text::{parse, render, Digits, Layout};
use fastwsp::law::sym::{canonical, flip, permute, rescale};
use fastwsp::law::table::same_function;
use fastwsp::make::fault::{plant, Fault};
use fastwsp::Error;

/// The seed the notebook's checks use.
const NOTEBOOK: Seed = Seed(20_261_204);

/// The tanh network of NB §2.3.
const TANH: &str = "arch 1-3-1 tanh linear\nL1.W[:, :] = [7/10, -11/10, 3/10]\n\
                    L1.b[:] = [-1/5, 2/5, 9/10]\nL2.W[:, :] = [3/2, -3/5, 2]";

/// Each of three inputs ranging over -2 … 2: 125 points.
fn cube() -> Vec<Vec<Rational>> {
    vec![(-2..=2).map(Rational::integer).collect(); 3]
}

fn random_3_4_4_2(seed: Seed) -> Result<Network<Rational>, Error> {
    Network::random(&[3, 4, 4, 2], seed, None, None, None)
}

fn float_outputs(net: &Network<Rational>, x: &[Rational]) -> Result<Vec<f64>, Error> {
    match evaluate(net, x, Mode::Float)? {
        Outputs::Float(out) => Ok(out),
        _ => unreachable!("float mode gives floats"),
    }
}

/// reordering hidden units: different weights, the same function on all 125 inputs
#[test]
fn reordering_hidden_units_keeps_the_function() -> Result<(), Error> {
    reordering_hidden_units_keeps_the_function_under(NOTEBOOK)
}

pub fn reordering_hidden_units_keeps_the_function_under(seed: Seed) -> Result<(), Error> {
    let net = random_3_4_4_2(seed)?;
    let moved = permute(&net, "L1", &[2, 0, 3, 1])?;
    assert!(moved != net && same_function(&moved, &net, &cube())?);
    Ok(())
}

/// scaling a ReLU unit in by 7/3 and out by 3/7: different weights, the same function
#[test]
fn scaling_a_relu_unit_in_and_out_keeps_the_function() -> Result<(), Error> {
    scaling_a_relu_unit_in_and_out_keeps_the_function_under(NOTEBOOK)
}

pub fn scaling_a_relu_unit_in_and_out_keeps_the_function_under(seed: Seed) -> Result<(), Error> {
    let net = random_3_4_4_2(seed)?;
    let scaled = rescale(&net, "L2", 0, &Rational::new(7, 3)?)?;
    assert!(scaled != net && same_function(&scaled, &net, &cube())?);
    Ok(())
}

/// the same scaling with a negative factor changes the function
#[test]
fn a_negative_factor_changes_the_function() -> Result<(), Error> {
    a_negative_factor_changes_the_function_under(NOTEBOOK)
}

pub fn a_negative_factor_changes_the_function_under(seed: Seed) -> Result<(), Error> {
    let net = random_3_4_4_2(seed)?;
    let negated = apply(
        &net,
        "L2.W[0, :] *= -7/3\nL2.b[0] *= -7/3\nL3.W[:, 0] *= -3/7",
    )?;
    assert!(!same_function(&negated, &net, &cube())?);
    assert!(
        matches!(
            rescale(&net, "L2", 0, &Rational::new(-7, 3)?),
            Err(Error::OutsideDomain { .. })
        ),
        "a negative factor is no symmetry, and rescale must refuse it"
    );
    Ok(())
}

/// a 3-4-4-2 network has 4! x 4! = 576 reorderings of one function
#[test]
fn a_3_4_4_2_network_has_576_reorderings() -> Result<(), Error> {
    a_3_4_4_2_network_has_576_reorderings_under(NOTEBOOK)
}

pub fn a_3_4_4_2_network_has_576_reorderings_under(seed: Seed) -> Result<(), Error> {
    let net = random_3_4_4_2(seed)?;
    let mut orders = Vec::new();
    for a in 0..4 {
        for b in 0..4 {
            for c in 0..4 {
                for d in 0..4 {
                    let order = [a, b, c, d];
                    if (0..4).all(|u| order.contains(&u)) {
                        orders.push(order);
                    }
                }
            }
        }
    }
    let mut copies = Vec::new();
    for p in &orders {
        for q in &orders {
            copies.push(permute(&permute(&net, "L1", p)?, "L2", q)?);
        }
    }
    let texts: std::collections::BTreeSet<String> = copies
        .iter()
        .map(|c| render(c, Layout::Dense, Digits::Exact))
        .collect();
    assert_eq!(texts.len(), 576);
    for c in &copies {
        assert!(same_function(c, &net, &cube())?);
    }
    Ok(())
}

/// tanh: negating one unit's incoming and outgoing weights leaves the function unchanged (float
/// mode, to 1e-12)
#[test]
fn negating_a_tanh_unit_on_both_sides_keeps_the_function() -> Result<(), Error> {
    let net = parse(TANH)?;
    let flipped = flip(&net, "L1", 1)?;
    assert!(flipped != net);
    for k in -50..=50 {
        let x = [Rational::new(k, 10)?];
        let (a, b) = (float_outputs(&flipped, &x)?, float_outputs(&net, &x)?);
        assert!((a[0] - b[0]).abs() < 1e-12);
    }
    Ok(())
}

/// exact mode refuses a tanh layer; it does not treat it as linear
#[test]
fn exact_mode_refuses_a_tanh_layer() -> Result<(), Error> {
    let net = parse(TANH)?;
    assert!(
        matches!(
            evaluate(&net, &[Rational::integer(1)], Mode::Exact),
            Err(Error::InexactRefused { .. })
        ),
        "exact mode evaluated a tanh layer"
    );
    Ok(())
}

/// float mode follows exact mode on the random rational network: on all 125 inputs the
/// difference stays within fastwsp's own bound, which is below 1e-12
#[test]
fn float_mode_stays_within_its_bound_of_exact_mode() -> Result<(), Error> {
    float_mode_stays_within_its_bound_of_exact_mode_under(NOTEBOOK)
}

pub fn float_mode_stays_within_its_bound_of_exact_mode_under(seed: Seed) -> Result<(), Error> {
    let net = random_3_4_4_2(seed)?;
    let bound = float_error(&net, &cube())?;
    assert!(bound < 1e-12);
    for x in grid(&cube(), 3)? {
        let Outputs::Exact(exact) = evaluate(&net, &x, Mode::Exact)? else {
            unreachable!("exact mode gives rationals")
        };
        for (f, e) in float_outputs(&net, &x)?.iter().zip(&exact) {
            assert!((f - e.to_f64()).abs() <= bound);
        }
    }
    Ok(())
}

/// every layer at once: the random 3-4-4-2 network with weights in sevenths, ninths and tenths,
/// scaled to whole weights, gives C times its outputs at all 125 inputs, and floats on the whole
/// network give its exact outputs; a network whose bound reaches 2^53 is refused the float path
#[test]
fn every_layer_at_once_gives_c_times_the_outputs_exactly_in_floats() -> Result<(), Error> {
    every_layer_at_once_gives_c_times_the_outputs_exactly_in_floats_under(NOTEBOOK)
}

pub fn every_layer_at_once_gives_c_times_the_outputs_exactly_in_floats_under(
    seed: Seed,
) -> Result<(), Error> {
    let net = Network::random(&[3, 4, 4, 2], seed, None, Some(&[7, 9, 10]), None)?;
    let s = scaled(&net, &cube())?;
    assert!(s.exact() && s.network().weights().iter().all(Rational::is_integer));
    for x in grid(&cube(), 3)? {
        let want = forward(&net, &x)?;
        let times = want
            .iter()
            .map(|v| v.checked_mul(&s.scale()))
            .collect::<Result<Vec<_>, Error>>()?;
        assert_eq!(forward(s.network(), &x)?, times);
        assert_eq!(s.forward(&x)?, want);
    }
    let wide = parse("arch 1-1 linear\nL1.W[:, :] = [134217728]\nL1.b[:] = [0]")?;
    let wide = scaled(&wide, &[vec![Rational::ZERO, Rational::integer(1 << 27)]])?;
    let refused = wide.forward(&[Rational::ONE]);
    assert_eq!(refused.unwrap_err().name(), "InexactRefused");
    Ok(())
}

/// one representative of all the copies: the 576 reorderings of the random 3-4-4-2 network, each
/// with a unit scaled by 7/3, share its canonical form, which computes the same function and is its
/// own canonical form; the network with its two outputs exchanged has another
#[test]
fn every_copy_shares_one_canonical_form() -> Result<(), Error> {
    every_copy_shares_one_canonical_form_under(NOTEBOOK)
}

pub fn every_copy_shares_one_canonical_form_under(seed: Seed) -> Result<(), Error> {
    let net = random_3_4_4_2(seed)?;
    let text = |n: &Network<Rational>| render(n, Layout::Dense, Digits::Exact);
    let form = text(&canonical(&net)?);
    let orders: Vec<[usize; 4]> = (0..4usize.pow(4))
        .map(|i| [i / 64, i / 16 % 4, i / 4 % 4, i % 4])
        .filter(|o| (0..4).all(|u| o.contains(&u)))
        .collect();
    let mut copies = Vec::new();
    for p in &orders {
        for q in &orders {
            let moved = permute(&permute(&net, "L1", p)?, "L2", q)?;
            copies.push(rescale(&moved, "L2", q[0], &Rational::new(7, 3)?)?);
        }
    }
    let mut texts: Vec<String> = copies.iter().map(text).collect();
    texts.sort();
    texts.dedup();
    assert_eq!(texts.len(), 576);
    for c in &copies {
        assert_eq!(text(&canonical(c)?), form);
    }
    assert!(same_function(&canonical(&net)?, &net, &cube())?);
    assert_eq!(text(&canonical(&canonical(&net)?)?), form);
    let swapped = plant(&net, Fault::SwappedOutputs { rows: (0, 1) })?;
    assert!(text(&canonical(&swapped)?) != form && !same_function(&swapped, &net, &cube())?);
    Ok(())
}
