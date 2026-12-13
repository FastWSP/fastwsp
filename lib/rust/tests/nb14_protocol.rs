//! The notebook's checks of NB §14, the protocol: one test for each, under the claim it ports.
//!
//! A check that draws from a seed is a public function of the seed, `…_under`: its test runs it
//! under the notebook's seed, and `seeds.rs` under seeds 0 … 99. The trained arm is behind the
//! crate's feature `trained`, and so is its check.

use fastwsp::ground::gate::Candidate;
use fastwsp::ground::net::{Mode, Network};
use fastwsp::ground::num::Rational;
use fastwsp::ground::seed::Seed;
use fastwsp::ground::text::{parse, render, Digits, Layout};
use fastwsp::host::protocol::{judge, plan, Judgement};
use fastwsp::host::socket::{Answer, Reader, Session, Setting};
use fastwsp::host::task::{Task, Verdict};
use fastwsp::know::read::general;
use fastwsp::make::build::Recipe;
use fastwsp::make::data::{from_rule, split, Split, Table, MINIMUM};
use fastwsp::make::fault::{plant, Fault};
use fastwsp::measure::ledger::{fields, hex, sha256};
use fastwsp::measure::oracle::{Budget, Host};
use fastwsp::measure::stat::SuccessRule;
use fastwsp::Error;

#[cfg(feature = "trained")]
use fastwsp::law::table::{agreement, Point};
#[cfg(feature = "trained")]
use fastwsp::make::data::Points;
#[cfg(feature = "trained")]
use fastwsp::search::arm::trained;

/// The seed the notebook's checks use.
const NOTEBOOK: Seed = Seed(20_261_204);

/// D5's architecture.
const ARCH: &str = "arch 3-6-3-3 relu relu linear";

fn r(n: i128) -> Rational {
    Rational::integer(n)
}

/// P1 on D5: write its rule at its architecture within 57 weights.
fn write_d5(table: &Table) -> Result<Task, Error> {
    let names = |n: [&str; 3]| n.map(String::from).to_vec();
    let (inputs, outputs) = (
        names(["fuel", "load", "dist"]),
        names(["wait", "refuel", "deliver"]),
    );
    Task::write(table, (&inputs, &outputs), ARCH, 57, 0)
}

/// D5's table and its parts split from `seed`.
fn d5_split(seed: Seed) -> Result<(Table, Split), Error> {
    let table = from_rule("D5", None)?;
    let parts = split(&table, seed, MINIMUM)?;
    Ok((table, parts))
}

/// A host on D5 with `budget` calls.
fn host(table: &Table, parts: &Split, budget: u32) -> Result<Host, Error> {
    Host::new(
        table,
        parts.clone(),
        Budget(budget),
        None,
        Mode::Exact,
        None,
        None,
    )
}

fn text(net: &Network<Rational>) -> String {
    render(net, Layout::Dense, Digits::Exact)
}

/// a success rule is fixed before the run: P2 with a budget of 50 also holds 3 repeats, a floor of
/// 1/2, 1/4 over the placebo and 2 over search, and its digest is the SHA-256 of its text; a run
/// planned against any other recorded digest is refused before any call
#[test]
fn a_success_rule_is_fixed_before_the_run() -> Result<(), Error> {
    let rule = SuccessRule::new("P2", &[("budget", r(50))])?;
    assert_eq!(
        rule.text(),
        "rule P2\nrepeats 3\nbudget 50\nfloor 1/2\nover-placebo 1/4\nover-search 2\n"
    );
    assert_eq!(rule.digest(), hex(&sha256(rule.text().as_bytes())));
    let write = SuccessRule::new("P1", &[("size-limit", r(57))])?;
    let task = write_d5(&from_rule("D5", None)?)?;
    let planned = plan(&task, &write, &write.digest(), &["a"], 3, NOTEBOOK, 0)?;
    assert_eq!(planned.calls().len(), 3);
    for recorded in [rule.digest(), "0".repeat(64)] {
        let refused = plan(&task, &write, &recorded, &["a"], 3, NOTEBOOK, 0);
        assert_eq!(refused.err().map(|e| e.name()), Some("OutsideDomain"));
    }
    Ok(())
}

/// one run, arms by repeats: three arms over 3 repeats make 9 calls, each on a session of its own,
/// in an order that puts each arm once in each place; the arm answering D5's reference is judged
/// right in 3 of 3 repeats, the empty network in none, at 3/32, and the arm that answers nothing in
/// none
#[test]
fn one_run_arms_by_repeats() -> Result<(), Error> {
    one_run_arms_by_repeats_under(NOTEBOOK)
}

