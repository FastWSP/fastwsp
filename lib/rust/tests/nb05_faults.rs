//! The notebook's checks of NB §5, the faults: one test for each, under the claim it ports.
//!
//! A check that draws from a seed is a public function of the seed, `…_under`: its test runs it
//! under the notebook's seed, and `seeds.rs` under seeds 0 … 99.

use fastwsp::ground::edit::apply;
use fastwsp::ground::gate::Candidate;
use fastwsp::ground::net::{Mode, Network};
use fastwsp::ground::num::Rational;
use fastwsp::ground::seed::Seed;
use fastwsp::ground::text::{render, Digits, Layout};
use fastwsp::host::task::Task;
use fastwsp::law::count::edit_size;
use fastwsp::law::table::{agreement, Point};
use fastwsp::make::data::{from_rule, split, Points, MINIMUM};
use fastwsp::make::fault::{is_invisible, plant, Fault};
use fastwsp::measure::oracle::{Budget, Host};
use fastwsp::search::choose::pick;
use fastwsp::Error;

/// The seed the notebook's checks use.
const NOTEBOOK: Seed = Seed(20_261_204);

fn text(net: &Network<Rational>) -> String {
    render(net, Layout::Dense, Digits::Exact)
}

fn contains(bytes: &[u8], part: &[u8]) -> bool {
    bytes.windows(part.len()).any(|w| w == part)
}

/// D5's reference and its points.
fn d5() -> Result<(Network<Rational>, Vec<Point>), Error> {
    let table = from_rule("D5", None)?;
    let Points::Classes(points) = table.points else {
        unreachable!("D5 has classes")
    };
    Ok((table.reference, points))
}

/// The four faults of NB §5.1, planted in `net`: the hot unit, the output bias, the swapped
/// outputs and the mirrored inputs.
fn the_four_faults(net: &Network<Rational>) -> Result<Vec<Network<Rational>>, Error> {
    [
        Fault::HotUnit { unit: 3 },
        Fault::OutputBias { row: 0 },
        Fault::SwappedOutputs { rows: (1, 2) },
        Fault::MirroredInputs { columns: (0, 2) },
    ]
    .into_iter()
    .map(|f| plant(net, f))
    .collect()
}

/// every planted fault lowers the accuracy below 100%: to 7/16, 11/32, 3/32 and 55/256 (43.8%,
/// 34.4%, 9.4% and 21.5%)
#[test]
fn every_planted_fault_lowers_the_accuracy() -> Result<(), Error> {
    let (net, points) = d5()?;
    let accuracies = the_four_faults(&net)?
        .iter()
        .map(|f| agreement(f, &points, Mode::Exact))
        .collect::<Result<Vec<_>, Error>>()?;
    assert_eq!(
        accuracies,
        [
            Rational::new(7, 16)?,
            Rational::new(11, 32)?,
            Rational::new(3, 32)?,
            Rational::new(55, 256)?
        ]
    );
    Ok(())
}

/// the two visible faults change the set of numbers in the network
#[test]
fn the_two_visible_faults_change_the_numbers() -> Result<(), Error> {
    let (net, _) = d5()?;
    assert!(!is_invisible(
        &plant(&net, Fault::HotUnit { unit: 3 })?,
        &net
    ));
    assert!(!is_invisible(
        &plant(&net, Fault::OutputBias { row: 0 })?,
        &net
    ));
    Ok(())
}

/// the two invisible faults leave exactly the same numbers, in other places
#[test]
fn the_two_invisible_faults_leave_exactly_the_same_numbers() -> Result<(), Error> {
    let (net, _) = d5()?;
    let swapped = plant(&net, Fault::SwappedOutputs { rows: (1, 2) })?;
    let mirrored = plant(&net, Fault::MirroredInputs { columns: (0, 2) })?;
    assert!(is_invisible(&swapped, &net));
    assert!(is_invisible(&mirrored, &net));
    Ok(())
}

/// the output-bias fault is repaired by an edit of one weight; the four faults differ from the
/// healthy network in 2, 1, 6 and 8 weights
#[test]
fn the_four_faults_differ_in_2_1_6_and_8_weights() -> Result<(), Error> {
    let (net, _) = d5()?;
    let sizes = the_four_faults(&net)?
        .iter()
        .map(|f| edit_size(f, &net))
        .collect::<Result<Vec<_>, Error>>()?;
    assert_eq!(sizes, [2, 1, 6, 8]);
    Ok(())
}

