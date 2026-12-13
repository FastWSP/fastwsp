//! The notebook's checks of NB §8, measurement: one test for each, under the claim it ports.
//!
//! A check that draws from a seed is a public function of the seed, `…_under`: its test runs it
//! under the notebook's seed, and `seeds.rs` under seeds 0 … 99.
//!
//! Where the notebook rounds a float with Python's `round`, a test rounds its exact value with
//! [`Rational::round`], which rounds as `round` does.

use fastwsp::ground::net::{decide_or_abstain, Mode, Network};
use fastwsp::ground::num::Rational;
use fastwsp::ground::seed::Seed;
use fastwsp::law::table::{agreement, Keep, Point};
use fastwsp::make::data::{from_rule, Points};
use fastwsp::make::fault::{plant, Fault};
use fastwsp::measure::stat::{
    depth, offer, random_pick, reply, se, se_paired, selection_gain, selective, selective_lean,
    selective_paired, width, Reply, SelectiveFold, SelectiveLeanFold, SelectivePairedFold,
};
use fastwsp::Error;

/// The seed the notebook's checks use.
const NOTEBOOK: Seed = Seed(20_261_204);

fn q(n: i128, d: i128) -> Result<Rational, Error> {
    Rational::new(n, d)
}

/// `x` rounded to one decimal place, as Python's `round(x, 1)` rounds it.
fn one_place(x: f64) -> Result<Rational, Error> {
    Rational::from_f64(x)?.round(1)
}

fn r(n: i128) -> Rational {
    Rational::integer(n)
}

/// D5's points and the hot-unit fault of NB §5.
fn d5_and_the_hot_unit() -> Result<(Vec<Point>, Network<Rational>), Error> {
    let table = from_rule("D5", None)?;
    let Points::Classes(points) = table.points else {
        unreachable!("D5 has classes")
    };
    Ok((points, plant(&table.reference, Fault::HotUnit { unit: 3 })?))
}

/// Varam et al.: one standard error on 128 trials is 3.2 to 4.3 points for accuracies from 0.60
/// to 0.85 (the source: about +-4)
#[test]
fn one_standard_error_on_128_trials_is_3_2_to_4_3_points() -> Result<(), Error> {
    for p in 60..=85 {
        let points = 100.0 * se(&q(p, 100)?, 128)?;
        assert!(3.1 < points && points < 4.4);
    }
    Ok(())
}

/// Ahmed: a 95% margin on 300 test images is 5.5 to 5.7 points for accuracies from 0.40 to 0.60
/// (the source: about +-5.6)
#[test]
fn a_95_percent_margin_on_300_images_is_5_5_to_5_7_points() -> Result<(), Error> {
    for p in 40..=60 {
        let points = 196.0 * se(&q(p, 100)?, 300)?;
        assert!((5.5..=5.7).contains(&points));
    }
    Ok(())
}

/// on a shared batch the same gain is measured more than twice as sharply: 4.8 points of
/// standard error across two batches of 128, 2.3 points on one batch with 7 items won and 2 lost
#[test]
fn a_shared_batch_measures_a_gain_more_than_twice_as_sharply() -> Result<(), Error> {
    let (a, b) = (se(&q(102, 128)?, 128)?, se(&q(107, 128)?, 128)?);
    let unpaired = (a * a + b * b).powf(0.5);
    let paired = se_paired(7, 2, 128)?;
    assert_eq!(
        (one_place(100.0 * unpaired)?, one_place(100.0 * paired)?),
        (q(48, 10)?, q(23, 10)?)
    );
    assert!(unpaired > 2.0 * paired);
    Ok(())
}

/// choosing the best of k equal candidates on the batch that scored them shows a gain that is not
/// there, growing with k, and below the bound sqrt(2 ln k) SE: 4.5, 6.4, 7.8, 9.0 and 10.1
/// points for k = 2 to 32
#[test]
fn the_best_of_k_shows_a_gain_that_is_not_there() -> Result<(), Error> {
    the_best_of_k_shows_a_gain_that_is_not_there_under(NOTEBOOK)
}

pub fn the_best_of_k_shows_a_gain_that_is_not_there_under(seed: Seed) -> Result<(), Error> {
    let runs = [1, 2, 4, 8, 16, 32]
        .map(|k| selection_gain(k, &Rational::new(3, 4)?, 128, 400, seed))
        .into_iter()
        .collect::<Result<Vec<_>, Error>>()?;
    assert!(runs[0].0.checked_abs()? < Rational::from_f64(0.007)?);
    assert!(runs.windows(2).all(|w| w[0].0 < w[1].0));
    for (gain, bound) in &runs[1..] {
        assert!(*gain <= Rational::from_f64(*bound)?);
    }
    let bounds = runs[1..]
        .iter()
        .map(|(_, bound)| one_place(100.0 * bound))
        .collect::<Result<Vec<_>, Error>>()?;
    assert_eq!(
        bounds,
        [q(45, 10)?, q(64, 10)?, q(78, 10)?, q(90, 10)?, q(101, 10)?]
    );
    Ok(())
}

/// a random pick among k independent candidates is right with chance exactly q, whatever k is
#[test]
fn a_random_pick_is_right_with_chance_exactly_q() -> Result<(), Error> {
    for a in [1, 4, 10] {
        for k in [1, 2, 4, 8, 16] {
            assert_eq!(random_pick(&q(a, 20)?, k)?, q(a, 20)?);
        }
    }
    Ok(())
}

