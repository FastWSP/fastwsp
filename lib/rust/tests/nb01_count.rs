//! The notebook's checks of NB §1, counting: one test for each, under the claim it ports.
//!
//! Each figure is one the cited source states; the test confirms that the law reproduces it. A
//! check that draws from a seed is a public function of the seed, `…_under`: its test runs it
//! under the notebook's seed, and `seeds.rs` under seeds 0 … 99.

use fastwsp::ground::edit::{apply, project_out};
use fastwsp::ground::gate::Candidate;
use fastwsp::ground::net::{decide, decide_or_abstain, decide_or_abstain_among, Mode};
use fastwsp::ground::num::Rational;
use fastwsp::ground::seed::Seed;
use fastwsp::ground::text::{parse, render, Digits, Layout};
use fastwsp::host::socket::{Answer, Session, Setting};
use fastwsp::host::task::{Task, Verdict};
use fastwsp::law::count::{edit_share, edit_size, params};
use fastwsp::make::data::{from_rule, split, MINIMUM};
use fastwsp::measure::oracle::{Budget, Host};
use fastwsp::Error;

/// The seed the notebook's checks use.
const NOTEBOOK: Seed = Seed(20_261_204);

fn r(n: i128) -> Rational {
    Rational::integer(n)
}

/// `changed` of `total` as a percentage, rounded to `digits` places as Python's `round` does.
fn percent(changed: u128, total: u128, digits: i32) -> Result<Rational, Error> {
    edit_share(changed, total)?
        .checked_mul(&Rational::integer(100))?
        .round(digits)
}

/// Takehi et al., game policy, 500-32-32-5: the law gives 17,253; the source states 17,253
#[test]
fn the_game_policy_has_17_253_weights() -> Result<(), Error> {
    assert_eq!(params(&[500, 32, 32, 5])?, 17_253);
    Ok(())
}

/// Takehi et al., diffusion MLP, 160-64-64-144: the law gives 23,824; the source states 23,824
#[test]
fn the_diffusion_mlp_has_23_824_weights() -> Result<(), Error> {
    assert_eq!(params(&[160, 64, 64, 144])?, 23_824);
    Ok(())
}

/// Takehi et al., car actor, 679-128-(5 x 128)-16: the law gives 171,664; the source states
/// 171,664
#[test]
fn the_car_actor_has_171_664_weights() -> Result<(), Error> {
    assert_eq!(params(&[679, 128, 128, 128, 128, 128, 128, 16])?, 171_664);
    Ok(())
}

/// Takehi et al., Go network, 243-(6 x 512)-82: the law gives 1,480,274; the source states
/// 1,480,274
#[test]
fn the_go_network_has_1_480_274_weights() -> Result<(), Error> {
    assert_eq!(params(&[243, 512, 512, 512, 512, 512, 512, 82])?, 1_480_274);
    Ok(())
}

/// Reini, per-layer counts of the car actor: 87,040 / 82,560 / 2,064
#[test]
fn the_car_actors_layers_have_87_040_82_560_and_2_064_weights() -> Result<(), Error> {
    assert_eq!(
        (
            params(&[679, 128])?,
            params(&[128; 6])?,
            params(&[128, 16])?
        ),
        (87_040, 82_560, 2_064)
    );
    Ok(())
}

/// Lindholz et al., K(9C+1) + n(49K+1) with K=10, C=1 gives 591 for 1 output and 6,974 for 14
#[test]
fn the_lindholz_count_gives_591_for_one_output_and_6_974_for_14() -> Result<(), Error> {
    assert_eq!(params(&[9, 10])? + params(&[490, 1])?, 591);
    assert_eq!(params(&[9, 10])? + params(&[490, 14])?, 6_974);
    Ok(())
}

/// a decision that may abstain answers as the arg max does or abstains: where the outputs are [1,
/// 2(x - 10)] it answers 0 at x = 41/4 and 1 at 43/4 for margins under 1/2, abstains from 1/2 on,
/// and abstains at 21/2, a tie, at every margin
#[test]
fn a_decision_that_may_abstain_answers_as_the_arg_max_does_or_abstains() -> Result<(), Error> {
    let net = parse(
        "arch 1-2-1-2 relu relu linear\nL1.W[:, :] = [1, 1]\nL1.b[:] = [-10, -11]\n\
         L2.W[:, :] = [1, -1]\nL2.b[:] = [0]\nL3.W[:, :] = [0, 2]\nL3.b[:] = [1, 0]",
    )?;
    let margins = [r(0), Rational::new(1, 4)?, Rational::new(1, 2)?, r(1)];
    for (x, answers) in [
        (Rational::new(41, 4)?, [Some(0), Some(0), None, None]),
        (Rational::new(43, 4)?, [Some(1), Some(1), None, None]),
        (Rational::new(21, 2)?, [None; 4]),
    ] {
        for mode in [Mode::Exact, Mode::Float] {
            let got = margins
                .iter()
                .map(|m| decide_or_abstain(&net, &[x], m, mode))
                .collect::<Result<Vec<_>, Error>>()?;
            assert_eq!(got, answers);
            for a in got.into_iter().flatten() {
                assert_eq!(a, decide(&net, &[x])?);
            }
        }
    }
    Ok(())
}

