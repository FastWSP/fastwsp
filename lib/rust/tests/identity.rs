//! The identity run (LLD §8): one fixed protocol in exact mode, whose record every platform must
//! write to the same bytes.
//!
//! It prints one line, `identity <digest>`, the SHA-256 of the record's bytes. No digest is typed
//! into the repository: the release workflow runs this on Linux, macOS, Windows and WebAssembly and
//! requires every digest printed to be equal (NB §15.2). Here the run is only required to be one
//! run: written twice, it writes the same bytes; read back, it writes them again; and each replays
//! the other. The run's table is also scaled to whole weights (NET-SCALED), and its `f64` path is
//! required to give the exact outputs at each of its 512 points, so a platform whose floats round
//! otherwise fails here. It has no test harness, and `cargo test` leaves it out:
//!
//! ```text
//! cargo test --all-features --locked --test identity
//! cargo test --all-features --locked --target wasm32-wasip1 --test identity
//! ```
//!
//! The second runs under `tools/wasi.mjs`, Node's WASI, set as the target's runner.

use fastwsp::ground::gate::Candidate;
use fastwsp::ground::net::{forward, scaled};
use fastwsp::ground::seed::Seed;
use fastwsp::ground::text::{render, Digits, Layout};
use fastwsp::host::protocol::{judge, plan, replay, Record, Replay};
use fastwsp::host::socket::Answer;
use fastwsp::host::task::Task;
use fastwsp::make::data::{from_rule, Points};
use fastwsp::measure::stat::SuccessRule;
use std::process::ExitCode;

const SEED: Seed = Seed(152);
const ARCH: &str = "arch 3-6-3-3 relu relu linear";
const REPEATS: usize = 4;

/// The run: P1 on D5, two arms over four repeats, each call's session driven in the plan's order.
/// `right` offers the reference once and scores it before giving it; `zero` gives the zero
/// network without a call.
fn identity() -> Record {
    let table = from_rule("D5", Some(SEED)).expect("D5 builds");
    let names = |v: &[&str]| v.iter().map(|n| (*n).to_string()).collect::<Vec<_>>();
    let (inputs, outputs) = (
        names(&["fuel", "load", "dist"]),
        names(&["wait", "refuel", "deliver"]),
    );
    let task = Task::write(&table, (&inputs, &outputs), ARCH, 57, 2).expect("the task writes");
    let rule = SuccessRule::read("rule P1\nsize-limit 57\n").expect("the rule reads");
    let recorded = rule.digest();
    let reference = render(&table.reference, Layout::Dense, Digits::Exact);
    let plan = plan(
        &task,
        &rule,
        &recorded,
        &["right", "zero"],
        REPEATS,
        SEED,
        0,
    )
    .expect("the run plans");
    let outcomes: Vec<_> = (0..plan.calls().len())
        .map(|i| {
            let mut session = plan.start(i).expect("the call starts");
            let answer = if plan.calls()[i].arm == "right" {
                let ticket = session.offer(&Candidate::read(&reference));
                let _ = session.score(&ticket);
                Answer::Network(reference.clone())
            } else {
                Answer::Network(ARCH.to_string())
            };
            session.submit(answer).expect("the answer is taken")
        })
        .collect();
    judge(&plan, &outcomes).expect("the run is judged")
}

/// The run's table scaled to whole weights: its `f64` path gives the exact outputs at every point,
/// or the first point where it does not.
fn scaled_holds() -> Result<usize, String> {
    let table = from_rule("D5", Some(SEED)).map_err(|e| e.to_string())?;
    let s = scaled(&table.reference, &table.domain).map_err(|e| e.to_string())?;
    if !s.exact() {
        return Err(format!("its bound {} reaches 2^53", s.bound()));
    }
    let Points::Classes(points) = &table.points else {
        return Err("D5 has no classes".to_string());
    };
    for (x, _) in points {
        let want = forward(&table.reference, x).map_err(|e| e.to_string())?;
        if s.forward(x).map_err(|e| e.to_string())? != want {
            return Err(format!("at {x:?} f64 gives another output"));
        }
    }
    Ok(points.len())
}

fn main() -> ExitCode {
    let first = identity();
    let second = identity();
    let bytes = first.bytes();
    let read = match Record::read(&bytes) {
        Ok(read) => read,
        Err(e) => {
            eprintln!("identity: the record does not read back: {e}");
            return ExitCode::FAILURE;
        }
    };
    if second.bytes() != bytes || read.bytes() != bytes {
        eprintln!("identity: one run wrote two different records");
        return ExitCode::FAILURE;
    }
    if let Replay::No(why) = replay(&first, &second) {
        eprintln!("identity: the second run does not replay the first: {why}");
        return ExitCode::FAILURE;
    }
    if first.calls.is_empty() || first.judgements.len() != 2 {
        eprintln!("identity: the run made no call, or judged other than two arms");
        return ExitCode::FAILURE;
    }
    match scaled_holds() {
        Ok(512) => {}
        Ok(n) => {
            eprintln!("identity: the scaled network held at {n} points, not D5's 512");
            return ExitCode::FAILURE;
        }
        Err(why) => {
            eprintln!("identity: the scaled network does not hold: {why}");
            return ExitCode::FAILURE;
        }
    }
    println!("identity {}", first.digest());
    ExitCode::SUCCESS
}
