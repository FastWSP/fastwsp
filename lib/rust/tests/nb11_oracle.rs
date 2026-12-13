//! The notebook's checks of NB §11, the oracle: one test for each, under the claim it ports.
//!
//! Every check here draws from a seed, so each is a public function of the seed, `…_under`: its
//! test runs it under the notebook's seed, and `seeds.rs` under seeds 0 … 99.

use fastwsp::ground::edit::apply;
use fastwsp::ground::gate::{Candidate, Gate, Value};
use fastwsp::ground::net::{Mode, Network};
use fastwsp::ground::num::Rational;
use fastwsp::ground::seed::Seed;
use fastwsp::ground::text::{render, Digits, Layout};
use fastwsp::law::table::{agreement, Point};
use fastwsp::make::data::{from_rule, split, Points, Split, Table, MINIMUM};
use fastwsp::make::fault::{plant, Fault};
use fastwsp::make::grow::add_silent_unit;
use fastwsp::measure::oracle::{rescore_exact, Batch, Budget, Host, Run};
use fastwsp::measure::stat::se;
use fastwsp::search::arm::{no_edit, random_search, reference};
use fastwsp::Error;

/// The seed the notebook's checks use.
const NOTEBOOK: Seed = Seed(20_261_204);

/// D5 and its parts under `seed`.
fn d5_split(seed: Seed) -> Result<(Table, Split), Error> {
    let table = from_rule("D5", None)?;
    let parts = split(&table, seed, MINIMUM)?;
    Ok((table, parts))
}

/// A host for D5 with a budget of 5 calls on the aim part, scored exactly on whole parts.
fn d5_host(seed: Seed) -> Result<(Table, Host), Error> {
    let (table, parts) = d5_split(seed)?;
    let host = Host::new(&table, parts, Budget(5), None, Mode::Exact, None, None)?;
    Ok((table, host))
}

fn classes(points: &Points) -> &[Point] {
    let Points::Classes(p) = points else {
        unreachable!("D5 has classes")
    };
    p
}

fn hot_unit(net: &Network<Rational>) -> Result<Network<Rational>, Error> {
    plant(net, Fault::HotUnit { unit: 3 })
}

/// the oracle's score is the candidate's accuracy on the aim part
#[test]
fn the_oracles_score_is_the_accuracy_on_the_aim_part() -> Result<(), Error> {
    the_oracles_score_is_the_accuracy_on_the_aim_part_under(NOTEBOOK)
}

pub fn the_oracles_score_is_the_accuracy_on_the_aim_part_under(seed: Seed) -> Result<(), Error> {
    let (table, parts) = d5_split(seed)?;
    let hot = hot_unit(&table.reference)?;
    let on_aim = agreement(&hot, classes(&parts.aim), Mode::Exact)?;
    let mut host = Host::new(&table, parts, Budget(5), None, Mode::Exact, None, None)?;
    assert_eq!(
        host.aim().evaluate(&Candidate::from(&hot))?,
        (Some(on_aim), vec![])
    );
    Ok(())
}

/// a budget of 5 gives 5 scores; the sixth call is refused
#[test]
fn a_budget_of_5_gives_5_scores_and_refuses_the_sixth() -> Result<(), Error> {
    a_budget_of_5_gives_5_scores_and_refuses_the_sixth_under(NOTEBOOK)
}

pub fn a_budget_of_5_gives_5_scores_and_refuses_the_sixth_under(seed: Seed) -> Result<(), Error> {
    let (table, mut host) = d5_host(seed)?;
    let reference = Candidate::from(&table.reference);
    let mut aim = host.aim();
    for _ in 0..5 {
        assert_eq!(aim.evaluate(&reference)?, (Some(Rational::ONE), vec![]));
    }
    assert!(
        matches!(aim.evaluate(&reference), Err(Error::BudgetSpent { .. })),
        "a sixth call was scored"
    );
    assert_eq!(aim.calls(), 5);
    Ok(())
}