/// recovery is 1 when the edit restores the healthy network, 0 when it changes nothing
#[test]
fn recovery_is_1_for_a_restoring_edit_and_0_for_none() -> Result<(), Error> {
    let (net, points) = d5()?;
    let swapped = plant(&net, Fault::SwappedOutputs { rows: (1, 2) })?;
    let restored = plant(&swapped, Fault::SwappedOutputs { rows: (1, 2) })?;
    let score = |n: &Network<Rational>| agreement(n, &points, Mode::Exact);
    let lost = score(&net)?.checked_sub(&score(&swapped)?)?;
    let recovery = |n: &Network<Rational>| -> Result<Rational, Error> {
        score(n)?.checked_sub(&score(&swapped)?)?.checked_div(&lost)
    };
    assert_eq!(recovery(&restored)?, Rational::integer(1));
    assert_eq!(recovery(&swapped)?, Rational::integer(0));
    Ok(())
}

/// the six problems are typed values: write, repair, grow, read, healthy and choose pose P1 to P6,
/// and the repair's view gives the faulty network, that one fault exists and the healthy network's
/// aim score, and neither the rule, a name nor the fault's kind
#[test]
fn the_six_problems_are_typed_values() -> Result<(), Error> {
    the_six_problems_are_typed_values_under(NOTEBOOK)
}

pub fn the_six_problems_are_typed_values_under(seed: Seed) -> Result<(), Error> {
    let table = from_rule("D5", None)?;
    let d5 = &table.reference;
    let hot = plant(d5, Fault::HotUnit { unit: 3 })?;
    let names = |n: [&str; 3]| n.map(String::from).to_vec();
    let (inputs, outputs) = (
        names(["fuel", "load", "dist"]),
        names(["wait", "refuel", "deliver"]),
    );
    let parts = split(&table, seed, MINIMUM)?;
    let tasks = [
        Task::write(
            &table,
            (&inputs, &outputs),
            "arch 3-6-3-3 relu relu linear",
            57,
            0,
        )?,
        Task::repair(&table, &hot, 5, &parts)?,
        Task::grow(&table, d5, "arch 3-7-3-3 relu relu linear", 0)?,
        Task::read(&table, d5)?,
        Task::healthy(&table, d5, 5)?,
        Task::choose(&table, &[hot.clone(), d5.clone()], 0)?,
    ];
    let problems: Vec<&str> = tasks.iter().map(|t| t.kind().problem()).collect();
    assert_eq!(problems, ["P1", "P2", "P3", "P4", "P5", "P6"]);
    let view = tasks[1].bytes()?;
    assert!(contains(&view, text(&hot).as_bytes()));
    assert!(contains(&view, b"\nfaults 1\n1\n") && contains(&view, b"\nhealthy-aim-score 1\n1\n"));
    for word in [
        "if x0", "fuel", "load", "dist", "wait", "refuel", "deliver", "hot",
    ] {
        assert!(!contains(&view, word.as_bytes()), "{word}");
    }
    Ok(())
}

/// choosing one of k costs no call and keeps the best on the select part: the healthy network is
/// kept wherever it stands among the four faulty ones, the faults alone give the one that scores
/// highest there, a tie goes to the lower index, and a candidate that does not read or fails a gate
/// is never kept
#[test]
fn choosing_one_of_k_keeps_the_best_on_the_select_part_at_no_cost() -> Result<(), Error> {
    choosing_one_of_k_keeps_the_best_on_the_select_part_at_no_cost_under(NOTEBOOK)
}

pub fn choosing_one_of_k_keeps_the_best_on_the_select_part_at_no_cost_under(
    seed: Seed,
) -> Result<(), Error> {
    let table = from_rule("D5", None)?;
    let d5 = &table.reference;
    let parts = split(&table, seed, MINIMUM)?;
    let Points::Classes(select) = &parts.select else {
        unreachable!("D5 has classes")
    };
    let scores = the_four_faults(d5)?
        .iter()
        .map(|f| agreement(f, select, Mode::Exact))
        .collect::<Result<Vec<_>, Error>>()?;
    let host = Host::new(
        &table,
        parts.clone(),
        Budget(0),
        None,
        Mode::Exact,
        None,
        None,
    )?;
    let texts: Vec<Candidate> = the_four_faults(d5)?
        .iter()
        .map(|f| Candidate::read(&text(f)))
        .collect();
    for k in 0..5 {
        let mut candidates = texts.clone();
        candidates.insert(k, Candidate::read(&text(d5)));
        assert_eq!(pick(&host, &candidates)?, Some(k));
    }
    let best = scores.iter().max().expect("four scores");
    assert_eq!(pick(&host, &texts)?, scores.iter().position(|s| s == best));
    assert_eq!(pick(&host, &[texts[2].clone(), texts[2].clone()])?, Some(0));
    let unread = Candidate::read("arch 3-6");
    let unbounded = Candidate::read(&text(&apply(d5, "L1.W[0, 0] = 10000000")?));
    assert_eq!(
        pick(&host, &[unread.clone(), unbounded, texts[0].clone()])?,
        Some(2)
    );
    assert_eq!((pick(&host, &[unread])?, host.calls()), (None, 0));
    Ok(())
}
