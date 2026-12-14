//! The timing run (LLD §9.5): one fixed workload, the same in Rust, Python and JavaScript, whose
//! exact and float forward passes are timed, so that each release shows whether it got faster or
//! slower.
//!
//! - **The workload**: the five networks and 1,000 points of `workload/mod.rs`, one network for
//!   each kind of weight: `binary`, `ternary`, `sparse-whole`, `dyadic` and `fractions`.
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

mod workload;

use fastwsp::ground::net::{evaluate, scaled, Mode, Outputs};
use fastwsp::ground::num::Rational;
use std::hint::black_box;
use std::time::Instant;
use workload::{domain, networks, points, POINTS};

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
    for (kind, net) in networks() {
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
        let whole = scaled(&net, &domain()).expect("the workload's network scales");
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