/// a decision among the legal outputs counts no other output: on the outputs [x, 2, 3 - x] at x = 0
/// the legal pair 0, 1 gives 1 although output 2 is the largest; none legal abstains, one legal is
/// given whatever the margin, and with every output legal it is the decision that may abstain
#[test]
fn a_decision_among_the_legal_outputs_counts_no_other_output() -> Result<(), Error> {
    let net = parse("arch 1-3 linear\nL1.W[:, :] = [1, 0, -1]\nL1.b[:] = [0, 2, 3]")?;
    let exact = Mode::Exact;
    let zero = [r(0)];
    assert_eq!(
        decide_or_abstain_among(&net, &zero, &[0, 1], &r(0), exact)?,
        Some(1)
    );
    assert_eq!(decide_or_abstain(&net, &zero, &r(0), exact)?, Some(2));
    assert_eq!(
        decide_or_abstain_among(&net, &zero, &[], &r(0), exact)?,
        None
    );
    assert_eq!(
        decide_or_abstain_among(&net, &zero, &[0], &r(5), exact)?,
        Some(0)
    );
    for x in -2..6 {
        for m in [r(0), Rational::new(1, 2)?, r(1), r(3)] {
            assert_eq!(
                decide_or_abstain_among(&net, &[r(x)], &[0, 1, 2], &m, exact)?,
                decide_or_abstain(&net, &[r(x)], &m, exact)?
            );
        }
    }
    Ok(())
}

/// Takehi et al.: 131,072 of 0.8 billion weights is 0.016%
#[test]
fn an_edit_of_131_072_of_0_8_billion_weights_is_0_016_percent() -> Result<(), Error> {
    assert_eq!(percent(131_072, 800_000_000, 3)?, Rational::new(16, 1000)?);
    Ok(())
}

/// Takehi et al.: 131,072 = 2 layers x 64 columns x 1,024 rows
#[test]
fn two_layers_of_64_columns_by_1_024_rows_are_131_072_weights() -> Result<(), Error> {
    let net = parse("arch 64-1024-1024 relu linear\nL1.W[:, :] = 1\nL2.W[:, :] = 1")?;
    let d = vec![Rational::integer(1); 1024];
    let columns: Vec<usize> = (0..64).collect();
    let one = apply(&net, &project_out(&net, "L1", &d, &columns)?)?;
    let two = apply(&one, &project_out(&one, "L2", &d, &columns)?)?;
    assert_eq!(edit_size(&net, &two)?, 131_072);
    Ok(())
}

/// Reini: 6,073 of 171,664 is 3.5% (the authors' edit, Takehi et al.)
#[test]
fn the_authors_edit_of_6_073_weights_is_3_5_percent() -> Result<(), Error> {
    assert_eq!(percent(6_073, 171_664, 1)?, Rational::new(35, 10)?);
    Ok(())
}

/// Reini: 7,326 of 171,664 is 4.3% (the replication's edit)
#[test]
fn the_replications_edit_of_7_326_weights_is_4_3_percent() -> Result<(), Error> {
    assert_eq!(percent(7_326, 171_664, 1)?, Rational::new(43, 10)?);
    Ok(())
}

/// with no feedback the programmer has the view and nothing else: an offer cannot be scored, and
/// the reference's text, submitted as the one answer, agrees with D5 on the whole report part with
/// no call spent
#[test]
fn with_no_feedback_the_programmer_has_the_view_and_nothing_else() -> Result<(), Error> {
    with_no_feedback_the_programmer_has_the_view_and_nothing_else_under(NOTEBOOK)
}

pub fn with_no_feedback_the_programmer_has_the_view_and_nothing_else_under(
    seed: Seed,
) -> Result<(), Error> {
    let table = from_rule("D5", None)?;
    let names = |n: [&str; 3]| n.map(String::from).to_vec();
    let (inputs, outputs) = (
        names(["fuel", "load", "dist"]),
        names(["wait", "refuel", "deliver"]),
    );
    let task = Task::write(
        &table,
        (&inputs, &outputs),
        "arch 3-6-3-3 relu relu linear",
        57,
        0,
    )?;
    let parts = split(&table, seed, MINIMUM)?;
    let host = Host::new(
        &table,
        parts,
        Budget(0),
        None,
        Mode::Exact,
        Some(seed),
        None,
    )?;
    let mut session = Session::start(Setting::Once, &task, host)?;
    assert!(session.view().starts_with(b"task 5\nwrite\n"));
    let text = render(&table.reference, Layout::Dense, Digits::Exact);
    let ticket = session.offer(&Candidate::read(&text));
    assert_eq!(session.score(&ticket).unwrap_err().name(), "BudgetSpent");
    let outcome = session.submit(Answer::Network(text))?;
    assert_eq!((outcome.answer.form(), outcome.calls), ("network", 0));
    assert!(matches!(outcome.verdict, Verdict::Write { right, .. } if right == Rational::ONE));
    Ok(())
}
