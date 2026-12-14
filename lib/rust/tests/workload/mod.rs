//! The timing run's workload (LLD §9.5), shared by the timing run, which times it, and by
//! `scaled.rs`, which holds the scaled network to it at every point.
//!
//! - **The networks**: `Network::random` of widths 16-64-64-16 (relu, relu, linear) under seed 1,
//!   one for each kind of weight: `binary` (±1), `ternary` (−1, 0, 1), `sparse-whole` (two in three
//!   zero, the rest ±1 … ±3), `dyadic` (the defaults, ±1 … ±4 over 1, 2 and 4) and `fractions`
//!   (±1 … ±5 over 7, 9 and 10).
//! - **The points**: 1,000 of them, input `i` of point `p` being the whole number
//!   `(7p + 3i + pi) mod 6`, so every input lies in 0 … 5.

use fastwsp::ground::net::Network;
use fastwsp::ground::num::Rational;
use fastwsp::ground::seed::Seed;

pub const SEED: Seed = Seed(1);
pub const WIDTHS: [usize; 4] = [16, 64, 64, 16];
pub const POINTS: i128 = 1000;

/// Each kind of weight: its name, the numerators drawn from and the denominators, `None` for the
/// defaults.
type Kind = (&'static str, Option<Vec<i128>>, Option<Vec<i128>>);

fn kinds() -> Vec<Kind> {
    let mut sparse = vec![0; 12];
    sparse.extend([-3, -2, -1, 1, 2, 3]);
    vec![
        ("binary", Some(vec![-1, 1]), Some(vec![1])),
        ("ternary", Some(vec![-1, 0, 1]), Some(vec![1])),
        ("sparse-whole", Some(sparse), Some(vec![1])),
        ("dyadic", None, None),
        (
            "fractions",
            Some(vec![-5, -4, -3, -2, -1, 1, 2, 3, 4, 5]),
            Some(vec![7, 9, 10]),
        ),
    ]
}

/// Each kind's name and its network.
pub fn networks() -> Vec<(&'static str, Network<Rational>)> {
    kinds()
        .into_iter()
        .map(|(kind, nums, dens)| {
            let net = Network::random(&WIDTHS, SEED, nums.as_deref(), dens.as_deref(), None)
                .expect("the workload's network");
            (kind, net)
        })
        .collect()
}

/// The 1,000 points.
pub fn points() -> Vec<Vec<Rational>> {
    (0..POINTS)
        .map(|p| {
            (0..WIDTHS[0] as i128)
                .map(|i| Rational::integer((7 * p + 3 * i + p * i) % 6))
                .collect()
        })
        .collect()
}

/// The box every point lies in: 0 … 5 at every input.
pub fn domain() -> Vec<Vec<Rational>> {
    vec![(0..6).map(Rational::integer).collect(); WIDTHS[0]]
}
