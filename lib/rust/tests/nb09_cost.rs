//! The notebook's checks of NB §9, cost: one test for each, under the claim it ports.
//!
//! A check that draws from a seed is a public function of the seed, `…_under`: its test runs it
//! under the seeds the notebook uses, and `seeds.rs` under seeds 0 … 99.

use fastwsp::ground::net::{decide, evaluate, forward, Mode, Network, Outputs};
use fastwsp::ground::num::Rational;
use fastwsp::ground::seed::Seed;
use fastwsp::ground::text::parse;
use fastwsp::know::bound::{
    complete, decision_safe, interval, interval_layers, linear, linear_layers, query, verify,
    Answer, Certificate, Range,
};
use fastwsp::law::count::{params, rounding_shift, signature};
use fastwsp::make::build::{realize, Recipe};
use fastwsp::make::data::{from_rule, Points};
use fastwsp::Error;

fn r(n: i128) -> Rational {
    Rational::integer(n)
}

/// The number of weights of a network.
fn size(net: &Network<Rational>) -> Result<u128, Error> {
    let widths: Vec<u64> = net.widths().iter().map(|&w| w as u64).collect();
    params(&widths)
}

/// D5's box, [0, 7]^3.
fn d5_box() -> Vec<Range> {
    vec![(r(0), r(7)); 3]
}

/// D5's reference and its 512 states.
fn d5_and_states() -> Result<(Network<Rational>, Vec<Vec<Rational>>), Error> {
    let table = from_rule("D5", None)?;
    let Points::Classes(points) = table.points else {
        unreachable!("D5 has classes")
    };
    Ok((
        table.reference,
        points.into_iter().map(|(x, _)| x).collect(),
    ))
}

/// The seed the notebook's checks use.
const NOTEBOOK: Seed = Seed(20_261_204);

/// the Go network is more than 20 times larger than the most a 128,000-token reply could hold at
/// 2 tokens a weight
#[test]
fn the_go_network_is_over_20_times_what_a_reply_can_hold() -> Result<(), Error> {
    assert!(params(&[243, 512, 512, 512, 512, 512, 512, 82])? > 20 * 128_000 / 2);
    Ok(())
}

/// every compiled reference network uses at most 12 distinct values; D3, D5 and D7 use 5, 7 and
/// 5, with 4/21, 31/57 and 13/31 of their weights exactly zero
#[test]
fn every_compiled_reference_uses_at_most_12_values() -> Result<(), Error> {
    (0..20).try_for_each(|s| every_compiled_reference_uses_at_most_12_values_under(Seed(s)))
}

pub fn every_compiled_reference_uses_at_most_12_values_under(seed: Seed) -> Result<(), Error> {
    for name in ["D1", "D2", "D3", "D5", "D6", "D7"] {
        assert!(signature(&from_rule(name, Some(seed))?.reference)?.1 <= 12);
    }
    let fixed = ["D3", "D5", "D7"]
        .map(|name| signature(&from_rule(name, None)?.reference))
        .into_iter()
        .collect::<Result<Vec<_>, Error>>()?;
    assert_eq!(
        fixed,
        [
            (Rational::new(4, 21)?, 5),
            (Rational::new(31, 57)?, 7),
            (Rational::new(13, 31)?, 5)
        ]
    );
    Ok(())
}

/// every classification reference decides with a margin of at least 1 between the best and the
/// second output
#[test]
fn every_reference_decides_with_a_margin_of_at_least_1() -> Result<(), Error> {
    every_reference_decides_with_a_margin_of_at_least_1_under(NOTEBOOK)
}

pub fn every_reference_decides_with_a_margin_of_at_least_1_under(seed: Seed) -> Result<(), Error> {
    for name in ["D1", "D2", "D3", "D4", "D5", "D6", "D7"] {
        let table = from_rule(name, Some(seed))?;
        let Points::Classes(points) = &table.points else {
            unreachable!("a rule table has classes")
        };
        for (x, _) in points {
            let mut out = forward(&table.reference, x)?;
            out.sort();
            let (best, second) = (out[out.len() - 1], out[out.len() - 2]);
            assert!(best.checked_sub(&second)? >= Rational::integer(1));
        }
    }
    Ok(())
}

/// moving every weight of the D5 reference by up to 0.0005, in any direction, never changes one of
/// its 512 decisions
#[test]
fn moving_every_d5_weight_by_0_0005_changes_no_decision() -> Result<(), Error> {
    let table = from_rule("D5", None)?;
    let Points::Classes(points) = &table.points else {
        unreachable!("D5 has classes")
    };
    let radius = Mode::Interval(Rational::new(1, 2000)?);
    for (x, _) in points {
        let chosen = decide(&table.reference, x)?;
        let Outputs::Interval(out) = evaluate(&table.reference, x, radius)? else {
            unreachable!("interval mode gives intervals")
        };
        for (k, other) in out.iter().enumerate().filter(|(k, _)| *k != chosen) {
            assert!(out[chosen].lo() - other.hi() > 0.0, "output {k} could win");
        }
    }
    Ok(())
}