pub fn one_run_arms_by_repeats_under(seed: Seed) -> Result<(), Error> {
    let table = from_rule("D5", None)?;
    let task = write_d5(&table)?;
    let rule = SuccessRule::new("P1", &[("size-limit", r(57))])?;
    let arms = ["right", "zero", "nothing"];
    let planned = plan(&task, &rule, &rule.digest(), &arms, 3, seed, 0)?;
    let answer = |arm: &str| match arm {
        "right" => Answer::Network(text(&table.reference)),
        "zero" => Answer::Network(ARCH.to_string()),
        _ => Answer::Nothing,
    };
    let outcomes = (0..planned.calls().len())
        .map(|i| planned.start(i)?.submit(answer(&planned.calls()[i].arm)))
        .collect::<Result<Vec<_>, Error>>()?;
    let record = judge(&planned, &outcomes)?;
    assert_eq!(record.calls.len(), 9);
    for slot in 0..3 {
        let mut place: Vec<usize> = record.order.iter().map(|o| o[slot]).collect();
        place.sort_unstable();
        assert_eq!(place, [0, 1, 2]);
    }
    let tally = |successes, first: Option<&str>| Judgement::Tally {
        successes,
        repeats: 3,
        first: first.map(String::from),
    };
    let expected = [
        ("right", tally(3, None)),
        ("zero", tally(0, Some("agreement 3/32, not 1"))),
        ("nothing", tally(0, Some("does not read"))),
    ];
    let expected: Vec<(String, Judgement)> = expected
        .into_iter()
        .map(|(n, j)| (n.to_string(), j))
        .collect();
    assert_eq!(record.judgements, expected);
    Ok(())
}

/// with a budget the programmer may score its candidates: on P2 with B = 5 the five offers are
/// scored in any order and the sixth is refused, and the edit it submits mends the hot unit, right
/// on the report part at 2 of 57 weights changed
#[test]
fn with_a_budget_the_programmer_may_score_its_candidates() -> Result<(), Error> {
    with_a_budget_the_programmer_may_score_its_candidates_under(NOTEBOOK)
}

pub fn with_a_budget_the_programmer_may_score_its_candidates_under(
    seed: Seed,
) -> Result<(), Error> {
    let (table, parts) = d5_split(seed)?;
    let hot = plant(&table.reference, Fault::HotUnit { unit: 3 })?;
    let task = Task::repair(&table, &hot, 5, &parts)?;
    let at = Host::new(
        &table,
        parts.clone(),
        Budget(5),
        None,
        Mode::Exact,
        Some(seed),
        None,
    )?;
    let mut session = Session::start(Setting::Budgeted, &task, at)?;
    let tickets: Vec<_> = (0..6)
        .map(|_| session.offer(&Candidate::from(&hot)))
        .collect();
    let backwards = tickets[..5]
        .iter()
        .rev()
        .map(|t| session.score(t))
        .collect::<Result<Vec<_>, Error>>()?;
    let forwards = tickets[..5]
        .iter()
        .map(|t| session.score(t))
        .collect::<Result<Vec<_>, Error>>()?;
    assert_eq!(backwards, forwards);
    assert_eq!(
        session.score(&tickets[5]).unwrap_err().name(),
        "BudgetSpent"
    );
    let outcome = session.submit(Answer::Edit("L1.W[3, :] *= 1/20\nL1.b[3] *= 1/20".into()))?;
    let mended = Verdict::Repair {
        recovery: Some(Rational::ONE),
        edit: Rational::new(2, 57)?,
        full: true,
    };
    assert_eq!(
        (outcome.answer.form(), outcome.verdict, outcome.calls),
        ("edit", mended, 5)
    );
    Ok(())
}

/// the recipe setting takes a recipe and nothing else: D5's rule list as a recipe writes a network
/// right on the whole table with 26 weights that are not zero, within the limit, and D5's own text,
/// a right network, is refused as not a recipe
#[test]
fn the_recipe_setting_takes_a_recipe_and_nothing_else() -> Result<(), Error> {
    the_recipe_setting_takes_a_recipe_and_nothing_else_under(NOTEBOOK)
}

pub fn the_recipe_setting_takes_a_recipe_and_nothing_else_under(seed: Seed) -> Result<(), Error> {
    let (table, parts) = d5_split(seed)?;
    let task = write_d5(&table)?;
    let recipe = Recipe::parse(
        r#"compile_rules("if x0 < 2: 1\nelif x1 >= 1 and x0 - x2 >= 1: 2\nelif x1 >= 1: 1\nelse: 0", 3, [[0, 7], [0, 7], [0, 7]])"#,
    )?;
    let submit =
        |answer| Session::start(Setting::Recipe, &task, host(&table, &parts, 0)?)?.submit(answer);
    let written = submit(Answer::Recipe(recipe))?;
    let right = Verdict::Write {
        right: Rational::ONE,
        used: 26,
        within: true,
    };
    assert_eq!(written.verdict, right);
    let refused = submit(Answer::Network(text(&table.reference)))?;
    assert_eq!(refused.verdict, Verdict::Refused(vec!["not a recipe"]));
    Ok(())
}