/// with a perfect chooser, k candidates and one candidate revised k-1 times do equally well
/// exactly when a revision is as good as a fresh try
#[test]
fn width_and_depth_tie_when_a_revision_is_a_fresh_try() -> Result<(), Error> {
    for chance in [q(1, 20)?, q(1, 5)?] {
        for k in [2, 4, 8] {
            let w = width(&chance, k)?;
            assert_eq!(depth(&chance, &chance, k)?, w);
            assert_eq!(w, offer(&chance, k)?);
        }
    }
    Ok(())
}

/// revising wins when a revision succeeds more often than a fresh try, and loses when it succeeds
/// less often: 517/625 > 369/625 > 521/1250 at q = 1/5 and k = 4
#[test]
fn revising_wins_when_a_revision_succeeds_more_often() -> Result<(), Error> {
    assert_eq!(depth(&q(1, 5)?, &q(2, 5)?, 4)?, q(517, 625)?);
    assert_eq!(width(&q(1, 5)?, 4)?, q(369, 625)?);
    assert_eq!(depth(&q(1, 5)?, &q(1, 10)?, 4)?, q(521, 1250)?);
    Ok(())
}

/// the hot-unit fault abstaining at margin 1 answers 155 of D5's 512 states and is wrong on none:
/// coverage 155/512 at risk 0, against coverage 1 at risk 9/16 with no margin; item by item it wins
/// the 288 it no longer gets wrong and loses the 69 right answers it now asks on, and the folds
/// count the same
#[test]
fn abstaining_at_margin_1_the_hot_unit_is_wrong_on_none() -> Result<(), Error> {
    let (points, hot) = d5_and_the_hot_unit()?;
    let key: Vec<usize> = points.iter().map(|(_, y)| *y).collect();
    let answers = |m: Rational| {
        points
            .iter()
            .map(|(x, _)| decide_or_abstain(&hot, x, &m, Mode::Exact))
            .collect::<Result<Vec<_>, Error>>()
    };
    let (wary, bold) = (answers(r(1))?, answers(r(0))?);
    let counts = |a: &[Option<usize>]| -> Result<_, Error> {
        let s = selective(a, &key)?;
        Ok((s.right, s.wrong, s.asked, s.coverage, s.risk))
    };
    assert_eq!(counts(&wary)?, (155, 0, 357, q(155, 512)?, Some(r(0))));
    assert_eq!(counts(&bold)?, (224, 288, 0, r(1), Some(q(9, 16)?)));
    assert_eq!(selective_paired(&wary, &bold, &key)?, (288, 69));
    let mut fold = SelectiveFold::new(Keep::All)?;
    let mut paired = SelectivePairedFold::new(Keep::All)?;
    for ((a, b), k) in wary.iter().zip(&bold).zip(&key) {
        fold.add(*a, *k)?;
        paired.add(*a, *b, *k)?;
    }
    let folded = fold.result()?;
    assert_eq!((folded.right, folded.wrong, folded.asked), (155, 0, 357));
    assert_eq!(paired.result()?, (288, 69));
    Ok(())
}

/// an ask keeps its lean: the hot-unit fault's 357 asks at margin 1 all lean, 69 of them right, so
/// the lean's accuracy (155 + 69)/512 is the arg max's 7/16; with every eighth answer never coming,
/// coverage and risk are counted over the other 448, the 64 are reported beside them, and two folds
/// merged count the same
#[test]
fn an_ask_keeps_its_lean() -> Result<(), Error> {
    let (points, hot) = d5_and_the_hot_unit()?;
    let key: Vec<usize> = points.iter().map(|(_, y)| *y).collect();
    let replies = points
        .iter()
        .map(|(x, _)| reply(&hot, x, &r(1), Mode::Exact))
        .collect::<Result<Vec<_>, Error>>()?;
    let lean = selective_lean(&replies, &key)?;
    assert_eq!(
        (
            lean.right,
            lean.asked,
            lean.asked_with_lean,
            lean.asked_lean_right
        ),
        (155, 357, 357, 69)
    );
    let top = q(i128::from(lean.top_right), i128::from(lean.top_of))?;
    assert_eq!(
        (top, agreement(&hot, &points, Mode::Exact)?),
        (q(7, 16)?, q(7, 16)?)
    );
    let some: Vec<Reply> = replies
        .iter()
        .enumerate()
        .map(|(i, &r)| if i % 8 == 0 { Reply::Nothing } else { r })
        .collect();
    let partial = selective_lean(&some, &key)?;
    let answered = i128::from(partial.right + partial.wrong);
    assert_eq!(
        (partial.nothing, partial.coverage),
        (64, Some(q(answered, 448)?))
    );
    let mut first = SelectiveLeanFold::new();
    first.add_all(&some[..200], &key[..200])?;
    let mut second = SelectiveLeanFold::new();
    second.add_all(&some[200..], &key[200..])?;
    first.merge(&second)?;
    let merged = first.result()?;
    let fields = |s: &fastwsp::measure::stat::SelectiveLean| {
        (
            s.right,
            s.wrong,
            s.asked,
            s.nothing,
            s.asked_lean_right,
            s.coverage,
        )
    };
    assert_eq!(fields(&merged), fields(&partial));
    Ok(())
}
