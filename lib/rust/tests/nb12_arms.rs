//! The notebook's checks of NB §12, the arms: one test for each, under the claim it ports.
//!
//! Every check here draws from a seed, so each is a public function of the seed, `…_under`: its
//! test runs it under the notebook's seed, and `seeds.rs` under seeds 0 … 99. The seed is the
//! one that splits the table; each run's own seed is its index, as in the notebook. The repairs
//! by structure draw nothing, and are plain tests.
//!
//! Where the notebook compares an exact score with a float, Python compares the float's exact
//! value; a test does the same with [`Rational::from_f64`].

use fastwsp::ground::net::{decide, Mode, Network};
use fastwsp::ground::num::Rational;
use fastwsp::ground::seed::Seed;
use fastwsp::ground::text::{render, Digits, Layout};
use fastwsp::know::read::RuleList;
use fastwsp::law::count::edit_size;
use fastwsp::law::table::{agreement, Point};
use fastwsp::make::data::{from_rule, split, Points, Split, Table, MINIMUM};
use fastwsp::make::fault::{plant, Fault};
use fastwsp::measure::oracle::{rescore_exact, Batch, Budget, Host, Run};
use fastwsp::measure::stat::gains;
use fastwsp::search::arm::{majority, no_edit, placebo, random_search, reference};
use fastwsp::search::repair::{
    from_reading, invisible, invisible_candidates, visible, Move, Repair,
};
use fastwsp::Error;
use std::collections::BTreeSet;

/// The seed the notebook's checks use.
const NOTEBOOK: Seed = Seed(20_261_204);

/// The budgets of the search.
const BUDGETS: [u32; 4] = [5, 10, 25, 50];

/// A planted fault, with the size of the edit that repairs it.
type Planted = (Network<Rational>, usize);

/// D5, its parts under `seed`, and its four faults.
fn d5_faults(seed: Seed) -> Result<(Table, Split, Vec<Planted>), Error> {
    let table = from_rule("D5", None)?;
    let parts = split(&table, seed, MINIMUM)?;
    let mut faults = Vec::new();
    for (fault, size) in [
        (Fault::HotUnit { unit: 3 }, 2),
        (Fault::OutputBias { row: 0 }, 1),
        (Fault::SwappedOutputs { rows: (1, 2) }, 6),
        (Fault::MirroredInputs { columns: (0, 2) }, 8),
    ] {
        faults.push((plant(&table.reference, fault)?, size));
    }
    Ok((table, parts, faults))
}

/// A host that scores nothing: the arm's run is read on the report part alone.
fn no_budget(table: &Table, parts: &Split) -> Result<Host, Error> {
    Host::new(
        table,
        parts.clone(),
        Budget(0),
        None,
        Mode::Exact,
        None,
        None,
    )
}

/// A host of `budget` calls on fresh batches of 64, scored in float mode.
fn on_batches(table: &Table, parts: &Split, budget: u32, seed: Seed) -> Result<Host, Error> {
    let batch = Some(Batch::new(64)?);
    Host::new(
        table,
        parts.clone(),
        Budget(budget),
        batch,
        Mode::Float,
        Some(seed),
        None,
    )
}

/// Random search from `start`, with edits of `size`, under `budget` calls; run `i` of a cell.
fn search(
    table: &Table,
    parts: &Split,
    start: &Network<Rational>,
    size: usize,
    budget: u32,
    i: u64,
) -> Result<Run, Error> {
    random_search(
        &mut on_batches(table, parts, budget, Seed(i))?,
        start,
        size,
        Seed(i),
    )
}

fn classes(points: &Points) -> &[Point] {
    let Points::Classes(p) = points else {
        unreachable!("a rule table has classes")
    };
    p
}

fn text(net: &Network<Rational>) -> String {
    render(net, Layout::Dense, Digits::Exact)
}

/// D5's table, its rule list as the specification, and its reference.
fn d5_spec() -> Result<(Table, RuleList), Error> {
    let table = from_rule("D5", None)?;
    let spec = RuleList::from_rules(&table.rules, table.default.expect("a rule table"), 3, 3)?;
    Ok((table, spec))
}

/// the all-zero network answers the first class everywhere, so it scores that class's share: the
/// floor every written network starts from (1/2 on D3 and D4, 3/32 on D5, 1/10 on D7)
#[test]
fn the_all_zero_network_scores_the_first_classs_share() -> Result<(), Error> {
    the_all_zero_network_scores_the_first_classs_share_under(NOTEBOOK)
}