/// a recipe's length does not grow with the network it writes: parity(8) and parity(64) are 9 and
/// 10 characters for 81 and 4,225 weights; D5's rule list as a recipe realizes D5's reference
/// exactly, and a name outside the constructions is refused when the text is read, never run
#[test]
fn a_recipes_length_does_not_grow_with_the_network() -> Result<(), Error> {
    for (text, length, weights) in [("parity(8)", 9, 81), ("parity(64)", 10, 4_225)] {
        let recipe = Recipe::parse(text)?;
        assert_eq!(
            (recipe.length(), size(&realize(&recipe)?)?),
            (length, weights)
        );
    }
    let rules = "if x0 < 2: 1\\nelif x1 >= 1 and x0 - x2 >= 1: 2\\nelif x1 >= 1: 1\\nelse: 0";
    let d5 = Recipe::parse(&format!(
        r#"compile_rules("{rules}", 3, [[0, 7], [0, 7], [0, 7]])"#
    ))?;
    assert_eq!(realize(&d5)?, from_rule("D5", None)?.reference);
    assert_eq!(
        Recipe::parse("exec(1)").unwrap_err().name(),
        "OutsideDomain"
    );
    Ok(())
}

/// three decimals move a unit by at most d(|x|_1 + 1) with d = 1/2000, 11/1000 at (7, 7, 7); all
/// 512 of D5's decisions are certified safe at that d, fewer as d grows (289 at 1/200, 18 at 1/10),
/// and a tie is never safe, not even at d = 0
#[test]
fn three_decimals_move_a_unit_by_at_most_the_rounding_law() -> Result<(), Error> {
    let (d5, states) = d5_and_states()?;
    let d = Rational::new(1, 2000)?;
    for x in &states {
        let norm = x
            .iter()
            .try_fold(r(1), |s, v| s.checked_add(&v.checked_abs()?))?;
        assert_eq!(rounding_shift(x, 3)?, d.checked_mul(&norm)?);
    }
    assert_eq!(rounding_shift(&[r(7); 3], 3)?, Rational::new(11, 1000)?);
    let mut safe = Vec::new();
    for delta in [d, Rational::new(1, 200)?, Rational::new(1, 10)?] {
        let mut n = 0;
        for x in &states {
            n += usize::from(decision_safe(&d5, x, &delta)?);
        }
        safe.push(n);
    }
    assert_eq!(safe, [512, 289, 18]);
    let net = parse(
        "arch 1-2-1-2 relu relu linear\nL1.W[:, :] = [1, 1]\nL1.b[:] = [-10, -11]\n\
         L2.W[:, :] = [1, -1]\nL2.b[:] = [0]\nL3.W[:, :] = [0, 2]\nL3.b[:] = [1, 0]",
    )?;
    assert!(!decision_safe(&net, &[Rational::new(21, 2)?], &r(0))?);
    assert!(decision_safe(&net, &[Rational::new(41, 4)?], &r(0))?);
    Ok(())
}

/// on D5's box [0, 7]^3, interval propagation bounds outputs 1 and 2 above by 62 and 52 and the
/// linear relaxation by 18 and 28; the relaxation is never looser, at any layer, and both hold
/// every output at all 512 states
#[test]
fn the_linear_relaxation_is_never_looser_than_intervals() -> Result<(), Error> {
    let (d5, states) = d5_and_states()?;
    let (loose, tight) = (interval(&d5, &d5_box())?, linear(&d5, &d5_box())?);
    assert_eq!(
        [loose[1].1, loose[2].1, tight[1].1, tight[2].1],
        [62, 52, 18, 28].map(r)
    );
    let (by_layer, tight_by_layer) = (
        interval_layers(&d5, &d5_box())?,
        linear_layers(&d5, &d5_box())?,
    );
    for (ls, ts) in by_layer.iter().zip(&tight_by_layer) {
        for ((a, b), (c, d)) in ls.iter().zip(ts) {
            assert!(a <= c && c <= d && d <= b);
        }
    }
    for x in &states {
        let y = forward(&d5, x)?;
        for bounds in [&loose, &tight] {
            assert!(bounds
                .iter()
                .zip(&y)
                .all(|((lo, hi), v)| lo <= v && v <= hi));
        }
    }
    Ok(())
}

/// branch and bound makes the bound exact: outputs 1 and 2 reach at most 10 and 4 on the box, at
/// states of the table; the query at that value is proven, one below it gives a state that exceeds
/// it, and the certificate checks against the network alone, and fails with its bound lowered by 1
#[test]
fn branch_and_bound_makes_the_bound_exact() -> Result<(), Error> {
    let (d5, states) = d5_and_states()?;
    for (k, top) in [(1, r(10)), (2, r(4))] {
        let objective = ((0..3).map(|j| r(i128::from(j == k))).collect(), r(0));
        let found = complete(&d5, &d5_box(), &objective, 4096)?;
        assert_eq!(found.bound, top);
        assert_eq!(forward(&d5, &found.x)?[k], top);
        assert!(states.contains(&found.x));
        assert_eq!(
            query(&d5, &d5_box(), &objective, &top, 4096)?,
            Answer::Proven(top)
        );
        let below = top.checked_sub(&r(1))?;
        let Answer::Counterexample(x) = query(&d5, &d5_box(), &objective, &below, 4096)? else {
            panic!("a value below the maximum was proven")
        };
        assert!(forward(&d5, &x)?[k] > below);
        assert!(verify(&d5, &d5_box(), &objective, &found)?.is_empty());
        let lowered = Certificate {
            bound: below,
            ..found
        };
        assert!(!verify(&d5, &d5_box(), &objective, &lowered)?.is_empty());
    }
    Ok(())
}