/// the reader is posed four networks in an order drawn from the seed, D5's, its twin's, a symmetric
/// copy and random weights: a reader that reads each view's network is right on all four, answering
/// the random one with nothing exactly where it has no reading within the cap, and reads the copy
/// as the network; one that gives D5's rule everywhere is wrong on the twin
#[test]
fn the_reader_is_posed_four_networks_in_an_order_drawn_from_the_seed() -> Result<(), Error> {
    the_reader_is_posed_four_networks_in_an_order_drawn_from_the_seed_under(NOTEBOOK)
}

pub fn the_reader_is_posed_four_networks_in_an_order_drawn_from_the_seed_under(
    seed: Seed,
) -> Result<(), Error> {
    let table = from_rule("D5", None)?;
    let task = Task::read(&table, &table.reference)?;
    let network = |view: &[u8]| -> Result<Network<Rational>, Error> {
        let all = fields(view).expect("a view reads as fields");
        let (_, net) = all.iter().find(|(n, _)| n == "network").expect("a network");
        parse(net)
    };
    let honest = |view: &[u8]| -> Result<Answer, Error> {
        Ok(match general(&network(view)?, &table.domain, 4)? {
            Some(reading) => Answer::Reading(reading.to_string()),
            None => Answer::Nothing,
        })
    };
    let reader = Reader::start(&task, seed, 4)?;
    let mut order = reader.order();
    order.sort_unstable();
    assert_eq!(order, [0, 1, 2, 3]);
    let answers = [0, 1, 2, 3].map(|i| reader.view(i).and_then(|v| honest(&v)));
    let [a, b, c, d] = answers;
    let read = reader.submit([a?, b?, c?, d?])?;
    let right = Verdict::Read {
        agreement: Rational::ONE,
        size: 4,
    };
    for outcome in [&read.network, &read.twin, &read.copy] {
        assert_eq!(outcome.verdict, right);
    }
    assert!(read.random_right && read.same);
    assert_eq!(read.random.answer == Answer::Nothing, !read.exists);
    let rule = read.network.answer.clone();
    let blind = Reader::start(&task, seed, 4)?.submit([0, 1, 2, 3].map(|_| rule.clone()))?;
    let wrong = Verdict::Read {
        agreement: Rational::ZERO,
        size: 4,
    };
    assert_eq!(blind.twin.verdict, wrong);
    Ok(())
}

/// the healthy network is the negative control: answering nothing, or an empty edit, leaves it
/// right on the whole table and counts as unchanged, and an edit that raises one bias by 1 changes
/// 15 of its 512 decisions
#[test]
fn the_healthy_network_is_the_negative_control() -> Result<(), Error> {
    the_healthy_network_is_the_negative_control_under(NOTEBOOK)
}

pub fn the_healthy_network_is_the_negative_control_under(seed: Seed) -> Result<(), Error> {
    let (table, parts) = d5_split(seed)?;
    let task = Task::healthy(&table, &table.reference, 0)?;
    let verdicts = [
        Answer::Nothing,
        Answer::Edit(String::new()),
        Answer::Edit("L1.b[0] += 1".into()),
    ]
    .into_iter()
    .map(|a| {
        Ok(
            Session::start(Setting::Healthy, &task, host(&table, &parts, 0)?)?
                .submit(a)?
                .verdict,
        )
    })
    .collect::<Result<Vec<_>, Error>>()?;
    let healthy = |unchanged, damage| Verdict::Healthy { unchanged, damage };
    assert_eq!(
        verdicts,
        [
            healthy(true, Rational::ZERO),
            healthy(true, Rational::ZERO),
            healthy(false, Rational::new(15, 512)?)
        ]
    );
    Ok(())
}

/// the trained arm spends no call; its price is in labels: D5's architecture fitted from random
/// weights on 128 labels of the aim part, 200 steps of 1/20, keeps the architecture, rounds every
/// weight to 4 decimals, reports its final network's score on the report part and gives the same
/// run from the same seed; a float step is refused
#[cfg(feature = "trained")]
#[test]
fn the_trained_arm_spends_no_call() -> Result<(), Error> {
    the_trained_arm_spends_no_call_under(NOTEBOOK)
}

/// The float step of the claim cannot be given here: the step is a `Rational`, and the type
/// refuses it.
#[cfg(feature = "trained")]
pub fn the_trained_arm_spends_no_call_under(seed: Seed) -> Result<(), Error> {
    let (table, parts) = d5_split(seed)?;
    let start = Network::random(&[3, 6, 3, 3], seed, None, None, None)?;
    let rate = Rational::new(1, 20)?;
    let run = || trained(&mut host(&table, &parts, 0)?, &start, 128, 200, &rate, seed);
    let (first, second) = (run()?, run()?);
    let fin = &first.r#final;
    let Points::Classes(report) = &parts.report else {
        unreachable!("a rule table has classes")
    };
    let report: &[Point] = report;
    assert_eq!((first.calls, fin.widths()), (0, vec![3, 6, 3, 3]));
    assert_eq!(first.reported, agreement(fin, report, Mode::Exact)?);
    assert!(fin.weights().iter().all(|w| 10_000 % w.denominator() == 0));
    assert_eq!(first.bytes(), second.bytes());
    Ok(())
}
