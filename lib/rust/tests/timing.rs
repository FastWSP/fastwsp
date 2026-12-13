//! The timing run (LLD §9.5): one fixed workload, the same in Rust, Python and JavaScript, whose
//! exact and float forward passes are timed, so that each release shows whether it got faster or
//! slower.
//!
//! - **The networks**: `Network::random` of widths 16-64-64-16 (relu, relu, linear) under seed 1,
//!   one for each kind of weight: `binary` (±1), `ternary` (−1, 0, 1), `sparse-whole` (two in three
//!   zero, the rest ±1 … ±3), `dyadic` (the defaults, ±1 … ±4 over 1, 2 and 4) and `fractions`
//!   (±1 … ±5 over 7, 9 and 10).
//! - **The points**: 1,000 of them, input `i` of point `p` being the whole number
//!   `(7p + 3i + pi) mod 6`.
//! - **A line a kind**: `timing rust <version> <kind> exact <µs> float <µs> scaled <µs> sum <text>`,
//!   each time the best of five passes over the points (one with `--quick`), in microseconds a
//!   point: exact and float through `evaluate` as a caller calls it, and scaled through
//!   `Scaled::forward`, the network scaled to whole weights once over the inputs 0 … 5 and run in
//!   `f64` under its bound. The sum is that of every exact output at every point, which says the
//!   work was the same wherever it ran; the scaled outputs must give the same sum.
//!
//! Its numbers depend on the machine, so nothing here judges them: `tools/timing.py --table` sets
//! runs side by side and requires only that their sums agree. It has no test harness, and
//! `cargo test` leaves it out; a timing means a release build:
//!
//! ```text
//! cargo test --release --all-features --locked --test timing [-- --quick]
//! ```

use fastwsp::ground::net::{evaluate, scaled, Mode, Network, Outputs};
use fastwsp::ground::num::Rational;
use fastwsp::ground::seed::Seed;
use std::hint::black_box;
use std::time::Instant;

const SEED: Seed = Seed(1);
const WIDTHS: [usize; 4] = [16, 64, 64, 16];
const POINTS: i128 = 1000;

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

fn points() -> Vec<Vec<Rational>> {
    (0..POINTS)
        .map(|p| {
            (0..WIDTHS[0] as i128)
                .map(|i| Rational::integer((7 * p + 3 * i + p * i) % 6))
                .collect()
        })
        .collect()
}

/// The best of `passes` timings of `pass`, in microseconds a point.
fn per_point(passes: usize, mut pass: impl FnMut()) -> f64 {
    (0..passes)
        .map(|_| {
            let start = Instant::now();
            pass();
            start.elapsed().as_secs_f64() * 1e6 / POINTS as f64
        })
        .fold(f64::INFINITY, f64::min)
}

fn main() {
    let passes = if std::env::args().any(|a| a == "--quick") {
        1
    } else {
        5
    };
    let xs = points();
    for (kind, nums, dens) in kinds() {
        let net = Network::random(&WIDTHS, SEED, nums.as_deref(), dens.as_deref(), None)
            .expect("the workload's network");
        let mut sum = Rational::ZERO;
        for x in &xs {
            let Ok(Outputs::Exact(out)) = evaluate(&net, x, Mode::Exact) else {
                panic!("{kind}: the exact pass is refused");
            };
            for v in &out {
                sum = sum.checked_add(v).expect("the sum fits");
            }
        }
        let run = |mode: Mode| {
            per_point(passes, || {
                for x in &xs {
                    black_box(evaluate(&net, x, mode).expect("the pass"));
                }
            })
        };
        let (exact, float) = (run(Mode::Exact), run(Mode::Float));
        let whole = scaled(
            &net,
            &vec![(0..6).map(Rational::integer).collect(); WIDTHS[0]],
        )
        .expect("the workload's network scales");
        let mut same = Rational::ZERO;
        for x in &xs {
            for v in whole.forward(x).expect("the scaled pass") {
                same = same.checked_add(&v).expect("the sum fits");
            }
        }
        assert_eq!(same, sum, "{kind}: the scaled pass gives another sum");
        let scaled = per_point(passes, || {
            for x in &xs {
                black_box(whole.forward(x).expect("the scaled pass"));
            }
        });
        println!(
            "timing rust {} {kind} exact {exact:.2} float {float:.2} scaled {scaled:.2} sum {sum}",
            env!("CARGO_PKG_VERSION")
        );
    }
}
