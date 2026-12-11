//! The notebook's checks of NB §9, cost: one test for each, under the claim it ports.
//!
//! A check that draws from a seed is a public function of the seed, `…_under`: its test runs it
//! under the seeds the notebook uses, and `seeds.rs` under seeds 0 … 99.

use fastwsp::ground::net::{decide, evaluate, forward, Mode, Outputs};
use fastwsp::ground::num::Rational;
use fastwsp::ground::seed::Seed;
use fastwsp::law::count::{params, signature};
use fastwsp::make::data::{from_rule, Points};
use fastwsp::Error;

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