/// four malformed candidates are refused with the gate they fail (shape, bound, finite, size), and
/// none of them costs a call
#[test]
fn four_malformed_candidates_are_refused_at_no_cost() -> Result<(), Error> {
    four_malformed_candidates_are_refused_at_no_cost_under(NOTEBOOK)
}

pub fn four_malformed_candidates_are_refused_at_no_cost_under(seed: Seed) -> Result<(), Error> {
    let (table, mut host) = d5_host(seed)?;
    let d5 = &table.reference;
    let Candidate::Layers(layers) = Candidate::from(d5) else {
        unreachable!("a network reads as layers")
    };
    let mut one_row_too_many = layers.clone();
    let first = one_row_too_many[1].w[0].clone();
    one_row_too_many[1].w.push(first);
    let mut not_a_number = layers;
    not_a_number[0].w[0][0] = Value::Float(f64::NAN);
    let incoming = [1, -2, 3, 0, -1, 2].map(Rational::integer);
    let candidates = [
        Candidate::Layers(one_row_too_many),
        Candidate::from(&apply(d5, "L1.W[0, 0] = 10000000")?),
        Candidate::Layers(not_a_number),
        Candidate::from(&add_silent_unit(
            d5,
            "L2",
            &incoming,
            &Rational::integer(-3),
        )?),
    ];
    let mut aim = host.aim();
    let answers = candidates
        .iter()
        .map(|c| aim.evaluate(c))
        .collect::<Result<Vec<_>, Error>>()?;
    assert_eq!(
        answers,
        [
            (None, vec![Gate::Shape]),
            (None, vec![Gate::Bound]),
            (None, vec![Gate::Finite]),
            (None, vec![Gate::Size])
        ]
    );
    assert_eq!(aim.calls(), 0);
    Ok(())
}

/// the report part is read once; a second reading is refused
#[test]
fn the_report_part_is_read_once() -> Result<(), Error> {
    the_report_part_is_read_once_under(NOTEBOOK)
}

pub fn the_report_part_is_read_once_under(seed: Seed) -> Result<(), Error> {
    let (table, mut host) = d5_host(seed)?;
    assert_eq!(host.report(&table.reference)?, Rational::ONE);
    assert!(
        matches!(host.report(&table.reference), Err(Error::ReportRead)),
        "the report part was read twice"
    );
    Ok(())
}

/// the host keeps the healthy network over a faulty one, and not a faulty one over the healthy
#[test]
fn the_host_keeps_the_healthy_network_over_a_faulty_one() -> Result<(), Error> {
    the_host_keeps_the_healthy_network_over_a_faulty_one_under(NOTEBOOK)
}

pub fn the_host_keeps_the_healthy_network_over_a_faulty_one_under(seed: Seed) -> Result<(), Error> {
    let (table, host) = d5_host(seed)?;
    let hot = hot_unit(&table.reference)?;
    assert!(host.keeps(&table.reference, &hot)?);
    assert!(!host.keeps(&hot, &table.reference)?);
    Ok(())
}

/// float mode gives the same scores as exact mode: reference and four faulty networks, on each of
/// the three parts
#[test]
fn float_mode_gives_the_same_scores_as_exact_mode() -> Result<(), Error> {
    float_mode_gives_the_same_scores_as_exact_mode_under(NOTEBOOK)
}

pub fn float_mode_gives_the_same_scores_as_exact_mode_under(seed: Seed) -> Result<(), Error> {
    let (table, parts) = d5_split(seed)?;
    let d5 = &table.reference;
    let mut networks = vec![d5.clone()];
    for fault in [
        Fault::HotUnit { unit: 3 },
        Fault::OutputBias { row: 0 },
        Fault::SwappedOutputs { rows: (1, 2) },
        Fault::MirroredInputs { columns: (0, 2) },
    ] {
        networks.push(plant(d5, fault)?);
    }
    for net in &networks {
        for part in [&parts.aim, &parts.select, &parts.report] {
            let points = classes(part);
            assert_eq!(
                agreement(net, points, Mode::Float)?,
                rescore_exact(net, points)?
            );
        }
    }
    Ok(())
}

