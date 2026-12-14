//! Exact fractions at integer speed (NET-SCALED, LLD §6.2), held at every point of every table and
//! of the timing run's workload: the network scaled to whole weights gives C times the outputs,
//! and its `f64` path gives the exact outputs, never a rounded one.

mod workload;

use fastwsp::ground::net::{forward, scaled, Network};
use fastwsp::ground::num::Rational;
use fastwsp::ground::seed::Seed;
use fastwsp::make::data::{from_rule, Points};

const TABLES: [&str; 8] = ["D1", "D2", "D3", "D4", "D5", "D6", "D7", "D8"];

/// Holds `net` scaled over `domain` to the law at each of `points`: whole weights, a bound under
/// 2⁵³, `N'(D·x) = C·N(x)` and `f64` giving `N(x)` exactly. Returns how many points it held.
fn holds(
    what: &str,
    net: &Network<Rational>,
    domain: &[Vec<Rational>],
    points: &[Vec<Rational>],
) -> usize {
    let s = scaled(net, domain).unwrap_or_else(|e| panic!("{what}: not scaled: {e}"));
    assert!(
        s.network().weights().iter().all(Rational::is_integer),
        "{what}: a weight is not whole"
    );
    assert!(s.exact(), "{what}: its bound {} reaches 2^53", s.bound());
    for x in points {
        let want = forward(net, x).expect("the exact pass");
        let at: Vec<Rational> = x
            .iter()
            .map(|v| v.checked_mul(&s.input_scale()).unwrap())
            .collect();
        let times: Vec<Rational> = want
            .iter()
            .map(|v| v.checked_mul(&s.scale()).unwrap())
            .collect();
        assert_eq!(
            forward(s.network(), &at).unwrap(),
            times,
            "{what} at {x:?}: not C times the outputs"
        );
        assert_eq!(
            s.forward(x).unwrap(),
            want,
            "{what} at {x:?}: f64 gives another output"
        );
    }
    points.len()
}

/// Every table, D1 to D8, under seeds 0 … 99 (a table that draws nothing is the same under each):
/// its reference network scaled over its domain gives C times its outputs at every one of its
/// points, and f64 gives them exactly.
#[test]
fn every_table_scales_to_c_times_its_outputs_under_every_seed() {
    let mut held = 0;
    for seed in 0..100 {
        for name in TABLES {
            let t = from_rule(name, Some(Seed(seed))).expect("the table builds");
            let points: Vec<Vec<Rational>> = match &t.points {
                Points::Classes(p) => p.iter().map(|(x, _)| x.clone()).collect(),
                Points::Values(p) => p.iter().map(|(x, _)| x.clone()).collect(),
            };
            held += holds(
                &format!("{name} under seed {seed}"),
                &t.reference,
                &t.domain,
                &points,
            );
        }
    }
    // 16 + 32 + 4 + 64 + 512 + 256 + 100 + 65 points a seed.
    assert_eq!(held, 1049 * 100);
}

/// The timing run's five networks, whose weights are whole, ternary, sparse, dyadic and general
/// fractions: each scaled over 0 … 5 gives C times its outputs at all 1,000 points, and f64 gives
/// them exactly.
#[test]
fn every_timing_network_scales_to_c_times_its_outputs() {
    let points = workload::points();
    for (kind, net) in workload::networks() {
        assert_eq!(holds(kind, &net, &workload::domain(), &points), 1000);
    }
}
