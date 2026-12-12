//! The identity run (LLD §8): one fixed protocol in exact mode, whose record every platform must
//! write to the same bytes.
//!
//! It prints one line, `identity <digest>`, the SHA-256 of the record's bytes. No digest is typed
//! into the repository: the release workflow runs this on Linux, macOS, Windows and WebAssembly and
//! requires every digest printed to be equal (NB §15.2). Here the run is only required to be one
//! run: written twice, it writes the same bytes; read back, it writes them again; and each replays
//! the other. It has no test harness, and `cargo test` leaves it out:
//!
//! ```text
//! cargo test --all-features --locked --test identity
//! cargo test --all-features --locked --target wasm32-wasip1 --test identity
//! ```
//!
//! The second runs under `tools/wasi.mjs`, Node's WASI, set as the target's runner.

use fastwsp::ground::gate::Candidate;
use fastwsp::ground::seed::Seed;
use fastwsp::ground::text::{render, Digits, Layout};
use fastwsp::host::protocol::{own, replay, run, Programmer, Record, Replay};
use fastwsp::host::socket::{Answer, Oracle};
use fastwsp::host::task::Task;
use fastwsp::make::data::from_rule;
use fastwsp::measure::stat::SuccessRule;
use std::process::ExitCode;

const SEED: Seed = Seed(152);
const ARCH: &str = "arch 3-6-3-3 relu relu linear";
const REPEATS: usize = 4;

/// The run: P1 on D5, two arms over four repeats. `right` scores the reference once through its
/// oracle before giving it; `zero` gives the zero network without a call.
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
    let mut right = |_: &[u8], oracle: &mut dyn Oracle| {
        let _ = oracle.evaluate(&Candidate::read(&reference));
        Answer::Network(reference.clone())
    };
    let mut zero = |_: &[u8], _: &mut dyn Oracle| Answer::Network(ARCH.to_string());
    let mut arms: Vec<(&str, Programmer<'_>)> = vec![("right", &mut right), ("zero", &mut zero)];
    run(
        &task, &rule, &recorded, &mut arms, &mut own, REPEATS, SEED, 0,
    )
    .expect("the run runs")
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
    println!("identity {}", first.digest());
    ExitCode::SUCCESS
}