/// on fresh batches the scores scatter as the law of section 8.1 says: over 400 calls on batches
/// of 64 the spread is within 20% of it, the mean within 5 standard errors
#[test]
fn scores_on_fresh_batches_scatter_as_the_law_says() -> Result<(), Error> {
    scores_on_fresh_batches_scatter_as_the_law_says_under(NOTEBOOK)
}

pub fn scores_on_fresh_batches_scatter_as_the_law_says_under(seed: Seed) -> Result<(), Error> {
    let (table, parts) = d5_split(seed)?;
    let hot = hot_unit(&table.reference)?;
    let truth = agreement(&hot, classes(&parts.aim), Mode::Exact)?;
    let batch = Some(Batch::new(64)?);
    let mut host = Host::new(
        &table,
        parts,
        Budget(400),
        batch,
        Mode::Float,
        Some(seed),
        None,
    )?;
    let mut aim = host.aim();
    let candidate = Candidate::from(&hot);
    let mut scores = Vec::with_capacity(400);
    for _ in 0..400 {
        scores.push(
            aim.evaluate(&candidate)?
                .0
                .expect("the candidate passes every gate"),
        );
    }
    let law = se(&truth, 64)?;
    let mut sum = Rational::ZERO;
    for s in &scores {
        sum = sum.checked_add(s)?;
    }
    let mean = sum.checked_div(&Rational::integer(400))?;
    let mut squares = Rational::ZERO;
    for s in &scores {
        let d = s.checked_sub(&mean)?;
        squares = squares.checked_add(&d.checked_mul(&d)?)?;
    }
    let spread = squares
        .checked_div(&Rational::integer(399))?
        .to_f64()
        .powf(0.5);
    assert!((spread / law - 1.0).abs() < 0.20);
    assert!(mean.checked_sub(&truth)?.checked_abs()? < Rational::from_f64(5.0 * law / 20.0)?);
    Ok(())
}

/// an arm's run is kept as bytes: the runs of no edit, the reference and random search on each of
/// the four faults read back from their bytes and write those bytes again, with their calls, scores
/// and final network; a field changed is refused
#[test]
fn an_arms_run_is_kept_as_bytes() -> Result<(), Error> {
    an_arms_run_is_kept_as_bytes_under(NOTEBOOK)
}

pub fn an_arms_run_is_kept_as_bytes_under(seed: Seed) -> Result<(), Error> {
    let (table, parts) = d5_split(seed)?;
    let d5 = &table.reference;
    let host = |budget| {
        Host::new(
            &table,
            parts.clone(),
            Budget(budget),
            None,
            Mode::Exact,
            None,
            None,
        )
    };
    let mut runs = Vec::new();
    for fault in [
        Fault::HotUnit { unit: 3 },
        Fault::OutputBias { row: 0 },
        Fault::SwappedOutputs { rows: (1, 2) },
        Fault::MirroredInputs { columns: (0, 2) },
    ] {
        let start = plant(d5, fault)?;
        runs.push(no_edit(&mut host(0)?, &start)?);
        runs.push(reference(&mut host(0)?, &start, d5)?);
        runs.push(random_search(&mut host(10)?, &start, 2, seed)?);
    }
    let text = |n: &Network<Rational>| render(n, Layout::Dense, Digits::Exact);
    for run in &runs {
        let back = Run::read(&run.bytes())?;
        assert_eq!(back.bytes(), run.bytes());
        assert_eq!(
            (back.calls, back.reported, text(&back.r#final)),
            (run.calls, run.reported, text(&run.r#final))
        );
    }
    let kept = runs[0].bytes();
    let at = kept
        .windows(7)
        .position(|w| w == b"\ncalls ")
        .expect("a calls field");
    let changed = [&kept[..at], b"\ncallz ".as_slice(), &kept[at + 7..]].concat();
    assert_eq!(Run::read(&changed).unwrap_err().name(), "OutsideDomain");
    Ok(())
}