pub fn the_all_zero_network_scores_the_first_classs_share_under(seed: Seed) -> Result<(), Error> {
    for name in ["D1", "D2", "D3", "D4", "D5", "D6", "D7"] {
        let table = from_rule(name, Some(seed))?;
        let zeros = table.reference.zeros_like();
        for (x, _) in classes(&table.points) {
            assert_eq!(decide(&zeros, x)?, 0);
        }
    }
    let floors = ["D3", "D4", "D5", "D7"]
        .map(|name| {
            let table = from_rule(name, None)?;
            agreement(
                &table.reference.zeros_like(),
                classes(&table.points),
                Mode::Exact,
            )
        })
        .into_iter()
        .collect::<Result<Vec<_>, Error>>()?;
    assert_eq!(
        floors,
        [
            Rational::new(1, 2)?,
            Rational::new(1, 2)?,
            Rational::new(3, 32)?,
            Rational::new(1, 10)?
        ]
    );
    Ok(())
}

/// a random edit of size k changes exactly k weights (200 edits of each size used below)
#[test]
fn a_random_edit_of_size_k_changes_exactly_k_weights() -> Result<(), Error> {
    a_random_edit_of_size_k_changes_exactly_k_weights_under(NOTEBOOK)
}

pub fn a_random_edit_of_size_k_changes_exactly_k_weights_under(seed: Seed) -> Result<(), Error> {
    let (table, parts, faults) = d5_faults(seed)?;
    for (fault, k) in &faults {
        for i in 0..200 {
            let run = placebo(&mut no_budget(&table, &parts)?, fault, *k, Seed(i))?;
            assert_eq!(edit_size(&run.r#final, fault)?, *k);
        }
    }
    Ok(())
}

/// the reference repair wins back everything on the report part, for each of the four faults
#[test]
fn the_reference_repair_wins_back_everything() -> Result<(), Error> {
    the_reference_repair_wins_back_everything_under(NOTEBOOK)
}

pub fn the_reference_repair_wins_back_everything_under(seed: Seed) -> Result<(), Error> {
    let (table, parts, faults) = d5_faults(seed)?;
    for (fault, _) in &faults {
        let run = reference(&mut no_budget(&table, &parts)?, fault, &table.reference)?;
        assert_eq!(gains(&[run])?.recovery, Some(Rational::ONE));
    }
    Ok(())
}

/// the placebo is not a zero line: its mean recovery is above 0.15 for each of the two exchanges,
/// and at least 0.1 lower for the hot unit
#[test]
fn the_placebo_is_not_a_zero_line() -> Result<(), Error> {
    the_placebo_is_not_a_zero_line_under(NOTEBOOK)
}

pub fn the_placebo_is_not_a_zero_line_under(seed: Seed) -> Result<(), Error> {
    let (table, parts, faults) = d5_faults(seed)?;
    let mut recovery = Vec::new();
    for index in [0, 2, 3] {
        let (fault, k) = &faults[index];
        let runs = (0..200)
            .map(|i| placebo(&mut no_budget(&table, &parts)?, fault, *k, Seed(i)))
            .collect::<Result<Vec<_>, Error>>()?;
        recovery.push(
            gains(&runs)?
                .recovery
                .expect("a fault scores below the reference"),
        );
    }
    let (hot, exchanges) = (recovery[0], recovery[1].min(recovery[2]));
    assert!(exchanges > Rational::from_f64(0.15)?);
    assert!(hot < Rational::from_f64(exchanges.to_f64() - 0.1)?);
    Ok(())
}

/// every one of the 384 runs used exactly its budget, and no call beyond it
#[test]
fn every_run_used_exactly_its_budget() -> Result<(), Error> {
    every_run_used_exactly_its_budget_under(NOTEBOOK)
}

pub fn every_run_used_exactly_its_budget_under(seed: Seed) -> Result<(), Error> {
    let (table, parts, faults) = d5_faults(seed)?;
    let mut runs = 0;
    for (fault, k) in &faults {
        for budget in BUDGETS {
            for i in 0..24 {
                assert_eq!(search(&table, &parts, fault, *k, budget, i)?.calls, budget);
                runs += 1;
            }
        }
    }
    assert_eq!(runs, 384);
    Ok(())
}

/// at every budget the gain seen on the batches exceeds the true gain of the same networks on the
/// part the batches come from, on average over the four faults
#[test]
fn the_gain_seen_on_batches_exceeds_the_true_gain() -> Result<(), Error> {
    the_gain_seen_on_batches_exceeds_the_true_gain_under(NOTEBOOK)
}

pub fn the_gain_seen_on_batches_exceeds_the_true_gain_under(seed: Seed) -> Result<(), Error> {
    let (table, parts, faults) = d5_faults(seed)?;
    for budget in BUDGETS {
        let mut runs = Vec::new();
        for (fault, k) in &faults {
            for i in 0..24 {
                runs.push(search(&table, &parts, fault, *k, budget, i)?);
            }
        }
        let g = gains(&runs)?;
        assert!(g.seen.expect("every run scored") > g.r#true);
    }
    Ok(())
}

/// random search is not a low bar for recovery: at 50 calls its mean recovery is 0.5 or more for
/// at least 2 of the 4 faults
#[test]
fn random_search_recovers_half_or_more_on_two_faults() -> Result<(), Error> {
    random_search_recovers_half_or_more_on_two_faults_under(NOTEBOOK)
}

pub fn random_search_recovers_half_or_more_on_two_faults_under(seed: Seed) -> Result<(), Error> {
    let (table, parts, faults) = d5_faults(seed)?;
    let half = Rational::new(1, 2)?;
    let mut recovered = 0;
    for (fault, k) in &faults {
        let runs = (0..24)
            .map(|i| search(&table, &parts, fault, *k, 50, i))
            .collect::<Result<Vec<_>, Error>>()?;
        let recovery = gains(&runs)?
            .recovery
            .expect("a fault scores below the reference");
        recovered += usize::from(recovery >= half);
    }
    assert!(recovered >= 2);
    Ok(())
}

/// a full repair is another matter: of the runs on the two exchanges, which need 6 and 8 weights
/// set right together, none ends fully repaired
#[test]
fn no_run_fully_repairs_an_exchange() -> Result<(), Error> {
    no_run_fully_repairs_an_exchange_under(NOTEBOOK)
}

pub fn no_run_fully_repairs_an_exchange_under(seed: Seed) -> Result<(), Error> {
    let (table, parts, faults) = d5_faults(seed)?;
    let mut runs = Vec::new();
    for (fault, k) in &faults[2..] {
        for budget in BUDGETS {
            for i in 0..24 {
                runs.push(search(&table, &parts, fault, *k, budget, i)?);
            }
        }
    }
    assert_eq!(runs.len(), 192);
    assert_eq!(gains(&runs)?.full, 0);
    Ok(())
}

/// the scores of the search, taken in float mode, are the exact ones: the network left in place by
/// the first run of each cell, rescored exactly
#[test]
fn the_searchs_float_scores_are_the_exact_ones() -> Result<(), Error> {
    the_searchs_float_scores_are_the_exact_ones_under(NOTEBOOK)
}

pub fn the_searchs_float_scores_are_the_exact_ones_under(seed: Seed) -> Result<(), Error> {
    let (table, parts, faults) = d5_faults(seed)?;
    for (fault, k) in &faults {
        for budget in BUDGETS {
            let run = search(&table, &parts, fault, *k, budget, 0)?;
            assert_eq!(
                rescore_exact(&run.r#final, classes(&parts.report))?,
                run.reported
            );
        }
    }
    Ok(())
}

/// on the healthy network the same search, 10 runs of 50 calls, changes nothing: no edit can score
/// above 100%, so the healthy network stays in place
#[test]
fn on_the_healthy_network_the_search_changes_nothing() -> Result<(), Error> {
    on_the_healthy_network_the_search_changes_nothing_under(NOTEBOOK)
}

pub fn on_the_healthy_network_the_search_changes_nothing_under(seed: Seed) -> Result<(), Error> {
    let (table, parts, _) = d5_faults(seed)?;
    for i in 0..10 {
        let run = search(&table, &parts, &table.reference, 2, 50, i)?;
        assert_eq!(run.r#final, table.reference);
        assert_eq!(run.reported, Rational::ONE);
        assert_eq!(run.calls, 50);
    }
    Ok(())
}

/// the two arms that fix the ends of the scale spend no call: no edit leaves each fault in place,
/// reporting the fault's own score on the report part, and majority answers the aim part's
/// commonest class at all 512 states, reporting that class's share of the report part
#[test]
fn the_two_arms_that_fix_the_ends_of_the_scale_spend_no_call() -> Result<(), Error> {
    the_two_arms_that_fix_the_ends_of_the_scale_spend_no_call_under(NOTEBOOK)
}

pub fn the_two_arms_that_fix_the_ends_of_the_scale_spend_no_call_under(
    seed: Seed,
) -> Result<(), Error> {
    let (table, parts, faults) = d5_faults(seed)?;
    let (aim, report) = (classes(&parts.aim), classes(&parts.report));
    for (fault, _) in &faults {
        let kept = no_edit(&mut no_budget(&table, &parts)?, fault)?;
        assert_eq!(
            (kept.calls, text(&kept.r#final), kept.reported),
            (0, text(fault), agreement(fault, report, Mode::Exact)?)
        );
        let floor = majority(&mut no_budget(&table, &parts)?, fault)?;
        let answers = classes(&table.points)
            .iter()
            .map(|(x, _)| decide(&floor.r#final, x))
            .collect::<Result<BTreeSet<_>, Error>>()?;
        assert_eq!((answers.len(), floor.calls), (1, 0));
        let c = *answers.first().expect("one class");
        let count = |part: &[Point], k: usize| part.iter().filter(|(_, y)| *y == k).count();
        assert_eq!(
            count(aim, c),
            (0..3).map(|k| count(aim, k)).max().expect("three classes")
        );
        let share = Rational::new(count(report, c) as i128, report.len() as i128)?;
        assert_eq!(floor.reported, share);
    }
    Ok(())
}

/// a visible fault is repaired by the structure it breaks, with no model and no call: the hot unit
/// divided by its factor 20 and the output bias set to 1 by the margin law give D5 back exactly;
/// the two exchanges, which break no structure, are not repaired, and D5 is left as it is
#[test]
fn a_visible_fault_is_repaired_by_the_structure_it_breaks() -> Result<(), Error> {
    let (table, spec) = d5_spec()?;
    let d5 = &table.reference;
    let program = |p: &str| Some(Move::Program(p.to_string()));
    for (fault, step) in [
        (
            Fault::HotUnit { unit: 3 },
            program("L1.W[3, :] *= 1/20\nL1.b[3] *= 1/20"),
        ),
        (Fault::OutputBias { row: 0 }, program("L3.b[0] = 1")),
    ] {
        let (net, made) = visible(&plant(d5, fault)?, &spec, &table.domain)?.expect("a repair");
        assert_eq!((text(&net), made), (text(d5), step));
    }
    for fault in [
        Fault::SwappedOutputs { rows: (1, 2) },
        Fault::MirroredInputs { columns: (0, 2) },
    ] {
        assert!(visible(&plant(d5, fault)?, &spec, &table.domain)?.is_none());
    }
    let (net, made) = visible(d5, &spec, &table.domain)?.expect("the network itself");
    assert_eq!((text(&net), made), (text(d5), None));
    Ok(())
}

/// an invisible fault is repaired by its class: of the six exchanges, three of outputs and then
/// three of inputs, the first that agrees exchanges outputs 1 and 2 back, or inputs x0 and x2,
/// giving D5 exactly; the repair guided by the reading makes the same move, and neither repairs a
/// visible fault
#[test]
fn an_invisible_fault_is_repaired_by_its_class() -> Result<(), Error> {
    let (table, spec) = d5_spec()?;
    let d5 = &table.reference;
    let swapped = plant(d5, Fault::SwappedOutputs { rows: (1, 2) })?;
    let mirrored = plant(d5, Fault::MirroredInputs { columns: (0, 2) })?;
    let kinds: Vec<&str> = invisible_candidates(&swapped)?
        .iter()
        .map(|(_, m)| match m {
            Move::Outputs(_) => "outputs",
            Move::Inputs(_) => "inputs",
            Move::Program(_) => "program",
        })
        .collect();
    assert_eq!(
        kinds,
        ["outputs", "outputs", "outputs", "inputs", "inputs", "inputs"]
    );
    type Repairer = fn(&Network<Rational>, &RuleList, &[Vec<Rational>]) -> Result<Repair, Error>;
    let repairs: [Repairer; 2] = [invisible, from_reading];
    for repair in repairs {
        for (fault, step) in [
            (&swapped, Move::Outputs(vec![0, 2, 1])),
            (&mirrored, Move::Inputs(vec![2, 1, 0])),
        ] {
            let (net, made) = repair(fault, &spec, &table.domain)?.expect("a repair");
            assert_eq!((text(&net), made), (text(d5), Some(step)));
        }
        for fault in [Fault::HotUnit { unit: 3 }, Fault::OutputBias { row: 0 }] {
            assert!(repair(&plant(d5, fault)?, &spec, &table.domain)?.is_none());
        }
    }
    Ok(())
}
