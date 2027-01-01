//! `stat`: standard error and paired SE; false gain from choosing; offer and choice; width against depth; four gains; success rules fixed before a run; coverage and risk of a classifier that may abstain; the lean of a classifier that may abstain, and answers that never came; the two-way analysis of variance; the permutation test; two coders' agreement beyond chance; a segmentation against a reference; information gain, and the largest chosen exactly; the exact McNemar test and its mid-p; many coders' agreement beyond chance; a weighted sum judged against its arrangements within blocks.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - STAT-STANDARD-ERROR standard error and paired SE: [`se`], [`se_paired`], [`se_variance`], [`se_paired_variance`], implemented
//! - STAT-OPTIMIZERS-CURSE false gain from choosing: [`selection_gain`], implemented
//! - STAT-OFFER offer and choice: [`offer`], [`random_pick`], [`random_pick_cases`], implemented
//! - STAT-WIDTH-DEPTH width against depth: [`width`], [`depth`], implemented
//! - STAT-GAINS four gains: [`gains`], [`Gains`], implemented
//! - STAT-PREREGISTERED success rules fixed before a run: [`SuccessRule`], [`judge`], [`Evidence`], [`Verdict`], [`above`], [`Bits`], [`TAGS`], [`CONDITIONS`], implemented
//! - STAT-SELECTIVE coverage and risk of a classifier that may abstain: [`selective`], [`Selective`], [`SelectiveFold`], [`selective_paired`], [`SelectivePairedFold`], implemented
//! - STAT-SELECTIVE-LEAN the lean of a classifier that may abstain, and answers that never came: [`selective_lean`], [`SelectiveLean`], [`SelectiveLeanFold`], [`selective_lean_paired`], [`SelectiveLeanPaired`], [`PairOrder`], [`Reply`], [`reply`], implemented
//! - STAT-TWO-WAY-ANOVA the two-way analysis of variance, one value a cell: [`two_way`], [`TwoWay`], [`TwoWayFold`], implemented
//! - STAT-PERMUTATION-TEST the permutation test within blocks, dealt and judged without a call: [`Permutations`], [`PValue`], implemented
//! - STAT-COHEN-KAPPA two coders' agreement beyond chance, each coder's own distribution: [`inter_coder`], [`InterCoder`], [`InterCoderFold`], implemented
//! - STAT-SCOTT-PI two coders' agreement beyond chance, one distribution for both: [`inter_coder`], [`InterCoder`], [`InterCoderFold`], implemented
//! - STAT-PK Pk: a segmentation against a reference, by a probe of k units: [`segment_probes`], [`SegmentProbes`], implemented
//! - STAT-WINDOWDIFF WindowDiff: boundaries counted against a reference's in a probe of k units: [`segment_probes`], [`SegmentProbes`], implemented
//! - STAT-INFORMATION-GAIN information gain, chosen exactly, a tie given whole: [`information_gain`], [`split_gain`], [`InformationGain`], [`choose`], [`Choice`], [`ChoiceFold`], [`GAIN_WHOLE_BITS`], implemented
//! - STAT-MCNEMAR the exact McNemar test, exact where it fits and always enclosed: [`mcnemar`], [`McNemar`], [`MCNEMAR_STEPS`], implemented
//! - STAT-MCNEMAR-MID-P the McNemar test's mid-p, exact where it fits and always enclosed: [`mcnemar`], [`McNemar`], [`MCNEMAR_STEPS`], implemented
//! - STAT-FLEISS many coders' agreement beyond chance, one distribution for all: [`many_coders`], [`ManyCoders`], [`ManyCodersFold`], [`verify_many_coders`], [`MANY_CODERS_CATEGORIES`], implemented
//! - STAT-PERMUTATION-BLOCK a weighted sum judged against its arrangements within blocks, as a value that replays: [`block_test`], [`BlockTest`], [`Tail`], [`verify_block_test`], [`BLOCK_TEST_UNITS`], [`BLOCK_TEST_STEPS`], implemented
//!
//! The laws of NB §8, in exact arithmetic wherever the law is rational. The probabilities of
//! offer, choice, width and depth are exact, and so are the squares of the standard errors; a
//! standard error itself is a square root, and is a float. The false gain from choosing is
//! measured by simulation on the stream `stat.selection`, and the gain it measures is exact. The
//! four gains of a run are read from the host's record of it, and are exact.
//!
//! Two more measure how a score depends on what was varied. Fisher's (1925) two-way analysis of
//! variance splits a table's variation, rows such as seeds by columns such as arms, into the part
//! that follows the rows, the part that follows the columns and the remainder, exactly. A
//! permutation test within blocks judges whether a statistic is larger than its arrangements
//! give by chance, with Phipson and Smyth's (2010) p-value: the crate deals the arrangements and
//! judges, and the caller, who computes the statistic, is never called.
//! The block test is that test with the statistic declared as data, a weighted sum, so that its
//! answer is a value with its key that a checker replays.
//!
//! Two more compare two readings of the same items. Cohen's kappa and Scott's pi say how far two coders agree
//! beyond chance, multi-pi how far many coders do, and Pk and WindowDiff how far a segmentation of a text agrees with a reference one, by a probe
//! of `k` units; every one is exact.
//!
//! One more chooses among attributes by what their values tell of a class: Quinlan's (1986) gain in Shannon's
//! (1948) entropy, over any number of classes. The gain is held as a sum of `k · log₂ k` terms of whole counts, so
//! two gains compare exactly and a tie is given whole; its values in bits are enclosures.
//!
//! The last judges two classifiers compared item by item on the same items: given the items only
//! one of them got right, is the split between them more uneven than chance gives? The exact
//! McNemar test and its mid-p, as Fagerland, Lydersen & Laake (2013) give them, are exact
//! fractions while they fit and always enclosed; the counts come from the paired comparisons
//! above.

use crate::error::amount;
use crate::ground::net::{self, Mode, Network, Outputs};
use crate::ground::num::{self, euclid, log2_fixed, Rational, LOG2_FRAC_BITS};
use crate::ground::seed::Seed;
use crate::ground::text::{field, hex, sha256, truth, Fields, Sha256};
use crate::law::table::{one_more, read_keep, reason, sum, Carried, Form, Keep, Outcome, Takes};
use crate::measure::oracle::Run;
use crate::Error;
use std::cmp::Ordering;
use std::collections::BTreeMap;

fn refuse(operation: &'static str, reason: impl Into<String>) -> Error {
    Error::OutsideDomain {
        operation,
        reason: reason.into(),
    }
}

/// A probability: a number in `[0, 1]`.
fn probability(operation: &'static str, p: &Rational) -> Result<(), Error> {
    if *p < Rational::ZERO || *p > Rational::ONE {
        return Err(refuse(
            operation,
            format!("{p} is not a probability in [0, 1]"),
        ));
    }
    Ok(())
}

/// A count of at least 1.
fn positive(operation: &'static str, what: &str, n: u64) -> Result<(), Error> {
    if n == 0 {
        return Err(refuse(operation, format!("{what} must be at least 1")));
    }
    Ok(())
}

fn whole(n: u64) -> Rational {
    Rational::integer(i128::from(n))
}

/// `r^k`, exactly, by repeated squaring.
fn power(r: &Rational, mut k: u64) -> Result<Rational, Error> {
    let mut base = *r;
    let mut out = Rational::ONE;
    while k > 0 {
        if k & 1 == 1 {
            out = out.checked_mul(&base)?;
        }
        k >>= 1;
        if k > 0 {
            base = base.checked_mul(&base)?;
        }
    }
    Ok(out)
}

/// The square of the standard error of an accuracy `p` measured on `m` items (NB §8.1):
/// `p(1 − p)/m`, exactly.
pub fn se_variance(p: &Rational, m: u64) -> Result<Rational, Error> {
    const OP: &str = "a standard error";
    probability(OP, p)?;
    positive(OP, "the number of items", m)?;
    p.checked_mul(&Rational::ONE.checked_sub(p)?)?
        .checked_div(&whole(m))
}

/// The standard error of an accuracy `p` measured on `m` items: `√(p(1 − p)/m)` (NB §8.1).
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::measure::stat::se;
///
/// // √(1/2 · 1/2 / 100) = 0.05
/// assert!((se(&Rational::new(1, 2)?, 100)? - 0.05).abs() < 1e-12);
/// assert!(se(&Rational::new(1, 2)?, 0).is_err());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn se(p: &Rational, m: u64) -> Result<f64, Error> {
    se_variance(p, m).map(|v| v.to_f64().sqrt())
}

/// The square of the standard error of a difference measured on one shared batch of `m` items,
/// `w` of them won and `l` lost (NB §8.1): `(w + l − (w − l)²/m)/m²`, exactly.
pub fn se_paired_variance(w: u64, l: u64, m: u64) -> Result<Rational, Error> {
    const OP: &str = "a paired standard error";
    positive(OP, "the number of items", m)?;
    if w.checked_add(l).is_none_or(|n| n > m) {
        return Err(refuse(
            OP,
            format!("{w} won and {l} lost is more than {}", amount(m, "item")),
        ));
    }
    let (w, l, m) = (whole(w), whole(l), whole(m));
    let d = w.checked_sub(&l)?;
    w.checked_add(&l)?
        .checked_sub(&d.checked_mul(&d)?.checked_div(&m)?)?
        .checked_div(&m.checked_mul(&m)?)
}

/// The standard error of a difference measured on one shared batch: `(1/m)·√(w + l − (w − l)²/m)`.
pub fn se_paired(w: u64, l: u64, m: u64) -> Result<f64, Error> {
    se_paired_variance(w, l, m).map(|v| v.to_f64().sqrt())
}

/// The offer (NB §8.3): the chance that a right one is among `k` candidates, each right
/// independently with chance `q`: `1 − (1 − q)^k`, exactly.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::measure::stat::offer;
///
/// // 1 − (1 − 1/2)³
/// assert_eq!(offer(&Rational::new(1, 2)?, 3)?, Rational::new(7, 8)?);
/// assert!(offer(&Rational::new(1, 2)?, 0).is_err()); // no candidates: refused
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn offer(q: &Rational, k: u64) -> Result<Rational, Error> {
    const OP: &str = "the offer";
    probability(OP, q)?;
    positive(OP, "the number of candidates", k)?;
    Rational::ONE.checked_sub(&power(&Rational::ONE.checked_sub(q)?, k)?)
}

/// The chance that a pick at random among `k` candidates, each right independently with chance
/// `q`, is right: `q`, whatever `k` is (NB §8.3).
pub fn random_pick(q: &Rational, k: u64) -> Result<Rational, Error> {
    const OP: &str = "a random pick";
    probability(OP, q)?;
    positive(OP, "the number of candidates", k)?;
    Ok(*q)
}

/// The expected score of a pick at random over cases that offer different numbers of candidates
/// (NB §8.3): the mean over the cases `(right, offered)` of `right/offered`, exactly.
pub fn random_pick_cases(cases: &[(u64, u64)]) -> Result<Rational, Error> {
    const OP: &str = "a random pick over cases";
    if cases.is_empty() {
        return Err(refuse(OP, "there are no cases"));
    }
    let mut sum = Rational::ZERO;
    for &(right, offered) in cases {
        positive(OP, "the number offered in a case", offered)?;
        if right > offered {
            return Err(refuse(OP, format!("{right} right of {offered} offered")));
        }
        sum = sum.checked_add(&Rational::new(i128::from(right), i128::from(offered))?)?;
    }
    sum.checked_div(&whole(cases.len() as u64))
}

/// Width (NB §8.4): `k` fresh candidates under a perfect chooser, `1 − (1 − q)^k`.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::measure::stat::{depth, width};
///
/// let q = Rational::new(1, 4)?;
/// // Two fresh candidates: 1 − (3/4)²
/// assert_eq!(width(&q, 2)?, Rational::new(7, 16)?);
/// // One candidate revised once, a revision succeeding half the time: 1 − (3/4)(1/2)
/// assert_eq!(depth(&q, &Rational::new(1, 2)?, 2)?, Rational::new(5, 8)?);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn width(q: &Rational, k: u64) -> Result<Rational, Error> {
    offer(q, k)
}

/// Depth (NB §8.4): one candidate revised `k − 1` times, a revision of a wrong one succeeding
/// with chance `rho`, and a right one never given up: `1 − (1 − q)(1 − rho)^(k−1)`, exactly.
pub fn depth(q: &Rational, rho: &Rational, k: u64) -> Result<Rational, Error> {
    const OP: &str = "depth";
    probability(OP, q)?;
    probability(OP, rho)?;
    positive(OP, "the number of calls", k)?;
    let stays = power(&Rational::ONE.checked_sub(rho)?, k - 1)?;
    Rational::ONE.checked_sub(&Rational::ONE.checked_sub(q)?.checked_mul(&stays)?)
}

/// The false gain from choosing (NB §8.2), measured: `(gain, bound)`.
///
/// Each of `trials` trials scores `k` candidates of true accuracy `p` on `m` items each, and keeps
/// the largest score. With `p = a/q` in lowest terms, an item is right when `below(q) < a`. The
/// draws come from one stream, `stat.selection` of `seed`, whose counter runs on through the
/// trials, their candidates and their items, in that order.
///
/// - `gain` is the mean over the trials of the kept score minus `p`, exactly.
/// - `bound` is `√(2 ln k)·SE(p, m)`, a float; it is 0 for `k = 1`.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::ground::seed::Seed;
/// use fastwsp::measure::stat::selection_gain;
///
/// // The best of 10 candidates, each right half the time, on 50 items: 200 trials.
/// let (gain, bound) = selection_gain(10, &Rational::new(1, 2)?, 50, 200, Seed(1))?;
/// // Choosing the largest score gains on paper what no candidate has.
/// assert!(gain > Rational::ZERO);
/// assert!(bound > 0.0);
/// assert_eq!(selection_gain(1, &Rational::new(1, 2)?, 50, 200, Seed(1))?.1, 0.0);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn selection_gain(
    k: u64,
    p: &Rational,
    m: u64,
    trials: u64,
    seed: Seed,
) -> Result<(Rational, f64), Error> {
    const OP: &str = "the false gain from choosing";
    probability(OP, p)?;
    positive(OP, "the number of candidates", k)?;
    positive(OP, "the number of items", m)?;
    positive(OP, "the number of trials", trials)?;
    let (a, q) = (p.numerator() as u64, p.denominator() as u64);
    let mut stream = seed.stream("stat.selection");
    let mut kept: u128 = 0;
    for _ in 0..trials {
        let mut best = 0u64;
        for _ in 0..k {
            let mut right = 0u64;
            for _ in 0..m {
                if stream.below(q)? < a {
                    right += 1;
                }
            }
            best = best.max(right);
        }
        kept += u128::from(best);
    }
    let over = |n: u128| i128::try_from(n).map_err(|_| Error::Overflow { operation: OP });
    let total = over(u128::from(m) * u128::from(trials))?;
    let gain = Rational::new(over(kept)?, total)?.checked_sub(p)?;
    let bound = (2.0 * (k as f64).ln()).sqrt() * se(p, m)?;
    Ok((gain, bound))
}

/// The four gains of a run and its recovery (NB §12.2), or their means over runs.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Gains {
    /// Gain seen: the best score seen minus the first; `None` when a run scored nothing.
    pub seen: Option<Rational>,
    /// True gain: the gain of the best network on the whole aim part, which the batches are drawn
    /// from.
    pub r#true: Rational,
    /// Held-out gain: the gain of the best network on the report part.
    pub held_out: Rational,
    /// Gain in place: the gain, on the report part, of the network the host left in place.
    pub in_place: Rational,
    /// Recovery `R = (s(final) − s(start)) / (s(reference) − s(start))` on the report part (NB §5,
    /// P2); `None` when a run starts at the reference's score, where `R` is not defined.
    pub recovery: Option<Rational>,
    /// The number of full repairs: runs whose recovery is 1 (NB §14.3).
    pub full: usize,
    /// The number of runs.
    pub runs: usize,
}

fn mean(values: &[Rational]) -> Result<Rational, Error> {
    let mut sum = Rational::ZERO;
    for v in values {
        sum = sum.checked_add(v)?;
    }
    sum.checked_div(&whole(values.len() as u64))
}

fn mean_of_all(values: &[Option<Rational>]) -> Result<Option<Rational>, Error> {
    values
        .iter()
        .copied()
        .collect::<Option<Vec<_>>>()
        .map(|v| mean(&v))
        .transpose()
}

/// The gains of one run, or their exact means over several, with the count of full repairs.
/// A mean of `seen` or `recovery` is `None` when any run's is. Refused with `OutsideDomain`
/// when there are no runs.
///
/// # Example
///
/// ```
/// use fastwsp::ground::net::Mode;
/// use fastwsp::ground::num::Rational;
/// use fastwsp::ground::seed::Seed;
/// use fastwsp::make::data::{from_rule, split};
/// use fastwsp::measure::oracle::{Budget, Host};
/// use fastwsp::measure::stat::gains;
///
/// let d7 = from_rule("D7", None)?;
/// let mut host = Host::new(&d7, split(&d7, Seed(1), 5)?, Budget(0), None, Mode::Exact, None, None)?;
/// // A run that left the reference in place: a full repair.
/// let run = host.record(&d7.reference.zeros_like(), &d7.reference, &d7.reference, None)?;
/// let g = gains(&[run])?;
/// assert_eq!(g.recovery, Some(Rational::ONE));
/// assert_eq!((g.full, g.runs), (1, 1));
/// assert_eq!(g.seen, None); // it scored nothing
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn gains(runs: &[Run]) -> Result<Gains, Error> {
    if runs.is_empty() {
        return Err(refuse("the gains", "there are no runs"));
    }
    let (mut seen, mut truth, mut held, mut place, mut rec) =
        (vec![], vec![], vec![], vec![], vec![]);
    for r in runs {
        seen.push(
            r.seen
                .map(|(first, best)| best.checked_sub(&first))
                .transpose()?,
        );
        truth.push(r.aim.1.checked_sub(&r.aim.0)?);
        held.push(r.held_out.1.checked_sub(&r.held_out.0)?);
        let gained = r.reported.checked_sub(&r.held_out.0)?;
        let room = r.ceiling.checked_sub(&r.held_out.0)?;
        rec.push(if room == Rational::ZERO {
            None
        } else {
            Some(gained.checked_div(&room)?)
        });
        place.push(gained);
    }
    Ok(Gains {
        seen: mean_of_all(&seen)?,
        r#true: mean(&truth)?,
        held_out: mean(&held)?,
        in_place: mean(&place)?,
        recovery: mean_of_all(&rec)?,
        full: rec.iter().filter(|r| **r == Some(Rational::ONE)).count(),
        runs: runs.len(),
    })
}

// ---- A classifier that may abstain ----------------------------------------------------------

/// What a classifier that may abstain did on a set of items: each answer right or wrong, or
/// asked when it abstained. `right + wrong + asked` is the number of items.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Selective {
    /// Answered, and right.
    pub right: u64,
    /// Answered, and wrong.
    pub wrong: u64,
    /// Abstained.
    pub asked: u64,
    /// The share of the items answered, exactly.
    pub coverage: Rational,
    /// The share of the answers that are wrong, exactly; `None` when nothing was answered.
    pub risk: Option<Rational>,
}

/// One item's outcome, best first: right, then asked, then wrong.
fn outcome(answer: Option<usize>, key: usize) -> u8 {
    match answer {
        Some(a) if a == key => 2,
        None => 1,
        Some(_) => 0,
    }
}

/// Counts `answers` against `key`, item by item, where `None` is an abstention. Refused with
/// `OutsideDomain` when there are no items, or the answers and keys differ in number.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::measure::stat::selective;
///
/// let s = selective(&[Some(1), None, Some(0), Some(2)], &[1, 1, 1, 2])?;
/// assert_eq!((s.right, s.wrong, s.asked), (2, 1, 1));
/// assert_eq!(s.coverage, Rational::new(3, 4)?);
/// assert_eq!(s.risk, Some(Rational::new(1, 3)?)); // wrong among the answered
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn selective(answers: &[Option<usize>], key: &[usize]) -> Result<Selective, Error> {
    const OP: &str = "a selective count";
    if key.is_empty() {
        return Err(refuse(OP, "there are no items"));
    }
    if answers.len() != key.len() {
        return Err(refuse(
            OP,
            format!(
                "{} for {}; each item has one of each",
                amount(answers.len(), "answer"),
                amount(key.len(), "key")
            ),
        ));
    }
    let mut counts = [0u64; 3];
    for (a, k) in answers.iter().zip(key) {
        counts[usize::from(outcome(*a, *k))] += 1;
    }
    let [wrong, asked, right] = counts;
    measures(right, wrong, asked)
}

/// The measures of these counts, of which there is at least one.
fn measures(right: u64, wrong: u64, asked: u64) -> Result<Selective, Error> {
    let answered = whole(right + wrong);
    Ok(Selective {
        right,
        wrong,
        asked,
        coverage: answered.checked_div(&whole(right + wrong + asked))?,
        risk: if right + wrong == 0 {
            None
        } else {
            Some(whole(wrong).checked_div(&answered)?)
        },
    })
}

/// Compares two classifiers that may abstain on the same items: `a` wins an item when its
/// outcome is better than `b`'s, right being better than asked and asked better than wrong, and
/// loses it when worse. Gives `(wins, losses)`, ready for [`se_paired`]. Refused with
/// `OutsideDomain` when there are no items, or the answers and keys differ in number.
pub fn selective_paired(
    a: &[Option<usize>],
    b: &[Option<usize>],
    key: &[usize],
) -> Result<(u64, u64), Error> {
    const OP: &str = "a selective comparison";
    if key.is_empty() {
        return Err(refuse(OP, "there are no items"));
    }
    if a.len() != key.len() || b.len() != key.len() {
        return Err(refuse(
            OP,
            format!(
                "{} and {} for {}; each item has one of each",
                amount(a.len(), "answer"),
                amount(b.len(), "answer"),
                amount(key.len(), "key")
            ),
        ));
    }
    let (mut wins, mut losses) = (0, 0);
    for ((x, y), k) in a.iter().zip(b).zip(key) {
        match outcome(*x, *k).cmp(&outcome(*y, *k)) {
            std::cmp::Ordering::Greater => wins += 1,
            std::cmp::Ordering::Less => losses += 1,
            std::cmp::Ordering::Equal => {}
        }
    }
    Ok((wins, losses))
}

/// What an answer that may abstain carries for a filter: its form, its outcome when it answers,
/// and its key.
fn carried(answer: Option<usize>, key: usize) -> Carried {
    Carried {
        form: Some(if answer.is_some() {
            Form::Answer
        } else {
            Form::Ask
        }),
        outcome: answer.map(|a| {
            if a == key {
                Outcome::Right
            } else {
                Outcome::Wrong
            }
        }),
        class: Some(key),
        ..Carried::default()
    }
}

/// The record a count fold's bytes start with, and a whole-number field.
fn count_field(out: &mut Vec<u8>, name: &str, n: u64) {
    out.extend(field(name, &n.to_string()));
}

const SELECTIVE_FOLD: &str = "a selective fold";
const SELECTIVE_BYTES: &str = "a selective fold read from bytes";
const PAIR_FOLD: &str = "a selective pair fold";
const PAIR_BYTES: &str = "a selective pair fold read from bytes";
const DECLARED: &str = "the folds are declared differently";

/// The policies a count fold takes: all, or only what matches a filter on what its items carry
/// (role, form, outcome, class).
const fn count_fold(fold: &'static str, carries: [bool; 4]) -> Takes {
    Takes {
        fold,
        commonest: false,
        last: false,
        only: true,
        carries,
    }
}

/// [`selective`] as a fold that the caller holds: items are added one at a time or as lists,
/// and the measures can be read at any point. Its result over the items it kept is
/// [`selective`] over them, however they were split, merged, written and read back. It keeps
/// all, or only what matches a filter on an item's form (`answer` or `ask`), the outcome of its
/// answer, or its key's class. It holds four numbers, whatever the stream's length.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelectiveFold {
    keep: Keep,
    right: u64,
    wrong: u64,
    asked: u64,
    seen: u64,
}

impl SelectiveFold {
    /// A fold with no items, keeping by `keep`. Refused with `OutsideDomain` for a policy it
    /// does not take.
    pub fn new(keep: Keep) -> Result<Self, Error> {
        keep.check(&count_fold(SELECTIVE_FOLD, [false, true, true, true]))?;
        Ok(Self {
            keep,
            right: 0,
            wrong: 0,
            asked: 0,
            seen: 0,
        })
    }

    /// Adds one item: its answer, `None` for an abstention, and its key. Refused with
    /// `Overflow` past 2⁶⁴ − 1 items.
    pub fn add(&mut self, answer: Option<usize>, key: usize) -> Result<(), Error> {
        one_more(&mut self.seen, SELECTIVE_FOLD)?;
        if self.keep.admits(&carried(answer, key)) {
            *match outcome(answer, key) {
                2 => &mut self.right,
                1 => &mut self.asked,
                _ => &mut self.wrong,
            } += 1;
        }
        Ok(())
    }

    /// Adds every item of the lists, in order: the same as adding them one by one. Refused
    /// with `OutsideDomain`, adding nothing, when the answers and keys differ in number.
    pub fn add_all(&mut self, answers: &[Option<usize>], key: &[usize]) -> Result<(), Error> {
        if answers.len() != key.len() {
            return Err(refuse(
                SELECTIVE_FOLD,
                format!(
                    "{} for {}; each item has one of each",
                    amount(answers.len(), "answer"),
                    amount(key.len(), "key")
                ),
            ));
        }
        sum(self.seen, key.len() as u64, SELECTIVE_FOLD)?;
        for (a, k) in answers.iter().zip(key) {
            self.add(*a, *k)?;
        }
        Ok(())
    }

    /// Adds every item of `other`, a fold of the same policy. Refused with `OutsideDomain` for
    /// a fold declared otherwise.
    pub fn merge(&mut self, other: &Self) -> Result<(), Error> {
        if self.keep != other.keep {
            return Err(refuse(SELECTIVE_FOLD, DECLARED));
        }
        let seen = sum(self.seen, other.seen, SELECTIVE_FOLD)?;
        self.right += other.right;
        self.wrong += other.wrong;
        self.asked += other.asked;
        self.seen = seen;
        Ok(())
    }

    /// The measures of the items kept: [`selective`] over them. Refused with `OutsideDomain`
    /// when none is kept.
    pub fn result(&self) -> Result<Selective, Error> {
        if self.kept() == 0 {
            return Err(refuse(SELECTIVE_FOLD, "there are no items"));
        }
        measures(self.right, self.wrong, self.asked)
    }

    /// The items added.
    pub const fn seen(&self) -> u64 {
        self.seen
    }

    /// The items kept: the ones its result is over.
    pub const fn kept(&self) -> u64 {
        self.right + self.wrong + self.asked
    }

    /// The policy it was made with.
    pub const fn keep(&self) -> &Keep {
        &self.keep
    }

    /// The fold as ledger fields: `record selective-fold`, `keep`, `right`, `wrong`, `asked`
    /// and `seen`. [`SelectiveFold::read`] reads them back.
    pub fn bytes(&self) -> Vec<u8> {
        let mut out = field("record", "selective-fold");
        out.extend(field("keep", &self.keep.to_string()));
        count_field(&mut out, "right", self.right);
        count_field(&mut out, "wrong", self.wrong);
        count_field(&mut out, "asked", self.asked);
        count_field(&mut out, "seen", self.seen);
        out
    }

    /// The SHA-256 of [`SelectiveFold::bytes`], in hex.
    pub fn digest(&self) -> String {
        hex(&sha256(&self.bytes()))
    }

    /// A fold read back from [`SelectiveFold::bytes`]. Refused with `OutsideDomain`, naming the
    /// first field that does not read: what is not ledger fields, a field missing or out of
    /// place, a policy or count that does not read, a policy the fold does not take, counts that
    /// do not hold together, and bytes that do not write back the same.
    pub fn read(bytes: &[u8]) -> Result<Self, Error> {
        let mut f = Fields::of(bytes, SELECTIVE_BYTES)?;
        f.header("selective-fold")?;
        let keep = read_keep(&mut f)?;
        let mut fold = Self::new(keep).map_err(|e| f.unread(reason(e)))?;
        fold.right = f.number("right")?;
        fold.wrong = f.number("wrong")?;
        fold.asked = f.number("asked")?;
        fold.seen = f.number("seen")?;
        f.end()?;
        let kept = [fold.wrong, fold.asked]
            .iter()
            .try_fold(fold.right, |t, n| t.checked_add(*n));
        if kept.is_none_or(|k| k > fold.seen || (keep == Keep::All && k != fold.seen)) {
            return Err(f.unread(format!(
                "it counts {} right, {} wrong and {} asked of {} seen, keeping {keep}",
                fold.right, fold.wrong, fold.asked, fold.seen
            )));
        }
        f.written_back(&fold.bytes(), bytes)?;
        Ok(fold)
    }
}

/// [`selective_paired`] as a fold that the caller holds: its result over the items it kept is
/// [`selective_paired`] over them. It keeps all, or only the items of one key's class. It holds
/// four numbers, whatever the stream's length.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelectivePairedFold {
    keep: Keep,
    wins: u64,
    losses: u64,
    kept: u64,
    seen: u64,
}

impl SelectivePairedFold {
    /// A fold with no items, keeping by `keep`. Refused with `OutsideDomain` for a policy it
    /// does not take.
    pub fn new(keep: Keep) -> Result<Self, Error> {
        keep.check(&count_fold(PAIR_FOLD, [false, false, false, true]))?;
        Ok(Self {
            keep,
            wins: 0,
            losses: 0,
            kept: 0,
            seen: 0,
        })
    }

    /// Adds one item: the answers of `a` and `b`, `None` for an abstention, and its key.
    /// Refused with `Overflow` past 2⁶⁴ − 1 items.
    pub fn add(&mut self, a: Option<usize>, b: Option<usize>, key: usize) -> Result<(), Error> {
        one_more(&mut self.seen, PAIR_FOLD)?;
        let item = Carried {
            class: Some(key),
            ..Carried::default()
        };
        if self.keep.admits(&item) {
            self.kept += 1;
            match outcome(a, key).cmp(&outcome(b, key)) {
                std::cmp::Ordering::Greater => self.wins += 1,
                std::cmp::Ordering::Less => self.losses += 1,
                std::cmp::Ordering::Equal => {}
            }
        }
        Ok(())
    }

    /// Adds every item of the lists, in order: the same as adding them one by one. Refused
    /// with `OutsideDomain`, adding nothing, when the answers and keys differ in number.
    pub fn add_all(
        &mut self,
        a: &[Option<usize>],
        b: &[Option<usize>],
        key: &[usize],
    ) -> Result<(), Error> {
        if a.len() != key.len() || b.len() != key.len() {
            return Err(refuse(
                PAIR_FOLD,
                format!(
                    "{} and {} for {}; each item has one of each",
                    amount(a.len(), "answer"),
                    amount(b.len(), "answer"),
                    amount(key.len(), "key")
                ),
            ));
        }
        sum(self.seen, key.len() as u64, PAIR_FOLD)?;
        for ((x, y), k) in a.iter().zip(b).zip(key) {
            self.add(*x, *y, *k)?;
        }
        Ok(())
    }

    /// Adds every item of `other`, a fold of the same policy. Refused with `OutsideDomain` for
    /// a fold declared otherwise.
    pub fn merge(&mut self, other: &Self) -> Result<(), Error> {
        if self.keep != other.keep {
            return Err(refuse(PAIR_FOLD, DECLARED));
        }
        let seen = sum(self.seen, other.seen, PAIR_FOLD)?;
        self.wins += other.wins;
        self.losses += other.losses;
        self.kept += other.kept;
        self.seen = seen;
        Ok(())
    }

    /// `(wins, losses)` over the items kept: [`selective_paired`] over them. Refused with
    /// `OutsideDomain` when none is kept.
    pub fn result(&self) -> Result<(u64, u64), Error> {
        if self.kept == 0 {
            return Err(refuse(PAIR_FOLD, "there are no items"));
        }
        Ok((self.wins, self.losses))
    }

    /// The items added.
    pub const fn seen(&self) -> u64 {
        self.seen
    }

    /// The items kept: the ones its result is over.
    pub const fn kept(&self) -> u64 {
        self.kept
    }

    /// The policy it was made with.
    pub const fn keep(&self) -> &Keep {
        &self.keep
    }

    /// The fold as ledger fields: `record selective-pair-fold`, `keep`, `wins`, `losses`,
    /// `kept` and `seen`. [`SelectivePairedFold::read`] reads them back.
    pub fn bytes(&self) -> Vec<u8> {
        let mut out = field("record", "selective-pair-fold");
        out.extend(field("keep", &self.keep.to_string()));
        count_field(&mut out, "wins", self.wins);
        count_field(&mut out, "losses", self.losses);
        count_field(&mut out, "kept", self.kept);
        count_field(&mut out, "seen", self.seen);
        out
    }

    /// The SHA-256 of [`SelectivePairedFold::bytes`], in hex.
    pub fn digest(&self) -> String {
        hex(&sha256(&self.bytes()))
    }

    /// A fold read back from [`SelectivePairedFold::bytes`], refused as [`SelectiveFold::read`]
    /// refuses.
    pub fn read(bytes: &[u8]) -> Result<Self, Error> {
        let mut f = Fields::of(bytes, PAIR_BYTES)?;
        f.header("selective-pair-fold")?;
        let keep = read_keep(&mut f)?;
        let mut fold = Self::new(keep).map_err(|e| f.unread(reason(e)))?;
        fold.wins = f.number("wins")?;
        fold.losses = f.number("losses")?;
        fold.kept = f.number("kept")?;
        fold.seen = f.number("seen")?;
        f.end()?;
        let decided = fold.wins.checked_add(fold.losses);
        if decided.is_none_or(|d| d > fold.kept)
            || fold.kept > fold.seen
            || (keep == Keep::All && fold.kept != fold.seen)
        {
            return Err(f.unread(format!(
                "it counts {} wins and {} losses of {} kept and {} seen, keeping {keep}",
                fold.wins, fold.losses, fold.kept, fold.seen
            )));
        }
        f.written_back(&fold.bytes(), bytes)?;
        Ok(fold)
    }
}

// ---- A classifier that may abstain, keeping its lean -----------------------------------------

/// What one item got from a classifier that may abstain: an answer, an ask, or nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Reply {
    /// An answer: the class chosen.
    Answer(usize),
    /// An ask: the class it leans to, if any, and whether that lean comes only from a tie.
    Ask {
        /// The class the ask leans to, if any.
        lean: Option<usize>,
        /// Whether the lean comes only from a tie at the top, broken to the lowest index.
        tie: bool,
    },
    /// No answer came.
    Nothing,
}

const TIE: &str = "only an ask that leans can lean on a tie";

impl Reply {
    /// The reply of this form, `answer`, `ask` or `nothing`, with its choice (the class an answer
    /// names, or the class an ask leans to) and whether an ask leans only on a tie. Refused with
    /// `OutsideDomain`: another form, an answer without its class, nothing with a class, and a
    /// tie on anything but an ask that leans.
    pub fn new(form: &str, choice: Option<usize>, tie: bool) -> Result<Self, Error> {
        const OP: &str = "a reply";
        let r = match (form, choice) {
            ("answer", Some(c)) => Self::Answer(c),
            ("answer", None) => return Err(refuse(OP, "an answer names its class")),
            ("ask", lean) => Self::Ask { lean, tie },
            ("nothing", None) => Self::Nothing,
            ("nothing", Some(_)) => return Err(refuse(OP, "nothing names no class")),
            _ => {
                return Err(refuse(
                    OP,
                    format!("the form {form:?} is none of answer, ask and nothing"),
                ))
            }
        };
        if tie && !r.leans_on_tie() {
            return Err(refuse(OP, TIE));
        }
        Ok(r)
    }

    /// The reply as ledger fields: `form`, `answer`, `ask` or `nothing`; `class`, the class an
    /// answer names or an ask leans to, or `-`; and, for an ask, `tie`, `yes` or `no`. Replies
    /// are written one after another, so a list's bytes are its replies' bytes joined, and
    /// [`Reply::read_all`] reads them back.
    pub fn bytes(&self) -> Vec<u8> {
        let (form, choice, tie) = match self {
            Self::Answer(c) => ("answer", Some(*c), None),
            Self::Ask { lean, tie } => ("ask", *lean, Some(*tie)),
            Self::Nothing => ("nothing", None, None),
        };
        let mut out = field("form", form);
        out.extend(field(
            "class",
            &choice.map_or_else(|| "-".into(), |c| c.to_string()),
        ));
        if let Some(t) = tie {
            out.extend(field("tie", truth(t)));
        }
        out
    }

    /// The replies the bytes hold, in order; no bytes hold none. Refused with `OutsideDomain`,
    /// naming the first field that does not read: bytes that are not ledger fields; a field
    /// missing or out of place; a class that is not a whole number or `-`; a reply that
    /// [`Reply::new`] refuses, in its words; and replies that do not write back to the same bytes.
    pub fn read_all(bytes: &[u8]) -> Result<Vec<Self>, Error> {
        let mut f = Fields::of(bytes, "replies read from bytes")?;
        let mut out = Vec::new();
        while let Some(form) = f.maybe("form") {
            let class = f.take("class")?;
            let choice =
                match class.as_str() {
                    "-" => None,
                    c => Some(c.parse::<usize>().map_err(|_| {
                        f.unread(format!("`class` is not a whole number or -: {c:?}"))
                    })?),
                };
            let tie = form == "ask" && f.truth("tie")?;
            out.push(Self::new(&form, choice, tie)?);
        }
        f.end()?;
        let written: Vec<u8> = out.iter().flat_map(Self::bytes).collect();
        f.written_back(&written, bytes)?;
        Ok(out)
    }

    /// `answer`, `ask` or `nothing`.
    pub const fn form(&self) -> &'static str {
        match self {
            Self::Answer(_) => "answer",
            Self::Ask { .. } => "ask",
            Self::Nothing => "nothing",
        }
    }

    /// The class an answer names, or the class an ask leans to; `None` for nothing and for an
    /// ask without a lean.
    pub const fn choice(&self) -> Option<usize> {
        match self {
            Self::Answer(c) => Some(*c),
            Self::Ask { lean, .. } => *lean,
            Self::Nothing => None,
        }
    }

    /// Whether an ask leans only on a tie.
    pub const fn tie(&self) -> bool {
        matches!(self, Self::Ask { tie: true, .. })
    }

    const fn leans_on_tie(&self) -> bool {
        matches!(
            self,
            Self::Ask {
                lean: Some(_),
                tie: true
            }
        )
    }

    /// Refused when it leans on a tie with no lean.
    const fn valid(&self) -> bool {
        !matches!(
            self,
            Self::Ask {
                lean: None,
                tie: true
            }
        )
    }
}

/// The reply of a network at `x`: the answer of [`crate::ground::net::decide_or_abstain`] when
/// it answers, and otherwise an ask that leans to [`crate::ground::net::decide`]'s class, with
/// `tie` when the two largest outputs are equal. Refused as `decide_or_abstain` refuses: a
/// negative margin, a network with one output, interval mode, and what the forward pass refuses.
pub fn reply(
    net: &Network<Rational>,
    x: &[Rational],
    margin: &Rational,
    mode: Mode,
) -> Result<Reply, Error> {
    if let Some(c) = net::decide_or_abstain(net, x, margin, mode)? {
        return Ok(Reply::Answer(c));
    }
    let (lean, tie) = match net::evaluate(net, x, mode)? {
        Outputs::Exact(o) => top(&o),
        Outputs::Float(o) => top(&o),
        Outputs::Interval(_) => unreachable!("decide_or_abstain refuses interval mode"),
    };
    Ok(Reply::Ask {
        lean: Some(lean),
        tie,
    })
}

/// The index of the largest of two or more values, a tie going to the lowest, and whether the
/// largest of the rest equals it.
fn top<T: PartialOrd>(out: &[T]) -> (usize, bool) {
    let mut best = 0;
    for (i, v) in out.iter().enumerate().skip(1) {
        if v > &out[best] {
            best = i;
        }
    }
    let tie = out
        .iter()
        .enumerate()
        .any(|(i, v)| i != best && v == &out[best]);
    (best, tie)
}

/// What a classifier that may abstain did on a set of items, keeping each ask's lean. Every
/// count is exact; `right + wrong + asked + nothing` is the number of items.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct SelectiveLean {
    /// Answered, and right.
    pub right: u64,
    /// Answered, and wrong.
    pub wrong: u64,
    /// Asked.
    pub asked: u64,
    /// No answer came.
    pub nothing: u64,
    /// The asks that lean to a class.
    pub asked_with_lean: u64,
    /// The asks that lean to no class.
    pub asked_without_lean: u64,
    /// The asks that lean only on a tie.
    pub asked_on_tie: u64,
    /// The asks whose lean is right.
    pub asked_lean_right: u64,
    /// The answers and leans that are right: `right + asked_lean_right`.
    pub top_right: u64,
    /// Its divisor, the items with an answer or a lean: `right + wrong + asked_with_lean`.
    pub top_of: u64,
    /// The share answered of the items that are not nothing, exactly; `None` when every item is
    /// nothing.
    pub coverage: Option<Rational>,
    /// The share of the answers that are wrong, exactly; `None` when nothing was answered.
    pub risk: Option<Rational>,
}

/// A count of replies, item by item, that the caller holds and adds to: its result over the
/// items it kept is [`selective_lean`] over them, however they are split, merged, written and
/// read back. It keeps all, or only what matches a filter on a reply's form, the outcome of an
/// answer, or the key's class. It holds eight numbers, whatever the stream's length.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SelectiveLeanFold {
    keep: Keep,
    right: u64,
    wrong: u64,
    nothing: u64,
    lean_right: u64,
    lean_wrong: u64,
    no_lean: u64,
    on_tie: u64,
    seen: u64,
}

const COUNT: &str = "a lean count";
const LEAN_BYTES: &str = "a lean count read from bytes";

impl SelectiveLeanFold {
    /// A fold with no items, keeping all.
    pub fn new() -> Self {
        Self::default()
    }

    /// A fold with no items, keeping by `keep`. Refused with `OutsideDomain` for a policy it
    /// does not take.
    pub fn keeping(keep: Keep) -> Result<Self, Error> {
        keep.check(&count_fold(COUNT, [false, true, true, true]))?;
        Ok(Self {
            keep,
            ..Self::default()
        })
    }

    /// Adds one item: its reply and its key. Refused with `OutsideDomain` for an ask that leans
    /// on a tie with no lean, and with `Overflow` past 2⁶⁴ − 1 items.
    pub fn add(&mut self, reply: Reply, key: usize) -> Result<(), Error> {
        if !reply.valid() {
            return Err(refuse(COUNT, TIE));
        }
        one_more(&mut self.seen, COUNT)?;
        let item = Carried {
            form: Some(match reply {
                Reply::Answer(_) => Form::Answer,
                Reply::Ask { .. } => Form::Ask,
                Reply::Nothing => Form::Nothing,
            }),
            outcome: match reply {
                Reply::Answer(c) if c == key => Some(Outcome::Right),
                Reply::Answer(_) => Some(Outcome::Wrong),
                _ => None,
            },
            class: Some(key),
            ..Carried::default()
        };
        if !self.keep.admits(&item) {
            return Ok(());
        }
        *match reply {
            Reply::Answer(c) if c == key => &mut self.right,
            Reply::Answer(_) => &mut self.wrong,
            Reply::Nothing => &mut self.nothing,
            Reply::Ask { lean: None, .. } => &mut self.no_lean,
            Reply::Ask { lean: Some(c), tie } => {
                self.on_tie += u64::from(tie);
                if c == key {
                    &mut self.lean_right
                } else {
                    &mut self.lean_wrong
                }
            }
        } += 1;
        Ok(())
    }

    /// Adds every item of the lists, in order: the same as adding them one by one. Refused with
    /// `OutsideDomain`, adding nothing, when the replies and keys differ in number, or a reply
    /// leans on a tie with no lean.
    pub fn add_all(&mut self, replies: &[Reply], key: &[usize]) -> Result<(), Error> {
        if replies.len() != key.len() {
            return Err(refuse(
                COUNT,
                format!(
                    "{} for {}; each item has one of each",
                    self::replies(replies.len()),
                    amount(key.len(), "key")
                ),
            ));
        }
        if let Some(i) = replies.iter().position(|r| !r.valid()) {
            return Err(refuse(COUNT, format!("reply {i}: {TIE}")));
        }
        sum(self.seen, key.len() as u64, COUNT)?;
        for (r, k) in replies.iter().zip(key) {
            self.add(*r, *k)?;
        }
        Ok(())
    }

    /// Adds every item of `other`, a fold of the same policy. Refused with `OutsideDomain` for
    /// a fold declared otherwise, and with `Overflow` past 2⁶⁴ − 1 items.
    pub fn merge(&mut self, other: &Self) -> Result<(), Error> {
        if self.keep != other.keep {
            return Err(refuse(COUNT, DECLARED));
        }
        let seen = sum(self.seen, other.seen, COUNT)?;
        let merged = Self {
            keep: self.keep,
            right: self.right + other.right,
            wrong: self.wrong + other.wrong,
            nothing: self.nothing + other.nothing,
            lean_right: self.lean_right + other.lean_right,
            lean_wrong: self.lean_wrong + other.lean_wrong,
            no_lean: self.no_lean + other.no_lean,
            on_tie: self.on_tie + other.on_tie,
            seen,
        };
        *self = merged;
        Ok(())
    }

    /// The items added. The same as [`SelectiveLeanFold::seen`].
    pub const fn items(&self) -> u64 {
        self.seen
    }

    /// The items added.
    pub const fn seen(&self) -> u64 {
        self.seen
    }

    /// The items kept: the ones its result is over.
    pub const fn kept(&self) -> u64 {
        self.right + self.wrong + self.nothing + self.lean_right + self.lean_wrong + self.no_lean
    }

    /// The policy it was made with.
    pub const fn keep(&self) -> &Keep {
        &self.keep
    }

    /// The count of the items kept so far. Refused with `OutsideDomain` when there are none.
    pub fn result(&self) -> Result<SelectiveLean, Error> {
        if self.kept() == 0 {
            return Err(refuse(COUNT, "there are no items"));
        }
        let asked_with_lean = self.lean_right + self.lean_wrong;
        let answered = self.right + self.wrong;
        let posed = answered + asked_with_lean + self.no_lean;
        Ok(SelectiveLean {
            right: self.right,
            wrong: self.wrong,
            asked: asked_with_lean + self.no_lean,
            nothing: self.nothing,
            asked_with_lean,
            asked_without_lean: self.no_lean,
            asked_on_tie: self.on_tie,
            asked_lean_right: self.lean_right,
            top_right: self.right + self.lean_right,
            top_of: answered + asked_with_lean,
            coverage: if posed == 0 {
                None
            } else {
                Some(whole(answered).checked_div(&whole(posed))?)
            },
            risk: if answered == 0 {
                None
            } else {
                Some(whole(self.wrong).checked_div(&whole(answered))?)
            },
        })
    }

    /// The fold as ledger fields: `record selective-lean-fold`, `keep`, then `right`, `wrong`,
    /// `nothing`, `lean-right`, `lean-wrong`, `no-lean`, `on-tie` and `seen`.
    /// [`SelectiveLeanFold::read`] reads them back.
    pub fn bytes(&self) -> Vec<u8> {
        let mut out = field("record", "selective-lean-fold");
        out.extend(field("keep", &self.keep.to_string()));
        for (name, n) in self.counts() {
            count_field(&mut out, name, n);
        }
        count_field(&mut out, "seen", self.seen);
        out
    }

    fn counts(&self) -> [(&'static str, u64); 7] {
        [
            ("right", self.right),
            ("wrong", self.wrong),
            ("nothing", self.nothing),
            ("lean-right", self.lean_right),
            ("lean-wrong", self.lean_wrong),
            ("no-lean", self.no_lean),
            ("on-tie", self.on_tie),
        ]
    }

    /// The SHA-256 of [`SelectiveLeanFold::bytes`], in hex.
    pub fn digest(&self) -> String {
        hex(&sha256(&self.bytes()))
    }

    /// A fold read back from [`SelectiveLeanFold::bytes`], refused as
    /// [`SelectiveFold::read`] refuses, and for more asks on a tie than asks that lean.
    pub fn read(bytes: &[u8]) -> Result<Self, Error> {
        let mut f = Fields::of(bytes, LEAN_BYTES)?;
        f.header("selective-lean-fold")?;
        let keep = read_keep(&mut f)?;
        let mut fold = Self::keeping(keep).map_err(|e| f.unread(reason(e)))?;
        let mut n = [0u64; 7];
        for (v, (name, _)) in n.iter_mut().zip(fold.counts()) {
            *v = f.number(name)?;
        }
        let seen: u64 = f.number("seen")?;
        f.end()?;
        let [right, wrong, nothing, lean_right, lean_wrong, no_lean, on_tie] = n;
        let kept = n[..6].iter().try_fold(0u64, |t, k| t.checked_add(*k));
        let leaning = lean_right.checked_add(lean_wrong);
        if kept.is_none_or(|k| k > seen || (keep == Keep::All && k != seen))
            || leaning.is_none_or(|l| on_tie > l)
        {
            return Err(f.unread(format!(
                "its counts do not hold together: {} of {seen} seen, keeping {keep}",
                n.iter().map(u64::to_string).collect::<Vec<_>>().join(", ")
            )));
        }
        fold = Self {
            keep,
            right,
            wrong,
            nothing,
            lean_right,
            lean_wrong,
            no_lean,
            on_tie,
            seen,
        };
        f.written_back(&fold.bytes(), bytes)?;
        Ok(fold)
    }
}

/// `1 reply` or `n replies`.
fn replies(n: usize) -> String {
    if n == 1 {
        "1 reply".into()
    } else {
        format!("{n} replies")
    }
}

/// Counts `replies` against `key`, item by item: the fold over them. Refused with
/// `OutsideDomain` when there are no items, the replies and keys differ in number, or a reply
/// leans on a tie with no lean.
///
/// # Example
///
/// ```
/// use fastwsp::measure::stat::{selective_lean, Reply};
///
/// let replies = [
///     Reply::Answer(1),
///     Reply::Ask { lean: Some(1), tie: false },
///     Reply::Ask { lean: None, tie: false },
///     Reply::Nothing,
/// ];
/// let s = selective_lean(&replies, &[1, 1, 0, 0])?;
/// assert_eq!((s.right, s.wrong, s.asked, s.nothing), (1, 0, 2, 1));
/// // Of the asks, one leaned, and to the right class.
/// assert_eq!((s.asked_with_lean, s.asked_without_lean, s.asked_lean_right), (1, 1, 1));
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn selective_lean(replies: &[Reply], key: &[usize]) -> Result<SelectiveLean, Error> {
    if key.is_empty() {
        return Err(refuse(COUNT, "there are no items"));
    }
    if replies.len() != key.len() {
        return Err(refuse(
            COUNT,
            format!(
                "{} for {}; each item has one of each",
                self::replies(replies.len()),
                amount(key.len(), "key")
            ),
        ));
    }
    let mut fold = SelectiveLeanFold::new();
    for (i, (r, k)) in replies.iter().zip(key).enumerate() {
        if !r.valid() {
            return Err(refuse(COUNT, format!("reply {i}: {TIE}")));
        }
        fold.add(*r, *k)?;
    }
    fold.result()
}

/// The order a comparison of two classifiers ranks each item's outcome by, declared before it
/// is counted.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PairOrder {
    /// `right-asked-wrong`: right beats asked, and asked beats wrong, as [`selective_paired`]
    /// ranks. Nothing ranks with wrong.
    RightAskedWrong,
    /// `right-or-not`: right beats anything else.
    RightOrNot,
}

impl crate::Choice for PairOrder {
    const OPERATION: &'static str = "a pair order";
    const ALL: &'static [Self] = &[Self::RightAskedWrong, Self::RightOrNot];
    const WORDS: &'static [&'static str] = &["right-asked-wrong", "right-or-not"];

    fn read(word: &str) -> Result<Self, crate::Error> {
        word.parse()
    }
}

impl PairOrder {
    /// `right-asked-wrong` or `right-or-not`.
    pub const fn name(&self) -> &'static str {
        match self {
            Self::RightAskedWrong => "right-asked-wrong",
            Self::RightOrNot => "right-or-not",
        }
    }

    /// An item's outcome under this order, best highest. Nothing is never right.
    fn rank(self, reply: Reply, key: usize) -> u8 {
        match (self, reply) {
            (Self::RightAskedWrong, Reply::Answer(c)) | (Self::RightOrNot, Reply::Answer(c))
                if c == key =>
            {
                2
            }
            (Self::RightAskedWrong, Reply::Ask { .. }) => 1,
            _ => 0,
        }
    }
}

impl std::str::FromStr for PairOrder {
    type Err = Error;

    /// The order named `right-asked-wrong` or `right-or-not`. Anything else is refused with
    /// `OutsideDomain`.
    fn from_str(name: &str) -> Result<Self, Error> {
        match name {
            "right-asked-wrong" => Ok(Self::RightAskedWrong),
            "right-or-not" => Ok(Self::RightOrNot),
            _ => Err(refuse(
                "a pair order",
                format!(
                    "{name:?} is no pair order; the orders are right-asked-wrong and right-or-not"
                ),
            )),
        }
    }
}

/// Two classifiers that may abstain, compared item by item under a declared order. The wins,
/// losses and items are ready for [`se_paired`]; beside them, the wins, losses and items in
/// which either side gave nothing, so a count that leaves those items out is a subtraction.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct SelectiveLeanPaired {
    /// The items `a` wins.
    pub wins: u64,
    /// The items `a` loses.
    pub losses: u64,
    /// The items.
    pub items: u64,
    /// The wins against nothing.
    pub wins_with_nothing: u64,
    /// The losses of nothing.
    pub losses_with_nothing: u64,
    /// The items in which either side gave nothing.
    pub items_with_nothing: u64,
}

/// Compares `a` against `b` on the same items under `order`: `a` wins an item when its outcome
/// ranks above `b`'s, and loses it when below. Nothing is never right, so it never wins. Refused
/// with `OutsideDomain` when there are no items, the replies and keys differ in number, or a
/// reply leans on a tie with no lean.
pub fn selective_lean_paired(
    a: &[Reply],
    b: &[Reply],
    key: &[usize],
    order: PairOrder,
) -> Result<SelectiveLeanPaired, Error> {
    const OP: &str = "a lean comparison";
    if key.is_empty() {
        return Err(refuse(OP, "there are no items"));
    }
    if a.len() != key.len() || b.len() != key.len() {
        return Err(refuse(
            OP,
            format!(
                "{} and {} for {}; each item has one of each",
                replies(a.len()),
                replies(b.len()),
                amount(key.len(), "key")
            ),
        ));
    }
    for (side, v) in [("a", a), ("b", b)] {
        if let Some(i) = v.iter().position(|r| !r.valid()) {
            return Err(refuse(OP, format!("reply {i} of {side}: {TIE}")));
        }
    }
    let mut p = SelectiveLeanPaired {
        wins: 0,
        losses: 0,
        items: 0,
        wins_with_nothing: 0,
        losses_with_nothing: 0,
        items_with_nothing: 0,
    };
    for ((x, y), k) in a.iter().zip(b).zip(key) {
        let nothing = *x == Reply::Nothing || *y == Reply::Nothing;
        p.items += 1;
        p.items_with_nothing += u64::from(nothing);
        match order.rank(*x, *k).cmp(&order.rank(*y, *k)) {
            std::cmp::Ordering::Greater => {
                p.wins += 1;
                p.wins_with_nothing += u64::from(nothing);
            }
            std::cmp::Ordering::Less => {
                p.losses += 1;
                p.losses_with_nothing += u64::from(nothing);
            }
            std::cmp::Ordering::Equal => {}
        }
    }
    Ok(p)
}

// ---- Success rules fixed before a run (NB §14.3) -------------------------------------------

/// A rule's value: its name, and its default as a fraction, if it has one.
type Value = (&'static str, Option<(i128, i128)>);

/// The values each problem's rule takes, in order, with their defaults.
fn rule_values(problem: &str) -> Option<&'static [Value]> {
    Some(match problem {
        "P1" => &[("size-limit", None)],
        "P2" => &[
            ("repeats", Some((3, 1))),
            ("budget", None),
            ("floor", Some((1, 2))),
            ("over-placebo", Some((1, 4))),
            ("over-search", Some((2, 1))),
        ],
        "P3" => &[],
        "P4" => &[("size-factor", None), ("rule-size", None)],
        "P5" | "P6" => &[("repeats", Some((3, 1)))],
        _ => return None,
    })
}

/// A success rule (NB §14.3): a problem's conditions, fixed and recorded before any run.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::measure::stat::SuccessRule;
///
/// let rule = SuccessRule::new("P2", &[("budget", Rational::integer(20))])?;
/// let text = "rule P2\nrepeats 3\nbudget 20\nfloor 1/2\nover-placebo 1/4\nover-search 2\n";
/// assert_eq!(rule.text(), text);
/// assert_eq!(SuccessRule::read(text), Some(rule));
/// // P2 has no default budget: it must be given.
/// assert!(SuccessRule::new("P2", &[]).is_err());
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct SuccessRule {
    problem: &'static str,
    values: Vec<(&'static str, Rational)>,
}

impl SuccessRule {
    /// The rule for problem `P1` to `P6` with `given` values; the others take their defaults.
    /// - P1: `size-limit`.
    /// - P2: `repeats` 3, `budget`, `floor` 1/2, `over-placebo` 1/4, `over-search` 2.
    /// - P3: no values.
    /// - P4: `size-factor`, `rule-size`.
    /// - P5: `repeats` 3.
    /// - P6: `repeats` 3.
    ///
    /// Refused: another problem, an unknown or a missing value, `floor` or `over-placebo` outside
    /// `[0, 1]`, `repeats`, `budget`, `size-limit` or `rule-size` not a whole number of at least 1,
    /// `size-factor` below 1, `over-search` below 0, and fewer than 2 repeats for P2, whose
    /// comparison with random search needs a spread.
    pub fn new(problem: &str, given: &[(&str, Rational)]) -> Result<Self, Error> {
        const OP: &str = "a success rule";
        let names = rule_values(problem)
            .ok_or_else(|| refuse(OP, format!("{problem:?} is not P1 to P6")))?;
        if let Some((n, _)) = given
            .iter()
            .find(|(n, _)| !names.iter().any(|(m, _)| m == n))
        {
            return Err(refuse(OP, format!("{problem} has no value {n:?}")));
        }
        let mut values = Vec::with_capacity(names.len());
        for (name, default) in names {
            let v = match (given.iter().rev().find(|(n, _)| n == name), default) {
                (Some((_, v)), _) => *v,
                (None, Some((n, d))) => Rational::new(*n, *d)?,
                (None, None) => {
                    return Err(refuse(OP, format!("{problem} needs a value for {name}")))
                }
            };
            let bad = match *name {
                "floor" | "over-placebo" => v < Rational::ZERO || v > Rational::ONE,
                "repeats" | "budget" | "size-limit" | "rule-size" => {
                    !v.is_integer() || v < Rational::ONE
                }
                "size-factor" => v < Rational::ONE,
                _ => v < Rational::ZERO,
            };
            if bad || (problem == "P2" && *name == "repeats" && v < Rational::integer(2)) {
                return Err(refuse(OP, format!("{name} {v} is out of range")));
            }
            values.push((*name, v));
        }
        let problem = ["P1", "P2", "P3", "P4", "P5", "P6"]
            .into_iter()
            .find(|p| *p == problem)
            .unwrap_or("P1");
        Ok(Self { problem, values })
    }

    /// The problem, `P1` to `P6`.
    pub fn problem(&self) -> &'static str {
        self.problem
    }

    /// The values, in the rule's order.
    pub fn values(&self) -> &[(&'static str, Rational)] {
        &self.values
    }

    fn get(&self, name: &str) -> Rational {
        self.values
            .iter()
            .find(|(n, _)| *n == name)
            .map_or(Rational::ZERO, |(_, v)| *v)
    }

    /// The rule as text: `rule <P>`, then one `<name> <value>` line for each value, in order, each
    /// line ending in a newline.
    pub fn text(&self) -> String {
        let mut t = format!("rule {}\n", self.problem);
        for (n, v) in &self.values {
            t.push_str(&format!("{n} {v}\n"));
        }
        t
    }

    /// The rule its [`SuccessRule::text`] writes, read back; `None` when the text is not one.
    pub fn read(text: &str) -> Option<Self> {
        let body = text.strip_suffix('\n')?;
        let mut lines = body.split('\n');
        let problem = lines.next()?.strip_prefix("rule ")?;
        let mut given = Vec::new();
        for line in lines {
            let (name, value) = line.split_once(' ')?;
            given.push((name, value.parse::<Rational>().ok()?));
        }
        let rule = Self::new(problem, &given).ok()?;
        (rule.text() == text).then_some(rule)
    }

    /// The SHA-256 of [`SuccessRule::text`], in hex: what is recorded before the run.
    pub fn digest(&self) -> String {
        crate::measure::ledger::hex(&crate::measure::ledger::sha256(self.text().as_bytes()))
    }
}

/// One run's bits: for each item of the shared report part, whether it is right.
pub type Bits = Vec<bool>;

/// What a run gives a rule to judge.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Evidence {
    /// P1: the agreement on the whole table and the weights used.
    Write {
        /// The share of the whole table that is right.
        agreement: Rational,
        /// The weights used.
        params: u128,
    },
    /// P2: per-item correctness on the shared report part of `m` items.
    Repair {
        /// The items of the report part.
        m: usize,
        /// The items the faulty network gets right.
        start: usize,
        /// The items the reference gets right.
        ceiling: usize,
        /// Each repeat of the arm: its bits and the calls it spent.
        arm: Vec<(Bits, u32)>,
        /// Random search beside each repeat, in the same order: its bits and its calls.
        search: Vec<(Bits, u32)>,
        /// The placebo runs' bits.
        placebo: Vec<Bits>,
    },
    /// P3: the outputs at every point of the table, before and after growth: "the same
    /// function" is equal outputs, as `law::table::same_function` decides it.
    Grow {
        /// Before.
        before: Vec<Vec<Rational>>,
        /// After.
        after: Vec<Vec<Rational>>,
    },
    /// P4: the reading's agreement on the whole table, its size, and whether the symmetric copy
    /// reads the same.
    Read {
        /// Agreement with the network.
        agreement: Rational,
        /// The size of the reading.
        size: u128,
        /// Whether the symmetric copy gives the same reading.
        same: bool,
    },
    /// P5: for each repeat, whether the final network differs from the start.
    Healthy {
        /// One flag for each repeat.
        changed: Vec<bool>,
    },
    /// P6: for each repeat, whether a right candidate was among the `k`, whether the one kept was
    /// right, and the random pick's chance, the right candidates over `k`.
    Choose {
        /// One `(any right, kept right, chance)` for each repeat.
        repeats: Vec<(bool, bool, Rational)>,
    },
}

/// A rule's verdict.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Verdict {
    /// `success`, `partial` or `failed`.
    pub tag: &'static str,
    /// The conditions not met, each with its reason; none on success.
    pub unmet: Vec<(&'static str, String)>,
    /// For P2: the mean arm recovery, the mean placebo recovery, the mean paired difference to
    /// random search, and the variance of that mean. For P6: the repeats kept right, the
    /// repeats, and the sum of the random pick's chances.
    pub figures: Option<Vec<Rational>>,
}

/// The mean of `d` and the variance of that mean, `Σ (d_r − d̄)² / (n (n − 1))`. Refused for
/// fewer than 2 values, which have no spread.
fn mean_and_variance(d: &[Rational]) -> Result<(Rational, Rational), Error> {
    if d.len() < 2 {
        return Err(refuse(
            "a run-level comparison",
            "one repeat has no standard error",
        ));
    }
    let m = mean(d)?;
    let mut ss = Rational::ZERO;
    for v in d {
        let e = v.checked_sub(&m)?;
        ss = ss.checked_add(&e.checked_mul(&e)?)?;
    }
    let n = whole(d.len() as u64);
    Ok((
        m,
        ss.checked_div(&n.checked_mul(&n.checked_sub(&Rational::ONE)?)?)?,
    ))
}

/// Whether the paired differences `d`, one for each repeat, are above 0 by `k` standard errors of
/// their mean: `d̄ > 0` and `d̄² > k² V`, with V the variance of the mean. No square root is
/// taken, and equality is not above. The repeat is the unit: the items of one run succeed or fail
/// together, so pooling them would understate the variance. Refused for fewer than 2 values or a
/// negative `k`.
pub fn above(d: &[Rational], k: &Rational) -> Result<bool, Error> {
    if *k < Rational::ZERO {
        return Err(refuse(
            "a run-level comparison",
            format!("k {k} is negative"),
        ));
    }
    let (m, v) = mean_and_variance(d)?;
    Ok(m > Rational::ZERO && m.checked_mul(&m)? > k.checked_mul(k)?.checked_mul(&v)?)
}

/// Every tag a verdict carries.
pub const TAGS: [&str; 3] = ["success", "partial", "failed"];

/// Every condition a verdict can name as unmet.
pub const CONDITIONS: [&str; 9] = [
    "agreement",
    "size-limit",
    "unchanged",
    "size",
    "copy",
    "floor",
    "over-placebo",
    "over-search",
    "over-random",
];

fn verdict(unmet: Vec<(&'static str, String)>, figures: Option<Vec<Rational>>) -> Verdict {
    let tag = if unmet.is_empty() {
        "success"
    } else {
        "failed"
    };
    Verdict {
        tag,
        unmet,
        figures,
    }
}

/// Applies `rule` to `evidence`, once the rule's digest is checked against the one `recorded`
/// before the run. P1 succeeds with agreement 1 within the size limit; P3 when no decision
/// changed; P4 with agreement 1, a size within `size-factor × rule-size` and the same reading of
/// the symmetric copy; P5 when no repeat changed the network, with at least the rule's repeats.
/// P6 succeeds when the one kept is right in every repeat; otherwise it is `partial` when the
/// repeats kept right are above `E`, the sum of the random pick's chances (equality is not
/// above), and `failed` on `over-random`.
/// P2 succeeds when every repeat recovers fully; otherwise it is `partial` when the mean recovery
/// meets `floor`, exceeds the placebo's by `over-placebo`, and is [`above`] random search by
/// `over-search` standard errors, run by run, and `failed` with the unmet conditions named.
/// Refused: a digest that differs, evidence for another problem, and P2 evidence with no room
/// (the reference no better than the start), fewer repeats than the rule's, a search run for
/// each repeat missing, a run not of `m` items, a search run not spending the budget, an arm run
/// over it, or no placebo; P6 evidence with fewer repeats than the rule's, a repeat with no right
/// candidate, whatever chance it states, or a chance outside `(0, 1]`.
pub fn judge(rule: &SuccessRule, evidence: &Evidence, recorded: &str) -> Result<Verdict, Error> {
    const OP: &str = "a judgement";
    if rule.digest() != recorded {
        return Err(refuse(
            OP,
            "the rule is not the one recorded before the run",
        ));
    }
    let one = Rational::ONE;
    match (rule.problem, evidence) {
        ("P1", Evidence::Write { agreement, params }) => {
            let mut unmet = Vec::new();
            if *agreement != one {
                unmet.push(("agreement", format!("agreement {agreement}, not 1")));
            }
            let limit = rule.get("size-limit");
            if Rational::integer(i128::try_from(*params).unwrap_or(i128::MAX)) > limit {
                unmet.push((
                    "size-limit",
                    format!("{} over the limit {limit}", amount(*params, "weight")),
                ));
            }
            Ok(verdict(unmet, None))
        }
        ("P3", Evidence::Grow { before, after }) => {
            if before.len() != after.len() {
                return Err(refuse(
                    OP,
                    "the outputs before and after cover different points",
                ));
            }
            let changed = before.iter().zip(after).filter(|(a, b)| a != b).count();
            let unmet = if changed == 0 {
                vec![]
            } else {
                vec![(
                    "unchanged",
                    format!("{changed} of {} changed", amount(before.len(), "point")),
                )]
            };
            Ok(verdict(unmet, None))
        }
        (
            "P4",
            Evidence::Read {
                agreement,
                size,
                same,
            },
        ) => {
            let mut unmet = Vec::new();
            if *agreement != one {
                unmet.push(("agreement", format!("agreement {agreement}, not 1")));
            }
            let most = rule
                .get("size-factor")
                .checked_mul(&rule.get("rule-size"))?;
            if Rational::integer(i128::try_from(*size).unwrap_or(i128::MAX)) > most {
                unmet.push(("size", format!("size {size} over {most}")));
            }
            if !same {
                unmet.push(("copy", "the symmetric copy reads differently".to_string()));
            }
            Ok(verdict(unmet, None))
        }
        ("P5", Evidence::Healthy { changed }) => {
            if whole(changed.len() as u64) < rule.get("repeats") {
                return Err(refuse(
                    OP,
                    format!(
                        "{}, fewer than the rule's repeats {}",
                        amount(changed.len(), "repeat"),
                        rule.get("repeats")
                    ),
                ));
            }
            let moved = changed.iter().filter(|c| **c).count();
            let unmet = if moved == 0 {
                vec![]
            } else {
                vec![(
                    "unchanged",
                    format!(
                        "{moved} of {} changed the network",
                        amount(changed.len(), "repeat")
                    ),
                )]
            };
            Ok(verdict(unmet, None))
        }
        (
            "P2",
            Evidence::Repair {
                m,
                start,
                ceiling,
                arm,
                search,
                placebo,
            },
        ) => {
            if ceiling <= start || ceiling > m {
                return Err(refuse(OP, "the reference is no better than the start: there is no room to repair, judge it as P5"));
            }
            if whole(arm.len() as u64) < rule.get("repeats") {
                return Err(refuse(
                    OP,
                    format!(
                        "{}, fewer than the rule's repeats {}",
                        amount(arm.len(), "repeat"),
                        rule.get("repeats")
                    ),
                ));
            }
            if search.len() != arm.len() {
                return Err(refuse(
                    OP,
                    format!(
                        "{} for {}",
                        amount(search.len(), "search run"),
                        amount(arm.len(), "repeat")
                    ),
                ));
            }
            if placebo.is_empty() {
                return Err(refuse(OP, "there is no placebo"));
            }
            let budget = rule.get("budget");
            let runs = arm
                .iter()
                .map(|(b, _)| b)
                .chain(search.iter().map(|(b, _)| b))
                .chain(placebo);
            if runs.into_iter().any(|b| b.len() != *m) {
                return Err(refuse(
                    OP,
                    format!("a run is not of {}", amount(*m, "item")),
                ));
            }
            if let Some((_, c)) = search
                .iter()
                .find(|(_, c)| Rational::integer(i128::from(*c)) != budget)
            {
                return Err(refuse(
                    OP,
                    format!(
                        "a search run spent {}, not the budget {budget}",
                        amount(*c, "call")
                    ),
                ));
            }
            if let Some((_, c)) = arm
                .iter()
                .find(|(_, c)| Rational::integer(i128::from(*c)) > budget)
            {
                return Err(refuse(
                    OP,
                    format!(
                        "an arm run spent {}, over the budget {budget}",
                        amount(*c, "call")
                    ),
                ));
            }
            let room = whole((ceiling - start) as u64);
            let recovery = |b: &Bits| -> Result<Rational, Error> {
                let right = b.iter().filter(|v| **v).count() as i128;
                Rational::integer(right - *start as i128).checked_div(&room)
            };
            let arms: Vec<Rational> = arm
                .iter()
                .map(|(b, _)| recovery(b))
                .collect::<Result<_, _>>()?;
            let searches: Vec<Rational> = search
                .iter()
                .map(|(b, _)| recovery(b))
                .collect::<Result<_, _>>()?;
            let placebos: Vec<Rational> = placebo.iter().map(recovery).collect::<Result<_, _>>()?;
            let d: Vec<Rational> = arms
                .iter()
                .zip(&searches)
                .map(|(a, s)| a.checked_sub(s))
                .collect::<Result<_, _>>()?;
            let (mean_arm, mean_placebo) = (mean(&arms)?, mean(&placebos)?);
            let (mean_d, v) = mean_and_variance(&d)?;
            let figures = Some(vec![mean_arm, mean_placebo, mean_d, v]);
            if arms.iter().all(|r| *r == one) {
                return Ok(Verdict {
                    tag: "success",
                    unmet: vec![],
                    figures,
                });
            }
            let mut unmet = Vec::new();
            let floor = rule.get("floor");
            if mean_arm < floor {
                unmet.push(("floor", format!("mean recovery {mean_arm} under {floor}")));
            }
            let margin = rule.get("over-placebo");
            if mean_arm < mean_placebo.checked_add(&margin)? {
                unmet.push((
                    "over-placebo",
                    format!(
                        "mean recovery {mean_arm} not {margin} above the placebo's {mean_placebo}"
                    ),
                ));
            }
            let k = rule.get("over-search");
            if !above(&d, &k)? {
                unmet.push((
                    "over-search",
                    format!("mean paired difference {mean_d}, variance of the mean {v}, not above by {k} standard errors"),
                ));
            }
            let tag = if unmet.is_empty() {
                "partial"
            } else {
                "failed"
            };
            Ok(Verdict {
                tag,
                unmet,
                figures,
            })
        }
        ("P6", Evidence::Choose { repeats }) => {
            let n = repeats.len();
            if whole(n as u64) < rule.get("repeats") {
                return Err(refuse(
                    OP,
                    format!(
                        "{}, fewer than the rule's repeats {}",
                        amount(n, "repeat"),
                        rule.get("repeats")
                    ),
                ));
            }
            let mut e = Rational::ZERO;
            for (i, (any, _, chance)) in repeats.iter().enumerate() {
                if !any {
                    return Err(refuse(
                        OP,
                        format!("repeat {i} has no right candidate: P6 judges a choice among candidates of which one is right"),
                    ));
                }
                if *chance <= Rational::ZERO || *chance > Rational::ONE {
                    return Err(refuse(
                        OP,
                        format!("repeat {i}: the chance {chance} is outside (0, 1]"),
                    ));
                }
                e = e.checked_add(chance)?;
            }
            let kept = repeats.iter().filter(|(_, k, _)| *k).count();
            let figures = Some(vec![whole(kept as u64), whole(n as u64), e]);
            let (tag, unmet) = if kept == n {
                ("success", vec![])
            } else if whole(kept as u64) > e {
                ("partial", vec![])
            } else {
                (
                    "failed",
                    vec![(
                        "over-random",
                        format!(
                            "kept right in {kept} of {}, not above the random pick's {e}",
                            amount(n, "repeat")
                        ),
                    )],
                )
            };
            Ok(Verdict {
                tag,
                unmet,
                figures,
            })
        }
        (p, _) => Err(refuse(OP, format!("the evidence is not for {p}"))),
    }
}

// ---------------------------------------------------------------------------------------------
// The two-way analysis of variance (STAT-TWO-WAY-ANOVA), after Fisher (1925, §42).

const TWO_WAY: &str = "the two-way analysis of variance";

/// Fisher's analysis of variance into more than two portions (1925, §42), of a table with one
/// value a cell: its total sum of squares about the grand mean, split into the part between the
/// rows' means, the part between the columns' means, and the remainder, each with its degrees of
/// freedom and its mean square, and the ratio of each mean square to the remainder's.
///
/// With `r` rows, `c` columns, row sums `R_i`, column sums `C_j`, grand sum `G` and `N = rc`:
/// `SS_rows = Σ R_i²/c − G²/N` on `r − 1` degrees of freedom, `SS_columns = Σ C_j²/r − G²/N` on
/// `c − 1`, `SS_total = Σ y² − G²/N` on `N − 1`, and the remainder `SS_total − SS_rows −
/// SS_columns` on `(r − 1)(c − 1)`. Each mean square is its sum of squares over its degrees of
/// freedom. Every number is exact, and the values may be any exact numbers, negative or
/// fractional, where Fisher's are counts. Fisher judges each mean square against the
/// remainder's by `z`, half the natural logarithm of their ratio, read against his table; here
/// the ratio itself is given, exactly, and no logarithm, `z` or significance level.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct TwoWay {
    /// The number of rows, `r`.
    pub rows: u64,
    /// The number of columns, `c`.
    pub columns: u64,
    /// The sum of squares between the rows' means.
    pub ss_rows: Rational,
    /// The sum of squares between the columns' means.
    pub ss_columns: Rational,
    /// What remains: the total less the two.
    pub ss_remainder: Rational,
    /// The sum of squares about the grand mean.
    pub ss_total: Rational,
    /// `r − 1`.
    pub df_rows: u64,
    /// `c − 1`.
    pub df_columns: u64,
    /// `(r − 1)(c − 1)`.
    pub df_remainder: u64,
    /// `rc − 1`.
    pub df_total: u64,
    /// `ss_rows / df_rows`.
    pub ms_rows: Rational,
    /// `ss_columns / df_columns`.
    pub ms_columns: Rational,
    /// `ss_remainder / df_remainder`.
    pub ms_remainder: Rational,
    /// `ms_rows / ms_remainder`, or `None` where the remainder is 0.
    pub f_rows: Option<Rational>,
    /// `ms_columns / ms_remainder`, or `None` where the remainder is 0.
    pub f_columns: Option<Rational>,
}

/// The table of a two-way analysis, folded a row at a time: it keeps each column's sum, the sum
/// of the squares of the rows' sums, and the sum of the squares of the values, so its memory is
/// in its columns, never in its rows. One value a cell is its shape: a row of another length is
/// refused. Rows added and merged in any order and grouping give the same fold, wherever no
/// step overflows; whether one does may depend on the order, as `i128` bounds every step.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TwoWayFold {
    sums: Vec<Rational>,
    rows: u64,
    row_squares: Rational,
    squares: Rational,
}

impl TwoWayFold {
    /// The empty table of `columns` columns. Refused for no columns, and `Overflow` for more
    /// than memory can hold.
    pub fn new(columns: usize) -> Result<Self, Error> {
        if columns == 0 {
            return Err(refuse(TWO_WAY, "a table of no columns"));
        }
        let mut sums = Vec::new();
        sums.try_reserve_exact(columns)
            .map_err(|_| Error::Overflow { operation: TWO_WAY })?;
        sums.resize(columns, Rational::ZERO);
        Ok(Self {
            sums,
            rows: 0,
            row_squares: Rational::ZERO,
            squares: Rational::ZERO,
        })
    }

    /// Adds one row, a value for each column. Refused for a row of another length, and
    /// `Overflow` where a sum, a square or a step of the exact arithmetic leaves `i128`; a
    /// refused row leaves the fold unchanged.
    pub fn add_row(&mut self, row: &[Rational]) -> Result<(), Error> {
        if row.len() != self.sums.len() {
            return Err(refuse(
                TWO_WAY,
                format!(
                    "the table has {}, and the row {}",
                    amount(self.sums.len(), "column"),
                    amount(row.len(), "value")
                ),
            ));
        }
        let mut sums = self.sums.clone();
        let (mut total, mut squares) = (Rational::ZERO, self.squares);
        for (s, y) in sums.iter_mut().zip(row) {
            *s = s.checked_add(y)?;
            total = total.checked_add(y)?;
            squares = squares.checked_add(&y.checked_mul(y)?)?;
        }
        let row_squares = self.row_squares.checked_add(&total.checked_mul(&total)?)?;
        let rows = self
            .rows
            .checked_add(1)
            .ok_or(Error::Overflow { operation: TWO_WAY })?;
        *self = Self {
            sums,
            rows,
            row_squares,
            squares,
        };
        Ok(())
    }

    /// Adds every row of `other`, a table of the same columns. Refused otherwise; `Overflow`
    /// where a sum leaves its type, or a step of the exact arithmetic leaves `i128`; a refused
    /// merge leaves the fold unchanged.
    pub fn merge(&mut self, other: &TwoWayFold) -> Result<(), Error> {
        if other.sums.len() != self.sums.len() {
            return Err(refuse(
                TWO_WAY,
                format!(
                    "a table of {} merged into one of {}",
                    amount(other.sums.len(), "column"),
                    amount(self.sums.len(), "column")
                ),
            ));
        }
        let sums = self
            .sums
            .iter()
            .zip(&other.sums)
            .map(|(a, b)| a.checked_add(b))
            .collect::<Result<Vec<_>, _>>()?;
        let merged = Self {
            sums,
            rows: self
                .rows
                .checked_add(other.rows)
                .ok_or(Error::Overflow { operation: TWO_WAY })?,
            row_squares: self.row_squares.checked_add(&other.row_squares)?,
            squares: self.squares.checked_add(&other.squares)?,
        };
        *self = merged;
        Ok(())
    }

    /// The rows added.
    pub fn rows(&self) -> u64 {
        self.rows
    }

    /// The columns.
    pub fn columns(&self) -> usize {
        self.sums.len()
    }

    /// Each column's sum.
    pub fn column_sums(&self) -> &[Rational] {
        &self.sums
    }

    /// The analysis. Refused for fewer than two rows or two columns, where the remainder has no
    /// degrees of freedom; `Overflow` where a sum, a square, a quotient or any step of the exact
    /// arithmetic leaves `i128`.
    pub fn result(&self) -> Result<TwoWay, Error> {
        let (r, c) = (self.rows, self.sums.len() as u64);
        if r < 2 || c < 2 {
            return Err(refuse(
                TWO_WAY,
                format!(
                    "{} and {}: the remainder needs two of each",
                    amount(r as usize, "row"),
                    amount(c as usize, "column")
                ),
            ));
        }
        let over = || Error::Overflow { operation: TWO_WAY };
        let whole = |n: u64| -> Result<Rational, Error> { Ok(Rational::integer(i128::from(n))) };
        let n = r.checked_mul(c).ok_or_else(over)?;
        let mut grand = Rational::ZERO;
        let mut column_squares = Rational::ZERO;
        for s in &self.sums {
            grand = grand.checked_add(s)?;
            column_squares = column_squares.checked_add(&s.checked_mul(s)?)?;
        }
        let correction = grand.checked_mul(&grand)?.checked_div(&whole(n)?)?;
        let ss_total = self.squares.checked_sub(&correction)?;
        let ss_rows = self
            .row_squares
            .checked_div(&whole(c)?)?
            .checked_sub(&correction)?;
        let ss_columns = column_squares
            .checked_div(&whole(r)?)?
            .checked_sub(&correction)?;
        let ss_remainder = ss_total.checked_sub(&ss_rows)?.checked_sub(&ss_columns)?;
        let (df_rows, df_columns) = (r - 1, c - 1);
        let df_remainder = df_rows.checked_mul(df_columns).ok_or_else(over)?;
        let ms_rows = ss_rows.checked_div(&whole(df_rows)?)?;
        let ms_columns = ss_columns.checked_div(&whole(df_columns)?)?;
        let ms_remainder = ss_remainder.checked_div(&whole(df_remainder)?)?;
        let ratio = |ms: &Rational| -> Result<Option<Rational>, Error> {
            if ms_remainder == Rational::ZERO {
                Ok(None)
            } else {
                ms.checked_div(&ms_remainder).map(Some)
            }
        };
        Ok(TwoWay {
            rows: r,
            columns: c,
            f_rows: ratio(&ms_rows)?,
            f_columns: ratio(&ms_columns)?,
            ss_rows,
            ss_columns,
            ss_remainder,
            ss_total,
            df_rows,
            df_columns,
            df_remainder,
            df_total: n - 1,
            ms_rows,
            ms_columns,
            ms_remainder,
        })
    }
}

/// The two-way analysis of a whole table, its rows in order: `TwoWayFold` over them. Refused for
/// no rows, no columns, rows of different lengths, and fewer than two rows or two columns;
/// `Overflow` as the fold's.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::measure::stat::two_way;
///
/// let r = Rational::integer;
/// // Each row adds 3 and each column 1: an additive table leaves no remainder.
/// let t = two_way(&[vec![r(1), r(2), r(3)], vec![r(4), r(5), r(6)]])?;
/// assert_eq!((t.ss_rows, t.ss_columns, t.ss_remainder), (Rational::new(27, 2)?, r(4), r(0)));
/// assert_eq!(t.ss_total, Rational::new(35, 2)?);
/// assert_eq!((t.df_rows, t.df_columns, t.df_remainder), (1, 2, 2));
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn two_way(table: &[Vec<Rational>]) -> Result<TwoWay, Error> {
    let Some(first) = table.first() else {
        return Err(refuse(TWO_WAY, "a table of no rows"));
    };
    let mut fold = TwoWayFold::new(first.len())?;
    for row in table {
        fold.add_row(row)?;
    }
    fold.result()
}

// ---------------------------------------------------------------------------------------------
// The permutation test (STAT-PERMUTATION-TEST), after Phipson & Smyth (2010).

const PERMUTATION: &str = "the permutation test";

/// The arrangements of a permutation test within blocks, and its p-value, without calling
/// anything: the crate deals the arrangements, the caller computes the statistic of each and
/// hands the values back, and the crate judges them.
///
/// The units are numbered `0..n`, block by block: block `b` holds the next `blocks[b]` of them,
/// and an arrangement moves units only within their blocks. An arrangement is a list `π` of the
/// `n` units, `π[i]` the unit put in place `i`. There are `N = Π blocks[b]!` arrangements, the
/// identity among them.
///
/// - Where `N − 1 ≤ draws`, the test is **exhaustive**: the arrangements are the `N − 1` that
///   are not the identity, the first block's slowest, each block's in lexicographic order.
/// - Otherwise it is **drawn**: `draws` arrangements, each independent of the others and of the
///   data, with replacement, so the identity may be among them. Arrangement `k` is dealt by
///   Fisher–Yates from the top within each block, in order, on the stream `name` of the seed
///   `seed.draw(name, k)`, so any one is dealt without the others.
///
/// [`Permutations::p_value`] counts the `b` statistics at least as large as the observed one, a
/// tie counted as extreme, and gives `(b + 1)/(m + 1)` for `m` arrangements: Phipson and Smyth's
/// (2010) p-value. The observed statistic is the caller's statistic of the data as they are, the
/// identity's; the `+ 1` counts it. Exhaustive, it is the exact permutation p-value (their §5,
/// counting arrangements rather than distinct values). Drawn, it is valid and a little above the
/// exact value, as their §6 shows, and never 0. For the lower tail the caller hands back `−t`, for
/// both tails `|t|`. Where every block holds one unit, the identity is the only arrangement: there
/// is nothing to judge, the test is exhaustive and `p = 1`.
///
/// Phipson and Smyth permute the labels of the whole sample; here the arrangements are those
/// within the blocks, which form a group with the identity in it, so under the null hypothesis
/// that the units of a block are exchangeable each arrangement is as likely as the data's own,
/// and their argument holds as it stands. Their §5 also draws `m < m_t` distinct permutations
/// without replacement; this test does not: it enumerates every one, or draws with replacement.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::ground::seed::Seed;
/// use fastwsp::measure::stat::Permutations;
///
/// let r = Rational::integer;
/// // Two blocks of two units: 2!·2! = 4 arrangements, the identity and 3 others, all dealt.
/// let perms = Permutations::new(&[2, 2], 100, Seed(1), "example")?;
/// assert!(perms.exhaustive());
/// assert_eq!(perms.count(), 3);
/// assert_eq!(perms.arrangement(0)?, [0, 1, 3, 2]);
/// // The caller's statistic at each arrangement, against the observed 5: one reaches it.
/// let p = perms.p_value(&r(5), &[r(1), r(5), r(2)])?;
/// assert_eq!((p.extreme, p.arrangements), (1, 3));
/// assert_eq!(p.p, Rational::new(1, 2)?); // (1 + 1)/(3 + 1)
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Permutations {
    blocks: Vec<usize>,
    total: Option<u128>,
    count: usize,
    exhaustive: bool,
    seed: Seed,
    name: String,
}

/// A permutation test's judgement: `extreme`, the arrangements whose statistic is at least the
/// observed one; `arrangements`, their number `m`; `p = (extreme + 1)/(m + 1)`; and `exact`,
/// whether the arrangements were every one but the identity.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct PValue {
    /// `b`: the statistics at least as large as the observed one.
    pub extreme: usize,
    /// `m`: the arrangements judged.
    pub arrangements: usize,
    /// `(b + 1)/(m + 1)`.
    pub p: Rational,
    /// True where the arrangements were every one but the identity.
    pub exact: bool,
}

impl Permutations {
    /// The arrangements of `blocks` (each block's number of units), exhaustive where they number
    /// at most `draws` besides the identity, else `draws` drawn from `seed` on the stream
    /// `name`. Refused for no blocks, a block of no units, and no draws; `Overflow` where the
    /// units number past `usize`.
    pub fn new(blocks: &[usize], draws: usize, seed: Seed, name: &str) -> Result<Self, Error> {
        if blocks.is_empty() {
            return Err(refuse(PERMUTATION, "no blocks"));
        }
        if let Some(b) = blocks.iter().position(|n| *n == 0) {
            return Err(refuse(PERMUTATION, format!("block {b} holds no units")));
        }
        if draws == 0 {
            return Err(refuse(PERMUTATION, "no draws"));
        }
        blocks
            .iter()
            .try_fold(0usize, |a, n| a.checked_add(*n))
            .ok_or(Error::Overflow {
                operation: PERMUTATION,
            })?;
        // Π n_b!, stopping at the first factor past u128 (35! is, so at most 34 steps a block).
        let mut total = Some(1u128);
        'blocks: for &n in blocks {
            for k in 2..=n {
                total = total.and_then(|t| t.checked_mul(k as u128));
                if total.is_none() {
                    break 'blocks;
                }
            }
        }
        let others = total.map(|t| t - 1);
        let exhaustive = others.is_some_and(|o| o <= draws as u128);
        let count = match (exhaustive, others) {
            (true, Some(o)) => o as usize,
            _ => draws,
        };
        Ok(Self {
            blocks: blocks.to_vec(),
            total,
            count,
            exhaustive,
            seed,
            name: name.to_string(),
        })
    }

    /// The arrangements to judge, `m`.
    pub fn count(&self) -> usize {
        self.count
    }

    /// True where the arrangements are every one but the identity.
    pub fn exhaustive(&self) -> bool {
        self.exhaustive
    }

    /// Every arrangement within the blocks, the identity included, `Π blocks[b]!`, or `None`
    /// past `u128`.
    pub fn total(&self) -> Option<u128> {
        self.total
    }

    /// The units, `n`.
    pub fn units(&self) -> usize {
        self.blocks.iter().sum()
    }

    /// Arrangement `k`, for `k` below `count()`. Refused otherwise, and `Overflow` where its
    /// units are more than memory can hold.
    pub fn arrangement(&self, k: usize) -> Result<Vec<usize>, Error> {
        if k >= self.count {
            return Err(refuse(
                PERMUTATION,
                format!("arrangement {k} of {}", amount(self.count, "arrangement")),
            ));
        }
        let mut order: Vec<usize> = Vec::new();
        order
            .try_reserve_exact(self.units())
            .map_err(|_| Error::Overflow {
                operation: PERMUTATION,
            })?;
        order.extend(0..self.units());
        if self.exhaustive {
            // Mixed radix, the last block fastest; each block's digit read as a Lehmer code.
            let mut index = k as u128 + 1;
            let mut digits = vec![0u128; self.blocks.len()];
            for (b, &n) in self.blocks.iter().enumerate().rev() {
                let radix = (2..=n as u128).product::<u128>();
                digits[b] = index % radix;
                index /= radix;
            }
            let mut start = 0;
            for (&n, &digit) in self.blocks.iter().zip(&digits) {
                let mut left: Vec<usize> = (start..start + n).collect();
                let mut d = digit;
                for i in 0..n {
                    let f = (2..=(n - 1 - i) as u128).product::<u128>();
                    let pick = (d / f) as usize;
                    d %= f;
                    order[start + i] = left.remove(pick);
                }
                start += n;
            }
        } else {
            let mut stream = Seed(self.seed.draw(&self.name, k as u64)).stream(&self.name);
            let mut start = 0;
            for &n in &self.blocks {
                stream.shuffle(&mut order[start..start + n])?;
                start += n;
            }
        }
        Ok(order)
    }

    /// The p-value of `observed`, the statistic of the data as they are (the identity), against
    /// `statistics`, the caller's statistic at each arrangement: see [`Permutations`]. Only how
    /// many reach `observed` counts, so their order does not change it. Refused where
    /// `statistics` does not hold `count()` values.
    pub fn p_value(&self, observed: &Rational, statistics: &[Rational]) -> Result<PValue, Error> {
        if statistics.len() != self.count {
            return Err(refuse(
                PERMUTATION,
                format!(
                    "{} for {}",
                    amount(statistics.len(), "statistic"),
                    amount(self.count, "arrangement")
                ),
            ));
        }
        let extreme = statistics.iter().filter(|t| *t >= observed).count();
        let p = Rational::new(extreme as i128 + 1, self.count as i128 + 1)?;
        Ok(PValue {
            extreme,
            arrangements: self.count,
            p,
            exact: self.exhaustive,
        })
    }
}

// ---------------------------------------------------------------------------------------------
// Two coders' agreement beyond chance (STAT-COHEN-KAPPA, STAT-SCOTT-PI), after Cohen (1960) and
// Scott (1955), as Artstein & Poesio (2008, §2.4) set them out.

const INTER_CODER: &str = "the agreement of two coders beyond chance";

/// How far two coders agree beyond chance, having each put the same items into one of `k`
/// categories: Cohen's kappa and Scott's pi, with the counts and shares they rest on.
///
/// Both are `(A_o − A_e)/(1 − A_e)`, where `A_o` is the share of items the two put in the same
/// category. They differ in `A_e`, the agreement expected by chance. Cohen's takes each coder's
/// own distribution: `A_e = Σ r_k c_k / N²`, with `r_k` and `c_k` the items the first and the
/// second coder put in category `k`. Scott's takes one distribution for both, their labels
/// pooled: `A_e = Σ (r_k + c_k)² / 4N²`. Over whole numbers, with `D` the items agreed on,
/// `κ = (N·D − Σ r_k c_k)/(N² − Σ r_k c_k)` and `π = (4N·D − Σ n_k²)/(4N² − Σ n_k²)` with
/// `n_k = r_k + c_k`, so each is exact, and `π ≤ κ`, equal where the two coders' counts are.
/// An abstention is no category here: the caller declares it a category of its own or leaves
/// the item out, so none is counted silently.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct InterCoder {
    /// The items, `N`.
    pub items: u64,
    /// The items the two coders put in the same category, `D`.
    pub agreed: u64,
    /// `D/N`, the agreement observed.
    pub observed: Rational,
    /// The agreement expected by chance under Cohen's model, each coder's own distribution.
    pub cohen_expected: Rational,
    /// Cohen's kappa.
    pub cohen_kappa: Rational,
    /// The agreement expected by chance under Scott's model, one distribution for both.
    pub scott_expected: Rational,
    /// Scott's pi.
    pub scott_pi: Rational,
}

/// Two coders' labels, folded an item at a time: it keeps each coder's count of each category
/// and the count of items agreed on, so its memory is in its categories, never in its items.
/// Items added and merged in any order and grouping give the same fold.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InterCoderFold {
    first: Vec<u64>,
    second: Vec<u64>,
    agreed: u64,
    items: u64,
}

/// `a/b` exact, from the magnitudes `a` and `b > 0` and a sign, reduced on 128 bits before it
/// must fit `i128`; `Overflow` where it does not.
fn reduced(negative: bool, a: u128, b: u128) -> Result<Rational, Error> {
    let over = || Error::Overflow {
        operation: INTER_CODER,
    };
    let g = euclid(a, b);
    let n = i128::try_from(a / g).map_err(|_| over())?;
    let d = i128::try_from(b / g).map_err(|_| over())?;
    Rational::new(if negative { -n } else { n }, d)
}

impl InterCoderFold {
    /// The empty fold over `categories` categories, numbered from 0. Refused for none, and
    /// `Overflow` for more than memory can hold.
    pub fn new(categories: usize) -> Result<Self, Error> {
        if categories == 0 {
            return Err(refuse(INTER_CODER, "no categories"));
        }
        let over = || Error::Overflow {
            operation: INTER_CODER,
        };
        let mut first = Vec::new();
        first.try_reserve_exact(categories).map_err(|_| over())?;
        first.resize(categories, 0);
        let mut second = Vec::new();
        second.try_reserve_exact(categories).map_err(|_| over())?;
        second.resize(categories, 0);
        Ok(Self {
            first,
            second,
            agreed: 0,
            items: 0,
        })
    }

    fn category(&self, label: usize) -> Result<(), Error> {
        if label < self.first.len() {
            Ok(())
        } else {
            Err(refuse(
                INTER_CODER,
                format!(
                    "the label {label} is past the {} categor{}",
                    self.first.len(),
                    if self.first.len() == 1 { "y" } else { "ies" }
                ),
            ))
        }
    }

    /// Adds one item, put in category `first` by the first coder and `second` by the second.
    /// Refused for a label past the categories, and `Overflow` past `u64::MAX` items; a refused
    /// item leaves the fold unchanged.
    pub fn add(&mut self, first: usize, second: usize) -> Result<(), Error> {
        self.add_count(first, second, 1)
    }

    /// Adds `count` items, each put in category `first` by the first coder and `second` by the
    /// second: a cell of a confusion table. Refused as `add` is.
    pub fn add_count(&mut self, first: usize, second: usize, count: u64) -> Result<(), Error> {
        self.category(first)?;
        self.category(second)?;
        let items = self.items.checked_add(count).ok_or(Error::Overflow {
            operation: INTER_CODER,
        })?;
        // Each count is at most `items`, so none of these can overflow.
        self.items = items;
        self.first[first] += count;
        self.second[second] += count;
        if first == second {
            self.agreed += count;
        }
        Ok(())
    }

    /// Adds the items of two lists of labels, item by item. Refused for lists of different
    /// lengths or any label past the categories, and `Overflow` past `u64::MAX` items; a refused
    /// call adds nothing.
    pub fn add_all(&mut self, first: &[usize], second: &[usize]) -> Result<(), Error> {
        if first.len() != second.len() {
            return Err(refuse(
                INTER_CODER,
                format!(
                    "the first coder has {} and the second {}",
                    amount(first.len(), "label"),
                    amount(second.len(), "label")
                ),
            ));
        }
        for label in first.iter().chain(second) {
            self.category(*label)?;
        }
        let n = u64::try_from(first.len()).map_err(|_| Error::Overflow {
            operation: INTER_CODER,
        })?;
        self.items.checked_add(n).ok_or(Error::Overflow {
            operation: INTER_CODER,
        })?;
        for (a, b) in first.iter().zip(second) {
            self.add_count(*a, *b, 1)?;
        }
        Ok(())
    }

    /// Adds every item of `other`, a fold over the same categories. Refused otherwise, and
    /// `Overflow` past `u64::MAX` items; a refused merge leaves the fold unchanged.
    pub fn merge(&mut self, other: &InterCoderFold) -> Result<(), Error> {
        if other.first.len() != self.first.len() {
            let kinds = |n: usize| format!("{n} categor{}", if n == 1 { "y" } else { "ies" });
            return Err(refuse(
                INTER_CODER,
                format!(
                    "a fold of {} merged into one of {}",
                    kinds(other.first.len()),
                    kinds(self.first.len())
                ),
            ));
        }
        let items = self.items.checked_add(other.items).ok_or(Error::Overflow {
            operation: INTER_CODER,
        })?;
        // Each count is at most its fold's items, so the sums are at most `items`.
        self.items = items;
        self.agreed += other.agreed;
        for (a, b) in self.first.iter_mut().zip(&other.first) {
            *a += b;
        }
        for (a, b) in self.second.iter_mut().zip(&other.second) {
            *a += b;
        }
        Ok(())
    }

    /// The items added, `N`.
    pub fn items(&self) -> u64 {
        self.items
    }

    /// The items the two coders put in the same category, `D`.
    pub fn agreed(&self) -> u64 {
        self.agreed
    }

    /// The categories.
    pub fn categories(&self) -> usize {
        self.first.len()
    }

    /// The first coder's count of each category, `r_k`.
    pub fn first_counts(&self) -> &[u64] {
        &self.first
    }

    /// The second coder's count of each category, `c_k`.
    pub fn second_counts(&self) -> &[u64] {
        &self.second
    }

    /// Kappa and pi, exact. Refused where they are `0/0`: for no items, and where both coders
    /// put every item in one and the same category, so that chance alone agrees on every item.
    /// `Overflow` where `4N²` leaves 128 bits, as it does from `2⁶³` items, or a value reduced
    /// to its lowest terms leaves `i128`.
    pub fn result(&self) -> Result<InterCoder, Error> {
        if self.items == 0 {
            return Err(refuse(INTER_CODER, "no items"));
        }
        let over = || Error::Overflow {
            operation: INTER_CODER,
        };
        let (n, d) = (u128::from(self.items), u128::from(self.agreed));
        // N < 2⁶⁴, so N², N·D and Σ r_k c_k ≤ N² fit in 128 bits.
        let nn = n * n;
        let nd = n * d;
        let mut m: u128 = 0;
        let mut pooled: u128 = 0;
        for (r, c) in self.first.iter().zip(&self.second) {
            m += u128::from(*r) * u128::from(*c);
            let nk = u128::from(*r) + u128::from(*c);
            pooled = nk
                .checked_mul(nk)
                .and_then(|s| pooled.checked_add(s))
                .ok_or_else(over)?;
        }
        if m == nn {
            let k = self
                .first
                .iter()
                .position(|r| *r == self.items)
                .unwrap_or(0);
            return Err(refuse(
                INTER_CODER,
                format!(
                    "both coders put every item in category {k}, so chance agrees on every item \
                     and kappa and pi are 0/0"
                ),
            ));
        }
        let nn4 = nn.checked_mul(4).ok_or_else(over)?;
        let nd4 = nd.checked_mul(4).ok_or_else(over)?;
        let chance = |agreed: u128, expected: u128, whole: u128| {
            if agreed >= expected {
                reduced(false, agreed - expected, whole - expected)
            } else {
                reduced(true, expected - agreed, whole - expected)
            }
        };
        Ok(InterCoder {
            items: self.items,
            agreed: self.agreed,
            observed: reduced(false, d, n)?,
            cohen_expected: reduced(false, m, nn)?,
            cohen_kappa: chance(nd, m, nn)?,
            scott_expected: reduced(false, pooled, nn4)?,
            scott_pi: chance(nd4, pooled, nn4)?,
        })
    }
}

/// Kappa and pi of two lists of labels, item by item, over `categories` categories:
/// `InterCoderFold` over them. Refused as the fold's `add_all` and `result` are.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::measure::stat::inter_coder;
///
/// let k = inter_coder(&[0, 0, 1, 1], &[0, 1, 1, 1], 2)?;
/// assert_eq!(k.observed, Rational::new(3, 4)?);
/// // Cohen: chance from each coder's own shares, 1/2 · 1/4 + 1/2 · 3/4.
/// assert_eq!((k.cohen_expected, k.cohen_kappa), (Rational::new(1, 2)?, Rational::new(1, 2)?));
/// // Scott: chance from the pooled shares, (3/8)² + (5/8)².
/// assert_eq!((k.scott_expected, k.scott_pi), (Rational::new(17, 32)?, Rational::new(7, 15)?));
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn inter_coder(
    first: &[usize],
    second: &[usize],
    categories: usize,
) -> Result<InterCoder, Error> {
    let mut fold = InterCoderFold::new(categories)?;
    fold.add_all(first, second)?;
    fold.result()
}

// ---------------------------------------------------------------------------------------------
// How far a segmentation agrees with a reference (STAT-PK, STAT-WINDOWDIFF), probe by probe, as
// Pevzner & Hearst (2002) set out Pk (their §1.2) and WindowDiff (their §3).

const SEGMENTS: &str = "comparing two segmentations";

/// How far a segmentation of a text agrees with a reference one, by a probe of `k` units moved
/// along the text: Pk and WindowDiff, with the counts they rest on. Each is a share of the probes
/// penalised, so 0 is full agreement.
///
/// The text has `N` units (sentences, token-sequences); probe `i`, for `i` from 0 to `N − k − 1`,
/// has its ends at units `i` and `i + k` and covers the gaps `i` to `i + k − 1`, gap `g` lying
/// between unit `g` and unit `g + 1`. Pk penalises a probe whose two ends lie in one segment in
/// one segmentation and in two in the other: one covers no boundary and the other some.
/// WindowDiff penalises a probe that covers a different number of boundaries in the two. So
/// every Pk penalty is a WindowDiff penalty, and `pk ≤ window_diff`.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct SegmentProbes {
    /// The probes, `N − k`.
    pub probes: u64,
    /// The probes whose ends lie in one segment in one segmentation and not in the other.
    pub pk_penalties: u64,
    /// The probes that cover a different number of boundaries in the two segmentations.
    pub window_diff_penalties: u64,
    /// Pk: the share of the probes it penalises.
    pub pk: Rational,
    /// WindowDiff: the share of the probes it penalises.
    pub window_diff: Rational,
}

/// A segmentation's boundaries checked as gaps of `units` units, strictly increasing; `units` is
/// at least 2.
fn gaps(units: usize, which: &str, boundaries: &[usize]) -> Result<(), Error> {
    for (j, &g) in boundaries.iter().enumerate() {
        if g >= units - 1 {
            return Err(refuse(
                SEGMENTS,
                format!(
                    "a boundary at gap {g} of the {which}; {units} units have gaps 0 to {}",
                    units - 2
                ),
            ));
        }
        if j > 0 && boundaries[j - 1] >= g {
            return Err(refuse(
                SEGMENTS,
                format!(
                    "the {which}'s boundaries {} then {g}; each is above the one before",
                    boundaries[j - 1]
                ),
            ));
        }
    }
    Ok(())
}

/// The probes where a boundary enters (its first probe) and where it leaves (the probe after its
/// last), each list in increasing order, as the boundaries are.
fn sweep_points(boundaries: &[usize], k: usize) -> (Vec<usize>, Vec<usize>) {
    let enter = boundaries
        .iter()
        .map(|&g| (g + 1).saturating_sub(k))
        .collect();
    let leave = boundaries.iter().map(|&g| g + 1).collect();
    (enter, leave)
}

/// Pk and WindowDiff (STAT-PK, STAT-WINDOWDIFF) of the `hypothesis` segmentation of a text of
/// `units` units against the `reference` one, by a probe of `k` units: Pk as Pevzner and Hearst
/// (2002, §1.2) describe it, and their WindowDiff (2002, §3). A segmentation is its boundaries as gaps,
/// gap `g` between unit `g` and unit `g + 1`, strictly increasing: the form TextTiling's
/// [`crate::ground::lex::Tiling`] gives them in. Both segmentations are of the same text, so
/// either may be the reference: the counts are the same both ways.
///
/// `k` is the caller's. The sources take half the reference's mean segment, `N/(2(B + 1))` for
/// `B` boundaries, and give no rounding, so none is taken here. A probe's count changes only
/// where a boundary enters it or leaves it, so the probes are counted from change to change: the
/// cost is in the boundaries, not in the units, and a text of 2^60 units costs what its
/// boundaries cost.
///
/// Refused with [`Error::OutsideDomain`] for `k` of 0 or of `units` or more (no probe fits), a
/// boundary at a gap the text lacks, and boundaries that do not increase.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::measure::stat::segment_probes;
///
/// // Ten units; the reference has one boundary, after unit 4; the hypothesis puts two around it.
/// let p = segment_probes(10, &[4], &[3, 5], 4)?;
/// assert_eq!((p.probes, p.pk_penalties, p.window_diff_penalties), (6, 2, 4));
/// // Pk misses the probes that cover two boundaries where the reference has one; WindowDiff not.
/// assert_eq!((p.pk, p.window_diff), (Rational::new(1, 3)?, Rational::new(2, 3)?));
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn segment_probes(
    units: usize,
    reference: &[usize],
    hypothesis: &[usize],
    k: usize,
) -> Result<SegmentProbes, Error> {
    if k == 0 || k >= units {
        return Err(refuse(
            SEGMENTS,
            format!("a probe of {k} units in a text of {units}; from 1 to one less than the text"),
        ));
    }
    gaps(units, "reference", reference)?;
    gaps(units, "hypothesis", hypothesis)?;
    let probes = units - k;
    let (r_enter, r_leave) = sweep_points(reference, k);
    let (h_enter, h_leave) = sweep_points(hypothesis, k);
    let (mut ri, mut rl, mut hi, mut hl) = (0, 0, 0, 0);
    let (mut covered_r, mut covered_h) = (0usize, 0usize);
    let (mut pk, mut wd) = (0usize, 0usize);
    let mut at = 0;
    while at < probes {
        // Every change at `at` first; the counts then hold until the next change.
        while r_enter.get(ri) == Some(&at) {
            covered_r += 1;
            ri += 1;
        }
        while r_leave.get(rl) == Some(&at) {
            covered_r -= 1;
            rl += 1;
        }
        while h_enter.get(hi) == Some(&at) {
            covered_h += 1;
            hi += 1;
        }
        while h_leave.get(hl) == Some(&at) {
            covered_h -= 1;
            hl += 1;
        }
        let next = [
            r_enter.get(ri),
            r_leave.get(rl),
            h_enter.get(hi),
            h_leave.get(hl),
        ]
        .into_iter()
        .flatten()
        .copied()
        .min()
        .map_or(probes, |p| p.min(probes));
        let run = next - at;
        if (covered_r == 0) != (covered_h == 0) {
            pk += run;
        }
        if covered_r != covered_h {
            wd += run;
        }
        at = next;
    }
    let share = |n: usize| Rational::new(n as i128, probes as i128);
    Ok(SegmentProbes {
        probes: probes as u64,
        pk_penalties: pk as u64,
        window_diff_penalties: wd as u64,
        pk: share(pk)?,
        window_diff: share(wd)?,
    })
}

const GAIN: &str = "information gain";

/// The most bits either whole number may be counted to take when two gains are compared by
/// multiplying out (see [`InformationGain::order`]): `2^20` bits, 128 KiB. A number `Π q^e` is
/// counted as `Σ e · b(q)` bits, `b(q)` the bits of `q`: never fewer than it takes, and up to
/// twice as many (`3^600,000` takes 950,978 bits and is counted as 1,200,000), so a number a
/// little under the limit may be refused.
pub const GAIN_WHOLE_BITS: u64 = 1 << 20;

/// `Σ a_k · log₂ k` over whole `k ≥ 2`, every coefficient `a_k` exact and none 0.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Logs(BTreeMap<u64, i128>);

impl Logs {
    /// Adds `a · log₂ k`; nothing for `k ≤ 1`, whose logarithm is 0 (and `0 · log₂ 0` is 0).
    fn add(&mut self, k: u64, a: i128) -> Result<(), Error> {
        if k <= 1 || a == 0 {
            return Ok(());
        }
        let v = self
            .0
            .get(&k)
            .copied()
            .unwrap_or(0)
            .checked_add(a)
            .ok_or(Error::Overflow { operation: GAIN })?;
        if v == 0 {
            self.0.remove(&k);
        } else {
            self.0.insert(k, v);
        }
        Ok(())
    }

    /// `sign · k · log₂ k`: a count's term of `N` times an entropy.
    fn count(&mut self, k: u64, sign: i128) -> Result<(), Error> {
        self.add(k, sign * i128::from(k))
    }

    /// `s · self + t · other`.
    fn combine(&self, s: i128, other: &Self, t: i128) -> Result<Self, Error> {
        let over = || Error::Overflow { operation: GAIN };
        let mut out = Self::default();
        for (&k, &a) in &self.0 {
            out.add(k, a.checked_mul(s).ok_or_else(over)?)?;
        }
        for (&k, &a) in &other.0 {
            out.add(k, a.checked_mul(t).ok_or_else(over)?)?;
        }
        Ok(out)
    }
}

/// `log₂ k · 2^f` for a whole `k ≥ 2`, by [`log2_fixed`]: `r ≤ ⌊log₂ k · 2^f⌋ ≤ r + 1`.
fn log2_whole(k: u64, f: u32) -> Option<i128> {
    log2_fixed(&Rational::integer(i128::from(k)), f).ok()
}

/// The ends `[lo, hi]` of a sum `Σ a_q · log₂(q) · 2^f`, a term at a time. [`log2_fixed`] gives
/// `r ≤ ⌊t⌋ ≤ r + 1` for `t = log₂(q) · 2^f`, so `t` lies in `[r, r + 2)`, and is `r` itself at a
/// power of two.
#[derive(Clone, Copy, Default)]
struct Ends {
    lo: i128,
    hi: i128,
}

impl Ends {
    /// Adds `a · log₂ q`, `r` its logarithm from [`log2_whole`]; `None` when a sum leaves `i128`.
    fn add(&mut self, q: u64, a: i128, r: i128) -> Option<()> {
        let top = if q.is_power_of_two() { r } else { r + 2 };
        let (x, y) = (a.checked_mul(r)?, a.checked_mul(top)?);
        let (l, h) = if a > 0 { (x, y) } else { (y, x) };
        self.lo = self.lo.checked_add(l)?;
        self.hi = self.hi.checked_add(h)?;
        Some(())
    }
}

/// The ends of `Σ a_q · log₂(q) · 2^f` over `terms` ([`Ends`]); `None` when a sum leaves `i128`.
fn fixed_ends(terms: impl Iterator<Item = (u64, i128)>, f: u32) -> Option<(i128, i128)> {
    let mut ends = Ends::default();
    for (q, a) in terms {
        ends.add(q, a, log2_whole(q, f)?)?;
    }
    Some((ends.lo, ends.hi))
}

/// The sign of a sum whose ends are `[lo, hi]`, where the ends settle it.
fn settled(ends: Option<(i128, i128)>) -> Option<Ordering> {
    match ends {
        Some((lo, _)) if lo > 0 => Some(Ordering::Greater),
        Some((_, hi)) if hi < 0 => Some(Ordering::Less),
        _ => None,
    }
}

fn gcd64(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

/// A coprime base of `values`: numbers above 1, no two sharing a factor, over which every value
/// is a product of powers. Any two that share a factor `g` are split into `a/g`, `g` and `b/g`
/// until none do; each split lowers the product of all the numbers held, so it ends. Numbers
/// above 1 and pairwise coprime are multiplicatively independent: `Π q^e_q = 1` only when every
/// `e_q` is 0.
fn coprime_base(values: impl Iterator<Item = u64>) -> Vec<u64> {
    let mut base: Vec<u64> = Vec::new();
    let mut pending: Vec<u64> = values.collect();
    while let Some(x) = pending.pop() {
        if x <= 1 {
            continue;
        }
        match base.iter().position(|&b| gcd64(x, b) > 1) {
            None => base.push(x),
            Some(i) => {
                let b = base.swap_remove(i);
                let g = gcd64(x, b);
                pending.extend([b / g, g, x / g]);
            }
        }
    }
    base.sort_unstable();
    base
}

/// The exponents of `terms` over `base`: `Σ a_k · log₂ k = Σ e_q · log₂ q`.
fn over_base(terms: &Logs, base: &[u64]) -> Result<Vec<i128>, Error> {
    let mut e = vec![0i128; base.len()];
    for (&k, &a) in &terms.0 {
        let mut rest = k;
        for (j, &q) in base.iter().enumerate() {
            while rest % q == 0 {
                rest /= q;
                e[j] = e[j]
                    .checked_add(a)
                    .ok_or(Error::Overflow { operation: GAIN })?;
            }
            if rest == 1 {
                break;
            }
        }
    }
    Ok(e)
}

/// `words · m`, the words little-endian.
fn times(words: &mut Vec<u64>, m: u64) {
    let mut carry = 0u128;
    for w in words.iter_mut() {
        let p = u128::from(*w) * u128::from(m) + carry;
        *w = p as u64;
        carry = p >> 64;
    }
    if carry > 0 {
        words.push(carry as u64);
    }
}

/// `Π q^e` as little-endian words, each `q ≥ 2`: a power of `q` below `2^64` at a time.
fn multiply_out(factors: impl Iterator<Item = (u64, u128)>) -> Vec<u64> {
    let mut words = vec![1u64];
    for (q, mut e) in factors {
        let (mut most, mut j) = (q, 1u128);
        while let Some(next) = most.checked_mul(q) {
            most = next;
            j += 1;
        }
        while e > 0 {
            let take = e.min(j);
            times(
                &mut words,
                if take == j { most } else { q.pow(take as u32) },
            );
            e -= take;
        }
    }
    words
}

/// Two whole numbers as little-endian words, neither with a top word of 0.
fn cmp_words(a: &[u64], b: &[u64]) -> Ordering {
    a.len()
        .cmp(&b.len())
        .then_with(|| a.iter().rev().cmp(b.iter().rev()))
}

/// The sign of `Σ a_k · log₂ k`, exactly, and whether whole numbers settled it. First in fixed
/// point with `f` binary places; then over a coprime base, where every exponent 0 is exactly 0;
/// then in fixed point over the base; then `Π q^e` for the positive exponents against the same
/// for the negative ones, multiplied out. Refused with [`Error::Overflow`] when either is
/// counted past [`GAIN_WHOLE_BITS`].
fn sign(terms: &Logs, f: u32) -> Result<(Ordering, bool), Error> {
    if terms.0.is_empty() {
        return Ok((Ordering::Equal, false));
    }
    if let Some(o) = settled(fixed_ends(terms.0.iter().map(|(&k, &a)| (k, a)), f)) {
        return Ok((o, false));
    }
    let base = coprime_base(terms.0.keys().copied());
    let e = over_base(terms, &base)?;
    let pairs = || {
        base.iter()
            .copied()
            .zip(e.iter().copied())
            .filter(|&(_, a)| a != 0)
    };
    if pairs().next().is_none() {
        return Ok((Ordering::Equal, false));
    }
    if let Some(o) = settled(fixed_ends(pairs(), f)) {
        return Ok((o, false));
    }
    let side = |positive: bool| {
        pairs()
            .filter(move |&(_, a)| (a > 0) == positive)
            .map(|(q, a)| (q, a.unsigned_abs()))
    };
    let over = Error::Overflow { operation: GAIN };
    for positive in [true, false] {
        let mut bits = 0u128;
        for (q, a) in side(positive) {
            bits = a
                .checked_mul(u128::from(64 - q.leading_zeros()))
                .and_then(|b| bits.checked_add(b))
                .ok_or(over.clone())?;
        }
        if bits > u128::from(GAIN_WHOLE_BITS) {
            return Err(over);
        }
    }
    let (p, n) = (multiply_out(side(true)), multiply_out(side(false)));
    Ok((cmp_words(&p, &n), true))
}

/// What knowing an attribute's value tells of the classes of `N` items (STAT-INFORMATION-GAIN),
/// in bits: the classes' entropy before ([`prior`](Self::prior)), its expectation once the value
/// is known ([`posterior`](Self::posterior)), and the gain between them ([`gain`](Self::gain)).
///
/// Shannon's (1948, §6) entropy, `H = −Σ p·log₂ p`, of the classes' shares, and of each value's
/// row; Quinlan's (1986, §4) gain, `gain(A) = I − E(A)`, over any number of classes. With `N`
/// items, `c_j` a class's count, `n_i` a value's and `c_ij` a cell's (each `0^0` taken as 1):
///
/// ```text
/// N · gain = log₂( N^N · Π c_ij^c_ij / (Π c_j^c_j · Π n_i^n_i) )
/// ```
///
/// The gain is held as that sum of `k · log₂ k` terms, exactly, so two gains compare exactly
/// ([`order`](Self::order)) and a gain of 0, the value and the class independent, is known as 0
/// ([`is_zero`](Self::is_zero)). The three values in bits are intervals of doubles that hold the
/// true value: each term from [`log2_fixed`] at [`LOG2_FRAC_BITS`] places, within two units
/// of its own, and the ends enclosed outward.
#[derive(Clone, Debug, PartialEq)]
pub struct InformationGain {
    items: u64,
    terms: Logs,
    zero: bool,
    prior: num::Interval,
    posterior: num::Interval,
    gain: num::Interval,
}

impl InformationGain {
    fn new(parts: Parts) -> Result<Self, Error> {
        Self::with_logs(parts, |k| log2_whole(k, LOG2_FRAC_BITS))
    }

    /// [`new`](Self::new), each count's logarithm at [`LOG2_FRAC_BITS`] places from `log`.
    fn with_logs(
        (items, prior, posterior, zero): Parts,
        mut log: impl FnMut(u64) -> Option<i128>,
    ) -> Result<Self, Error> {
        let den = i128::from(items) << LOG2_FRAC_BITS;
        let over = || Error::Overflow { operation: GAIN };
        let terms = prior.combine(1, &posterior, -1)?;
        // The prior's, the posterior's and the gain's ends in one walk over the counts in order,
        // each count's logarithm taken once. Each sum takes its terms in the order `fixed_ends`
        // would, a count it lacks adding 0, so its ends are the same; the gain's coefficient is
        // the prior's less the posterior's, as in `terms`.
        let (mut p, mut q, mut g) = (Ends::default(), Ends::default(), Ends::default());
        let (mut before, mut after) = (prior.0.iter().peekable(), posterior.0.iter().peekable());
        loop {
            let k = match (before.peek(), after.peek()) {
                (Some(&(&x, _)), Some(&(&y, _))) => x.min(y),
                (Some(&(&x, _)), None) | (None, Some(&(&x, _))) => x,
                (None, None) => break,
            };
            let cp = before.next_if(|&(&x, _)| x == k).map_or(0, |(_, &c)| c);
            let cq = after.next_if(|&(&x, _)| x == k).map_or(0, |(_, &c)| c);
            let r = log(k).ok_or_else(over)?;
            p.add(k, cp, r).ok_or_else(over)?;
            q.add(k, cq, r).ok_or_else(over)?;
            if !zero {
                g.add(k, cp.checked_sub(cq).ok_or_else(over)?, r)
                    .ok_or_else(over)?;
            }
        }
        let bits = |e: Ends| -> Result<num::Interval, Error> {
            let lo = num::enclose_quotient(e.lo, den)?.0.max(0.0);
            num::Interval::new(lo, num::enclose_quotient(e.hi, den)?.1.max(lo))
        };
        let gain = if zero {
            num::Interval::new(0.0, 0.0)?
        } else {
            bits(g)?
        };
        Ok(Self {
            items,
            prior: bits(p)?,
            posterior: bits(q)?,
            gain,
            zero,
            terms,
        })
    }

    /// `N`, the items counted.
    pub fn items(&self) -> u64 {
        self.items
    }

    /// The classes' entropy before the value is known, in bits.
    pub fn prior(&self) -> num::Interval {
        self.prior
    }

    /// The classes' entropy expected once the value is known, each value's weighted by its share
    /// of the items, in bits.
    pub fn posterior(&self) -> num::Interval {
        self.posterior
    }

    /// The gain, prior less posterior, in bits: never below 0, and `[0, 0]` exactly when
    /// [`is_zero`](Self::is_zero).
    pub fn gain(&self) -> num::Interval {
        self.gain
    }

    /// True when the gain is 0 exactly: every cell's count times `N` is its row's count times
    /// its column's, so the value and the class are independent.
    pub fn is_zero(&self) -> bool {
        self.zero
    }

    /// The two gains in bits compared, exactly, over the same or different numbers of items.
    ///
    /// Two gains whose intervals in bits ([`gain`](Self::gain)) are apart are in that order.
    /// Otherwise: `gain_a · N_a` and `gain_b · N_b` are sums of `k · log₂ k`, so the sign of
    /// `N_b · (N_a · gain_a) − N_a · (N_b · gain_b)` is the order, each count first divided by
    /// their greatest common divisor. It is read in fixed point when the ends there are apart;
    /// they are `2 · Σ |a_k|` units of `2^-48` apart at most, `a_k` the sum's coefficients, so the
    /// width grows with the counts. Otherwise it is read over a coprime base of the `k`, where a
    /// tie is every exponent 0, and otherwise by multiplying out the two whole numbers whose ratio
    /// the sum is the logarithm of.
    ///
    /// Refused with [`Error::Overflow`] when either number is counted past [`GAIN_WHOLE_BITS`],
    /// or a coefficient passes `i128`. Only gains whose intervals meet reach either: near `2^64`
    /// items, two splits a few items apart are refused (about `2^70` bits), and so are two gains
    /// within about `2^-44` bits over counts that differ, when both are above about `2^62`.
    pub fn order(&self, other: &Self) -> Result<Ordering, Error> {
        Ok(self.settle(other)?.0)
    }

    /// [`compare`](Self::compare) at [`LOG2_FRAC_BITS`] places, after the intervals in bits: they
    /// hold the true gains, so two apart are in their order whatever the counts.
    fn settle(&self, other: &Self) -> Result<(Ordering, bool), Error> {
        if self.gain.lo() > other.gain.hi() {
            return Ok((Ordering::Greater, false));
        }
        if self.gain.hi() < other.gain.lo() {
            return Ok((Ordering::Less, false));
        }
        self.compare(other, LOG2_FRAC_BITS)
    }

    /// [`order`](Self::order) at `f` places, and whether whole numbers settled it.
    fn compare(&self, other: &Self, f: u32) -> Result<(Ordering, bool), Error> {
        match (self.zero, other.zero) {
            (true, true) => return Ok((Ordering::Equal, false)),
            (true, false) => return Ok((Ordering::Less, false)),
            (false, true) => return Ok((Ordering::Greater, false)),
            (false, false) => {}
        }
        let g = gcd64(self.items, other.items);
        let s = i128::from(other.items / g);
        let t = i128::from(self.items / g);
        sign(&self.terms.combine(s, &other.terms, -t)?, f)
    }
}

/// The gain of an attribute whose values split `N` items among classes (STAT-INFORMATION-GAIN):
/// `table[i][j]` the items with value `i` and class `j`, whole counts. See [`InformationGain`].
///
/// Refused: no rows, no classes, rows of different lengths, or no items; [`Error::Overflow`]
/// where a count's sum passes `u64`.
///
/// # Example
///
/// ```
/// use fastwsp::measure::stat::{choose, information_gain};
///
/// // Quinlan (1986), Table 1: 14 Saturday mornings, 9 of class P and 5 of class N, by
/// // outlook, temperature, humidity and windy, each value's row its (P, N) counts.
/// let outlook = information_gain(&[vec![2, 3], vec![4, 0], vec![3, 2]])?;
/// let temperature = information_gain(&[vec![2, 2], vec![4, 2], vec![3, 1]])?;
/// let humidity = information_gain(&[vec![3, 4], vec![6, 1]])?;
/// let windy = information_gain(&[vec![6, 2], vec![3, 3]])?;
/// // He gives I = 0.940 bits, and gains 0.246, 0.029, 0.151 and 0.048.
/// assert!((outlook.prior().lo() - 0.940).abs() < 0.001);
/// assert!((outlook.gain().lo() - 0.2467).abs() < 0.0001);
/// let gains = [outlook, temperature, humidity, windy];
/// assert_eq!(choose(&gains)?.unwrap().best(), &[0]); // outlook
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn information_gain(table: &[Vec<u64>]) -> Result<InformationGain, Error> {
    InformationGain::new(table_parts(table)?)
}

/// `N`, the prior's and the posterior's terms, and whether the gain is 0: what a gain is built
/// from.
type Parts = (u64, Logs, Logs, bool);

/// The parts of [`information_gain`]'s gain, refused as it is.
fn table_parts(table: &[Vec<u64>]) -> Result<Parts, Error> {
    let over = || Error::Overflow { operation: GAIN };
    let classes = table.first().map_or(0, Vec::len);
    if classes == 0 {
        return Err(refuse(GAIN, "a table needs a row and a class"));
    }
    if let Some(i) = table.iter().position(|row| row.len() != classes) {
        return Err(refuse(
            GAIN,
            format!(
                "row {i} has {} counts and row 0 has {classes}",
                table[i].len()
            ),
        ));
    }
    let mut column = vec![0u64; classes];
    let mut rows = Vec::with_capacity(table.len());
    let (mut items, mut prior, mut posterior) = (0u64, Logs::default(), Logs::default());
    for row in table {
        let mut n = 0u64;
        for (j, &c) in row.iter().enumerate() {
            n = n.checked_add(c).ok_or_else(over)?;
            column[j] = column[j].checked_add(c).ok_or_else(over)?;
            posterior.count(c, -1)?;
        }
        posterior.count(n, 1)?;
        items = items.checked_add(n).ok_or_else(over)?;
        rows.push(n);
    }
    if items == 0 {
        return Err(refuse(GAIN, "no items: every count is 0"));
    }
    prior.count(items, 1)?;
    for &c in &column {
        prior.count(c, -1)?;
    }
    let wide = u128::from;
    let zero = table.iter().zip(&rows).all(|(row, &n)| {
        row.iter()
            .zip(&column)
            .all(|(&c, &cj)| wide(c) * wide(items) == wide(n) * wide(cj))
    });
    Ok((items, prior, posterior, zero))
}

/// The gain of a split of `N` items into parts of `counts`, each item its own class
/// (STAT-INFORMATION-GAIN): `gain = log₂ N − Σ (n_i/N) · log₂ n_i`, the entropy of the split
/// itself. It is [`information_gain`] of a table with a class for each item, and Quinlan's
/// (1986, §7) split information `IV(A)`. Its prior is `log₂ N`; it is 0 exactly when one part
/// holds every item.
///
/// Refused: no items; [`Error::Overflow`] where the counts' sum passes `u64`.
///
/// # Example
///
/// ```
/// use fastwsp::measure::stat::{choose, split_gain};
///
/// // Eleven items split two ways: 4^4 · 3^3 and 3^3 · 2^2 · 2^2 · 2^2 · 2^2 are both 6,912, so
/// // the two gains are equal exactly, and both are chosen.
/// let a = split_gain(&[4, 3, 1, 1, 1, 1])?;
/// let b = split_gain(&[3, 2, 2, 2, 2])?;
/// assert_eq!(a.order(&b)?, std::cmp::Ordering::Equal);
/// assert_eq!(choose(&[a, b])?.unwrap().best(), &[0, 1]);
/// assert!(split_gain(&[11])?.is_zero());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn split_gain(counts: &[u64]) -> Result<InformationGain, Error> {
    InformationGain::new(split_parts(counts)?)
}

/// The parts of [`split_gain`]'s gain, refused as it is.
fn split_parts(counts: &[u64]) -> Result<Parts, Error> {
    let mut items = 0u64;
    let mut posterior = Logs::default();
    for &n in counts {
        items = items
            .checked_add(n)
            .ok_or(Error::Overflow { operation: GAIN })?;
        posterior.count(n, 1)?;
    }
    if items == 0 {
        return Err(refuse(GAIN, "no items: every count is 0"));
    }
    let mut prior = Logs::default();
    prior.count(items, 1)?;
    let zero = counts.contains(&items);
    Ok((items, prior, posterior, zero))
}

/// The largest of some gains, found exactly ([`choose`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    best: Vec<usize>,
    multiplied: usize,
}

impl Choice {
    /// Every index whose gain is the largest, exactly, in increasing order: a tie is given whole,
    /// so the caller's rule settles it (the first index, for one).
    pub fn best(&self) -> &[usize] {
        &self.best
    }

    /// The comparisons the fixed point could not settle, and whole numbers multiplied out did.
    pub fn multiplied(&self) -> usize {
        self.multiplied
    }
}

/// The largest gain so far, given one gain at a time ([`choose`] as a fold): a gain's index is the
/// number added before it. Only the best gain seen is held, its ties by index alone, so a choice
/// among any number of attributes holds one gain's terms, and a caller may compute each gain, add
/// it and let it go. [`choose`]'s example adds gains to one.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChoiceFold {
    best: Vec<usize>,
    held: Option<InformationGain>,
    seen: usize,
    multiplied: usize,
}

impl ChoiceFold {
    /// No gain yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds the next gain, compared with the best so far by [`InformationGain::order`]. Refused as
    /// that is, the fold unchanged.
    pub fn add(&mut self, gain: &InformationGain) -> Result<(), Error> {
        let i = self.seen;
        if !gain.zero {
            match &self.held {
                None => {
                    self.best = vec![i];
                    self.held = Some(gain.clone());
                }
                Some(held) => {
                    let (order, whole) = gain.settle(held)?;
                    self.multiplied += usize::from(whole);
                    match order {
                        Ordering::Greater => {
                            self.best = vec![i];
                            self.held = Some(gain.clone());
                        }
                        Ordering::Equal => self.best.push(i),
                        Ordering::Less => {}
                    }
                }
            }
        }
        self.seen += 1;
        Ok(())
    }

    /// The gains added.
    pub fn seen(&self) -> usize {
        self.seen
    }

    /// The choice so far: `None` while no gain added is above 0.
    pub fn choice(&self) -> Option<Choice> {
        (!self.best.is_empty()).then(|| Choice {
            best: self.best.clone(),
            multiplied: self.multiplied,
        })
    }
}

/// The largest gain among `gains`, exactly (STAT-INFORMATION-GAIN): `None` when no gain is above
/// 0, and for no gains, since a split that tells nothing is not chosen. A [`ChoiceFold`] over the
/// gains in order, refused as it is.
///
/// It chooses among attributes by what they tell; `search::choose`, a later stratum, chooses
/// among candidate networks by their scores.
///
/// # Example
///
/// ```
/// use fastwsp::ground::bits::Bits;
/// use fastwsp::measure::stat::{choose, split_gain, ChoiceFold};
///
/// // Eight candidates in play, and three yes-or-no questions, each the set it answers yes for.
/// let alive = Bits::full(8)?;
/// let questions = [
///     Bits::from_members(8, &[0, 1, 2, 3])?, // halves them
///     Bits::from_members(8, &[0, 2, 4, 6])?, // halves them another way
///     Bits::from_members(8, &[7])?,          // singles one out
/// ];
/// // Each candidate is its own class, so a question's gain is its split's: yes against no.
/// let mut gains = Vec::new();
/// for q in &questions {
///     let yes = alive.intersection_count(q)? as u64;
///     gains.push(split_gain(&[yes, alive.count() as u64 - yes])?);
/// }
/// // The two halvings tell one bit each, exactly: the tie is given whole, for the caller to settle.
/// let choice = choose(&gains)?.expect("a question that tells something");
/// assert_eq!(choice.best(), &[0, 1]);
/// // The same choice one gain at a time, each let go once added: the fold holds the best alone.
/// let mut fold = ChoiceFold::new();
/// for g in &gains {
///     fold.add(g)?;
/// }
/// assert_eq!(fold.choice(), Some(choice));
/// // Once the first halving is answered "yes", it tells nothing more, and is never chosen.
/// let narrowed = alive.intersection(&questions[0])?;
/// let again = narrowed.intersection_count(&questions[0])? as u64;
/// assert_eq!(choose(&[split_gain(&[again, narrowed.count() as u64 - again])?])?, None);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn choose(gains: &[InformationGain]) -> Result<Option<Choice>, Error> {
    let mut fold = ChoiceFold::new();
    for g in gains {
        fold.add(g)?;
    }
    Ok(fold.choice())
}

const MCNEMAR: &str = "the McNemar test";

/// The most steps [`mcnemar`]'s walk takes, `2^28`: the smaller count may be at most this. A
/// release build takes it in under a second; `2^32` steps would take more than ten.
pub const MCNEMAR_STEPS: u64 = 1 << 28;

/// The exact McNemar test of two classifiers compared item by item, and its mid-p
/// ([`mcnemar`]): two-sided p-values for the hypothesis that each discordant item is as likely
/// to go either way.
///
/// Each is exact where its fraction fits in `i128`, and always enclosed in an interval of
/// doubles. The exact p fits for every pair of counts with at most 127 discordant items, the
/// mid-p for every pair with at most 126; past that, the p of equal counts, which is 1, and
/// otherwise only where a power of two cancels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct McNemar {
    wins: u64,
    losses: u64,
    exact: Option<Rational>,
    bounds: num::Interval,
    mid_exact: Option<Rational>,
    mid_bounds: num::Interval,
}

impl McNemar {
    /// The items the first classifier won: right where the second was not, or better.
    pub const fn wins(&self) -> u64 {
        self.wins
    }

    /// The items it lost.
    pub const fn losses(&self) -> u64 {
        self.losses
    }

    /// The exact conditional p (STAT-MCNEMAR) exactly: with `n` the wins and losses together and `m`
    /// the smaller, `min(1, 2 · Σ_{x ≤ m} C(n, x) / 2^n)`. `None` where the fraction, or a binomial
    /// summed to it, does not fit in 128 bits.
    pub const fn exact(&self) -> Option<Rational> {
        self.exact
    }

    /// An interval of doubles that holds the exact p: the tightest one around [`exact`](Self::exact)
    /// where that is given, and else the walk's (see [`mcnemar`]).
    pub const fn bounds(&self) -> num::Interval {
        self.bounds
    }

    /// The mid-p (STAT-MCNEMAR-MID-P) exactly: the exact p less `C(n, wins) / 2^n`, or
    /// `1 − C(n, m) / 2^(n+1)` when the wins and losses are equal. `None` where its fraction does
    /// not fit, as for [`exact`](Self::exact).
    pub const fn mid_exact(&self) -> Option<Rational> {
        self.mid_exact
    }

    /// An interval of doubles that holds the mid-p, as [`bounds`](Self::bounds) holds the p.
    pub const fn mid_bounds(&self) -> num::Interval {
        self.mid_bounds
    }
}

/// The exact McNemar test and its mid-p (STAT-MCNEMAR, STAT-MCNEMAR-MID-P), from the items two
/// classifiers disagree on: `wins` where the first did better, `losses` where it did worse, as
/// [`selective_paired`], [`SelectivePairedFold::result`] and [`selective_lean_paired`] give
/// them. The items they agree on tell nothing here.
///
/// Under the hypothesis that the two do equally well, given `n = wins + losses`, the wins are
/// binomial `(n, 1/2)`: the chance of `x` is `C(n, x) / 2^n`. The exact conditional p is twice
/// the smaller tail, at most 1; the mid-p takes away the chance of the count seen, or half of it
/// when the counts are equal, and Fagerland, Lydersen & Laake (2013) recommend it, the exact
/// test being conservative. With no discordant item, `n = 0`, the p is 1 and the mid-p
/// `1 − 1/2`, as their eq. 6 gives.
///
/// Where a fraction does not fit, its interval comes from a walk over `x = 0 … m`, `m` the
/// smaller count: each `C(n, x) / 2^n` is kept as a double and a power of two apart, so `2^-n`
/// never underflows on the way, multiplied a step at a time by `(n − x) / (x + 1)` and summed in
/// doubles rounded to nearest. Every value on the way is positive and normal, so the sum is
/// within `γ_k = k·u / (1 − k·u)` of the true one, relatively, `u = 2^-53` and `k` the most
/// roundings any term passes, `2m + 1` (`3m + 1` past `n = 2^53`, where `n − x` is rounded
/// too). The interval is that, widened outward once and scaled into doubles at the end, the low
/// end down (to 0 below every double) and the high end up. The walk takes `m` steps and no
/// memory, about 3 ns a step in a release build, and its interval is about `4m · 2^-53` wide,
/// relatively: `2^-31` at `m = 2^20`, `2^-23` at `2^28`.
///
/// Refused with `Overflow` when `wins + losses` passes `2^64 − 1`, and with `OutsideDomain` when
/// `m` passes [`MCNEMAR_STEPS`], `2^28`.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::measure::stat::{mcnemar, selective_paired};
///
/// // Two classifiers on ten items, None an abstention. The first is right on seven the second
/// // gets wrong, and wrong on one the second gets right; they tie on the other two.
/// let key = [0, 1, 0, 1, 0, 1, 0, 1, 0, 1];
/// let a = [Some(0), Some(1), Some(0), Some(1), Some(0), Some(1), Some(0), Some(1), None, Some(0)];
/// let b = [Some(1), Some(0), Some(1), Some(0), Some(1), Some(0), Some(1), Some(1), None, Some(1)];
/// let (wins, losses) = selective_paired(&a, &b, &key)?;
/// assert_eq!((wins, losses), (7, 1));
/// // Fagerland, Lydersen & Laake's first table: 0.0703 and 0.0391, exactly.
/// let test = mcnemar(wins, losses)?;
/// assert_eq!(test.exact(), Some(Rational::new(9, 128)?));
/// assert_eq!(test.mid_exact(), Some(Rational::new(5, 128)?));
/// // Past 127 discordant items the fractions pass i128; the bounds always hold the value.
/// let large = mcnemar(400, 600)?;
/// assert_eq!(large.exact(), None);
/// assert!(2.7e-10 < large.bounds().lo() && large.bounds().hi() < 2.8e-10);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn mcnemar(wins: u64, losses: u64) -> Result<McNemar, Error> {
    wins.checked_add(losses)
        .ok_or(Error::Overflow { operation: MCNEMAR })?;
    let (exact, mid_exact) = mcnemar_exact(wins, losses);
    let (bounds, mid_bounds) = match (exact, mid_exact) {
        (Some(p), Some(mid)) => (num::Interval::of(&p), num::Interval::of(&mid)),
        _ => {
            let (walk, mid_walk) = mcnemar_walk(wins, losses)?;
            (
                exact.map_or(walk, |p| num::Interval::of(&p)),
                mid_exact.map_or(mid_walk, |mid| num::Interval::of(&mid)),
            )
        }
    };
    Ok(McNemar {
        wins,
        losses,
        exact,
        bounds,
        mid_exact,
        mid_bounds,
    })
}

/// `C(n, x + 1)` from `c = C(n, x)`: `q·k + (r·k)/d` with `q, r = divmod(c, d)`, `k = n − x`,
/// `d = x + 1`, so nothing on the way passes the coefficient built; `None` where that passes
/// `u128`.
fn next_binomial(c: u128, n: u64, x: u64) -> Option<u128> {
    let (k, d) = (u128::from(n - x), u128::from(x) + 1);
    let (q, r) = (c / d, c % d);
    q.checked_mul(k)?.checked_add(r.checked_mul(k)? / d)
}

/// `num / 2^e` reduced, where it fits a [`Rational`].
fn dyadic(num: u128, e: u64) -> Option<Rational> {
    let shared = u64::from(num.trailing_zeros()).min(e);
    let (num, e) = (num >> shared, e - shared);
    if e > 126 {
        return None;
    }
    Rational::new(i128::try_from(num).ok()?, 1 << e).ok()
}

/// The exact p and mid-p, each where it fits. The binomials pass `u128` within 128 steps of
/// `x = 0` once `n` passes 255, so the loops are short whatever the counts.
fn mcnemar_exact(wins: u64, losses: u64) -> (Option<Rational>, Option<Rational>) {
    let (n, m) = (wins + losses, wins.min(losses));
    let mut c = 1u128;
    let mut tail = Some(1u128);
    for x in 0..m {
        match next_binomial(c, n, x) {
            Some(next) => {
                c = next;
                tail = tail.and_then(|t| t.checked_add(c));
            }
            None => {
                return (
                    if wins == losses {
                        Some(Rational::ONE)
                    } else {
                        None
                    },
                    None,
                )
            }
        }
    }
    if wins == losses {
        let point = n.checked_add(1).and_then(|e| dyadic(c, e));
        let mid = point.and_then(|f| Rational::ONE.checked_sub(&f).ok());
        return (Some(Rational::ONE), mid);
    }
    let p = tail.and_then(|t| dyadic(t, n - 1));
    let mid = p.and_then(|p| p.checked_sub(&dyadic(c, n)?).ok());
    (p, mid)
}

/// `2^k` for `−1022 ≤ k ≤ 1023`, exactly.
fn power_of_two(k: i128) -> f64 {
    f64::from_bits(((k + 1023) as u64) << 52)
}

/// `x · 2^e` for `x` 0 or a normal double, as the doubles below and above it: itself twice
/// while it is a normal double, and below that the doubles either side, 0 and the least
/// subnormal at worst.
fn scaled(x: f64, e: i128) -> (f64, f64) {
    if x == 0.0 {
        return (0.0, 0.0);
    }
    let bits = x.to_bits();
    // x = f · 2^k with f in [1, 2).
    let k = ((bits >> 52) & 0x7ff) as i128 - 1023;
    let f = f64::from_bits((bits & !(0x7ff << 52)) | (1023 << 52));
    let total = k + e;
    if total > 1023 {
        (f64::MAX, f64::INFINITY)
    } else if total >= -1022 {
        let y = f * power_of_two(total);
        (y, y)
    } else if total < -1080 {
        (0.0, f64::from_bits(1))
    } else {
        // Exact into the normal range, then one rounding to the nearest subnormal.
        let y = f * power_of_two(total + 600) * power_of_two(-600);
        (num::next_down(y).max(0.0), num::next_up(y))
    }
}

/// `γ_k = k·u / (1 − k·u)` with `u = 2^-53`, rounded up: how far, relatively, `k` roundings to
/// nearest can move a positive value whose every step stays a normal double. 0 for none.
fn rounding_gamma(k: u64) -> f64 {
    if k == 0 {
        return 0.0;
    }
    let ku = k as f64 / (1u64 << 53) as f64;
    num::next_up(ku / num::next_down(1.0 - ku))
}

/// The doubles below and above a positive value computed as `v` within `γ` of it, relatively.
fn within(v: f64, gamma: f64) -> (f64, f64) {
    if gamma == 0.0 {
        return (v, v);
    }
    (
        num::next_down(v / num::next_up(1.0 + gamma)),
        num::next_up(v / num::next_down(1.0 - gamma)),
    )
}

/// The intervals of the p and the mid-p by the walk over `x = 0 … m` (see [`mcnemar`]).
///
/// The walk runs in doubles rounded to nearest, every value positive and normal: a ratio is at
/// least 1, as `x < m ≤ n/2`, and the term and sum are scaled down by `2^200`, exactly, when the
/// term passes `10^60`. Each operation's result is then the exact one times `1 + δ`, `|δ| ≤ u`.
/// A ratio takes one rounding, or two where `n` passes `2^53` and `n − x` is rounded too
/// (`x + 1 ≤ m ≤ 2^28` never is), and a term one more, so term `x` is `c·x` roundings from its
/// true value, `c` 2 or 3; it then passes `m − x + 1` additions of the sum. The sum of positive terms is so within
/// `γ_{c·m+1}` of the true one, and the last term within `γ_{c·m}`.
fn mcnemar_walk(wins: u64, losses: u64) -> Result<(num::Interval, num::Interval), Error> {
    let (n, m) = (wins + losses, wins.min(losses));
    if m > MCNEMAR_STEPS {
        return Err(refuse(
            MCNEMAR,
            format!("the smaller count {m} passes the walk's {MCNEMAR_STEPS} steps"),
        ));
    }
    const SCALE: f64 = 1.0 / (1u128 << 100) as f64 / (1u128 << 100) as f64;
    // The term C(n, x) / 2^n and the sum of the terms so far, each as a double times 2^e.
    let (mut t, mut s, mut e) = (1.0f64, 1.0f64, -i128::from(n));
    for x in 0..m {
        t *= (n - x) as f64 / (x + 1) as f64;
        s += t;
        if t > 1e60 {
            t *= SCALE;
            s *= SCALE;
            e += 200;
        }
    }
    let c = if n < 1 << 53 { 2 } else { 3 };
    let (t_lo, t_hi) = within(t, rounding_gamma(c * m));
    let (s_lo, s_hi) = within(s, rounding_gamma(if m == 0 { 0 } else { c * m + 1 }));
    let up = |x: f64, e: i128| scaled(x, e).1.min(1.0);
    let down = |x: f64, e: i128| scaled(x, e).0.min(1.0);
    let (p, mid) = if wins == losses {
        // p = 1; mid = 1 − t/2.
        let (lo, hi) = (down(t_lo, e - 1), up(t_hi, e - 1));
        (
            num::Interval::new(1.0, 1.0)?,
            num::Interval::new(
                num::next_down(1.0 - hi).max(0.0),
                num::next_up(1.0 - lo).min(1.0),
            )?,
        )
    } else {
        // p = 2s; mid = 2s − t, at least s.
        let p = num::Interval::new(down(s_lo, e + 1), up(s_hi, e + 1))?;
        let (d_lo, d_hi) = (
            num::next_down(2.0 * s_lo - t_hi).max(0.0),
            num::next_up(2.0 * s_hi - t_lo),
        );
        (p, num::Interval::new(down(d_lo, e), up(d_hi, e))?)
    };
    Ok((p, mid))
}

// ---------------------------------------------------------------------------------------------
// Many coders' agreement beyond chance (STAT-FLEISS): multi-pi, as Artstein & Poesio (2008,
// §2.5.1) set it out.

const MANY_CODERS: &str = "the agreement of many coders";

/// The most categories of one table of many coders' judgements.
pub const MANY_CODERS_CATEGORIES: usize = 1 << 20;

/// The most units of one block test.
pub const BLOCK_TEST_UNITS: usize = 1 << 16;

/// The most arrangements one block test judges, times its units.
pub const BLOCK_TEST_STEPS: u64 = 1 << 26;

/// How far many coders agree beyond chance, all having put the same items into one of `k`
/// categories, every item judged by all `c` of them: multi-pi, with the counts it rests on.
///
/// With `n_ik` the coders who put item `i` in category `k`, `T = i·c` the judgements,
/// `n_k = Σ_i n_ik`, `S = Σ_i Σ_k n_ik (n_ik − 1)` the ordered pairs of judgements of one item
/// that agree, and `Q = Σ_k n_k²`: the agreement observed is `S / (T (c − 1))`, the share of
/// agreeing pairs item by item; the agreement expected by chance is `Q / T²`, one distribution
/// for all coders; and `pi = (S·T − (c − 1)·Q) / ((c − 1)·(T² − Q))`, which is
/// `(observed − expected)/(1 − expected)`. Each is exact. With two coders it is Scott's pi.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ManyCoders {
    coders: u64,
    items: u64,
    counts: Vec<u64>,
    agreeing: u64,
    observed: Rational,
    expected: Rational,
    pi: Rational,
}

impl ManyCoders {
    /// A value of the agreement of many coders. Refused with `OutsideDomain` for fewer than two
    /// coders, no items, and `counts` empty or longer than [`MANY_CODERS_CATEGORIES`]. Nothing
    /// else is checked: whether a value is true of a table is [`verify_many_coders`]'s to say.
    pub fn new(
        coders: u64,
        items: u64,
        counts: Vec<u64>,
        agreeing: u64,
        observed: Rational,
        expected: Rational,
        pi: Rational,
    ) -> Result<Self, Error> {
        if coders < 2 {
            return Err(refuse(MANY_CODERS, "fewer than two coders"));
        }
        if items == 0 {
            return Err(refuse(MANY_CODERS, "no items"));
        }
        if counts.is_empty() || counts.len() > MANY_CODERS_CATEGORIES {
            return Err(refuse(
                MANY_CODERS,
                format!(
                    "{}; one to {MANY_CODERS_CATEGORIES}",
                    categories(counts.len())
                ),
            ));
        }
        Ok(Self {
            coders,
            items,
            counts,
            agreeing,
            observed,
            expected,
            pi,
        })
    }

    /// The coders of every item, `c`.
    pub const fn coders(&self) -> u64 {
        self.coders
    }

    /// The items, `i`.
    pub const fn items(&self) -> u64 {
        self.items
    }

    /// The judgements in each category over all items, `n_k`.
    pub fn counts(&self) -> &[u64] {
        &self.counts
    }

    /// The ordered pairs of judgements of one item that agree, `S`.
    pub const fn agreeing(&self) -> u64 {
        self.agreeing
    }

    /// The agreement observed, `S / (T (c − 1))`.
    pub const fn observed(&self) -> &Rational {
        &self.observed
    }

    /// The agreement expected by chance, `Q / T²`.
    pub const fn expected(&self) -> &Rational {
        &self.expected
    }

    /// Multi-pi, `(observed − expected)/(1 − expected)`.
    pub const fn pi(&self) -> &Rational {
        &self.pi
    }

    /// The value as ledger fields: `record many-coders`, `coders`, `items`, `counts` (joined by
    /// one space), `agreeing`, `observed`, `expected` and `pi`.
    pub fn bytes(&self) -> Vec<u8> {
        let mut out = field("record", "many-coders");
        count_field(&mut out, "coders", self.coders);
        count_field(&mut out, "items", self.items);
        out.extend(field("counts", &joined(&self.counts)));
        count_field(&mut out, "agreeing", self.agreeing);
        out.extend(field("observed", &self.observed.to_string()));
        out.extend(field("expected", &self.expected.to_string()));
        out.extend(field("pi", &self.pi.to_string()));
        out
    }

    /// The SHA-256 of [`ManyCoders::bytes`], in hex.
    pub fn digest(&self) -> String {
        hex(&sha256(&self.bytes()))
    }
}

/// A count of categories in words: "1 category", "2 categories".
fn categories(n: usize) -> String {
    if n == 1 {
        "1 category".to_string()
    } else {
        format!("{n} categories")
    }
}

/// Members joined by one space.
fn joined<T: std::fmt::Display>(items: &[T]) -> String {
    let mut out = String::new();
    for (i, x) in items.iter().enumerate() {
        if i > 0 {
            out.push(' ');
        }
        out.push_str(&x.to_string());
    }
    out
}

/// Many coders' judgements, folded an item at a time: it keeps the count of each category and
/// four numbers, never the items, so its memory is in its categories. Items added and merged in
/// any order and grouping give the same fold, and a refused call leaves it as it was.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ManyCodersFold {
    counts: Vec<u64>,
    row: Vec<u64>,
    coders: u64,
    pairs: u64,
    items: u64,
    agreeing: u64,
}

impl ManyCodersFold {
    /// The empty fold over `categories` categories, numbered from 0, every item judged by
    /// `coders` coders. Refused with `OutsideDomain` for no categories, more than
    /// [`MANY_CODERS_CATEGORIES`], and fewer than two coders; `Overflow` where `c·(c − 1)` leaves
    /// `u64`, as it does past 2³² coders, or the counts are more than memory can hold.
    pub fn new(categories: usize, coders: u64) -> Result<Self, Error> {
        if categories == 0 {
            return Err(refuse(MANY_CODERS, "no categories"));
        }
        if categories > MANY_CODERS_CATEGORIES {
            return Err(refuse(
                MANY_CODERS,
                format!("{categories} categories; at most {MANY_CODERS_CATEGORIES}"),
            ));
        }
        if coders < 2 {
            return Err(refuse(
                MANY_CODERS,
                format!("{}; at least two", amount(coders, "coder")),
            ));
        }
        let over = || Error::Overflow {
            operation: MANY_CODERS,
        };
        let pairs = coders.checked_mul(coders - 1).ok_or_else(over)?;
        let mut counts = Vec::new();
        counts.try_reserve_exact(categories).map_err(|_| over())?;
        counts.resize(categories, 0);
        let mut row = Vec::new();
        row.try_reserve_exact(categories).map_err(|_| over())?;
        row.resize(categories, 0);
        Ok(Self {
            counts,
            row,
            coders,
            pairs,
            items: 0,
            agreeing: 0,
        })
    }

    /// The items after `more` are added, under the pair bound: `items·c·(c − 1)` must fit `u64`.
    fn bound(&self, more: u64) -> Result<u64, Error> {
        self.items
            .checked_add(more)
            .filter(|n| n.checked_mul(self.pairs).is_some())
            .ok_or(Error::Overflow {
                operation: MANY_CODERS,
            })
    }

    /// Adds one item: `row[k]` its judgements in category `k`. Refused as
    /// [`ManyCodersFold::add_count`] is.
    pub fn add(&mut self, row: &[u64]) -> Result<(), Error> {
        self.add_count(row, 1)
    }

    /// Adds `times` items, each with the judgements `row`. Refused with `OutsideDomain` for a row
    /// that is not `categories` long, or whose sum is not `coders` (the item has a gap, or a
    /// judgement too many); then `Overflow` where `items·c·(c − 1)` would leave `u64`. No items
    /// is no refusal: it adds nothing.
    pub fn add_count(&mut self, row: &[u64], times: u64) -> Result<(), Error> {
        if row.len() != self.counts.len() {
            return Err(refuse(
                MANY_CODERS,
                format!(
                    "a row of {} for {}",
                    row.len(),
                    categories(self.counts.len())
                ),
            ));
        }
        let judged = row.iter().try_fold(0u64, |a, n| a.checked_add(*n));
        if judged != Some(self.coders) {
            return Err(refuse(
                MANY_CODERS,
                format!(
                    "an item judged {} by {}: a gap, or a judgement too many",
                    judged.map_or_else(|| "past 2^64 times".to_string(), |n| amount(n, "time")),
                    amount(self.coders, "coder")
                ),
            ));
        }
        let items = self.bound(times)?;
        // Each n_ik ≤ c, so the item's agreeing pairs are at most c·(c − 1), and under the pair
        // bound every sum below is at most items·c·(c − 1).
        let pairs: u64 = row.iter().map(|n| n * n.saturating_sub(1)).sum();
        self.items = items;
        self.agreeing += pairs * times;
        for (c, n) in self.counts.iter_mut().zip(row) {
            *c += n * times;
        }
        Ok(())
    }

    /// Adds one item given as one label a coder. Refused with `OutsideDomain` for labels that
    /// are not `coders` long or a label past the categories; then as [`ManyCodersFold::add`].
    pub fn add_labels(&mut self, labels: &[usize]) -> Result<(), Error> {
        if u64::try_from(labels.len()).ok() != Some(self.coders) {
            return Err(refuse(
                MANY_CODERS,
                format!(
                    "{} for {}",
                    amount(labels.len(), "label"),
                    amount(self.coders, "coder")
                ),
            ));
        }
        if let Some(l) = labels.iter().find(|l| **l >= self.counts.len()) {
            return Err(refuse(
                MANY_CODERS,
                format!(
                    "the label {l} is past the {}",
                    categories(self.counts.len())
                ),
            ));
        }
        let mut row = std::mem::take(&mut self.row);
        for l in labels {
            row[*l] += 1;
        }
        let added = self.add_count(&row, 1);
        for l in labels {
            row[*l] = 0;
        }
        self.row = row;
        added
    }

    /// Adds every item of `other`. Refused with `OutsideDomain` for a fold of other categories or
    /// coders; then `Overflow` where `items·c·(c − 1)` would leave `u64`.
    pub fn merge(&mut self, other: &ManyCodersFold) -> Result<(), Error> {
        if other.counts.len() != self.counts.len() || other.coders != self.coders {
            return Err(refuse(
                MANY_CODERS,
                format!(
                    "a fold of {} and {} merged into one of {} and {}",
                    categories(other.counts.len()),
                    amount(other.coders, "coder"),
                    categories(self.counts.len()),
                    amount(self.coders, "coder")
                ),
            ));
        }
        let items = self.bound(other.items)?;
        self.items = items;
        self.agreeing += other.agreeing;
        for (a, b) in self.counts.iter_mut().zip(&other.counts) {
            *a += b;
        }
        Ok(())
    }

    /// The categories.
    pub fn categories(&self) -> usize {
        self.counts.len()
    }

    /// The coders of every item, `c`.
    pub const fn coders(&self) -> u64 {
        self.coders
    }

    /// The items added, `i`.
    pub const fn items(&self) -> u64 {
        self.items
    }

    /// The judgements in each category over all items, `n_k`.
    pub fn counts(&self) -> &[u64] {
        &self.counts
    }

    /// The ordered pairs of judgements of one item that agree, `S`.
    pub const fn agreeing(&self) -> u64 {
        self.agreeing
    }

    /// The value, exact. Refused with `OutsideDomain` for no items, and where every judgement
    /// is in one category, so that chance agrees on everything and pi is `0/0`. `Overflow` where
    /// a value reduced to its lowest terms leaves `i128`, which the pair bound does not allow.
    pub fn result(&self) -> Result<ManyCoders, Error> {
        if self.items == 0 {
            return Err(refuse(MANY_CODERS, "no items"));
        }
        let c = u128::from(self.coders);
        let t = u128::from(self.items) * c;
        let s = u128::from(self.agreeing);
        // n_k ≤ T < 2⁶⁴, and Σ n_k² ≤ (Σ n_k)² = T², so Q fits; so do S·T and (c − 1)·Q, each
        // at most (c − 1)·T² < 2⁶⁴·T under the pair bound.
        let q: u128 = self.counts.iter().map(|n| u128::from(*n).pow(2)).sum();
        let tt = t * t;
        if q == tt {
            let k = self.counts.iter().position(|n| *n > 0).unwrap_or(0);
            return Err(refuse(
                MANY_CODERS,
                format!(
                    "every judgement is in category {k}, so chance agrees on everything and pi \
                     is 0/0"
                ),
            ));
        }
        let (st, cq) = (s * t, (c - 1) * q);
        let lowest = |negative: bool, a: u128, b: u128| {
            let g = euclid(a, b);
            let over = || Error::Overflow {
                operation: MANY_CODERS,
            };
            let n = i128::try_from(a / g).map_err(|_| over())?;
            let d = i128::try_from(b / g).map_err(|_| over())?;
            Rational::new(if negative { -n } else { n }, d)
        };
        let pi = if st >= cq {
            lowest(false, st - cq, (c - 1) * (tt - q))?
        } else {
            lowest(true, cq - st, (c - 1) * (tt - q))?
        };
        Ok(ManyCoders {
            coders: self.coders,
            items: self.items,
            counts: self.counts.clone(),
            agreeing: self.agreeing,
            observed: lowest(false, s, t * (c - 1))?,
            expected: lowest(false, q, tt)?,
            pi,
        })
    }
}

/// Multi-pi of a table, `table[i][k]` the coders who put item `i` in category `k`, every item
/// judged by `coders`: a [`ManyCodersFold`] over its rows, with the first row's length as the
/// categories. Refused for an empty table, then as the fold's `new`, `add` and `result` are.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::measure::stat::{many_coders, verify_many_coders};
///
/// // Three coders, two items: unanimous on the first, two against one on the second.
/// let table = [vec![3, 0], vec![2, 1]];
/// let v = many_coders(&table, 3)?;
/// assert_eq!((v.counts(), v.agreeing()), (&[5, 1][..], 8));
/// assert_eq!(*v.observed(), Rational::new(2, 3)?);
/// assert_eq!(*v.expected(), Rational::new(13, 18)?);
/// assert_eq!(*v.pi(), Rational::new(-1, 5)?);
/// assert!(verify_many_coders(&table, 3, &v)?.is_empty());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn many_coders(table: &[Vec<u64>], coders: u64) -> Result<ManyCoders, Error> {
    let Some(first) = table.first() else {
        return Err(refuse(MANY_CODERS, "no items"));
    };
    let mut fold = ManyCodersFold::new(first.len(), coders)?;
    for row in table {
        fold.add(row)?;
    }
    fold.result()
}

/// The reasons `value` is not [`many_coders`]'s value of `table` judged by `coders`, empty when
/// it is. It reads the table once with its own counts and does the arithmetic again in whole
/// numbers, reducing with its own loop; it calls neither [`many_coders`] nor
/// [`ManyCodersFold`]. Refused as [`many_coders`] refuses, by its own code.
pub fn verify_many_coders(
    table: &[Vec<u64>],
    coders: u64,
    value: &ManyCoders,
) -> Result<Vec<String>, Error> {
    let k = table.first().map_or(0, Vec::len);
    let pairs = coders.checked_mul(coders.saturating_sub(1));
    let by = amount(coders, "coder");
    let kinds = format!("{k} categor{}", if k == 1 { "y" } else { "ies" });
    let over = || Error::Overflow {
        operation: MANY_CODERS,
    };
    let (mut n, mut s, mut items) = (vec![0u128; k.min(MANY_CODERS_CATEGORIES)], 0u128, 0u64);
    for row in table {
        let sum = row.iter().try_fold(0u64, |a, x| a.checked_add(*x));
        let refused = if k == 0 {
            "no categories".to_string()
        } else if k > MANY_CODERS_CATEGORIES {
            format!("{k} categories; at most {MANY_CODERS_CATEGORIES}")
        } else if coders < 2 {
            format!("{by}; at least two")
        } else if pairs.is_none() {
            return Err(over());
        } else if row.len() != k {
            format!("a row of {} for {kinds}", row.len())
        } else if sum != Some(coders) {
            let judged = sum.map_or("past 2^64 times".to_string(), |j| amount(j, "time"));
            format!("an item judged {judged} by {by}: a gap, or a judgement too many")
        } else if pairs.and_then(|p| (items + 1).checked_mul(p)).is_none() {
            return Err(over());
        } else {
            String::new()
        };
        if !refused.is_empty() {
            return Err(refuse(MANY_CODERS, refused));
        }
        items += 1;
        for (total, x) in n.iter_mut().zip(row) {
            *total += u128::from(*x);
            s += u128::from(*x) * u128::from(x.saturating_sub(1));
        }
    }
    if items == 0 {
        return Err(refuse(MANY_CODERS, "no items"));
    }
    let (c, t) = (u128::from(coders), u128::from(items) * u128::from(coders));
    let q: u128 = n.iter().map(|x| x * x).sum();
    if q == t * t {
        let at = n.iter().position(|x| *x > 0).unwrap_or(0);
        let why = format!("every judgement is in category {at}, so chance agrees on everything");
        return Err(refuse(MANY_CODERS, format!("{why} and pi is 0/0")));
    }
    let mut out = Vec::new();
    let counts = value.counts().iter().map(|x| u128::from(*x));
    if (value.coders(), value.items()) != (coders, items) || !counts.eq(n.iter().copied()) {
        out.push("the coders, the items or the counts are not the table's".to_string());
    }
    if u128::from(value.agreeing()) != s {
        out.push(format!("{s} agreeing pairs, not {}", value.agreeing()));
    }
    let equal = |r: &Rational, negative: bool, a: u128, b: u128| {
        let g = std::iter::successors(Some((a, b)), |&(x, y)| x.checked_rem(y).map(|r| (y, r)));
        let x = g.last().map_or(1, |p| p.0);
        let n = r.numerator();
        let sign = (n < 0) == (negative && a != 0);
        sign && n.unsigned_abs() == a / x && r.denominator().unsigned_abs() == b / x
    };
    let (st, cq, below) = (s * t, (c - 1) * q, (c - 1) * (t * t - q));
    for (name, r, negative, a, b) in [
        ("observed", value.observed(), false, s, t * (c - 1)),
        ("expected", value.expected(), false, q, t * t),
        ("pi", value.pi(), st < cq, st.abs_diff(cq), below),
    ] {
        if !equal(r, negative, a, b) {
            out.push(format!("{name} is not the table's"));
        }
    }
    Ok(out)
}

// ---------------------------------------------------------------------------------------------
// A weighted sum judged against its arrangements within blocks (STAT-PERMUTATION-BLOCK), with
// Phipson & Smyth's (2010) p-value, as a value that replays.

const BLOCK_TEST: &str = "the block test";

/// Which arrangements count as extreme in a block test: those whose statistic is at least the
/// data's (`upper`), at most the data's (`lower`), or at least as far from zero (`both`). A tie
/// is counted in the tail.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Tail {
    /// `upper`: `T ≥ t`.
    Upper,
    /// `lower`: `T ≤ t`.
    Lower,
    /// `both`: `|T| ≥ |t|`.
    Both,
}

impl crate::Choice for Tail {
    const OPERATION: &'static str = BLOCK_TEST;
    const ALL: &'static [Self] = &Self::ALL;
    const WORDS: &'static [&'static str] = &["upper", "lower", "both"];

    fn read(word: &str) -> Result<Self, crate::Error> {
        word.parse()
    }
}

impl Tail {
    /// The three tails, in the order of their words.
    pub const ALL: [Self; 3] = [Self::Upper, Self::Lower, Self::Both];

    /// `upper`, `lower` or `both`.
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Upper => "upper",
            Self::Lower => "lower",
            Self::Both => "both",
        }
    }
}

impl std::str::FromStr for Tail {
    type Err = Error;

    /// The tail named `upper`, `lower` or `both`. Anything else is refused with `OutsideDomain`.
    fn from_str(name: &str) -> Result<Self, Error> {
        Self::ALL
            .into_iter()
            .find(|t| t.name() == name)
            .ok_or_else(|| {
                refuse(
                    BLOCK_TEST,
                    format!("{name:?} is no tail; the tails are upper, lower and both"),
                )
            })
    }
}

/// A block test's answer, and its own certificate: the key it was made under (the blocks, the
/// tail, the draws, the seed and the stream's name), the digest of the data it judged, the
/// statistic of the data as they are, the arrangements judged and those in the tail, and the
/// p-value `(extreme + 1)/(arrangements + 1)`.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct BlockTest {
    blocks: Vec<usize>,
    tail: Tail,
    draws: usize,
    seed: Seed,
    name: String,
    data: String,
    observed: Rational,
    extreme: usize,
    arrangements: usize,
    exact: bool,
    p: Rational,
}

impl BlockTest {
    /// A block test's value. Refused with `OutsideDomain` for no blocks, a block of no units,
    /// units past [`BLOCK_TEST_UNITS`] (or past `usize`), no draws, and `data` that is not 64
    /// hex digits in lower case. Nothing else is checked: whether a value is true of its data is
    /// [`verify_block_test`]'s to say.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        blocks: Vec<usize>,
        tail: Tail,
        draws: usize,
        seed: Seed,
        name: &str,
        data: &str,
        observed: Rational,
        extreme: usize,
        arrangements: usize,
        exact: bool,
        p: Rational,
    ) -> Result<Self, Error> {
        let units = blocks.iter().try_fold(0usize, |a, n| a.checked_add(*n));
        let refused = if blocks.is_empty() {
            "no blocks".to_string()
        } else if let Some(b) = blocks.iter().position(|n| *n == 0) {
            format!("block {b} holds no units")
        } else if units.is_none_or(|u| u > BLOCK_TEST_UNITS) {
            format!("more than {BLOCK_TEST_UNITS} units")
        } else if draws == 0 {
            "no draws".to_string()
        } else if data.len() != 64 || !data.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
        {
            format!("the data's digest {data:?} is not 64 hex digits in lower case")
        } else {
            String::new()
        };
        if !refused.is_empty() {
            return Err(refuse(BLOCK_TEST, refused));
        }
        Ok(Self {
            blocks,
            tail,
            draws,
            seed,
            name: name.to_string(),
            data: data.to_string(),
            observed,
            extreme,
            arrangements,
            exact,
            p,
        })
    }

    /// The units of each block.
    pub fn blocks(&self) -> &[usize] {
        &self.blocks
    }

    /// The units, the sum of the blocks.
    pub fn units(&self) -> usize {
        self.blocks.iter().sum()
    }

    /// The tail.
    pub const fn tail(&self) -> Tail {
        self.tail
    }

    /// The draws asked for.
    pub const fn draws(&self) -> usize {
        self.draws
    }

    /// The seed.
    pub const fn seed(&self) -> Seed {
        self.seed
    }

    /// The stream's name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The SHA-256 of the data's bytes, 64 hex digits.
    pub fn data(&self) -> &str {
        &self.data
    }

    /// `t`: the statistic of the data as they are.
    pub const fn observed(&self) -> &Rational {
        &self.observed
    }

    /// `b`: the arrangements judged whose statistic is in the tail.
    pub const fn extreme(&self) -> usize {
        self.extreme
    }

    /// `m`: the arrangements judged.
    pub const fn arrangements(&self) -> usize {
        self.arrangements
    }

    /// True where every arrangement but the identity was judged.
    pub const fn exact(&self) -> bool {
        self.exact
    }

    /// `(b + 1)/(m + 1)`.
    pub const fn p(&self) -> &Rational {
        &self.p
    }

    /// The value as ledger fields: `record block-test`, `blocks` (joined by one space), `tail`,
    /// `draws`, `seed`, `stream`, `data`, `observed`, `extreme`, `arrangements`, `exact` (`yes`
    /// or `no`) and `p`.
    pub fn bytes(&self) -> Vec<u8> {
        let mut out = field("record", "block-test");
        out.extend(field("blocks", &joined(&self.blocks)));
        out.extend(field("tail", self.tail.name()));
        out.extend(field("draws", &self.draws.to_string()));
        count_field(&mut out, "seed", self.seed.0);
        out.extend(field("stream", &self.name));
        out.extend(field("data", &self.data));
        out.extend(field("observed", &self.observed.to_string()));
        out.extend(field("extreme", &self.extreme.to_string()));
        out.extend(field("arrangements", &self.arrangements.to_string()));
        out.extend(field("exact", truth(self.exact)));
        out.extend(field("p", &self.p.to_string()));
        out
    }

    /// The SHA-256 of [`BlockTest::bytes`], in hex.
    pub fn digest(&self) -> String {
        hex(&sha256(&self.bytes()))
    }
}

/// The digest of the data of a block test: the SHA-256 of `record block-data`, `blocks`,
/// `values` and `weights` as ledger fields, each list joined by one space.
fn block_data(values: &[Rational], weights: &[Rational], blocks: &[usize]) -> String {
    let mut h = Sha256::new();
    h.update(&field("record", "block-data"));
    hash_list(&mut h, "blocks", blocks);
    hash_list(&mut h, "values", values);
    hash_list(&mut h, "weights", weights);
    hex(&h.finish())
}

/// One ledger field whose value is `items` joined by one space, hashed a member at a time: the
/// length of the value is counted first, so the field is never held whole.
fn hash_list<T: std::fmt::Display>(h: &mut Sha256, name: &str, items: &[T]) {
    use std::fmt::Write as _;
    let mut text = String::new();
    let mut len = items.len().saturating_sub(1);
    for x in items {
        text.clear();
        let _ = write!(text, "{x}");
        len += text.len();
    }
    h.update(format!("{name} {len}\n").as_bytes());
    for (i, x) in items.iter().enumerate() {
        text.clear();
        if i > 0 {
            text.push(' ');
        }
        let _ = write!(text, "{x}");
        h.update(text.as_bytes());
    }
    h.update(b"\n");
}

/// `Σ_i weights[i] · values[order[i]]`, in the order of the places.
fn weighted(values: &[Rational], weights: &[Rational], order: &[usize]) -> Result<Rational, Error> {
    weights
        .iter()
        .zip(order)
        .try_fold(Rational::ZERO, |sum, (w, u)| {
            sum.checked_add(&w.checked_mul(&values[*u])?)
        })
}

/// Steps `order` to the next arrangement within its blocks, the last block fastest, each
/// block's units in lexicographic order; false, with every block back in order, after the last.
fn next_within(order: &mut [usize], blocks: &[usize]) -> bool {
    let mut end = order.len();
    for &n in blocks.iter().rev() {
        let block = &mut order[end - n..end];
        end -= n;
        // The longest falling tail; then the place before it is raised to the next larger unit.
        let Some(i) = (1..block.len()).rev().find(|&i| block[i - 1] < block[i]) else {
            block.reverse();
            continue;
        };
        let j = (i..block.len())
            .rev()
            .find(|&j| block[j] > block[i - 1])
            .unwrap_or(i);
        block.swap(i - 1, j);
        block[i..].reverse();
        return true;
    }
    false
}

/// A weighted sum `T(π) = Σ_i weights[i] · values[π[i]]` judged against its arrangements within
/// `blocks`: the permutation test of [`Permutations`], with the statistic declared as data, so
/// nothing is handed back and the answer is a [`BlockTest`] that a checker replays.
///
/// Where every arrangement but the identity numbers at most `draws`, each is judged, in any
/// order; otherwise `draws` are drawn, arrangement `k` being [`Permutations::arrangement`]'s.
/// An arrangement is in the tail as [`Tail`] says, a tie counted, and `p = (b + 1)/(m + 1)` for
/// `b` in the tail of the `m` judged. Under `upper` the counts and `p` are those of
/// [`Permutations::p_value`] on the same statistics. A drawn arrangement also reads the stream's
/// name twice, to key its own stream, so a drawn test's time grows with the name's length too.
///
/// Refused, in this order: `OutsideDomain` for values and weights of different lengths, or
/// more than [`BLOCK_TEST_UNITS`]; for no blocks, a block of no units, or no draws; `Overflow`
/// for units past `usize`; `OutsideDomain` for blocks that do not sum to the number of values,
/// then for arrangements times units past [`BLOCK_TEST_STEPS`]; and `Overflow` where a product,
/// a sum or, under `both`, `|t|` leaves the exact fractions at any arrangement judged.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::ground::seed::Seed;
/// use fastwsp::measure::stat::{block_test, verify_block_test, Tail};
///
/// let r = Rational::integer;
/// // Three pairs, each pair's two units exchangeable: 2·2·2 = 8 arrangements, all taken.
/// let values = [r(5), r(3), r(4), r(1), r(6), r(2)];
/// let weights = [r(1), r(-1), r(1), r(-1), r(1), r(-1)];
/// let test = block_test(&values, &weights, &[2, 2, 2], Tail::Upper, 100, Seed(1), "example")?;
/// assert!(test.exact());
/// assert_eq!((*test.observed(), test.extreme(), test.arrangements()), (r(9), 0, 7));
/// assert_eq!(*test.p(), Rational::new(1, 8)?);
/// assert!(verify_block_test(&values, &weights, &test)?.is_empty());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn block_test(
    values: &[Rational],
    weights: &[Rational],
    blocks: &[usize],
    tail: Tail,
    draws: usize,
    seed: Seed,
    name: &str,
) -> Result<BlockTest, Error> {
    let n = values.len();
    if weights.len() != n {
        let w = amount(weights.len(), "weight");
        return Err(refuse(
            BLOCK_TEST,
            format!("{} and {w}", amount(n, "value")),
        ));
    }
    if n > BLOCK_TEST_UNITS {
        return Err(refuse(
            BLOCK_TEST,
            format!("{n} units; at most {BLOCK_TEST_UNITS}"),
        ));
    }
    if blocks.is_empty() {
        return Err(refuse(BLOCK_TEST, "no blocks"));
    }
    if let Some(b) = blocks.iter().position(|u| *u == 0) {
        return Err(refuse(BLOCK_TEST, format!("block {b} holds no units")));
    }
    if draws == 0 {
        return Err(refuse(BLOCK_TEST, "no draws"));
    }
    let units = blocks
        .iter()
        .try_fold(0usize, |a, u| a.checked_add(*u))
        .ok_or(Error::Overflow {
            operation: BLOCK_TEST,
        })?;
    if units != n {
        let given = amount(units, "unit");
        return Err(refuse(
            BLOCK_TEST,
            format!("the blocks hold {given} for {}", amount(n, "value")),
        ));
    }
    let perms = Permutations::new(blocks, draws, seed, name)?;
    let m = perms.count();
    if m as u128 * n as u128 > u128::from(BLOCK_TEST_STEPS) {
        return Err(refuse(
            BLOCK_TEST,
            format!(
                "{} times {}; at most {BLOCK_TEST_STEPS}",
                amount(m, "arrangement"),
                amount(n, "unit")
            ),
        ));
    }
    let mut order: Vec<usize> = (0..n).collect();
    let t = weighted(values, weights, &order)?;
    let far = match tail {
        Tail::Both => Some(t.checked_abs()?),
        _ => None,
    };
    let near = far.map(|f| f.checked_neg()).transpose()?;
    let counts = |s: &Rational| match (tail, far, near) {
        (Tail::Upper, ..) => *s >= t,
        (Tail::Lower, ..) => *s <= t,
        (Tail::Both, Some(f), Some(g)) => *s >= f || *s <= g,
        _ => false,
    };
    let extreme = if perms.exhaustive() {
        // Every arrangement, the identity first and always in the tail.
        let mut inside = 0usize;
        loop {
            if counts(&weighted(values, weights, &order)?) {
                inside += 1;
            }
            if !next_within(&mut order, blocks) {
                break;
            }
        }
        inside - 1
    } else {
        // One arrangement at a time: the identity is no longer needed.
        drop(order);
        let mut inside = 0usize;
        for k in 0..m {
            if counts(&weighted(values, weights, &perms.arrangement(k)?)?) {
                inside += 1;
            }
        }
        inside
    };
    Ok(BlockTest {
        blocks: blocks.to_vec(),
        tail,
        draws,
        seed,
        name: name.to_string(),
        data: block_data(values, weights, blocks),
        observed: t,
        extreme,
        arrangements: m,
        exact: perms.exhaustive(),
        p: Rational::new(extreme as i128 + 1, m as i128 + 1)?,
    })
}

/// The reasons `test` is not [`block_test`]'s answer for `values` and `weights` under the
/// test's own key, empty when it is: a replay. It writes the data's bytes and takes their digest
/// with its own lines, sums the statistic of every arrangement in its own enumeration (or deals
/// each drawn one from the seed itself), and forms the counts and `p` again; it calls neither
/// [`block_test`] nor [`Permutations`]. Refused as [`block_test`] refuses values, weights and
/// the value's blocks and draws, and `Overflow` where the arithmetic does.
///
/// A replay proves that the value is what this key and these data give, byte for byte. Whether
/// the units of a block may be exchanged is the caller's design, and nothing here judges it.
pub fn verify_block_test(
    values: &[Rational],
    weights: &[Rational],
    test: &BlockTest,
) -> Result<Vec<String>, Error> {
    let (n, blocks) = (values.len(), test.blocks());
    let units: usize = blocks.iter().sum();
    // N = Π blocks!, by a checked product, unknown past 128 bits.
    let mut all = Some(1u128);
    for f in blocks.iter().flat_map(|&b| 2..=b as u128) {
        all = all.and_then(|a| a.checked_mul(f));
    }
    let d = test.draws();
    let exact = all.is_some_and(|a| a - 1 <= d as u128);
    let m = all.map_or(d, |a| (a - 1).min(d as u128) as usize);
    let (vn, un) = (amount(n, "value"), amount(units, "unit"));
    let refused = if weights.len() != n {
        format!("{vn} and {}", amount(weights.len(), "weight"))
    } else if n > BLOCK_TEST_UNITS {
        format!("{n} units; at most {BLOCK_TEST_UNITS}")
    } else if units != n {
        format!("the blocks hold {un} for {vn}")
    } else if m as u128 * n as u128 > u128::from(BLOCK_TEST_STEPS) {
        let mn = amount(m, "arrangement");
        format!("{mn} times {un}; at most {BLOCK_TEST_STEPS}")
    } else {
        String::new()
    };
    if !refused.is_empty() {
        return Err(refuse(BLOCK_TEST, refused));
    }
    let mut h = Sha256::new();
    h.update(&field("record", "block-data"));
    let mut put = |name: &str, n: usize, at: &dyn Fn(usize) -> String| {
        let len: usize = (0..n).map(|i| at(i).len() + usize::from(i > 0)).sum();
        h.update(format!("{name} {len}\n").as_bytes());
        for i in 0..n {
            h.update(format!("{}{}", if i > 0 { " " } else { "" }, at(i)).as_bytes());
        }
        h.update(b"\n");
    };
    put("blocks", blocks.len(), &|i| blocks[i].to_string());
    put("values", values.len(), &|i| values[i].to_string());
    put("weights", weights.len(), &|i| weights[i].to_string());
    if hex(&h.finish()) != test.data() {
        return Ok(vec!["the data's digest is another's".into()]);
    }
    let at = |place: &[usize]| {
        let mut sum = Rational::ZERO;
        for (w, u) in weights.iter().zip(place) {
            sum = sum.checked_add(&w.checked_mul(&values[*u])?)?;
        }
        Ok::<Rational, Error>(sum)
    };
    let mut place: Vec<usize> = (0..n).collect();
    let t = at(&place)?;
    let high = (test.tail() == Tail::Both)
        .then(|| t.checked_abs())
        .transpose()?;
    let low = high.map(|h| h.checked_neg()).transpose()?;
    let tail = |s: Rational| match test.tail() {
        Tail::Upper => s >= t,
        Tail::Lower => s <= t,
        _ => high.is_some_and(|h| s >= h) || low.is_some_and(|l| s <= l),
    };
    let mut b = 0usize;
    if exact {
        // Every order of every block, the first block fastest: a block is stepped to its next
        // order, and one that wraps round is put back in order and steps the one after it.
        'every: loop {
            b += usize::from(tail(at(&place)?));
            let mut start = 0;
            for &size in blocks {
                let block = &mut place[start..start + size];
                start += size;
                if let Some(i) = (1..size).rev().find(|&i| block[i - 1] < block[i]) {
                    let j = (i..size)
                        .rev()
                        .find(|&j| block[j] > block[i - 1])
                        .unwrap_or(i);
                    block.swap(i - 1, j);
                    block[i..].reverse();
                    continue 'every;
                }
                block.sort_unstable();
            }
            break;
        }
        b -= 1;
    } else {
        for k in 0..m {
            let mut stream = Seed(test.seed().draw(test.name(), k as u64)).stream(test.name());
            place.iter_mut().enumerate().for_each(|(i, u)| *u = i);
            let mut start = 0;
            for &size in blocks {
                for top in (1..size).rev() {
                    let j = stream.below(top as u64 + 1)? as usize;
                    place.swap(start + top, start + j);
                }
                start += size;
            }
            b += usize::from(tail(at(&place)?));
        }
    }
    let mut out = Vec::new();
    if t != *test.observed() {
        out.push(format!("t is {t}, not {}", test.observed()));
    }
    if (exact, m) != (test.exact(), test.arrangements()) {
        out.push(format!("{}, exact {exact}", amount(m, "arrangement")));
    }
    if b != test.extreme() {
        out.push(format!("{b} in the tail, not {}", test.extreme()));
    }
    if Rational::new(b as i128 + 1, m as i128 + 1)? != *test.p() {
        out.push("p is not (b + 1)/(m + 1) of the arrangements judged".into());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q(n: i128, d: i128) -> Rational {
        Rational::new(n, d).unwrap()
    }

    fn outside(r: Result<impl std::fmt::Debug, Error>) -> bool {
        matches!(r, Err(Error::OutsideDomain { .. }))
    }

    /// Replies written one after another read back as the same list, and each form keeps its
    /// fields: an answer its class, an ask its lean or `-` and its tie, nothing `-`.
    #[test]
    fn replies_read_back_from_their_bytes() {
        let replies = [
            Reply::Answer(2),
            Reply::Ask {
                lean: Some(1),
                tie: true,
            },
            Reply::Ask {
                lean: None,
                tie: false,
            },
            Reply::Nothing,
            Reply::Ask {
                lean: Some(0),
                tie: false,
            },
        ];
        let bytes: Vec<u8> = replies.iter().flat_map(Reply::bytes).collect();
        assert_eq!(Reply::read_all(&bytes).unwrap(), replies);
        assert_eq!(Reply::read_all(b"").unwrap(), []);
        assert_eq!(
            String::from_utf8(
                Reply::Ask {
                    lean: None,
                    tie: false
                }
                .bytes()
            )
            .unwrap(),
            "form 3\nask\nclass 1\n-\ntie 2\nno\n"
        );
        let refused = |b: &[u8]| match Reply::read_all(b) {
            Err(Error::OutsideDomain { operation, reason }) => format!("{operation}: {reason}"),
            other => panic!("{other:?}"),
        };
        assert_eq!(
            refused(b"form 6\nanswer\nclass 1\n-\n"),
            "a reply: an answer names its class"
        );
        assert_eq!(
            refused(b"form 3\nask\nclass 1\n1\n"),
            "replies read from bytes: it ends where `tie` belongs"
        );
        assert_eq!(
            refused(b"form 6\nanswer\nclass 2\n01\n"),
            "replies read from bytes: it does not write back to the same bytes"
        );
        assert_eq!(
            refused(b"class 1\n1\n"),
            "replies read from bytes: field 0 is `class` where the end belongs"
        );
    }

    #[test]
    fn the_standard_errors_and_their_squares() {
        assert_eq!(se_variance(&q(1, 2), 100).unwrap(), q(1, 400));
        assert!((se(&q(1, 2), 100).unwrap() - 0.05).abs() < 1e-15);
        assert_eq!(se_variance(&q(3, 4), 128).unwrap(), q(3, 2048));
        assert_eq!(
            (
                se(&Rational::ZERO, 7).unwrap(),
                se(&Rational::ONE, 7).unwrap()
            ),
            (0.0, 0.0)
        );
        assert_eq!(se_paired_variance(7, 2, 128).unwrap(), q(1127, 2_097_152));
        assert_eq!(
            (100.0 * se_paired(7, 2, 128).unwrap() * 10.0).round() / 10.0,
            2.3
        );
        assert_eq!(se_paired_variance(0, 0, 50).unwrap(), Rational::ZERO);
        assert_eq!(se_paired_variance(50, 0, 50).unwrap(), Rational::ZERO);
        assert_eq!(se_paired_variance(3, 3, 50).unwrap(), q(6, 2500));
        // The exact example of NB §8.1: 102/128 against 107/128, a gain of 5 items.
        let unpaired = (se(&q(102, 128), 128).unwrap().powi(2)
            + se(&q(107, 128), 128).unwrap().powi(2))
        .sqrt();
        assert_eq!((1000.0 * unpaired).round() / 10.0, 4.8);
    }

    #[test]
    fn the_paired_square_is_the_variance_of_the_item_differences() {
        let m = 12u64;
        for w in 0..=m {
            for l in 0..=m - w {
                // Differences +1 (w times), −1 (l times), 0 otherwise: their variance over m, over m.
                let n = Rational::integer(i128::from(m));
                let mean = Rational::new(i128::from(w) - i128::from(l), i128::from(m)).unwrap();
                let mut sq = Rational::ZERO;
                for (d, count) in [(1, w), (-1, l), (0, m - w - l)] {
                    let e = Rational::integer(d).checked_sub(&mean).unwrap();
                    let c = Rational::integer(i128::from(count));
                    sq = sq
                        .checked_add(&e.checked_mul(&e).unwrap().checked_mul(&c).unwrap())
                        .unwrap();
                }
                let law = sq.checked_div(&n).unwrap().checked_div(&n).unwrap();
                assert_eq!(
                    se_paired_variance(w, l, m).unwrap(),
                    law,
                    "w = {w}, l = {l}"
                );
            }
        }
    }

    /// The chance, by enumerating the 2^k outcomes, that a right one is among k.
    fn offer_by_enumeration(p: &Rational, k: u32) -> (Rational, Rational) {
        let mut any = Rational::ZERO;
        let mut pick = Rational::ZERO;
        for outcome in 0u32..(1 << k) {
            let mut chance = Rational::ONE;
            for i in 0..k {
                let f = if outcome >> i & 1 == 1 {
                    *p
                } else {
                    Rational::ONE.checked_sub(p).unwrap()
                };
                chance = chance.checked_mul(&f).unwrap();
            }
            let right = i128::from(outcome.count_ones());
            if right > 0 {
                any = any.checked_add(&chance).unwrap();
            }
            pick = pick
                .checked_add(
                    &chance
                        .checked_mul(&Rational::new(right, i128::from(k)).unwrap())
                        .unwrap(),
                )
                .unwrap();
        }
        (any, pick)
    }

    #[test]
    fn offer_and_the_random_pick_equal_their_enumeration() {
        assert_eq!(offer(&q(1, 5), 4).unwrap(), q(369, 625));
        for p in [q(1, 20), q(1, 5), q(1, 2), q(2, 3)] {
            for k in 1..=8u32 {
                let (any, pick) = offer_by_enumeration(&p, k);
                assert_eq!(offer(&p, u64::from(k)).unwrap(), any);
                assert_eq!(random_pick(&p, u64::from(k)).unwrap(), pick);
            }
        }
        assert_eq!(offer(&q(1, 2), 8).unwrap(), q(255, 256));
        assert_eq!(offer(&Rational::ZERO, 5).unwrap(), Rational::ZERO);
        assert_eq!(offer(&Rational::ONE, 5).unwrap(), Rational::ONE);
        assert_eq!(offer(&q(3, 7), 1).unwrap(), q(3, 7));
        // The printed table of NB §8.3, to two places.
        let table = [
            (q(1, 20), [5, 10, 19, 34, 56]),
            (q(1, 5), [20, 36, 59, 83, 97]),
            (q(1, 2), [50, 75, 94, 100, 100]),
        ];
        for (p, row) in table {
            for (k, cell) in [1u64, 2, 4, 8, 16].into_iter().zip(row) {
                assert_eq!(offer(&p, k).unwrap().round(2).unwrap(), q(cell, 100));
            }
        }
    }

    #[test]
    fn a_random_pick_over_cases_counts_every_right_one() {
        assert_eq!(
            random_pick_cases(&[(1, 4), (2, 4), (0, 3)]).unwrap(),
            q(1, 4)
        );
        assert_eq!(
            random_pick_cases(&[(1, 4), (0, 2), (1, 1)]).unwrap(),
            q(5, 12)
        );
        assert!(outside(random_pick_cases(&[(3, 2)])));
        assert!(outside(random_pick_cases(&[])));
        assert!(outside(random_pick_cases(&[(0, 0)])));
    }

    /// Depth by the exact two-state chain: wrong → right with `rho` per revision.
    fn depth_by_chain(p: &Rational, rho: &Rational, k: u64) -> Rational {
        let mut right = *p;
        for _ in 1..k {
            let wrong = Rational::ONE.checked_sub(&right).unwrap();
            right = right.checked_add(&wrong.checked_mul(rho).unwrap()).unwrap();
        }
        right
    }

    #[test]
    fn width_and_depth() {
        assert_eq!(depth(&q(1, 5), &q(2, 5), 4).unwrap(), q(517, 625));
        assert_eq!(width(&q(1, 5), 4).unwrap(), q(369, 625));
        assert_eq!(depth(&q(1, 5), &q(1, 10), 4).unwrap(), q(521, 1250));
        let values = [Rational::ZERO, q(1, 10), q(1, 5), q(1, 2), Rational::ONE];
        for p in &values {
            for rho in &values {
                for k in 1..=6 {
                    assert_eq!(depth(p, rho, k).unwrap(), depth_by_chain(p, rho, k));
                }
                assert_eq!(depth(p, rho, 1).unwrap(), *p);
            }
        }
        for p in [q(1, 20), q(1, 5)] {
            for k in [2, 4, 8] {
                assert_eq!(depth(&p, &p, k).unwrap(), width(&p, k).unwrap());
                assert_eq!(width(&p, k).unwrap(), offer(&p, k).unwrap());
            }
        }
        let wins: Vec<bool> = [q(1, 10), q(1, 5), q(3, 10)]
            .iter()
            .map(|rho| depth(&q(1, 5), rho, 4).unwrap() > width(&q(1, 5), 4).unwrap())
            .collect();
        assert_eq!(wins, [false, false, true]);
    }

    #[test]
    fn the_false_gain_from_choosing() {
        let s = Seed(20_261_204);
        assert_eq!(selection_gain(4, &q(3, 4), 8, 6, s).unwrap().0, q(5, 48));
        assert_eq!(selection_gain(3, &q(2, 3), 9, 5, s).unwrap().0, q(8, 45));
        assert_eq!(
            selection_gain(3, &q(2, 3), 6, 4, Seed(7)).unwrap().0,
            q(1, 8)
        );
        let runs: Vec<(Rational, f64)> = [1, 2, 4, 8, 16, 32]
            .into_iter()
            .map(|k| selection_gain(k, &q(3, 4), 128, 400, s).unwrap())
            .collect();
        let bounds: Vec<f64> = runs.iter().map(|r| (1000.0 * r.1).round() / 10.0).collect();
        assert_eq!(bounds, [0.0, 4.5, 6.4, 7.8, 9.0, 10.1]);
        let gains: Vec<f64> = runs
            .iter()
            .map(|r| (100_000.0 * r.0.to_f64()).round() / 1000.0)
            .collect();
        assert_eq!(gains, [-0.277, 1.975, 3.799, 5.357, 6.549, 7.525]);
        assert!(runs.windows(2).all(|w| w[0].0 < w[1].0));
        assert!(runs[1..].iter().all(|(g, b)| g.to_f64() <= *b));
    }

    /// The operation and the reason of a refusal.
    fn why<T: std::fmt::Debug>(r: Result<T, Error>) -> (&'static str, String) {
        match r {
            Err(Error::OutsideDomain { operation, reason }) => (operation, reason),
            other => panic!("expected a refusal, got {other:?}"),
        }
    }

    #[test]
    fn each_refusal_names_its_operation_and_its_reason() {
        let pair = |op: &'static str, reason: &str| (op, reason.to_string());
        let not_p = |p: &str| format!("{p} is not a probability in [0, 1]");
        assert_eq!(why(offer(&q(6, 5), 2)), pair("the offer", &not_p("6/5")));
        assert_eq!(why(offer(&q(-1, 5), 2)), pair("the offer", &not_p("-1/5")));
        assert_eq!(
            why(offer(&q(1, 5), 0)),
            pair("the offer", "the number of candidates must be at least 1")
        );
        assert_eq!(why(width(&q(6, 5), 2)), pair("the offer", &not_p("6/5")));
        assert_eq!(
            why(se(&q(1, 2), 0)),
            pair("a standard error", "the number of items must be at least 1")
        );
        assert_eq!(
            why(se(&q(3, 2), 10)),
            pair("a standard error", &not_p("3/2"))
        );
        assert_eq!(
            why(se_paired(5, 6, 10)),
            pair(
                "a paired standard error",
                "5 won and 6 lost is more than 10 items"
            )
        );
        assert_eq!(
            why(se_paired(1, 1, 1)),
            pair(
                "a paired standard error",
                "1 won and 1 lost is more than 1 item"
            )
        );
        let gain = "the false gain from choosing";
        assert_eq!(
            why(selection_gain(0, &q(1, 2), 4, 4, Seed(0))),
            pair(gain, "the number of candidates must be at least 1")
        );
        assert_eq!(
            why(selection_gain(2, &q(1, 2), 4, 0, Seed(0))),
            pair(gain, "the number of trials must be at least 1")
        );
        assert_eq!(
            why(depth(&q(1, 5), &q(7, 5), 2)),
            pair("depth", &not_p("7/5"))
        );
        let cases = "a random pick over cases";
        assert_eq!(
            why(random_pick_cases(&[])),
            pair(cases, "there are no cases")
        );
        assert_eq!(
            why(random_pick_cases(&[(3, 2)])),
            pair(cases, "3 right of 2 offered")
        );
        assert_eq!(why(gains(&[])), pair("the gains", "there are no runs"));
        let level = "a run-level comparison";
        let tenth = [q(1, 10), q(1, 10)];
        assert_eq!(
            why(above(&tenth, &Rational::integer(-1))),
            pair(level, "k -1 is negative")
        );
        assert_eq!(
            why(above(&tenth[..1], &Rational::integer(2))),
            pair(level, "one repeat has no standard error")
        );
        let judged = "a judgement";
        let p3 = SuccessRule::new("P3", &[]).unwrap();
        let grow = |before: usize, after: usize| Evidence::Grow {
            before: vec![vec![Rational::ZERO]; before],
            after: vec![vec![Rational::ZERO]; after],
        };
        assert_eq!(
            why(judge(&p3, &grow(1, 0), &p3.digest())),
            pair(
                judged,
                "the outputs before and after cover different points"
            )
        );
        assert_eq!(
            why(judge(&p3, &grow(1, 1), "0")),
            pair(judged, "the rule is not the one recorded before the run")
        );
        let p5 = SuccessRule::new("P5", &[]).unwrap();
        assert_eq!(
            why(judge(&p5, &grow(0, 0), &p5.digest())),
            pair(judged, "the evidence is not for P5")
        );
        assert_eq!(
            why(judge(
                &p5,
                &Evidence::Healthy {
                    changed: vec![false]
                },
                &p5.digest()
            )),
            pair(judged, "1 repeat, fewer than the rule's repeats 3")
        );
    }

    fn run(seen: Option<(Rational, Rational)>, scores: [Rational; 6]) -> Run {
        let net = crate::ground::text::parse("arch 1-1 linear").unwrap();
        let [a0, a1, h0, h1, reported, ceiling] = scores;
        Run {
            start: net.clone(),
            best: net.clone(),
            r#final: net,
            calls: 0,
            seen,
            aim: (a0, a1),
            held_out: (h0, h1),
            reported,
            ceiling,
        }
    }

    #[test]
    fn a_run_that_starts_at_the_ceiling_has_no_recovery_and_its_mean_has_none() {
        let partial = run(
            Some((q(1, 4), q(3, 4))),
            [q(1, 4), q(1, 2), q(1, 4), q(1, 2), q(1, 2), Rational::ONE],
        );
        let full = run(
            Some((q(1, 4), Rational::ONE)),
            [
                q(1, 4),
                Rational::ONE,
                q(1, 4),
                Rational::ONE,
                Rational::ONE,
                Rational::ONE,
            ],
        );
        let at_ceiling = run(
            None,
            [
                q(1, 2),
                q(1, 2),
                Rational::ONE,
                Rational::ONE,
                Rational::ONE,
                Rational::ONE,
            ],
        );
        let one = gains(std::slice::from_ref(&partial)).unwrap();
        assert_eq!(
            (
                one.seen,
                one.r#true,
                one.held_out,
                one.in_place,
                one.recovery,
                one.full
            ),
            (Some(q(1, 2)), q(1, 4), q(1, 4), q(1, 4), Some(q(1, 3)), 0)
        );
        let two = gains(&[partial.clone(), full]).unwrap();
        assert_eq!((two.recovery, two.full, two.runs), (Some(q(2, 3)), 1, 2));
        let blind = gains(&[partial, at_ceiling]).unwrap();
        assert_eq!(
            (
                blind.seen,
                blind.r#true,
                blind.held_out,
                blind.in_place,
                blind.recovery
            ),
            (None, q(1, 8), q(1, 8), q(1, 8), None)
        );
        assert_eq!((blind.full, blind.runs), (0, 2));
    }

    fn r(n: i128, d: i128) -> Rational {
        Rational::new(n, d).unwrap()
    }

    fn bits(v: [u8; 4]) -> Bits {
        v.iter().map(|b| *b == 1).collect()
    }

    fn p2(budget: i128) -> (SuccessRule, String) {
        let rule = SuccessRule::new("P2", &[("budget", Rational::integer(budget))]).unwrap();
        let d = rule.digest();
        (rule, d)
    }

    fn repair(start: usize, arm: &[[u8; 4]], search: &[[u8; 4]], placebo: &[[u8; 4]]) -> Evidence {
        Evidence::Repair {
            m: 4,
            start,
            ceiling: 4,
            arm: arm.iter().map(|b| (bits(*b), 5)).collect(),
            search: search.iter().map(|b| (bits(*b), 5)).collect(),
            placebo: placebo.iter().map(|b| bits(*b)).collect(),
        }
    }

    #[test]
    fn a_rule_is_fixed_as_text_and_digest() {
        let (rule, digest) = p2(50);
        assert_eq!(
            rule.text(),
            "rule P2\nrepeats 3\nbudget 50\nfloor 1/2\nover-placebo 1/4\nover-search 2\n"
        );
        assert_eq!(
            digest,
            "9b16213dabb259d49a3349ea1734a64a51221f645c557f61b00ec4ae751d9fcc"
        );
        let p1 = SuccessRule::new("P1", &[("size-limit", Rational::integer(57))]).unwrap();
        assert_eq!(p1.text(), "rule P1\nsize-limit 57\n");
        assert_eq!((rule.problem(), p1.problem()), ("P2", "P1"));
        for p in ["P3", "P5", "P6"] {
            let other = SuccessRule::new(p, &[]).unwrap();
            assert_eq!(SuccessRule::read(&other.text()).unwrap().problem(), p);
        }
        let read = SuccessRule::read("rule P4\nsize-factor 1\nrule-size 4\n").unwrap();
        assert_eq!(read.problem(), "P4");
        let bad = |p: &str, v: &[(&str, Rational)]| SuccessRule::new(p, v).is_err();
        assert!(bad("P7", &[]));
        assert!(bad("P1", &[]));
        assert!(bad("P3", &[("budget", Rational::ONE)]));
        assert!(bad(
            "P2",
            &[("budget", Rational::integer(5)), ("floor", r(3, 2))]
        ));
        assert!(bad("P2", &[("budget", r(5, 2))]));
        assert!(bad(
            "P2",
            &[("budget", Rational::integer(5)), ("repeats", Rational::ONE)]
        ));
        assert!(bad(
            "P2",
            &[("budget", Rational::integer(5)), ("over-search", r(-1, 1))]
        ));
        assert!(bad(
            "P4",
            &[
                ("size-factor", r(1, 2)),
                ("rule-size", Rational::integer(6))
            ]
        ));
        assert!(judge(
            &rule,
            &repair(1, &[[1; 4]; 3], &[[1, 1, 0, 0]; 3], &[[1, 0, 0, 0]]),
            "0"
        )
        .is_err());
    }

    #[test]
    fn repair_is_judged_run_by_run() {
        let (rule, d) = p2(5);
        let placebo = [[1, 0, 0, 0], [0, 1, 0, 0]];
        let search = [[1, 1, 0, 0]; 3];
        let v = |e: &Evidence| judge(&rule, e, &d).unwrap();
        let names = |v: &Verdict| v.unmet.iter().map(|(n, _)| *n).collect::<Vec<_>>();
        let full = v(&repair(1, &[[1; 4]; 3], &search, &placebo));
        assert_eq!((full.tag, full.unmet.len()), ("success", 0));
        assert_eq!(
            full.figures,
            Some(vec![Rational::ONE, Rational::ZERO, r(2, 3), Rational::ZERO])
        );
        let two = v(&repair(
            1,
            &[[1; 4], [1, 1, 1, 0], [1, 1, 1, 0]],
            &search,
            &placebo,
        ));
        assert_eq!(two.tag, "partial");
        assert_eq!(
            two.figures,
            Some(vec![r(7, 9), Rational::ZERO, r(4, 9), r(1, 81)])
        );
        let three = v(&repair(
            1,
            &[[1, 1, 1, 0], [1, 1, 0, 0], [1, 1, 0, 0]],
            &search,
            &placebo,
        ));
        assert_eq!(
            (three.tag, names(&three)),
            ("failed", vec!["floor", "over-search"])
        );
        assert_eq!(three.unmet[0].1, "mean recovery 4/9 under 1/2");
        assert_eq!(
            three.unmet[1].1,
            "mean paired difference 1/9, variance of the mean 1/81, not above by 2 standard errors"
        );
        let half = [[1, 1, 0, 0]; 3];
        let none = [[0, 0, 0, 0]; 3];
        let four = v(&repair(0, &half, &none, &[[0, 0, 0, 0]]));
        assert_eq!(
            (four.tag, four.figures),
            (
                "partial",
                Some(vec![r(1, 2), Rational::ZERO, r(1, 2), Rational::ZERO])
            )
        );
        assert_eq!(v(&repair(0, &half, &none, &[[1, 0, 0, 0]])).tag, "partial");
        let six = v(&repair(0, &half, &none, &[[1, 1, 0, 0]]));
        assert_eq!((six.tag, names(&six)), ("failed", vec!["over-placebo"]));
        // Refusals.
        let refused = |e: Evidence| judge(&rule, &e, &d).is_err();
        assert!(refused(Evidence::Repair {
            m: 4,
            start: 4,
            ceiling: 4,
            arm: vec![],
            search: vec![],
            placebo: vec![]
        }));
        assert!(refused(repair(
            1,
            &[[1; 4]; 2],
            &[[1, 1, 0, 0]; 2],
            &placebo
        )));
        assert!(refused(repair(
            1,
            &[[1; 4]; 3],
            &[[1, 1, 0, 0]; 2],
            &placebo
        )));
        assert!(refused(repair(1, &[[1; 4]; 3], &search, &[])));
        let with = |f: &dyn Fn(&mut Evidence)| {
            let mut e = repair(1, &[[1; 4]; 3], &search, &placebo);
            f(&mut e);
            refused(e)
        };
        assert!(with(&|e| if let Evidence::Repair { arm, .. } = e {
            arm[0].0.pop();
        }));
        assert!(with(&|e| if let Evidence::Repair { search, .. } = e {
            search[0].1 = 4;
        }));
        assert!(with(&|e| if let Evidence::Repair { arm, .. } = e {
            arm[0].1 = 6;
        }));
    }

    #[test]
    fn above_is_run_level_and_strict() {
        let tenths = |v: &[i128]| v.iter().map(|x| r(*x, 10)).collect::<Vec<_>>();
        let two = Rational::integer(2);
        assert!(!above(&tenths(&[3, 1]), &two).unwrap());
        assert!(!above(&tenths(&[3, 3, 3, 3, -2]), &two).unwrap());
        assert!(above(&tenths(&[3, 3, 3, 3, -1]), &two).unwrap());
        assert!(above(&tenths(&[1, -0]), &Rational::ZERO).unwrap());
        assert!(!above(&tenths(&[-1, -1]), &Rational::ZERO).unwrap());
        assert!(above(&tenths(&[1]), &two).is_err());
    }

    #[test]
    fn the_other_problems_name_what_they_miss() {
        let rule = |p: &str, v: &[(&str, Rational)]| {
            let rule = SuccessRule::new(p, v).unwrap();
            let d = rule.digest();
            (rule, d)
        };
        let names = |v: Verdict| (v.tag, v.unmet.iter().map(|(n, _)| *n).collect::<Vec<_>>());
        let (p1, d1) = rule("P1", &[("size-limit", Rational::integer(57))]);
        let w =
            |agreement, params| judge(&p1, &Evidence::Write { agreement, params }, &d1).unwrap();
        assert_eq!(names(w(Rational::ONE, 57)), ("success", vec![]));
        assert_eq!(
            names(w(r(63, 64), 60)),
            ("failed", vec!["agreement", "size-limit"])
        );
        let (p3, d3) = rule("P3", &[]);
        let g = judge(
            &p3,
            &Evidence::Grow {
                before: [0, 1, 2, 0].map(|v| vec![Rational::integer(v)]).to_vec(),
                after: [0, 2, 1, 0].map(|v| vec![Rational::integer(v)]).to_vec(),
            },
            &d3,
        )
        .unwrap();
        assert_eq!(names(g), ("failed", vec!["unchanged"]));
        let (p4, d4) = rule(
            "P4",
            &[
                ("size-factor", Rational::integer(2)),
                ("rule-size", Rational::integer(6)),
            ],
        );
        let rd = |size, same| {
            judge(
                &p4,
                &Evidence::Read {
                    agreement: Rational::ONE,
                    size,
                    same,
                },
                &d4,
            )
            .unwrap()
        };
        assert_eq!(names(rd(12, true)), ("success", vec![]));
        assert_eq!(names(rd(13, false)), ("failed", vec!["size", "copy"]));
        let (p5, d5) = rule("P5", &[]);
        let h = |changed: Vec<bool>| judge(&p5, &Evidence::Healthy { changed }, &d5);
        assert_eq!(
            names(h(vec![false, true, false]).unwrap()),
            ("failed", vec!["unchanged"])
        );
        assert_eq!(names(h(vec![false; 3]).unwrap()), ("success", vec![]));
        assert!(h(vec![false; 2]).is_err());
        assert!(judge(
            &p5,
            &Evidence::Grow {
                before: vec![],
                after: vec![]
            },
            &d5
        )
        .is_err());
    }

    #[test]
    fn p6_is_kept_right_against_the_random_pick() {
        let rule = SuccessRule::new("P6", &[]).unwrap();
        assert_eq!(rule.text(), "rule P6\nrepeats 3\n");
        let d = rule.digest();
        let third = r(1, 3);
        let judge6 = |reps: &[(bool, bool, Rational)]| {
            judge(
                &rule,
                &Evidence::Choose {
                    repeats: reps.to_vec(),
                },
                &d,
            )
        };
        let v = |reps: &[(bool, bool, Rational)]| {
            let v = judge6(reps).unwrap();
            (v.tag, v.unmet, v.figures.unwrap())
        };
        let w = |n: i128| Rational::integer(n);
        let (t, f) = (true, false);
        assert_eq!(
            v(&[(t, t, third); 3]),
            ("success", vec![], vec![w(3), w(3), w(1)])
        );
        assert_eq!(
            v(&[(t, t, third), (t, t, third), (t, f, third)]),
            ("partial", vec![], vec![w(2), w(3), w(1)])
        );
        assert_eq!(
            v(&[(t, t, third), (t, f, third), (t, f, third)]),
            (
                "failed",
                vec![(
                    "over-random",
                    "kept right in 1 of 3 repeats, not above the random pick's 1".to_string()
                )],
                vec![w(1), w(3), w(1)]
            )
        );
        let two = r(2, 3);
        assert_eq!(v(&[(t, t, two), (t, t, two), (t, f, two)]).0, "failed");
        assert_eq!(v(&[(t, t, two); 3]).0, "success");
        let (half, quarter) = (r(1, 2), r(1, 4));
        assert_eq!(
            v(&[
                (t, t, half),
                (t, t, quarter),
                (t, t, quarter),
                (t, f, quarter)
            ]),
            ("partial", vec![], vec![w(3), w(4), r(5, 4)])
        );
        for bad in [
            vec![(t, t, third); 2],
            vec![(f, f, Rational::ZERO), (t, t, third), (t, t, third)],
            vec![(f, f, third), (t, t, third), (t, t, third)],
            vec![(t, t, Rational::ZERO), (t, t, third), (t, t, third)],
        ] {
            assert_eq!(judge6(&bad).unwrap_err().name(), "OutsideDomain", "{bad:?}");
        }
    }

    fn reason(r: Result<impl std::fmt::Debug, Error>, op: &str) -> String {
        match r {
            Err(Error::OutsideDomain { operation, reason }) => {
                assert_eq!(operation, op);
                reason
            }
            other => panic!("expected OutsideDomain, got {other:?}"),
        }
    }

    #[test]
    fn a_classifier_that_may_abstain_is_counted_right_wrong_or_asked() {
        let s = selective(&[Some(0), Some(1), None, Some(2), None], &[0, 0, 1, 2, 2]).unwrap();
        assert_eq!((s.right, s.wrong, s.asked), (2, 1, 2));
        assert_eq!(s.right + s.wrong + s.asked, 5);
        assert_eq!((s.coverage, s.risk), (q(3, 5), Some(q(1, 3))));

        let all_asked = selective(&[None, None], &[0, 1]).unwrap();
        assert_eq!((all_asked.coverage, all_asked.risk), (Rational::ZERO, None));
        let all_right = selective(&[Some(1), Some(0)], &[1, 0]).unwrap();
        assert_eq!(
            (all_right.coverage, all_right.risk),
            (Rational::ONE, Some(Rational::ZERO))
        );
    }

    #[test]
    fn of_two_classifiers_right_beats_asked_and_asked_beats_wrong() {
        let a = [Some(0), None, Some(1), None, Some(0)];
        let b = [None, Some(1), Some(1), None, Some(1)];
        let key = [0, 0, 1, 1, 1];
        // Item by item: right against asked, asked against wrong, both right, both asked, and
        // wrong against right.
        assert_eq!(selective_paired(&a, &b, &key).unwrap(), (2, 1));
        assert_eq!(selective_paired(&b, &a, &key).unwrap(), (1, 2));
        assert_eq!(selective_paired(&a, &a, &key).unwrap(), (0, 0));
        assert!(se_paired(2, 1, 5).is_ok());
    }

    #[test]
    fn what_the_selective_measures_refuse() {
        let (count, compare) = ("a selective count", "a selective comparison");
        assert_eq!(reason(selective(&[], &[]), count), "there are no items");
        assert_eq!(
            reason(selective(&[Some(0)], &[0, 1]), count),
            "1 answer for 2 keys; each item has one of each"
        );
        assert_eq!(
            reason(selective_paired(&[], &[], &[]), compare),
            "there are no items"
        );
        assert_eq!(
            reason(selective_paired(&[None, None], &[None], &[0, 1]), compare),
            "2 answers and 1 answer for 2 keys; each item has one of each"
        );
    }

    // ---- A classifier that may abstain, keeping its lean ----

    use crate::ground::net::{decide, Mode, Network, Outputs};
    use crate::ground::text::parse;

    fn ans(c: usize) -> Reply {
        Reply::Answer(c)
    }

    fn ask(lean: Option<usize>, tie: bool) -> Reply {
        Reply::Ask { lean, tie }
    }

    /// The 1-2-1-2 network: between 10 and 11 its outputs are [1, 2(x - 10)], so they tie at 21/2.
    fn d1() -> Network<Rational> {
        parse(
            "arch 1-2-1-2 relu relu linear\nL1.W[:, :] = [1, 1]\nL1.b[:] = [-10, -11]\n\
             L2.W[:, :] = [1, -1]\nL2.b[:] = [0]\nL3.W[:, :] = [0, 2]\nL3.b[:] = [1, 0]",
        )
        .unwrap()
    }

    /// Answers, asks that lean right, wrong, on a tie and not at all, and nothing.
    fn mixed() -> (Vec<Reply>, Vec<usize>) {
        (
            vec![
                ans(0),
                ans(1),
                ask(Some(2), false),
                ask(Some(0), true),
                ask(None, false),
                Reply::Nothing,
                ans(2),
                Reply::Nothing,
                ask(Some(1), false),
            ],
            vec![0, 0, 2, 1, 1, 2, 2, 0, 1],
        )
    }

    #[test]
    fn a_reply_is_an_answer_an_ask_that_may_lean_or_nothing() {
        assert_eq!(Reply::new("answer", Some(2), false).unwrap(), ans(2));
        assert_eq!(
            Reply::new("ask", Some(1), true).unwrap(),
            ask(Some(1), true)
        );
        assert_eq!(Reply::new("ask", None, false).unwrap(), ask(None, false));
        assert_eq!(Reply::new("nothing", None, false).unwrap(), Reply::Nothing);
        for r in [ans(2), ask(Some(1), true), ask(None, false), Reply::Nothing] {
            assert_eq!(Reply::new(r.form(), r.choice(), r.tie()).unwrap(), r);
        }
        let op = "a reply";
        assert_eq!(
            reason(Reply::new("maybe", None, false), op),
            "the form \"maybe\" is none of answer, ask and nothing"
        );
        assert_eq!(
            reason(Reply::new("answer", None, false), op),
            "an answer names its class"
        );
        assert_eq!(
            reason(Reply::new("nothing", Some(0), false), op),
            "nothing names no class"
        );
        for (form, choice) in [("answer", Some(0)), ("ask", None), ("nothing", None)] {
            assert_eq!(
                reason(Reply::new(form, choice, true), op),
                "only an ask that leans can lean on a tie"
            );
        }
    }

    #[test]
    fn a_network_replies_as_the_reject_option_does_and_keeps_its_lean() {
        let net = d1();
        let at = |x: Rational, m: Rational| reply(&net, &[x], &m, Mode::Exact).unwrap();
        assert_eq!(at(q(41, 4), q(1, 4)), ans(0));
        assert_eq!(at(q(43, 4), q(1, 4)), ans(1));
        assert_eq!(at(q(21, 2), q(1, 4)), ask(Some(0), true));
        assert_eq!(at(q(21, 2), Rational::ZERO), ask(Some(0), true));
        assert_eq!(at(q(41, 4), q(1, 2)), ask(Some(0), false));
        assert_eq!(at(q(43, 4), Rational::ONE), ask(Some(1), false));
        assert_eq!(
            reply(&net, &[q(21, 2)], &q(1, 4), Mode::Float).unwrap(),
            ask(Some(0), true)
        );
        let refused = |r: Result<Reply, Error>| reason(r, "a decision that may abstain");
        assert_eq!(
            refused(reply(&net, &[q(1, 1)], &q(-1, 2), Mode::Exact)),
            "a margin of -1/2; a margin is at least 0"
        );
        assert_eq!(
            refused(reply(
                &net,
                &[q(1, 1)],
                &Rational::ZERO,
                Mode::Interval(Rational::ZERO)
            )),
            "intervals bound the outputs and may overlap, so they decide nothing"
        );
    }

    #[test]
    fn replies_are_counted_in_four_cases_with_the_lean_and_its_divisor() {
        let (replies, key) = mixed();
        let s = selective_lean(&replies, &key).unwrap();
        assert_eq!((s.right, s.wrong, s.asked, s.nothing), (2, 1, 4, 2));
        assert_eq!(s.right + s.wrong + s.asked + s.nothing, 9);
        assert_eq!(
            (s.asked_with_lean, s.asked_without_lean, s.asked_on_tie),
            (3, 1, 1)
        );
        assert_eq!(s.asked_lean_right, 2);
        assert_eq!((s.top_right, s.top_of), (4, 6));
        assert_eq!((s.coverage, s.risk), (Some(q(3, 7)), Some(q(1, 3))));

        let all_nothing = selective_lean(&[Reply::Nothing, Reply::Nothing], &[0, 1]).unwrap();
        assert_eq!((all_nothing.coverage, all_nothing.risk), (None, None));
        assert_eq!((all_nothing.top_right, all_nothing.top_of), (0, 0));
    }

    #[test]
    fn without_nothing_the_counts_are_the_selective_counts() {
        let (replies, key) = mixed();
        let (kept, keys): (Vec<Reply>, Vec<usize>) = replies
            .iter()
            .zip(&key)
            .filter(|(r, _)| **r != Reply::Nothing)
            .map(|(r, k)| (*r, *k))
            .unzip();
        let answers: Vec<Option<usize>> = kept
            .iter()
            .map(|r| match r {
                Reply::Answer(c) => Some(*c),
                _ => None,
            })
            .collect();
        let g3 = selective(&answers, &keys).unwrap();
        for s in [
            selective_lean(&replies, &key).unwrap(),
            selective_lean(&kept, &keys).unwrap(),
        ] {
            assert_eq!((s.right, s.wrong, s.asked), (g3.right, g3.wrong, g3.asked));
            assert_eq!((s.coverage, s.risk), (Some(g3.coverage), g3.risk));
        }
    }

    #[test]
    fn with_leans_from_decide_the_lean_is_right_as_often_as_decide() {
        let t = crate::make::data::from_rule("D5", None).unwrap();
        let crate::make::data::Points::Classes(points) = t.points else {
            panic!("D5 has classes")
        };
        let biased = crate::make::fault::plant(
            &t.reference,
            crate::make::fault::Fault::OutputBias { row: 0 },
        )
        .unwrap();
        let key: Vec<usize> = points.iter().map(|(_, y)| *y).collect();
        let ties = points
            .iter()
            .filter(|(x, _)| {
                let Outputs::Exact(o) =
                    crate::ground::net::evaluate(&biased, x, Mode::Exact).unwrap()
                else {
                    panic!("exact outputs")
                };
                let mut sorted = o.clone();
                sorted.sort_unstable();
                sorted[sorted.len() - 1] == sorted[sorted.len() - 2]
            })
            .count() as u64;
        assert!(ties > 0, "the planted bias makes ties");
        for net in [&t.reference, &biased] {
            let agree = points
                .iter()
                .filter(|(x, y)| decide(net, x).unwrap() == *y)
                .count() as u64;
            let mut before: Option<SelectiveLean> = None;
            for m in [Rational::ZERO, q(1, 4), Rational::ONE, q(4, 1)] {
                let replies: Vec<Reply> = points
                    .iter()
                    .map(|(x, _)| reply(net, x, &m, Mode::Exact).unwrap())
                    .collect();
                let s = selective_lean(&replies, &key).unwrap();
                assert_eq!(s.top_right, agree);
                assert_eq!(s.top_of, key.len() as u64);
                assert_eq!(s.asked_without_lean, 0);
                if m == Rational::ZERO {
                    assert_eq!(s.asked, s.asked_on_tie);
                    let expected = if std::ptr::eq(net, &biased) { ties } else { 0 };
                    assert_eq!(s.asked, expected);
                }
                if let Some(b) = before {
                    assert!(s.right <= b.right && s.wrong <= b.wrong);
                    assert!(s.asked_lean_right >= b.asked_lean_right);
                    assert!(s.asked - s.asked_lean_right >= b.asked - b.asked_lean_right);
                }
                before = Some(s);
            }
        }
    }

    #[test]
    fn a_fold_gives_the_list_form_however_the_items_are_split_and_merged() {
        let (replies, key) = mixed();
        let whole = selective_lean(&replies, &key).unwrap();
        let fold_of = |r: &[Reply], k: &[usize]| {
            let mut f = SelectiveLeanFold::new();
            for (r, k) in r.iter().zip(k) {
                f.add(*r, *k).unwrap();
            }
            f
        };
        let all = fold_of(&replies, &key);
        assert_eq!(all.items(), 9);
        assert_eq!(all.result().unwrap(), whole);
        for cut in 0..=replies.len() {
            let (mut a, b) = (
                fold_of(&replies[..cut], &key[..cut]),
                fold_of(&replies[cut..], &key[cut..]),
            );
            let mut b_then_a = b.clone();
            a.merge(&b).unwrap();
            b_then_a
                .merge(&fold_of(&replies[..cut], &key[..cut]))
                .unwrap();
            assert_eq!(a.result().unwrap(), whole, "cut at {cut}");
            assert_eq!(b_then_a.result().unwrap(), whole, "cut at {cut}");
        }
        let mut reversed: Vec<(Reply, usize)> = replies.iter().copied().zip(key.clone()).collect();
        reversed.reverse();
        let (r, k): (Vec<Reply>, Vec<usize>) = reversed.into_iter().unzip();
        assert_eq!(selective_lean(&r, &k).unwrap(), whole);
    }

    #[test]
    fn in_a_pair_nothing_is_never_right_and_what_it_touches_is_counted() {
        let key = [0, 0, 1, 1, 1, 0];
        let a = [
            ans(0),
            ask(Some(0), false),
            ans(1),
            Reply::Nothing,
            ans(0),
            ans(0),
        ];
        let b = [
            ask(None, false),
            ans(1),
            ans(1),
            ans(1),
            Reply::Nothing,
            Reply::Nothing,
        ];
        let graded = selective_lean_paired(&a, &b, &key, PairOrder::RightAskedWrong).unwrap();
        // Item by item: right against asked, asked against wrong, both right, nothing against
        // right, wrong against nothing, and right against nothing.
        assert_eq!((graded.wins, graded.losses, graded.items), (3, 1, 6));
        assert_eq!(
            (
                graded.wins_with_nothing,
                graded.losses_with_nothing,
                graded.items_with_nothing
            ),
            (1, 1, 3)
        );
        let plain = selective_lean_paired(&a, &b, &key, PairOrder::RightOrNot).unwrap();
        assert_eq!((plain.wins, plain.losses), (2, 1));
        assert_eq!(
            (
                plain.wins_with_nothing,
                plain.losses_with_nothing,
                plain.items_with_nothing
            ),
            (1, 1, 3)
        );
        for order in [PairOrder::RightAskedWrong, PairOrder::RightOrNot] {
            let all = selective_lean_paired(&a, &b, &key, order).unwrap();
            let keep: Vec<usize> = (0..key.len())
                .filter(|&i| a[i] != Reply::Nothing && b[i] != Reply::Nothing)
                .collect();
            let pick = |v: &[Reply]| keep.iter().map(|&i| v[i]).collect::<Vec<_>>();
            let keys: Vec<usize> = keep.iter().map(|&i| key[i]).collect();
            let apart = selective_lean_paired(&pick(&a), &pick(&b), &keys, order).unwrap();
            assert_eq!(apart.wins, all.wins - all.wins_with_nothing);
            assert_eq!(apart.losses, all.losses - all.losses_with_nothing);
            assert_eq!(apart.items, all.items - all.items_with_nothing);
            let never = [Reply::Nothing; 6];
            assert_eq!(
                selective_lean_paired(&never, &b, &key, order).unwrap().wins,
                0
            );
            assert_eq!(order.name().parse::<PairOrder>().unwrap(), order);
        }
    }

    #[test]
    fn without_nothing_the_graded_pair_is_the_selective_pair() {
        let a = [Some(0), None, Some(1), None, Some(0)];
        let b = [None, Some(1), Some(1), None, Some(1)];
        let key = [0, 0, 1, 1, 1];
        let lean = |v: &[Option<usize>]| -> Vec<Reply> {
            v.iter()
                .map(|x| x.map_or(ask(Some(1), false), Reply::Answer))
                .collect()
        };
        let p =
            selective_lean_paired(&lean(&a), &lean(&b), &key, PairOrder::RightAskedWrong).unwrap();
        assert_eq!((p.wins, p.losses), selective_paired(&a, &b, &key).unwrap());
        assert_eq!(p.items_with_nothing, 0);
    }

    #[test]
    fn what_the_lean_measures_refuse() {
        let (count, compare) = ("a lean count", "a lean comparison");
        assert_eq!(
            reason(selective_lean(&[], &[]), count),
            "there are no items"
        );
        assert_eq!(
            reason(selective_lean(&[ans(0)], &[0, 1]), count),
            "1 reply for 2 keys; each item has one of each"
        );
        assert_eq!(
            reason(selective_lean(&[ans(0), ask(None, true)], &[0, 1]), count),
            "reply 1: only an ask that leans can lean on a tie"
        );
        assert_eq!(
            reason(SelectiveLeanFold::new().result(), count),
            "there are no items"
        );
        assert_eq!(
            reason(SelectiveLeanFold::new().add(ask(None, true), 0), count),
            "only an ask that leans can lean on a tie"
        );
        let order = PairOrder::RightAskedWrong;
        assert_eq!(
            reason(selective_lean_paired(&[], &[], &[], order), compare),
            "there are no items"
        );
        assert_eq!(
            reason(
                selective_lean_paired(&[ans(0), ans(0)], &[ans(0)], &[0, 1], order),
                compare
            ),
            "2 replies and 1 reply for 2 keys; each item has one of each"
        );
        assert_eq!(
            reason(
                selective_lean_paired(&[ans(0)], &[ask(None, true)], &[0], order),
                compare
            ),
            "reply 0 of b: only an ask that leans can lean on a tie"
        );
        assert_eq!(
            reason("best".parse::<PairOrder>(), "a pair order"),
            "\"best\" is no pair order; the orders are right-asked-wrong and right-or-not"
        );
    }

    // ---- The counts as folds ----

    use crate::law::table::Keep;

    fn keep(text: &str) -> Keep {
        text.parse().unwrap()
    }

    /// Answers and abstentions against keys, with every outcome on every class.
    fn answers(n: usize) -> (Vec<Option<usize>>, Vec<Option<usize>>, Vec<usize>) {
        let key: Vec<usize> = (0..n).map(|i| (i / 2) % 3).collect();
        let a = (0..n)
            .map(|i| match i % 4 {
                0 => None,
                1 | 2 => Some(key[i]),
                _ => Some((key[i] + 1) % 3),
            })
            .collect();
        let b = (0..n)
            .map(|i| match i % 5 {
                0 => None,
                1 | 2 => Some(key[i]),
                _ => Some((key[i] + 2) % 3),
            })
            .collect();
        (a, b, key)
    }

    #[test]
    fn a_selective_fold_is_the_list_form_and_obeys_the_five_laws() {
        let (a, _, key) = answers(30);
        let whole = selective(&a, &key).unwrap();
        let mut one = SelectiveFold::new(Keep::All).unwrap();
        for (x, k) in a.iter().zip(&key) {
            one.add(*x, *k).unwrap();
        }
        assert_eq!(one.result().unwrap(), whole);
        assert_eq!((one.seen(), one.kept()), (30, 30));
        let mut block = SelectiveFold::new(Keep::All).unwrap();
        block.add_all(&a, &key).unwrap();
        assert_eq!(block.bytes(), one.bytes());
        for cut in [0, 11, 30] {
            let mut left = SelectiveFold::new(Keep::All).unwrap();
            left.add_all(&a[..cut], &key[..cut]).unwrap();
            let mut right = SelectiveFold::new(Keep::All).unwrap();
            right.add_all(&a[cut..], &key[cut..]).unwrap();
            let mut back = right.clone();
            back.merge(&left).unwrap();
            left.merge(&right).unwrap();
            assert_eq!(left.bytes(), one.bytes(), "cut at {cut}");
            assert_eq!(back.bytes(), one.bytes(), "cut at {cut}");
        }
        let mut resumed = SelectiveFold::read(&one.bytes()).unwrap();
        resumed.add_all(&a, &key).unwrap();
        one.add_all(&a, &key).unwrap();
        assert_eq!(resumed.digest(), one.digest());
    }

    #[test]
    fn a_selective_fold_filters_on_form_outcome_and_class() {
        let (a, _, key) = answers(30);
        let pick = |want: &dyn Fn(Option<usize>, usize) -> bool| {
            let (x, k): (Vec<Option<usize>>, Vec<usize>) = a
                .iter()
                .zip(&key)
                .filter(|(x, k)| want(**x, **k))
                .map(|(x, k)| (*x, *k))
                .unzip();
            selective(&x, &k).unwrap()
        };
        for (text, want) in [
            (
                "only class 2",
                &(|_, k: usize| k == 2) as &dyn Fn(Option<usize>, usize) -> bool,
            ),
            ("only form ask", &|x: Option<usize>, _| x.is_none()),
            ("only form answer", &|x: Option<usize>, _| x.is_some()),
            ("only outcome wrong", &|x: Option<usize>, k| {
                x.is_some_and(|c| c != k)
            }),
            ("only outcome right class 1", &|x: Option<usize>, k| {
                x == Some(k) && k == 1
            }),
        ] {
            let mut f = SelectiveFold::new(keep(text)).unwrap();
            f.add_all(&a, &key).unwrap();
            let want = pick(want);
            assert_eq!(f.result().unwrap(), want, "{text}");
            assert_eq!(f.seen(), 30);
            assert_eq!(f.kept(), want.right + want.wrong + want.asked, "{text}");
            assert_eq!(SelectiveFold::read(&f.bytes()).unwrap().bytes(), f.bytes());
        }
    }

    #[test]
    fn a_paired_fold_is_the_list_form() {
        let (a, b, key) = answers(40);
        let mut f = SelectivePairedFold::new(Keep::All).unwrap();
        for ((x, y), k) in a.iter().zip(&b).zip(&key) {
            f.add(*x, *y, *k).unwrap();
        }
        assert_eq!(f.result().unwrap(), selective_paired(&a, &b, &key).unwrap());
        let mut g = SelectivePairedFold::new(Keep::All).unwrap();
        g.add_all(&a[..13], &b[..13], &key[..13]).unwrap();
        let mut h = SelectivePairedFold::new(Keep::All).unwrap();
        h.add_all(&a[13..], &b[13..], &key[13..]).unwrap();
        h.merge(&g).unwrap();
        assert_eq!(h.bytes(), f.bytes());
        let mut ones = SelectivePairedFold::new(keep("only class 1")).unwrap();
        ones.add_all(&a, &b, &key).unwrap();
        let at: Vec<usize> = (0..40).filter(|&i| key[i] == 1).collect();
        let pick = |v: &[Option<usize>]| at.iter().map(|&i| v[i]).collect::<Vec<_>>();
        assert_eq!(
            ones.result().unwrap(),
            selective_paired(&pick(&a), &pick(&b), &vec![1; at.len()]).unwrap()
        );
        assert_eq!((ones.seen(), ones.kept()), (40, at.len() as u64));
        let mut resumed = SelectivePairedFold::read(&ones.bytes()).unwrap();
        resumed.add_all(&a, &b, &key).unwrap();
        ones.add_all(&a, &b, &key).unwrap();
        assert_eq!(resumed.bytes(), ones.bytes());
    }

    #[test]
    fn a_lean_fold_keeps_a_policy_and_its_bytes() {
        let (replies, key) = mixed();
        let mut all = SelectiveLeanFold::new();
        all.add_all(&replies, &key).unwrap();
        assert_eq!(
            all,
            SelectiveLeanFold::keeping(Keep::All)
                .unwrap()
                .tap(&replies, &key)
        );
        assert_eq!((all.seen(), all.kept(), all.items()), (9, 9, 9));
        assert_eq!(all.keep(), &Keep::All);
        let b = all.bytes();
        assert_eq!(SelectiveLeanFold::read(&b).unwrap(), all);
        let mut asks = SelectiveLeanFold::keeping(keep("only form ask")).unwrap();
        asks.add_all(&replies, &key).unwrap();
        let (r, k): (Vec<Reply>, Vec<usize>) = replies
            .iter()
            .zip(&key)
            .filter(|(r, _)| r.form() == "ask")
            .map(|(r, k)| (*r, *k))
            .unzip();
        assert_eq!(asks.result().unwrap(), selective_lean(&r, &k).unwrap());
        assert_eq!((asks.seen(), asks.kept()), (9, 4));
        let mut nothing = SelectiveLeanFold::keeping(keep("only form nothing")).unwrap();
        nothing.add_all(&replies, &key).unwrap();
        assert_eq!(nothing.result().unwrap().nothing, 2);
        assert_eq!(
            reason(all.merge(&asks), "a lean count"),
            "the folds are declared differently"
        );
        let mut resumed = SelectiveLeanFold::read(&asks.bytes()).unwrap();
        resumed.add_all(&replies, &key).unwrap();
        asks.add_all(&replies, &key).unwrap();
        assert_eq!(resumed, asks);
    }

    impl SelectiveLeanFold {
        fn tap(mut self, r: &[Reply], k: &[usize]) -> Self {
            for (r, k) in r.iter().zip(k) {
                self.add(*r, *k).unwrap();
            }
            self
        }
    }

    #[test]
    fn what_the_count_folds_refuse() {
        let ops = ["a selective fold", "a selective pair fold", "a lean count"];
        let refusals = |text: &str| {
            let k = keep(text);
            [
                reason(SelectiveFold::new(k), ops[0]),
                reason(SelectivePairedFold::new(k), ops[1]),
                reason(SelectiveLeanFold::keeping(k), ops[2]),
            ]
        };
        assert_eq!(
            refusals("commonest 4"),
            ["it keeps all or only what matches, not commonest 4"; 3]
        );
        assert_eq!(
            refusals("last 9"),
            ["it keeps all or only what matches, not last 9"; 3]
        );
        assert_eq!(refusals("only role select"), ["its items carry no role"; 3]);
        assert_eq!(
            reason(SelectivePairedFold::new(keep("only outcome right")), ops[1]),
            "its items carry no outcome"
        );
        let mut f = SelectiveFold::new(Keep::All).unwrap();
        assert_eq!(reason(f.result(), ops[0]), "there are no items");
        assert_eq!(
            reason(f.add_all(&[Some(0)], &[0, 1]), ops[0]),
            "1 answer for 2 keys; each item has one of each"
        );
        let mut p = SelectivePairedFold::new(Keep::All).unwrap();
        assert_eq!(reason(p.result(), ops[1]), "there are no items");
        assert_eq!(
            reason(p.add_all(&[None], &[None, None], &[0]), ops[1]),
            "1 answer and 2 answers for 1 key; each item has one of each"
        );
        let mut lean = SelectiveLeanFold::new();
        assert_eq!(
            reason(lean.add_all(&[ans(0), ask(None, true)], &[0, 1]), ops[2]),
            "reply 1: only an ask that leans can lean on a tie"
        );
        assert_eq!(lean.seen(), 0, "a refused list adds nothing");
        assert_eq!(
            reason(
                SelectiveFold::read(b"record 4\nfold\n"),
                "a selective fold read from bytes"
            ),
            "its first field is not `record selective-fold`"
        );
        let text = String::from_utf8(SelectiveFold::new(Keep::All).unwrap().bytes()).unwrap();
        assert_eq!(
            text,
            "record 14\nselective-fold\nkeep 3\nall\nright 1\n0\nwrong 1\n0\nasked 1\n0\nseen 1\n0\n"
        );
        assert_eq!(
            reason(
                SelectiveFold::read(text.replace("seen 1\n0", "seen 1\n3").as_bytes()),
                "a selective fold read from bytes"
            ),
            "it counts 0 right, 0 wrong and 0 asked of 3 seen, keeping all"
        );
    }

    #[test]
    fn a_count_folds_memory_does_not_grow_with_the_stream() {
        let (a, b, key) = answers(300);
        let (replies, rkey) = mixed();
        let mut s = SelectiveFold::new(keep("only class 1")).unwrap();
        let mut p = SelectivePairedFold::new(Keep::All).unwrap();
        let mut l = SelectiveLeanFold::new();
        let mut sizes = std::collections::BTreeSet::new();
        for _ in 0..100 {
            s.add_all(&a, &key).unwrap();
            p.add_all(&a, &b, &key).unwrap();
            l.add_all(&replies, &rkey).unwrap();
            let n = |b: Vec<u8>| crate::ground::text::fields(&b).unwrap().len();
            sizes.insert((n(s.bytes()), n(p.bytes()), n(l.bytes())));
        }
        assert_eq!(sizes.into_iter().collect::<Vec<_>>(), [(6, 6, 10)]);
    }
}

#[cfg(test)]
mod two_way_and_permutation_tests {
    use super::*;

    fn q(n: i128, d: i128) -> Rational {
        Rational::new(n, d).unwrap()
    }

    fn ints(v: &[i128]) -> Vec<Rational> {
        v.iter().map(|x| Rational::integer(*x)).collect()
    }

    /// Fisher (1925), Table 44: rain at Richmond, hours (rows) by months (columns), as
    /// tests/stat-fisher-1925-table-44.txt holds it.
    const TABLE_44: &str = "
19 16 34 17 21 26 18 18 11 27 31 28
        27 16 32 21 18 25 17 24 14 37 27 29
        27 19 27 22 21 31 15 32 16 36 27 33
        19 20 23 25 26 28 15 31 20 39 28 34
        23 18 23 19 28 31 23 23 16 42 28 31
        20 23 33 19 22 29 15 22 17 42 24 26
        20 22 35 25 19 33 15 18 20 36 19 23
        22 22 28 26 24 23 15 18 20 32 21 31
        22 20 25 21 24 28 11 22 16 35 24 28
        21 19 19 15 18 22 16 19 16 31 20 24
        17 19 23 18 26 25 17 13 14 33 22 21
        20 21 31 19 25 27 24 25 20 36 31 25
        16 18 35 28 23 32 24 25 18 29 29 28
        21 20 35 28 23 32 20 27 15 28 24 28
        17 18 39 32 22 27 25 30 20 28 31 32
        18 31 38 38 31 32 31 28 15 37 27 34
        26 29 37 30 22 32 24 31 20 38 24 38
        21 25 41 24 24 28 25 27 21 37 26 33
        26 18 35 25 23 30 25 27 20 36 26 31
        24 18 30 21 28 25 28 18 16 34 30 25
        23 20 27 23 18 21 25 20 14 35 27 39
        25 16 33 22 29 23 22 22 14 22 26 36
        22 15 33 18 24 23 21 19 11 31 28 28
        22 18 30 19 26 27 18 22 14 22 28 27
    ";

    fn table_44() -> Vec<Vec<Rational>> {
        TABLE_44
            .lines()
            .filter(|l| !l.trim().is_empty())
            .map(|l| {
                l.split_whitespace()
                    .map(|v| Rational::integer(v.parse().unwrap()))
                    .collect()
            })
            .collect()
    }

    #[test]
    fn fisher_table_45_from_his_table_44() {
        let t = two_way(&table_44()).unwrap();
        assert_eq!((t.rows, t.columns), (24, 12));
        // Table 45: months 6,568.58 on 11, hours 1,539.33 on 23, remainder 3,819.58 on 253,
        // total 11,927.50 on 287; the mean squares 597.144, 66.928 and 15.097.
        assert_eq!(t.ss_columns, q(78823, 12));
        assert_eq!(t.ss_rows, q(4618, 3));
        assert_eq!(t.ss_remainder, q(45835, 12));
        assert_eq!(t.ss_total, q(23855, 2));
        assert_eq!(
            (t.df_columns, t.df_rows, t.df_remainder, t.df_total),
            (11, 23, 253, 287)
        );
        assert_eq!(t.ms_columns, q(78823, 132));
        assert_eq!(t.ms_rows, q(4618, 69));
        assert_eq!(t.ms_remainder, q(45835, 3036));
        assert_eq!(t.f_columns, Some(q(1812929, 45835)));
        assert_eq!(t.f_rows, Some(q(203192, 45835)));
        let printed = |r: &Rational, places: i32| (r.to_f64() * 10f64.powi(places)).round();
        assert_eq!(printed(&t.ss_columns, 2), 656858.0);
        assert_eq!(printed(&t.ss_rows, 2), 153933.0);
        assert_eq!(printed(&t.ss_remainder, 2), 381958.0);
        assert_eq!(printed(&t.ms_columns, 3), 597144.0);
        assert_eq!(printed(&t.ms_rows, 3), 66928.0);
        assert_eq!(printed(&t.ms_remainder, 3), 15097.0);
    }

    #[test]
    fn a_two_way_table_by_hand() {
        // [[1, 2], [3, 5]]: G = 11, G²/N = 121/4; total 39 − 121/4 = 35/4; rows (9 + 64)/2 −
        // 121/4 = 25/4; columns (16 + 49)/2 − 121/4 = 9/4; remainder 1/4, each on 1.
        let t = two_way(&[ints(&[1, 2]), ints(&[3, 5])]).unwrap();
        assert_eq!(
            (t.ss_total, t.ss_rows, t.ss_columns, t.ss_remainder),
            (q(35, 4), q(25, 4), q(9, 4), q(1, 4))
        );
        assert_eq!((t.f_rows, t.f_columns), (Some(q(25, 1)), Some(q(9, 1))));
        // An additive table leaves no remainder, and no ratio.
        let a = two_way(&[ints(&[1, 2]), ints(&[3, 4])]).unwrap();
        assert_eq!(
            (a.ss_remainder, a.f_rows, a.f_columns),
            (Rational::ZERO, None, None)
        );
        // Fractions stay exact: [[1/3, 1/2], [1/5, −7/2]], from the means. The grand mean is
        // −37/60, the rows' 5/12 and −33/20, the columns' 4/15 and −3/2. SS_rows = 2((31/30)² +
        // (31/30)²) = 961/225, SS_columns = 2((53/60)² + (53/60)²) = 2809/900, and each cell's
        // interaction y − row mean − column mean + grand mean is ±29/30, so the remainder is
        // 4(29/30)² = 841/225.
        let f = two_way(&[vec![q(1, 3), q(1, 2)], vec![q(1, 5), q(-7, 2)]]).unwrap();
        assert_eq!(
            (f.ss_rows, f.ss_columns, f.ss_remainder),
            (q(961, 225), q(2809, 900), q(841, 225))
        );
    }

    #[test]
    fn the_fold_is_the_same_in_any_order_and_any_split() {
        let rows = table_44();
        let whole = {
            let mut f = TwoWayFold::new(12).unwrap();
            for r in &rows {
                f.add_row(r).unwrap();
            }
            f
        };
        let mut reversed = TwoWayFold::new(12).unwrap();
        for r in rows.iter().rev() {
            reversed.add_row(r).unwrap();
        }
        assert_eq!(reversed, whole);
        for cut in [0, 1, 7, 23, 24] {
            let (mut a, mut b) = (TwoWayFold::new(12).unwrap(), TwoWayFold::new(12).unwrap());
            for r in &rows[..cut] {
                a.add_row(r).unwrap();
            }
            for r in &rows[cut..] {
                b.add_row(r).unwrap();
            }
            let mut ab = a.clone();
            ab.merge(&b).unwrap();
            b.merge(&a).unwrap();
            assert_eq!(ab, whole);
            assert_eq!(b, whole);
        }
        assert_eq!(whole.result().unwrap(), two_way(&rows).unwrap());
        assert_eq!((whole.rows(), whole.columns()), (24, 12));
        assert_eq!(whole.column_sums()[0], Rational::integer(518));
        // Three parts of signed fractions, merged in every order and grouping.
        let mut rng = Seed(1923).stream("two-way");
        let mut draw = |n: u64| rng.below(n).unwrap() as i128;
        let fractions: Vec<Vec<Rational>> = (0..9)
            .map(|_| (0..4).map(|_| q(draw(41) - 20, 1 + draw(6))).collect())
            .collect();
        let part = |rows: &[Vec<Rational>]| {
            let mut f = TwoWayFold::new(4).unwrap();
            for r in rows {
                f.add_row(r).unwrap();
            }
            f
        };
        let parts = [
            part(&fractions[..2]),
            part(&fractions[2..6]),
            part(&fractions[6..]),
        ];
        let all = part(&fractions);
        for order in [
            [0, 1, 2],
            [0, 2, 1],
            [1, 0, 2],
            [1, 2, 0],
            [2, 0, 1],
            [2, 1, 0],
        ] {
            let mut left = parts[order[0]].clone();
            left.merge(&parts[order[1]]).unwrap();
            left.merge(&parts[order[2]]).unwrap();
            assert_eq!(left, all);
            let mut right = parts[order[1]].clone();
            right.merge(&parts[order[2]]).unwrap();
            let mut grouped = parts[order[0]].clone();
            grouped.merge(&right).unwrap();
            assert_eq!(grouped, all);
        }
    }

    #[test]
    fn the_two_way_analysis_refuses() {
        let outside = |r: Result<TwoWay, Error>| matches!(r, Err(Error::OutsideDomain { .. }));
        assert!(matches!(
            TwoWayFold::new(0),
            Err(Error::OutsideDomain { .. })
        ));
        assert!(outside(two_way(&[])));
        assert!(outside(two_way(&[ints(&[1, 2])])));
        assert!(outside(two_way(&[ints(&[1]), ints(&[2])])));
        assert!(outside(two_way(&[ints(&[1, 2]), ints(&[3])])));
        assert!(matches!(
            TwoWayFold::new(usize::MAX),
            Err(Error::Overflow { .. })
        ));
        let mut f = TwoWayFold::new(2).unwrap();
        f.add_row(&ints(&[1, 2])).unwrap();
        let before = f.clone();
        assert!(matches!(
            f.add_row(&ints(&[1, 2, 3])),
            Err(Error::OutsideDomain { .. })
        ));
        assert!(matches!(
            f.merge(&TwoWayFold::new(3).unwrap()),
            Err(Error::OutsideDomain { .. })
        ));
        let max = Rational::integer(i128::MAX);
        assert!(matches!(
            f.add_row(&[max, max]),
            Err(Error::Overflow { .. })
        ));
        assert_eq!(f, before);
        // A late step: the second row of 2^63 passes the column sums, then its square leaves i128.
        let big = [Rational::integer(1 << 63), Rational::ZERO];
        let mut late = TwoWayFold::new(2).unwrap();
        late.add_row(&big).unwrap();
        let kept = late.clone();
        assert!(matches!(late.add_row(&big), Err(Error::Overflow { .. })));
        assert_eq!(late, kept);
        // result(): rows of ±2^62 hold, but the columns' squares sum to 2^127.
        let half = Rational::integer(1 << 62);
        let mut wide = TwoWayFold::new(2).unwrap();
        for _ in 0..2 {
            wide.add_row(&[half, half.checked_neg().unwrap()]).unwrap();
        }
        assert!(matches!(wide.result(), Err(Error::Overflow { .. })));
        let mut g = TwoWayFold::new(2).unwrap();
        // 2^63 squared is 2^126; two of them leave i128.
        g.add_row(&[Rational::integer(1 << 63), Rational::ZERO])
            .unwrap();
        let held = g.clone();
        assert!(matches!(g.merge(&held), Err(Error::Overflow { .. })));
        assert_eq!(g, held);
    }

    #[test]
    fn every_arrangement_but_the_identity_in_order() {
        let p = Permutations::new(&[3], 5, Seed(1), "perm").unwrap();
        assert!(p.exhaustive());
        assert_eq!((p.count(), p.total(), p.units()), (5, Some(6), 3));
        let all: Vec<Vec<usize>> = (0..5).map(|k| p.arrangement(k).unwrap()).collect();
        assert_eq!(all, [[0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]]);
        let two = Permutations::new(&[2, 2], 3, Seed(1), "perm").unwrap();
        let all: Vec<Vec<usize>> = (0..3).map(|k| two.arrangement(k).unwrap()).collect();
        assert_eq!(all, [[0, 1, 3, 2], [1, 0, 2, 3], [1, 0, 3, 2]]);
        // Blocks of 3 and 2: the first block slowest, each in lexicographic order.
        let mixed = Permutations::new(&[3, 2], 11, Seed(1), "perm").unwrap();
        let firsts = [
            [0, 1, 2],
            [0, 2, 1],
            [1, 0, 2],
            [1, 2, 0],
            [2, 0, 1],
            [2, 1, 0],
        ];
        let mut want = Vec::new();
        for a in firsts {
            for b in [[3, 4], [4, 3]] {
                want.push(vec![a[0], a[1], a[2], b[0], b[1]]);
            }
        }
        let got: Vec<Vec<usize>> = (0..11).map(|k| mixed.arrangement(k).unwrap()).collect();
        assert_eq!(got, want[1..]);
        // Blocks of 4, 1 and 3: 4!·1!·3! = 144, each arrangement once, within its blocks.
        let p = Permutations::new(&[4, 1, 3], 143, Seed(1), "perm").unwrap();
        assert_eq!((p.count(), p.exhaustive()), (143, true));
        let mut seen = std::collections::BTreeSet::new();
        seen.insert((0..8).collect::<Vec<usize>>());
        for k in 0..143 {
            let a = p.arrangement(k).unwrap();
            assert!(a[..4].iter().all(|u| *u < 4) && a[4] == 4 && a[5..].iter().all(|u| *u > 4));
            assert!(seen.insert(a));
        }
        assert_eq!(seen.len(), 144);
        // One unit in every block: only the identity, so nothing to judge, and p = 1.
        let one = Permutations::new(&[1, 1], 10, Seed(1), "perm").unwrap();
        assert_eq!((one.count(), one.exhaustive()), (0, true));
        assert_eq!(one.p_value(&Rational::ZERO, &[]).unwrap().p, Rational::ONE);
    }

    #[test]
    fn drawn_arrangements_stay_in_their_blocks_and_replay() {
        let p = Permutations::new(&[5, 5], 50, Seed(7), "perm").unwrap();
        assert_eq!(
            (p.count(), p.exhaustive(), p.total()),
            (50, false, Some(14400))
        );
        let first: Vec<Vec<usize>> = (0..50).map(|k| p.arrangement(k).unwrap()).collect();
        for a in &first {
            let mut left = a[..5].to_vec();
            let mut right = a[5..].to_vec();
            left.sort_unstable();
            right.sort_unstable();
            assert_eq!((left, right), ((0..5).collect(), (5..10).collect()));
        }
        // Each is dealt alone: backwards, or by a copy, the same.
        let again = Permutations::new(&[5, 5], 50, Seed(7), "perm").unwrap();
        for k in (0..50).rev() {
            assert_eq!(again.arrangement(k).unwrap(), first[k]);
        }
        let distinct: std::collections::BTreeSet<_> = first.iter().collect();
        assert!(distinct.len() > 45);
        // Arrangement k depends on the seed, the name and k, not on how many are drawn.
        let more = Permutations::new(&[5, 5], 80, Seed(7), "perm").unwrap();
        for (k, a) in first.iter().enumerate() {
            assert_eq!(&more.arrangement(k).unwrap(), a);
        }
        let other = Permutations::new(&[5, 5], 50, Seed(8), "perm").unwrap();
        let renamed = Permutations::new(&[5, 5], 50, Seed(7), "other").unwrap();
        for moved in [other, renamed] {
            let differ = (0..50)
                .filter(|k| moved.arrangement(*k).unwrap() != first[*k])
                .count();
            assert!(differ > 45, "{differ} of 50 differ");
        }
        // Past u128, the total is None and the test is drawn; a block of 2^60 units stops the
        // factorials at 35, and its arrangement, past what memory can hold, is refused.
        let huge = Permutations::new(&[1 << 60], 1, Seed(7), "perm").unwrap();
        assert_eq!(huge.total(), None);
        assert!(matches!(huge.arrangement(0), Err(Error::Overflow { .. })));
        let big = Permutations::new(&[40], 3, Seed(7), "perm").unwrap();
        assert_eq!(
            (big.total(), big.exhaustive(), big.count()),
            (None, false, 3)
        );
        assert_eq!(big.arrangement(2).unwrap().len(), 40);
    }

    #[test]
    fn the_exhaustive_p_value_is_exact() {
        // For every arrangement σ taken as the observed one, p(σ) = #{π: T(π) ≥ T(σ)}/N, and
        // for every α, #{σ: p(σ) ≤ α} ≤ αN: the test's size is never above α.
        let y = ints(&[3, -1, 4, 1, -5, 9]);
        let w = ints(&[2, 7, 1, 8, 2, 8]);
        let blocks = [3, 3];
        let p = Permutations::new(&blocks, 100, Seed(3), "perm").unwrap();
        assert_eq!((p.count(), p.exhaustive()), (35, true));
        let stat = |order: &[usize]| -> Rational {
            order.iter().enumerate().fold(Rational::ZERO, |a, (i, u)| {
                a.checked_add(&w[i].checked_mul(&y[*u]).unwrap()).unwrap()
            })
        };
        let mut every: Vec<Vec<usize>> = vec![(0..6).collect()];
        every.extend((0..35).map(|k| p.arrangement(k).unwrap()));
        let mut ps = Vec::new();
        for sigma in &every {
            let observed = stat(sigma);
            let compose = |pi: &[usize]| -> Vec<usize> { pi.iter().map(|u| sigma[*u]).collect() };
            let ts: Vec<Rational> = (0..35)
                .map(|k| stat(&compose(&p.arrangement(k).unwrap())))
                .collect();
            let v = p.p_value(&observed, &ts).unwrap();
            let direct = every.iter().filter(|pi| stat(pi) >= observed).count();
            assert_eq!(v.p, q(direct as i128, 36));
            assert!(v.exact && v.arrangements == 35);
            ps.push(v.p);
        }
        for a in 1..=36 {
            let alpha = q(a, 36);
            assert!(ps.iter().filter(|p| **p <= alpha).count() as i128 <= a);
        }
        // Blocks of 2, 3 and 1, and the sum of squared gaps to a target, with many ties.
        let target = ints(&[0, 1, 0, 2, 2, 1]);
        let p = Permutations::new(&[2, 3, 1], 11, Seed(3), "perm").unwrap();
        assert_eq!((p.count(), p.exhaustive()), (11, true));
        let gap = |order: &[usize]| -> Rational {
            order.iter().enumerate().fold(Rational::ZERO, |a, (i, u)| {
                let d = target[i].checked_sub(&y[*u]).unwrap();
                a.checked_add(&d.checked_mul(&d).unwrap()).unwrap()
            })
        };
        let mut every: Vec<Vec<usize>> = vec![(0..6).collect()];
        every.extend((0..11).map(|k| p.arrangement(k).unwrap()));
        for sigma in &every {
            let observed = gap(sigma);
            let ts: Vec<Rational> = (0..11)
                .map(|k| {
                    let pi = p.arrangement(k).unwrap();
                    gap(&pi.iter().map(|u| sigma[*u]).collect::<Vec<_>>())
                })
                .collect();
            let direct = every.iter().filter(|pi| gap(pi) >= observed).count();
            assert_eq!(p.p_value(&observed, &ts).unwrap().p, q(direct as i128, 12));
        }
    }

    #[test]
    fn a_drawn_p_value_never_reaches_zero_and_ties_count() {
        let p = Permutations::new(&[6], 9, Seed(5), "perm").unwrap();
        assert!(!p.exhaustive());
        let ts = ints(&[1, 2, 3, 3, 3, 4, 0, -1, 5]);
        let v = p.p_value(&Rational::integer(3), &ts).unwrap();
        assert_eq!(
            (v.extreme, v.arrangements, v.p, v.exact),
            (5, 9, q(6, 10), false)
        );
        let none = p.p_value(&Rational::integer(100), &ts).unwrap();
        assert_eq!(none.p, q(1, 10));
    }

    #[test]
    fn fishers_months_against_their_arrangements_within_hours() {
        // The months' sum of squares against 99 arrangements of the months within each hour:
        // none reaches it, so p = 1/100.
        let rows = table_44();
        let observed = two_way(&rows).unwrap().ss_columns;
        let p = Permutations::new(&[12; 24], 99, Seed(1925), "stat.fisher").unwrap();
        assert!(!p.exhaustive());
        let flat: Vec<&Rational> = rows.iter().flatten().collect();
        let ts: Vec<Rational> = (0..99)
            .map(|k| {
                let order = p.arrangement(k).unwrap();
                let mut f = TwoWayFold::new(12).unwrap();
                for r in order.chunks(12) {
                    let row: Vec<Rational> = r.iter().map(|u| *flat[*u]).collect();
                    f.add_row(&row).unwrap();
                }
                let t = f.result().unwrap();
                // Rows keep their sums, so only the columns' part moves.
                assert_eq!(t.ss_rows, q(4618, 3));
                t.ss_columns
            })
            .collect();
        let v = p.p_value(&observed, &ts).unwrap();
        assert_eq!((v.extreme, v.p), (0, q(1, 100)));
    }

    #[test]
    fn the_permutation_test_refuses() {
        let outside =
            |r: Result<Permutations, Error>| matches!(r, Err(Error::OutsideDomain { .. }));
        assert!(outside(Permutations::new(&[], 5, Seed(1), "p")));
        assert!(outside(Permutations::new(&[3, 0], 5, Seed(1), "p")));
        assert!(outside(Permutations::new(&[3], 0, Seed(1), "p")));
        assert!(matches!(
            Permutations::new(&[usize::MAX, 1], 5, Seed(1), "p"),
            Err(Error::Overflow { .. })
        ));
        let p = Permutations::new(&[3], 5, Seed(1), "p").unwrap();
        assert!(matches!(p.arrangement(5), Err(Error::OutsideDomain { .. })));
        assert!(matches!(
            p.p_value(&Rational::ZERO, &ints(&[1, 2])),
            Err(Error::OutsideDomain { .. })
        ));
    }
}

#[cfg(test)]
mod inter_coder_tests {
    use super::*;

    fn q(n: i128, d: i128) -> Rational {
        Rational::new(n, d).unwrap()
    }

    /// Artstein & Poesio (2008), Table 4: two coders, three categories (Statement, Info-Request,
    /// Check), 100 utterances; rows are coder B's category, columns coder A's.
    const TABLE_4: [[u64; 3]; 3] = [[46, 6, 0], [0, 32, 0], [0, 6, 10]];

    fn table_4() -> InterCoderFold {
        let mut f = InterCoderFold::new(3).unwrap();
        for (b, row) in TABLE_4.iter().enumerate() {
            for (a, n) in row.iter().enumerate() {
                f.add_count(a, b, *n).unwrap();
            }
        }
        f
    }

    #[test]
    fn artstein_and_poesio_table_4_exactly() {
        let f = table_4();
        assert_eq!((f.items(), f.agreed(), f.categories()), (100, 88, 3));
        assert_eq!(f.first_counts(), [46, 44, 10]);
        assert_eq!(f.second_counts(), [52, 32, 16]);
        let t = f.result().unwrap();
        assert_eq!((t.items, t.agreed), (100, 88));
        assert_eq!(t.observed, q(22, 25));
        assert_eq!(t.cohen_expected, q(99, 250)); // 0.396
        assert_eq!(t.cohen_kappa, q(121, 151)); // ≈ 0.8013
        assert_eq!(t.scott_expected, q(2007, 5000)); // 0.4014
        assert_eq!(t.scott_pi, q(2393, 2993)); // ≈ 0.7995
                                               // The same items as two lists of labels, and with the coders swapped.
        let (mut first, mut second) = (Vec::new(), Vec::new());
        for (b, row) in TABLE_4.iter().enumerate() {
            for (a, n) in row.iter().enumerate() {
                for _ in 0..*n {
                    first.push(a);
                    second.push(b);
                }
            }
        }
        assert_eq!(inter_coder(&first, &second, 3).unwrap(), t);
        let swapped = inter_coder(&second, &first, 3).unwrap();
        assert_eq!(
            (swapped.cohen_kappa, swapped.scott_pi),
            (t.cohen_kappa, t.scott_pi)
        );
    }

    #[test]
    fn a_small_table_by_hand() {
        // N = 4, D = 3, first [2, 2], second [1, 3]: κ = (12 − 8)/(16 − 8), π = (48 − 34)/(64 − 34).
        let t = inter_coder(&[0, 0, 1, 1], &[0, 1, 1, 1], 2).unwrap();
        assert_eq!((t.items, t.agreed), (4, 3));
        assert_eq!(t.observed, q(3, 4));
        assert_eq!(t.cohen_expected, q(1, 2));
        assert_eq!(t.cohen_kappa, q(1, 2));
        assert_eq!(t.scott_expected, q(17, 32));
        assert_eq!(t.scott_pi, q(7, 15));
        // One coder in one category, the other not: κ is exactly 0, with no special case.
        let t = inter_coder(&[0, 0, 0, 0, 0], &[0, 0, 1, 0, 1], 2).unwrap();
        assert_eq!(t.cohen_kappa, Rational::ZERO);
        assert_eq!(t.scott_pi, q(-1, 4));
        // Every item agreed, over two categories: both are 1.
        let t = inter_coder(&[0, 1, 1], &[0, 1, 1], 2).unwrap();
        assert_eq!((t.cohen_kappa, t.scott_pi), (Rational::ONE, Rational::ONE));
        // Always disagreeing, with equal margins: both are −1.
        let t = inter_coder(&[0, 1], &[1, 0], 2).unwrap();
        assert_eq!(
            (t.cohen_kappa, t.scott_pi),
            (Rational::integer(-1), Rational::integer(-1))
        );
    }

    #[test]
    fn the_laws_over_many_tables() {
        // xorshift64, so the tables are the same on every run.
        let mut s: u64 = 0x9E37_79B9_7F4A_7C15;
        let mut next = |m: u64| {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            s % m
        };
        let mut checked = 0;
        for _ in 0..3000 {
            let k = 1 + next(5) as usize;
            let n = 1 + next(30) as usize;
            let first: Vec<usize> = (0..n).map(|_| next(k as u64) as usize).collect();
            let second: Vec<usize> = (0..n).map(|_| next(k as u64) as usize).collect();
            let Ok(t) = inter_coder(&first, &second, k) else {
                // Refused only where every label of both coders is one category.
                let c = first[0];
                assert!(first.iter().chain(&second).all(|x| *x == c));
                continue;
            };
            checked += 1;
            let agreed = first.iter().zip(&second).filter(|(a, b)| a == b).count();
            assert_eq!(t.observed, q(agreed as i128, n as i128));
            assert!(t.scott_pi <= t.cohen_kappa, "π ≤ κ");
            assert!(t.scott_expected >= t.cohen_expected);
            for v in [t.cohen_kappa, t.scott_pi] {
                assert!(v >= Rational::integer(-1) && v <= Rational::ONE);
            }
            let swapped = inter_coder(&second, &first, k).unwrap();
            assert_eq!(swapped.cohen_kappa, t.cohen_kappa);
            assert_eq!(swapped.scott_pi, t.scott_pi);
            // Equal margins make the two the same.
            let (mut sa, mut sb) = (first.clone(), second.clone());
            sa.sort_unstable();
            sb.sort_unstable();
            if sa == sb {
                assert_eq!(t.cohen_kappa, t.scott_pi);
            }
            // Folded in two parts and merged, in either order, it is the one pass.
            let cut = next(n as u64 + 1) as usize;
            let mut left = InterCoderFold::new(k).unwrap();
            left.add_all(&first[..cut], &second[..cut]).unwrap();
            let mut right = InterCoderFold::new(k).unwrap();
            right.add_all(&first[cut..], &second[cut..]).unwrap();
            let mut lr = left.clone();
            lr.merge(&right).unwrap();
            right.merge(&left).unwrap();
            assert_eq!(lr, right);
            assert_eq!(lr.result().unwrap(), t);
        }
        // One table in five has one category, which is always refused.
        assert!(checked > 2000, "{checked}");
    }

    #[test]
    fn the_refusals_count_their_categories_in_plain_words() {
        let reason = |r: Result<(), Error>| match r {
            Err(Error::OutsideDomain { reason, .. }) => reason,
            other => panic!("{other:?}"),
        };
        let mut one = InterCoderFold::new(1).unwrap();
        let mut two = InterCoderFold::new(2).unwrap();
        let three = InterCoderFold::new(3).unwrap();
        let said = reason(one.add(1, 0));
        assert!(
            said.contains("the label 1 is past the 1 category"),
            "{said}"
        );
        let said = reason(two.add(0, 2));
        assert!(
            said.contains("the label 2 is past the 2 categories"),
            "{said}"
        );
        let said = reason(two.merge(&three));
        assert!(
            said.contains("a fold of 3 categories merged into one of 2 categories"),
            "{said}"
        );
        let said = reason(two.merge(&one));
        assert!(
            said.contains("a fold of 1 category merged into one of 2 categories"),
            "{said}"
        );
    }

    #[test]
    fn the_agreement_refuses() {
        let outside = |r: Result<InterCoder, Error>| matches!(r, Err(Error::OutsideDomain { operation, .. }) if operation == INTER_CODER);
        assert!(matches!(
            InterCoderFold::new(0),
            Err(Error::OutsideDomain { .. })
        ));
        assert!(matches!(
            InterCoderFold::new(usize::MAX),
            Err(Error::Overflow { .. })
        ));
        // No items, and the 0/0: every label of both coders one category.
        assert!(outside(InterCoderFold::new(2).unwrap().result()));
        assert!(outside(inter_coder(&[], &[], 2)));
        assert!(outside(inter_coder(&[1, 1, 1], &[1, 1, 1], 2)));
        assert!(outside(inter_coder(&[0], &[0], 1)));
        let Err(Error::OutsideDomain { reason, .. }) = inter_coder(&[1, 1], &[1, 1], 3) else {
            panic!("refused");
        };
        assert!(reason.contains("category 1"), "{reason}");
        // A label past the categories, or lists of different lengths, add nothing.
        let mut f = InterCoderFold::new(2).unwrap();
        f.add(0, 1).unwrap();
        let before = f.clone();
        assert!(matches!(f.add(2, 0), Err(Error::OutsideDomain { .. })));
        assert!(matches!(
            f.add_count(0, 2, 5),
            Err(Error::OutsideDomain { .. })
        ));
        assert!(matches!(
            f.add_all(&[0, 1], &[0]),
            Err(Error::OutsideDomain { .. })
        ));
        assert!(matches!(
            f.add_all(&[0, 1, 0], &[0, 1, 2]),
            Err(Error::OutsideDomain { .. })
        ));
        assert!(matches!(
            f.merge(&InterCoderFold::new(3).unwrap()),
            Err(Error::OutsideDomain { .. })
        ));
        assert!(outside(inter_coder(&[0, 1], &[0], 2)));
        assert_eq!(f, before);
        f.add_count(1, 1, 0).unwrap();
        assert_eq!(f, before);
    }

    #[test]
    fn the_extreme_counts_are_exact_or_refused_as_an_overflow() {
        let over = |r: Result<InterCoder, Error>| matches!(r, Err(Error::Overflow { operation }) if operation == INTER_CODER);
        let fold = |cells: &[(usize, usize, u64)]| {
            let mut f = InterCoderFold::new(2).unwrap();
            for (a, b, n) in cells {
                f.add_count(*a, *b, *n).unwrap();
            }
            f
        };
        // 2^62 items, agreed in two equal halves.
        let t = fold(&[(0, 0, 1 << 61), (1, 1, 1 << 61)]).result().unwrap();
        assert_eq!(t.items, 1 << 62);
        assert_eq!((t.cohen_expected, t.scott_expected), (q(1, 2), q(1, 2)));
        assert_eq!((t.cohen_kappa, t.scott_pi), (Rational::ONE, Rational::ONE));
        // Near 2^63 items with disagreement: every value reduced exactly on 128-bit magnitudes.
        let t = fold(&[
            (0, 0, (1 << 62) - 1),
            (1, 1, (1 << 61) + 5),
            (0, 1, (1 << 60) + 3),
            (1, 0, 7),
        ])
        .result()
        .unwrap();
        assert_eq!(
            (t.items, t.agreed),
            (8070450532247928846, 6917529027641081860)
        );
        assert_eq!(t.observed, q(3458764513820540930, 4035225266123964423));
        assert_eq!(
            t.cohen_expected,
            q(
                1234283138943136171402211392210899533,
                2326148992623602785652112887738531847
            )
        );
        assert_eq!(
            t.cohen_kappa,
            q(
                759558854734237642565185216637005237,
                1091865853680466614249901495527632314
            )
        );
        assert_eq!(
            t.scott_expected,
            q(
                8806135472075067682775534123404492829,
                16283042948365219499564790214169722929
            )
        );
        assert_eq!(
            t.scott_pi,
            q(
                5150758483666549014996242138530840561,
                7476907476290151816789256090765230100
            )
        );
        // 2^63 items: 4N² leaves 128 bits, so π's terms are refused.
        assert!(over(
            fold(&[(0, 0, 1 << 62), (1, 1, (1 << 62) - 1), (0, 1, 1)]).result()
        ));
        // u64::MAX items: refused, and one more item is refused by the fold, which keeps its count.
        let mut f = fold(&[(0, 0, 1 << 63), (1, 1, (1 << 63) - 1)]);
        assert_eq!(f.items(), u64::MAX);
        assert!(over(f.result()));
        let before = f.clone();
        assert!(matches!(f.add(1, 1), Err(Error::Overflow { .. })));
        assert!(matches!(
            f.add_count(0, 1, u64::MAX),
            Err(Error::Overflow { .. })
        ));
        assert!(matches!(f.add_all(&[0], &[0]), Err(Error::Overflow { .. })));
        assert!(matches!(f.merge(&before), Err(Error::Overflow { .. })));
        assert_eq!(f, before);
    }
}

#[cfg(test)]
mod segment_probes_tests {
    use super::*;

    fn q(n: i128, d: i128) -> Rational {
        Rational::new(n, d).unwrap()
    }

    /// Each probe counted by its definition: the boundaries among its gaps, one by one.
    fn by_definition(units: usize, r: &[usize], h: &[usize], k: usize) -> (u64, u64, u64) {
        let covered = |b: &[usize], i: usize| b.iter().filter(|&&g| i <= g && g < i + k).count();
        let (mut pk, mut wd) = (0, 0);
        for i in 0..units - k {
            let (a, b) = (covered(r, i), covered(h, i));
            pk += u64::from((a == 0) != (b == 0));
            wd += u64::from(a != b);
        }
        ((units - k) as u64, pk, wd)
    }

    fn counts(p: &SegmentProbes) -> (u64, u64, u64) {
        (p.probes, p.pk_penalties, p.window_diff_penalties)
    }

    /// Pevzner & Hearst's cases (their §2.1, §2.2): a missed boundary costs Pk k probes, and so does an
    /// added one far from the others; a near miss costs both as many probes as it is off, from
    /// each side; two boundaries where the reference has one are a WindowDiff penalty, not a Pk one.
    #[test]
    fn their_cases_by_hand() {
        let miss = segment_probes(10, &[4], &[], 2).unwrap();
        assert_eq!(counts(&miss), (8, 2, 2));
        assert_eq!((miss.pk, miss.window_diff), (q(1, 4), q(1, 4)));
        let added = segment_probes(10, &[], &[4], 2).unwrap();
        assert_eq!(counts(&added), (8, 2, 2));
        let near = segment_probes(10, &[4], &[5], 2).unwrap();
        assert_eq!(counts(&near), (8, 2, 2));
        let two = segment_probes(10, &[4], &[3, 5], 4).unwrap();
        assert_eq!(counts(&two), (6, 2, 4));
        assert_eq!((two.pk, two.window_diff), (q(1, 3), q(2, 3)));
    }

    /// Long segments: a missed boundary costs exactly k probes under Pk, wherever k is.
    #[test]
    fn a_missed_boundary_costs_k_probes() {
        for k in 1..=20 {
            let p = segment_probes(100, &[49], &[], k).unwrap();
            assert_eq!(counts(&p), (100 - k as u64, k as u64, k as u64), "k = {k}");
        }
    }

    /// The sweep equals the definition on seeded segmentations of every density, with the
    /// laws: penalties within the probes, Pk's within WindowDiff's, both 0 against itself, and
    /// the same either way round.
    #[test]
    fn the_sweep_is_the_definition() {
        let mut state = 0x9e37_79b9_7f4a_7c15_u64;
        let mut next = move || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        for _ in 0..3000 {
            let units = 2 + (next() % 40) as usize;
            let k = 1 + (next() % (units as u64 - 1)) as usize;
            let density = next() % 5;
            let mut draw = || {
                (0..units - 1)
                    .filter(|_| next() % 5 < density)
                    .collect::<Vec<usize>>()
            };
            let (r, h) = (draw(), draw());
            let p = segment_probes(units, &r, &h, k).unwrap();
            assert_eq!(
                counts(&p),
                by_definition(units, &r, &h, k),
                "{units} {k} {r:?} {h:?}"
            );
            assert!(
                p.pk_penalties <= p.window_diff_penalties && p.window_diff_penalties <= p.probes
            );
            assert_eq!(p.pk, q(p.pk_penalties as i128, p.probes as i128));
            assert_eq!(
                p.window_diff,
                q(p.window_diff_penalties as i128, p.probes as i128)
            );
            assert_eq!(
                counts(&segment_probes(units, &h, &r, k).unwrap()),
                counts(&p)
            );
            let same = segment_probes(units, &r, &r, k).unwrap();
            assert_eq!((same.pk_penalties, same.window_diff_penalties), (0, 0));
        }
    }

    /// The probe as long as it can be is one probe over every gap; with no boundaries on either
    /// side nothing is penalised.
    #[test]
    fn the_ends_of_k_and_of_the_boundaries() {
        assert_eq!(counts(&segment_probes(2, &[0], &[], 1).unwrap()), (1, 1, 1));
        assert_eq!(
            counts(&segment_probes(6, &[0, 4], &[2], 5).unwrap()),
            (1, 0, 1)
        );
        assert_eq!(counts(&segment_probes(6, &[], &[], 3).unwrap()), (3, 0, 0));
        // Boundaries at the first and the last gap.
        assert_eq!(
            counts(&segment_probes(8, &[0, 6], &[0, 6], 3).unwrap()),
            (5, 0, 0)
        );
        assert_eq!(
            counts(&segment_probes(8, &[0, 6], &[], 3).unwrap()),
            (5, 2, 2)
        );
    }

    /// A text of 2^60 units with a few boundaries costs what its boundaries cost, and gives what
    /// the definition gives for long segments.
    #[test]
    fn a_text_of_2_to_the_60_units() {
        let n = 1usize << 60;
        let p = segment_probes(n, &[10, n - 2], &[], 7).unwrap();
        assert_eq!(counts(&p), ((n - 7) as u64, 7 + 1, 7 + 1));
        let far = segment_probes(n, &[1 << 40], &[(1 << 40) + 3], 5).unwrap();
        assert_eq!(counts(&far), ((n - 5) as u64, 6, 6));
        assert_eq!(far.pk, q(6, (n - 5) as i128));
    }

    #[test]
    fn refusals() {
        let outside =
            |r: Result<SegmentProbes, Error>| matches!(r, Err(Error::OutsideDomain { .. }));
        assert!(outside(segment_probes(10, &[], &[], 0)));
        assert!(outside(segment_probes(10, &[], &[], 10)));
        assert!(outside(segment_probes(10, &[], &[], usize::MAX)));
        assert!(outside(segment_probes(0, &[], &[], 1)));
        assert!(outside(segment_probes(1, &[], &[], 1)));
        assert!(outside(segment_probes(10, &[9], &[], 2)));
        assert!(outside(segment_probes(10, &[], &[usize::MAX], 2)));
        assert!(outside(segment_probes(10, &[3, 3], &[], 2)));
        assert!(outside(segment_probes(10, &[], &[5, 4], 2)));
        assert!(segment_probes(10, &[8], &[0, 8], 9).is_ok());
        let Err(Error::OutsideDomain { reason, .. }) = segment_probes(10, &[2, 9], &[], 2) else {
            panic!("refused");
        };
        assert_eq!(
            reason,
            "a boundary at gap 9 of the reference; 10 units have gaps 0 to 8"
        );
    }
}

#[cfg(test)]
mod information_gain_tests {
    use super::*;
    use crate::ground::seed::{Seed, Stream};

    /// Shannon's entropy of counts in doubles, the reading a caller would make.
    fn entropy(c: &[u64]) -> f64 {
        let n: u64 = c.iter().sum();
        -c.iter()
            .filter(|&&x| x > 0)
            .map(|&x| x as f64 / n as f64 * (x as f64 / n as f64).log2())
            .sum::<f64>()
    }

    fn near(i: num::Interval, x: f64, width: f64) -> bool {
        i.lo() <= x + 1e-12 && x - 1e-12 <= i.hi() && i.hi() - i.lo() < width
    }

    /// Quinlan (1986), §4 on his Table 1: I = 0.940 bits; the gains of outlook, temperature,
    /// humidity and windy 0.246, 0.029, 0.151 and 0.048, each printed to three places by
    /// truncation; outlook chosen.
    #[test]
    fn quinlan_table_1() {
        let tables = [
            vec![vec![2, 3], vec![4, 0], vec![3, 2]],
            vec![vec![2, 2], vec![4, 2], vec![3, 1]],
            vec![vec![3, 4], vec![6, 1]],
            vec![vec![6, 2], vec![3, 3]],
        ];
        let printed = [0.246, 0.029, 0.151, 0.048];
        let gains: Vec<_> = tables
            .iter()
            .map(|t| information_gain(t).unwrap())
            .collect();
        for ((t, g), p) in tables.iter().zip(&gains).zip(printed) {
            let rows: f64 = t
                .iter()
                .map(|r| r.iter().sum::<u64>() as f64 / 14.0 * entropy(r))
                .sum();
            assert_eq!(g.items(), 14);
            assert!(near(g.prior(), entropy(&[9, 5]), 1e-9));
            assert!(near(g.posterior(), rows, 1e-9));
            assert!(near(g.gain(), entropy(&[9, 5]) - rows, 1e-9));
            assert!((g.gain().lo() - p) >= 0.0 && (g.gain().lo() - p) < 0.001);
            assert!(!g.is_zero());
        }
        assert!((gains[0].prior().lo() - 0.940).abs() < 0.001);
        let c = choose(&gains).unwrap().unwrap();
        assert_eq!((c.best(), c.multiplied()), (&[0][..], 0));
        // The order is the gains' order: outlook, humidity, windy, temperature.
        assert_eq!(gains[2].order(&gains[3]).unwrap(), Ordering::Greater);
        assert_eq!(gains[3].order(&gains[1]).unwrap(), Ordering::Greater);
        assert_eq!(gains[1].order(&gains[0]).unwrap(), Ordering::Less);
    }

    /// 4^4 · 3^3 = 3^3 · 2^2 · 2^2 · 2^2 · 2^2 = 6,912: a tie no fixed point can settle, given
    /// whole, and a tie of an attribute table with itself by rows reordered.
    #[test]
    fn exact_ties_are_given_whole() {
        let a = split_gain(&[4, 3, 1, 1, 1, 1]).unwrap();
        let b = split_gain(&[3, 2, 2, 2, 2]).unwrap();
        assert_eq!(a.order(&b).unwrap(), Ordering::Equal);
        assert_eq!(b.order(&a).unwrap(), Ordering::Equal);
        let c = choose(&[split_gain(&[5, 6]).unwrap(), a.clone(), b.clone()]).unwrap();
        assert_eq!(c.unwrap().best(), &[1, 2]);
        for f in [0, 1, 8, LOG2_FRAC_BITS] {
            assert_eq!(a.compare(&b, f).unwrap(), (Ordering::Equal, false));
        }
        // The same shares over twice the items are the same gain exactly, and so is the table
        // with its rows in the other order.
        let x = information_gain(&[vec![3, 1], vec![1, 3]]).unwrap();
        let y = information_gain(&[vec![6, 2], vec![2, 6]]).unwrap();
        assert_eq!(x.order(&y).unwrap(), Ordering::Equal);
        let z = information_gain(&[vec![1, 3], vec![3, 1]]).unwrap();
        assert_eq!(z.order(&x).unwrap(), Ordering::Equal);
    }

    /// The gain is 0 exactly when the value and the class are independent, and is then never
    /// chosen.
    #[test]
    fn zero_exactly_when_independent() {
        for t in [
            vec![vec![2, 4], vec![1, 2]],
            vec![vec![0, 0], vec![3, 5]],
            vec![vec![7]],
            vec![vec![3, 6, 9], vec![1, 2, 3], vec![0, 0, 0]],
        ] {
            let g = information_gain(&t).unwrap();
            assert!(g.is_zero(), "{t:?}");
            assert_eq!((g.gain().lo(), g.gain().hi()), (0.0, 0.0));
        }
        assert!(!information_gain(&[vec![2, 4], vec![1, 3]])
            .unwrap()
            .is_zero());
        assert!(split_gain(&[0, 9, 0]).unwrap().is_zero());
        assert!(!split_gain(&[1, 9]).unwrap().is_zero());
        let zero = split_gain(&[4]).unwrap();
        let some = split_gain(&[3, 1]).unwrap();
        assert_eq!(zero.order(&some).unwrap(), Ordering::Less);
        assert_eq!(some.order(&zero).unwrap(), Ordering::Greater);
        assert_eq!(zero.order(&zero.clone()).unwrap(), Ordering::Equal);
        assert_eq!(choose(&[zero.clone(), zero.clone()]).unwrap(), None);
        assert_eq!(choose(&[]).unwrap(), None);
        assert_eq!(choose(&[zero, some]).unwrap().unwrap().best(), &[1]);
        // A split of each item its own class is the table with a class for each item.
        let parts = [3u64, 1, 2];
        let mut table = vec![vec![0u64; 6]; 3];
        let mut item = 0;
        for (i, &n) in parts.iter().enumerate() {
            for _ in 0..n {
                table[i][item] = 1;
                item += 1;
            }
        }
        let (s, t) = (
            split_gain(&parts).unwrap(),
            information_gain(&table).unwrap(),
        );
        assert_eq!(s.order(&t).unwrap(), Ordering::Equal);
        assert_eq!(
            (s.prior(), s.posterior(), s.gain()),
            (t.prior(), t.posterior(), t.gain())
        );
    }

    /// `N · gain = log₂ R` with `R = N^N · Π c_ij^c_ij / (Π c_j^c_j · Π n_i^n_i)`, as a fraction
    /// of whole numbers, for tables small enough for `u128`.
    fn ratio(t: &[Vec<u64>]) -> (u128, u128) {
        let pw = |k: u64| (k as u128).pow(k as u32);
        let n: u64 = t.iter().flatten().sum();
        let (mut num, mut den) = (pw(n), 1u128);
        for row in t {
            den *= pw(row.iter().sum());
            for &c in row {
                num *= pw(c);
            }
        }
        for j in 0..t[0].len() {
            den *= pw(t.iter().map(|r| r[j]).sum());
        }
        (num, den)
    }

    fn table(rng: &mut Stream, n: u64) -> Vec<Vec<u64>> {
        let rows = 1 + rng.below(3).unwrap() as usize;
        let classes = 1 + rng.below(3).unwrap() as usize;
        let mut t = vec![vec![0u64; classes]; rows];
        for _ in 0..n {
            let (i, j) = (
                rng.below(rows as u64).unwrap(),
                rng.below(classes as u64).unwrap(),
            );
            t[i as usize][j as usize] += 1;
        }
        t
    }

    /// Every order against whole numbers multiplied out by hand, at every precision down to no
    /// binary places at all, where nearly every comparison falls through to the coprime base and
    /// the whole numbers; and choose against the orders.
    #[test]
    fn orders_agree_with_whole_numbers_at_every_precision() {
        let mut rng = Seed(65).stream("gain");
        let mut multiplied = 0;
        for round in 0..3000 {
            let same = round % 2 == 0;
            let n = 1 + rng.below(if same { 8 } else { 3 }).unwrap();
            let m = if same { n } else { 1 + rng.below(3).unwrap() };
            let (ta, tb) = (table(&mut rng, n), table(&mut rng, m));
            let (a, b) = (
                information_gain(&ta).unwrap(),
                information_gain(&tb).unwrap(),
            );
            // gain_a ? gain_b ⟺ R_a^m ? R_b^n, and R_a ? R_b when n = m.
            let ((na, da), (nb, db)) = (ratio(&ta), ratio(&tb));
            let (ra, rb) = if same {
                (na * db, nb * da)
            } else {
                (
                    na.pow(m as u32) * db.pow(n as u32),
                    nb.pow(n as u32) * da.pow(m as u32),
                )
            };
            let want = ra.cmp(&rb);
            assert_eq!(a.is_zero(), na == da, "{ta:?}");
            for f in [0, 1, 2, 5, LOG2_FRAC_BITS] {
                let (order, whole) = a.compare(&b, f).unwrap();
                assert_eq!(order, want, "{ta:?} {tb:?} at {f}");
                multiplied += usize::from(whole);
            }
            assert_eq!(a.order(&b).unwrap(), want);
            let c = choose(&[a.clone(), b.clone()]).unwrap();
            let expect: Option<Vec<usize>> = match (a.is_zero(), b.is_zero(), want) {
                (true, true, _) => None,
                (false, true, _) | (false, false, Ordering::Greater) => Some(vec![0]),
                (true, false, _) | (false, false, Ordering::Less) => Some(vec![1]),
                (false, false, Ordering::Equal) => Some(vec![0, 1]),
            };
            assert_eq!(c.clone().map(|c| c.best().to_vec()), expect);
            // The fold over the same gains, one at a time, is the same choice.
            let mut fold = ChoiceFold::new();
            for g in [&a, &b] {
                fold.add(g).unwrap();
            }
            assert_eq!((fold.choice(), fold.seen()), (c, 2));
            // The intervals hold the double reading.
            let x = (na as f64).log2() - (da as f64).log2();
            assert!(a.gain().lo() <= x / n as f64 + 1e-9 && x / n as f64 - 1e-9 <= a.gain().hi());
        }
        assert!(multiplied > 100, "{multiplied}");
    }

    #[test]
    fn a_coprime_base_factors_every_value() {
        let mut rng = Seed(66).stream("base");
        for _ in 0..300 {
            let k = 1 + rng.below(12).unwrap() as usize;
            let mut values: Vec<u64> = (0..k)
                .map(|_| {
                    let bits = 1 + rng.below(40).unwrap();
                    2 + rng.below(1 << bits).unwrap()
                })
                .collect();
            values.push(u64::MAX); // 3 · 5 · 17 · 257 · 641 · 65537 · 6700417
            values.push(1 << 63);
            let base = coprime_base(values.iter().copied());
            for (i, &p) in base.iter().enumerate() {
                assert!(p > 1);
                for &q in &base[i + 1..] {
                    assert_eq!(gcd64(p, q), 1, "{base:?}");
                }
            }
            for &v in &values {
                let mut terms = Logs::default();
                terms.add(v, 1).unwrap();
                let e = over_base(&terms, &base).unwrap();
                let mut back = 1u128;
                for (&q, &x) in base.iter().zip(&e) {
                    back *= (q as u128).pow(x as u32);
                }
                assert_eq!(back, v as u128);
            }
        }
    }

    #[test]
    fn whole_numbers_multiplied_out() {
        // 3^41 · 7^3 in words, against u128.
        let w = multiply_out([(3u64, 41u128), (7, 3)].into_iter());
        let want = 3u128.pow(41) * 343;
        assert_eq!(w, vec![want as u64, (want >> 64) as u64]);
        assert_eq!(multiply_out(std::iter::empty()), vec![1]);
        assert_eq!(cmp_words(&[0, 1], &[u64::MAX]), Ordering::Greater);
        assert_eq!(cmp_words(&[5, 2], &[6, 2]), Ordering::Less);
        assert_eq!(cmp_words(&[5, 2], &[5, 2]), Ordering::Equal);
        // The top word decides, whatever the lower ones say.
        assert_eq!(cmp_words(&[9, 1], &[0, 2]), Ordering::Less);
        // 3^(10^6) against 2^1,584,963: log₂ of the ratio is −0.5; no places settle nothing, and
        // the whole numbers would pass the limit.
        let mut t = Logs::default();
        t.add(3, 1_000_000).unwrap();
        t.add(2, -1_584_963).unwrap();
        assert!(matches!(sign(&t, 0), Err(Error::Overflow { .. })));
        assert_eq!(sign(&t, LOG2_FRAC_BITS).unwrap(), (Ordering::Less, false));
        // Below the limit, the same question is settled by multiplying out.
        let mut t = Logs::default();
        t.add(3, 12).unwrap();
        t.add(2, -19).unwrap(); // 531,441 against 524,288
        assert_eq!(sign(&t, 0).unwrap(), (Ordering::Greater, true));
        assert_eq!(sign(&t, 16).unwrap(), (Ordering::Greater, false));
    }

    #[test]
    fn refusals_and_extreme_counts() {
        let out = |r: Result<InformationGain, Error>| matches!(r, Err(Error::OutsideDomain { .. }));
        assert!(out(information_gain(&[])));
        assert!(out(information_gain(&[vec![]])));
        assert!(out(information_gain(&[vec![1, 2], vec![3]])));
        assert!(out(information_gain(&[vec![0, 0], vec![0, 0]])));
        assert!(out(split_gain(&[])));
        assert!(out(split_gain(&[0, 0])));
        let over = |r: Result<InformationGain, Error>| matches!(r, Err(Error::Overflow { .. }));
        assert!(over(information_gain(&[vec![u64::MAX, 1]])));
        assert!(over(information_gain(&[vec![u64::MAX], vec![1]])));
        assert!(over(information_gain(&[vec![u64::MAX, 0], vec![1, 0]])));
        assert!(over(split_gain(&[u64::MAX, 1])));
        // 2^64 − 1 items: a perfect split of two near-equal classes is one bit, less 2^-127.
        let half = 1u64 << 63;
        let g = information_gain(&[vec![half, 0], vec![0, half - 1]]).unwrap();
        assert_eq!(g.items(), u64::MAX);
        assert_eq!((g.posterior().lo(), g.posterior().hi()), (0.0, 0.0));
        assert!(g.gain().lo() <= 1.0 && g.gain().hi() >= 1.0 - 1e-12);
        assert!(g.gain().hi() - g.gain().lo() < 1e-9);
        assert!(g.prior() == g.gain());
        let s = split_gain(&[u64::MAX - 1, 1]).unwrap();
        assert!(!s.is_zero() && s.gain().lo() >= 0.0 && s.gain().hi() < 1e-13);
        assert!(split_gain(&[u64::MAX]).unwrap().is_zero());
        // Two items apart near 2^64: N · gain differs by about 65, but the fixed point's error
        // there is about 2^17, and the whole numbers would take about 2^70 bits: refused. At
        // 2^40 items the error is about 2^-6, and it is settled.
        let s2 = split_gain(&[u64::MAX - 2, 2]).unwrap();
        assert!(matches!(s.order(&s2), Err(Error::Overflow { .. })));
        assert!(matches!(
            choose(&[s.clone(), s2.clone()]),
            Err(Error::Overflow { .. })
        ));
        let mut fold = ChoiceFold::new();
        fold.add(&s).unwrap();
        let before = fold.clone();
        assert!(matches!(fold.add(&s2), Err(Error::Overflow { .. })));
        assert_eq!(fold, before);
        let near = |k: u64| split_gain(&[(1 << 40) - k, k]).unwrap();
        assert_eq!(near(1).order(&near(2)).unwrap(), Ordering::Less);
        // One bit exactly against one bit less about 2^-128: only whole numbers of about 2^70
        // bits could settle it, past the limit, so it is refused.
        let one = split_gain(&[1, 1]).unwrap();
        assert!(matches!(one.order(&g), Err(Error::Overflow { .. })));
        assert_eq!(
            one.order(&split_gain(&[1, 2]).unwrap()).unwrap(),
            Ordering::Greater
        );
    }

    /// A gain takes each distinct count's logarithm once, however many of its three intervals
    /// the count is in, and none of 1, whose logarithm is 0.
    #[test]
    fn a_gain_takes_one_logarithm_a_distinct_count() {
        // The gain built as `split_gain` and `information_gain` build it, each logarithm counted,
        // and the same gain as theirs.
        let taken = |parts: Parts, public: InformationGain| {
            let mut n = 0;
            let gain = InformationGain::with_logs(parts, |k| {
                n += 1;
                log2_whole(k, LOG2_FRAC_BITS)
            })
            .unwrap();
            assert_eq!(gain, public);
            (n, gain)
        };
        let split = |c: &[u64]| taken(split_parts(c).unwrap(), split_gain(c).unwrap());
        let table = |t: &[Vec<u64>]| taken(table_parts(t).unwrap(), information_gain(t).unwrap());
        // 15 items in parts 1 to 5: the counts 2, 3, 4, 5 and 15.
        let (n, gain) = split(&[1, 2, 3, 4, 5]);
        assert_eq!(n, 5);
        assert!(!gain.is_zero());
        // Quinlan's outlook: items 14, classes 9 and 5, rows 5, 4 and 5, cells 2, 3, 4, 0, 3 and 2.
        // 4 is a row and a cell, its terms cancelling: the counts 2, 3, 5, 9 and 14.
        assert_eq!(table(&[vec![2, 3], vec![4, 0], vec![3, 2]]).0, 5);
        // One part holds every item: the gain is 0, and 7 is taken once, for the prior and the
        // posterior.
        let (n, gain) = split(&[7]);
        assert_eq!((n, gain.is_zero()), (1, true));
        // The extremes: one item, whose every logarithm is 0, and the largest count.
        assert_eq!(split(&[1]).0, 0);
        assert_eq!(split(&[u64::MAX - 1, 1]).0, 2);
    }

    /// Each gain's prior, posterior and gain, every end a double's bits, at few counts, many and
    /// the largest, as Python and JavaScript pin them.
    #[test]
    fn the_intervals_in_bits_are_pinned_to_the_last_bit() {
        let (top, half) = (u64::MAX, 1u64 << 63);
        for (g, want) in [
            (
                split_gain(&[1, 2, 3, 4, 5]),
                [
                    0x400f_414f_db49_8220u64,
                    0x400f_414f_db49_8230,
                    0x3ffc_1f46_15f9_92d5,
                    0x3ffc_1f46_15f9_92e7,
                    0x4001_31ac_d04c_b8ac,
                    0x4001_31ac_d04c_b8c6,
                ],
            ),
            (
                information_gain(&[vec![2, 3], vec![4, 0], vec![3, 2]]),
                [
                    0x3fee_16d2_942c_1b46,
                    0x3fee_16d2_942c_1bc7,
                    0x3fe6_3172_b364_e764,
                    0x3fe6_3172_b364_e7ae,
                    0x3fcf_957f_831c_ce64,
                    0x3fcf_957f_831c_d18a,
                ],
            ),
            (
                split_gain(&[top - 1, 1]),
                [
                    0x404f_ffff_ffff_ffff,
                    0x4050_0000_0000_0001,
                    0x404f_ffff_ffff_ffff,
                    0x4050_0000_0000_0001,
                    0,
                    0x3d00_0200_0000_0000,
                ],
            ),
            (
                information_gain(&[vec![half, 0], vec![0, half - 1]]),
                [
                    0x3fef_ffff_ffff_ffd0,
                    0x3ff0_0000_0000_0018,
                    0,
                    0,
                    0x3fef_ffff_ffff_ffd0,
                    0x3ff0_0000_0000_0018,
                ],
            ),
        ] {
            let g = g.unwrap();
            let got = [g.prior(), g.posterior(), g.gain()].map(|i| [i.lo(), i.hi()]);
            let bits: Vec<u64> = got.as_flattened().iter().map(|x| x.to_bits()).collect();
            assert_eq!(bits, want);
        }
    }

    #[test]
    fn gains_apart_in_bits_are_ordered_whatever_their_counts() {
        // About one bit over 2^64 − 1 items against about 2^-59 bits over 2^64 − 2: scaled to
        // a common count, a coefficient passes i128, but the intervals in bits are apart.
        let half = 1u64 << 63;
        let one = split_gain(&[half, half - 1]).unwrap();
        let none = split_gain(&[1, u64::MAX - 2]).unwrap();
        assert!(one.gain().lo() > none.gain().hi());
        assert_eq!(one.order(&none).unwrap(), Ordering::Greater);
        assert_eq!(none.order(&one).unwrap(), Ordering::Less);
        let chosen = choose(&[none.clone(), one.clone()]).unwrap().unwrap();
        assert_eq!((chosen.best(), chosen.multiplied()), (&[1][..], 0));
        // One bit exactly, twice: intervals that only touch are no order, and the tie is given.
        let (a, b) = (split_gain(&[1, 1]).unwrap(), split_gain(&[2, 2]).unwrap());
        assert_eq!((a.gain().lo(), a.gain().hi()), (1.0, 1.0));
        assert_eq!(a.gain(), b.gain());
        assert_eq!(a.order(&b).unwrap(), Ordering::Equal);
        assert_eq!(choose(&[a, b]).unwrap().unwrap().best(), &[0, 1]);
        // Near in bits over counts that differ near 2^64: the intervals meet, and the common
        // count's coefficients pass i128, so it is refused.
        let near = split_gain(&[half, half - 2]).unwrap();
        assert!(one.gain().lo() <= near.gain().hi() && near.gain().lo() <= one.gain().hi());
        assert!(matches!(one.order(&near), Err(Error::Overflow { .. })));
    }
}

#[cfg(test)]
mod mcnemar_tests {
    use super::*;
    use crate::law::table::Keep;

    fn q(n: i128, d: i128) -> Rational {
        Rational::new(n, d).unwrap()
    }

    /// `num / den` from `u128`s, the twos they share taken out first, so `2^127` may be a
    /// denominator on the way.
    fn frac(mut num: u128, mut den: u128) -> Rational {
        while num.is_multiple_of(2) && den.is_multiple_of(2) && den > 1 {
            (num, den) = (num / 2, den / 2);
        }
        Rational::new(i128::try_from(num).unwrap(), i128::try_from(den).unwrap()).unwrap()
    }

    /// Row `n` of Pascal's triangle by additions alone, up to `n = 126`.
    fn pascal(n: usize) -> Vec<u128> {
        let mut row = vec![1u128];
        for _ in 0..n {
            let mut next = vec![1u128; row.len() + 1];
            for x in 1..row.len() {
                next[x] = row[x - 1] + row[x];
            }
            row = next;
        }
        row
    }

    /// The exact p and the mid-p by their definitions (Fagerland, Lydersen & Laake 2013, eq. 3
    /// to 6), from the row: twice the smaller tail and at most 1; less the point probability
    /// of the count seen, or 1 less half of it when the two counts are equal.
    fn by_definition(w: u64, l: u64) -> (Rational, Rational) {
        let n = (w + l) as usize;
        let row = pascal(n);
        let m = w.min(l) as usize;
        let tail: u128 = row[..=m].iter().sum();
        let whole = 1u128 << n;
        if w == l {
            (Rational::ONE, frac(2 * whole - row[m], 2 * whole))
        } else {
            (
                frac(2 * tail, whole),
                frac(2 * tail - row[w as usize], whole),
            )
        }
    }

    /// Their two worked tables, Bentur et al. and Cavo et al., recomputed exactly: the values
    /// they print to four places (0.0703 and 0.0391; 0.0525 and 0.0347).
    #[test]
    fn the_sources_tables_exactly() {
        for (w, l, p, mid) in [
            (1, 7, q(9, 128), q(5, 128)),
            (6, 16, q(13757, 262144), q(145499, 4194304)),
        ] {
            let t = mcnemar(w, l).unwrap();
            assert_eq!((t.wins(), t.losses()), (w, l));
            assert_eq!((t.exact(), t.mid_exact()), (Some(p), Some(mid)));
            assert_eq!(t.bounds(), num::Interval::of(&p));
            assert_eq!(t.mid_bounds(), num::Interval::of(&mid));
            let (walk, mid_walk) = mcnemar_walk(w, l).unwrap();
            assert!(walk.contains(&p) && mid_walk.contains(&mid));
        }
    }

    /// No discordant pair: eq. 4's rule gives 1, and eq. 6 gives 1/2. Equal counts give 1.
    #[test]
    fn no_pairs_and_equal_counts() {
        let t = mcnemar(0, 0).unwrap();
        assert_eq!(
            (t.exact(), t.mid_exact()),
            (Some(Rational::ONE), Some(q(1, 2)))
        );
        let t = mcnemar(3, 3).unwrap();
        // 1 − C(6, 3)/2^7 = 1 − 20/128.
        assert_eq!(
            (t.exact(), t.mid_exact()),
            (Some(Rational::ONE), Some(q(27, 32)))
        );
        // An odd n split as evenly as it can be: the smaller tail is half, so the p is 1.
        let t = mcnemar(63, 64).unwrap();
        assert_eq!(t.exact(), Some(Rational::ONE));
        assert_eq!(t.mid_exact(), None);
        assert_eq!((t.bounds().lo(), t.bounds().hi()), (1.0, 1.0));
    }

    #[test]
    fn symmetric_in_the_two_counts() {
        for (w, l) in [(0, 1), (1, 7), (6, 16), (50, 77), (0, 5000), (123_456, 7)] {
            let (a, b) = (mcnemar(w, l).unwrap(), mcnemar(l, w).unwrap());
            assert_eq!((a.wins(), a.losses()), (b.losses(), b.wins()));
            assert_eq!((a.exact(), a.mid_exact()), (b.exact(), b.mid_exact()));
            assert_eq!((a.bounds(), a.mid_bounds()), (b.bounds(), b.mid_bounds()));
        }
    }

    /// Every pair up to 126 discordant items: both exact values equal the definitions over a
    /// row of Pascal's triangle, and the walk's intervals, which the large pairs rest on, hold
    /// them.
    #[test]
    fn every_pair_to_126_against_pascal_and_inside_the_walk() {
        for n in 0..=126u64 {
            for w in 0..=n {
                let (p, mid) = by_definition(w, n - w);
                let t = mcnemar(w, n - w).unwrap();
                assert_eq!(t.exact(), Some(p), "{w}, {}", n - w);
                assert_eq!(t.mid_exact(), Some(mid), "{w}, {}", n - w);
                let (walk, mid_walk) = mcnemar_walk(w, n - w).unwrap();
                assert!(walk.contains(&p), "{w}, {}: {walk} {p}", n - w);
                assert!(mid_walk.contains(&mid), "{w}, {}: {mid_walk} {mid}", n - w);
            }
        }
    }

    /// The exact p fits every pair to 127 items and, at 128, only the even split; the mid-p
    /// fits none at 127. Where it does not fit, the bounds are the walk's.
    #[test]
    fn where_the_fractions_stop_fitting() {
        for w in 0..=127 {
            let t = mcnemar(w, 127 - w).unwrap();
            assert!(t.exact().is_some());
            assert_eq!(t.mid_exact(), None);
            assert_eq!(t.mid_bounds(), mcnemar_walk(w, 127 - w).unwrap().1);
        }
        let fits: Vec<u64> = (0..=128)
            .filter(|&w| mcnemar(w, 128 - w).unwrap().exact().is_some())
            .collect();
        assert_eq!(fits, [64]);
        let t = mcnemar(1, 127).unwrap();
        assert_eq!(t.bounds(), mcnemar_walk(1, 127).unwrap().0);
        // 2 · 129 / 2^128, a double, within a few units in the last place.
        let want = 258.0 / 2f64.powi(128);
        assert!(t.bounds().lo() <= want && want <= t.bounds().hi());
        assert!(t.bounds().hi().to_bits() - t.bounds().lo().to_bits() <= 16);
    }

    /// Past the doubles: `2 · 2^-5000` is below the least subnormal, so the bounds are 0 and it.
    #[test]
    fn a_value_below_every_double() {
        let t = mcnemar(0, 5000).unwrap();
        assert_eq!(t.exact(), None);
        for b in [t.bounds(), t.mid_bounds()] {
            assert_eq!((b.lo(), b.hi()), (0.0, f64::from_bits(1)));
        }
    }

    /// A pair of the size an evaluation of a thousand items gives, against the value to 17
    /// places from Python's `Fraction` by the definitions: the doubles either side of it meet
    /// the bounds, which are a few units in the last place wide.
    #[test]
    fn a_thousand_items_against_the_definition() {
        let t = mcnemar(400, 600).unwrap();
        assert_eq!((t.exact(), t.mid_exact()), (None, None));
        for (b, v) in [
            (t.bounds(), 2.7284641560660184e-10),
            (t.mid_bounds(), 2.265073348661045e-10),
        ] {
            assert!(
                b.lo() <= num::next_up(v) && num::next_down(v) <= b.hi(),
                "{b} {v}"
            );
            assert!(b.hi() - b.lo() < v * 1e-12, "{b}");
        }
    }

    /// Counts at the ends of `u64`: their sum past it is refused; at it, the walk is two steps.
    #[test]
    fn extreme_counts() {
        assert!(matches!(mcnemar(u64::MAX, 1), Err(Error::Overflow { .. })));
        for (w, l) in [(u64::MAX - 1, 1), (u64::MAX, 0), (1, u64::MAX - 1)] {
            let t = mcnemar(w, l).unwrap();
            assert_eq!((t.exact(), t.mid_exact()), (None, None));
            for b in [t.bounds(), t.mid_bounds()] {
                assert_eq!((b.lo(), b.hi()), (0.0, f64::from_bits(1)));
            }
        }
        // The walk is refused past its steps, before it starts: a release build takes the
        // largest it allows in under a second (the Python tests time it).
        for (w, l) in [
            (MCNEMAR_STEPS + 1, MCNEMAR_STEPS + 3),
            (u64::MAX / 2, u64::MAX / 2),
        ] {
            assert!(matches!(mcnemar(w, l), Err(Error::OutsideDomain { .. })));
            assert!(matches!(mcnemar(l, w), Err(Error::OutsideDomain { .. })));
        }
    }

    /// The paired folds count the two numbers; a test of their result is the test of the
    /// comparison over the items kept.
    #[test]
    fn the_paired_fold_feeds_it() {
        let key = [0, 1, 0, 1, 0, 1, 0, 1, 0, 1];
        let a = [
            Some(0),
            Some(1),
            Some(0),
            Some(1),
            Some(0),
            Some(1),
            Some(0),
            Some(1),
            None,
            Some(0),
        ];
        let b = [
            Some(1),
            Some(0),
            Some(1),
            Some(0),
            Some(1),
            Some(0),
            Some(1),
            Some(1),
            None,
            Some(1),
        ];
        let mut fold = SelectivePairedFold::new(Keep::All).unwrap();
        fold.add_all(&a, &b, &key).unwrap();
        let (w, l) = fold.result().unwrap();
        let (sw, sl) = selective_paired(&a, &b, &key).unwrap();
        assert_eq!((w, l), (7, 1));
        assert_eq!(mcnemar(w, l).unwrap(), mcnemar(sw, sl).unwrap());
        assert_eq!(mcnemar(w, l).unwrap().exact(), Some(q(9, 128)));
    }
}

#[cfg(test)]
mod many_coders_tests {
    use super::*;

    fn q(n: i128, d: i128) -> Rational {
        Rational::new(n, d).unwrap()
    }

    fn rows(spec: &[(u64, &[u64])]) -> Vec<Vec<u64>> {
        spec.iter()
            .flat_map(|(n, row)| (0..*n).map(|_| row.to_vec()))
            .collect()
    }

    fn values(v: &ManyCoders) -> (Vec<u64>, u64, Rational, Rational, Rational) {
        (
            v.counts().to_vec(),
            v.agreeing(),
            *v.observed(),
            *v.expected(),
            *v.pi(),
        )
    }

    fn outside(r: Result<impl std::fmt::Debug, Error>) -> String {
        match r {
            Err(Error::OutsideDomain { operation, reason }) => {
                assert_eq!(operation, MANY_CODERS);
                reason
            }
            other => panic!("not OutsideDomain: {other:?}"),
        }
    }

    fn overflow(r: Result<impl std::fmt::Debug, Error>) {
        match r {
            Err(Error::Overflow { operation }) => assert_eq!(operation, MANY_CODERS),
            other => panic!("not Overflow: {other:?}"),
        }
    }

    #[test]
    fn the_surveys_utterance_and_its_bytes() {
        // F1: Utterance 1 of Artstein & Poesio's Table 3, agreement one third (p. 563).
        let v = many_coders(&[vec![2, 1]], 3).unwrap();
        assert_eq!((v.coders(), v.items()), (3, 1));
        assert_eq!(values(&v), (vec![2, 1], 2, q(1, 3), q(5, 9), q(-1, 2)));
        let bytes = b"record 11\nmany-coders\ncoders 1\n3\nitems 1\n1\ncounts 3\n2 1\nagreeing 1\n2\nobserved 3\n1/3\nexpected 3\n5/9\npi 4\n-1/2\n";
        assert_eq!(v.bytes(), bytes.to_vec());
        assert_eq!(v.bytes().len(), 109);
        assert_eq!(
            v.digest(),
            "aa222e17fb7a5c131ea4cc5d87c68cd2b74a9de8b4e7ed2a8c2fbf8b433c1593"
        );
        assert!(verify_many_coders(&[vec![2, 1]], 3, &v).unwrap().is_empty());
    }

    #[test]
    fn the_worked_tables() {
        // F2: the totals of the survey's Table 3, 90 and 210, on two fillings of our own.
        let f2 = rows(&[(10, &[3, 0]), (20, &[2, 1]), (20, &[1, 2]), (50, &[0, 3])]);
        let v = many_coders(&f2, 3).unwrap();
        assert_eq!(
            values(&v),
            (vec![90, 210], 440, q(11, 15), q(29, 50), q(23, 63))
        );
        assert_eq!(
            (v.bytes().len(), v.digest().as_str()),
            (
                121,
                "c0c7d290a1ee40f80d7cff000d9124202af79719e81bcef8bdd045b7d9bc6821"
            )
        );
        let other = rows(&[(20, &[3, 0]), (5, &[2, 1]), (20, &[1, 2]), (55, &[0, 3])]);
        let w = many_coders(&other, 3).unwrap();
        assert_eq!(
            values(&w),
            (vec![90, 210], 500, q(5, 6), q(29, 50), q(38, 63))
        );
        // F3: inter_coder's own example, as two coders.
        let f3 = vec![vec![2, 0], vec![1, 1], vec![0, 2], vec![0, 2]];
        let v = many_coders(&f3, 2).unwrap();
        assert_eq!(values(&v), (vec![3, 5], 6, q(3, 4), q(17, 32), q(7, 15)));
        assert_eq!(
            (v.bytes().len(), v.digest().as_str()),
            (
                111,
                "9b2068511cf191daab83883cfa751cc02b10e4692bae43fa79ad16409adf658b"
            )
        );
        // F5 to F8.
        let f5 = many_coders(&[vec![4, 0], vec![0, 4], vec![0, 4]], 4).unwrap();
        assert_eq!(values(&f5), (vec![4, 8], 36, q(1, 1), q(5, 9), q(1, 1)));
        let f6t = [
            vec![4, 0, 0],
            vec![2, 2, 0],
            vec![1, 1, 2],
            vec![0, 3, 1],
            vec![0, 0, 4],
        ];
        let f6 = many_coders(&f6t, 4).unwrap();
        assert_eq!(
            values(&f6),
            (vec![7, 6, 7], 36, q(3, 5), q(67, 200), q(53, 133))
        );
        assert_eq!(
            f6.digest(),
            "6ad83e6f6735dddfe3b910985241c0495e93e9527be19d3e3c283a5fa5c9efc4"
        );
        let f7 = many_coders(&[vec![1, 1], vec![1, 1], vec![1, 1]], 2).unwrap();
        assert_eq!(values(&f7), (vec![3, 3], 0, q(0, 1), q(1, 2), q(-1, 1)));
        let f8 = many_coders(&[vec![2, 1, 1], vec![2, 1, 1]], 4).unwrap();
        assert_eq!(values(&f8), (vec![4, 2, 2], 4, q(1, 6), q(3, 8), q(-1, 3)));
        // F13: Example 6 of the Stata manual's entry kappa (p. 9), "combined 0.4179".
        let f13t = [
            vec![1, 4, 0],
            vec![2, 0, 3],
            vec![0, 0, 5],
            vec![4, 0, 1],
            vec![3, 0, 2],
            vec![1, 4, 0],
            vec![5, 0, 0],
            vec![0, 4, 1],
            vec![1, 0, 4],
            vec![3, 0, 2],
        ];
        let f13 = many_coders(&f13t, 5).unwrap();
        assert_eq!(
            values(&f13),
            (vec![20, 12, 18], 124, q(31, 50), q(217, 625), q(341, 816))
        );
        assert_eq!(
            (f13.bytes().len(), f13.digest().as_str()),
            (
                126,
                "7b90e9156ecac2fda98ade289a892e4a48aea4b867a2ee7797b2b09633029d8b"
            )
        );
        for (t, c) in [(&f2[..], 3), (&f3[..], 2), (&f6t[..], 4), (&f13t[..], 5)] {
            assert!(verify_many_coders(t, c, &many_coders(t, c).unwrap())
                .unwrap()
                .is_empty());
        }
    }

    #[test]
    fn two_coders_give_scotts_pi() {
        // M2, on the survey's Table 4 (§2.7), whose pi the released test pins at 2393/2993.
        let table4: [[u64; 3]; 3] = [[46, 6, 0], [0, 32, 0], [0, 6, 10]];
        let (mut first, mut second) = (Vec::new(), Vec::new());
        for (b, row) in table4.iter().enumerate() {
            for (a, n) in row.iter().enumerate() {
                for _ in 0..*n {
                    first.push(a);
                    second.push(b);
                }
            }
        }
        let mut fold = ManyCodersFold::new(3, 2).unwrap();
        for (a, b) in first.iter().zip(&second) {
            fold.add_labels(&[*a, *b]).unwrap();
        }
        let v = fold.result().unwrap();
        let s = inter_coder(&first, &second, 3).unwrap();
        assert_eq!(
            (*v.observed(), *v.expected(), *v.pi()),
            (s.observed, s.scott_expected, s.scott_pi)
        );
        assert_eq!(*v.pi(), q(2393, 2993));
        let small = inter_coder(&[0, 0, 1, 1], &[0, 1, 1, 1], 2).unwrap();
        let w = many_coders(&[vec![2, 0], vec![1, 1], vec![0, 2], vec![0, 2]], 2).unwrap();
        assert_eq!(
            (*w.observed(), *w.expected(), *w.pi()),
            (small.observed, small.scott_expected, small.scott_pi)
        );
    }

    #[test]
    fn the_mean_of_the_pairs_and_the_bounds() {
        // M3: labels (0, 0, 0) and (0, 0, 1); the three pairs agree on 1, 1/2 and 1/2.
        let mut fold = ManyCodersFold::new(2, 3).unwrap();
        fold.add_labels(&[0, 0, 0]).unwrap();
        fold.add_labels(&[0, 1, 0]).unwrap();
        let v = fold.result().unwrap();
        assert_eq!((*v.observed(), *v.pi()), (q(2, 3), q(-1, 5)));
        assert_eq!(v, many_coders(&[vec![3, 0], vec![2, 1]], 3).unwrap());
        // M4: every table of 1 to 3 items, 2 to 4 coders, 1 to 3 categories.
        for c in 2..=4u64 {
            for k in 1..=3usize {
                let all = rows_of(c, k);
                for i in 1..=3usize {
                    let mut at = vec![0usize; i];
                    loop {
                        let table: Vec<Vec<u64>> = at.iter().map(|r| all[*r].clone()).collect();
                        match many_coders(&table, c) {
                            Ok(v) => {
                                let low = q(-1, i128::from(c) - 1);
                                assert!(*v.pi() >= low && *v.pi() <= Rational::ONE);
                                let unanimous = table.iter().all(|r| r.contains(&c));
                                assert_eq!(*v.pi() == Rational::ONE, unanimous);
                                let same = table.iter().all(|r| *r == table[0]);
                                assert_eq!(*v.pi() == low, same);
                                assert!(verify_many_coders(&table, c, &v).unwrap().is_empty());
                            }
                            Err(e) => {
                                let q2 = (0..k)
                                    .map(|j| table.iter().map(|r| r[j]).sum::<u64>().pow(2))
                                    .sum::<u64>();
                                assert_eq!(q2, (i as u64 * c).pow(2), "{e:?}");
                            }
                        }
                        if !step(&mut at, all.len()) {
                            break;
                        }
                    }
                }
            }
        }
    }

    fn rows_of(c: u64, k: usize) -> Vec<Vec<u64>> {
        let mut out = Vec::new();
        let mut row = vec![0u64; k];
        fn fill(row: &mut Vec<u64>, at: usize, left: u64, out: &mut Vec<Vec<u64>>) {
            if at + 1 == row.len() {
                row[at] = left;
                out.push(row.clone());
                return;
            }
            for n in 0..=left {
                row[at] = n;
                fill(row, at + 1, left - n, out);
            }
        }
        fill(&mut row, 0, c, &mut out);
        out
    }

    fn step(at: &mut [usize], n: usize) -> bool {
        for x in at.iter_mut().rev() {
            *x += 1;
            if *x < n {
                return true;
            }
            *x = 0;
        }
        false
    }

    #[test]
    fn order_repetition_and_an_unused_category() {
        // M5 and M6.
        let t = vec![
            vec![4, 0, 0],
            vec![2, 2, 0],
            vec![1, 1, 2],
            vec![0, 3, 1],
            vec![0, 0, 4],
        ];
        let v = many_coders(&t, 4).unwrap();
        let mut back = t.clone();
        back.reverse();
        let r = many_coders(&back, 4).unwrap();
        assert_eq!(values(&v).2..=values(&v).4, values(&r).2..=values(&r).4);
        let turned: Vec<Vec<u64>> = t.iter().map(|r| vec![r[2], r[0], r[1], 0]).collect();
        let u = many_coders(&turned, 4).unwrap();
        assert_eq!(
            (*u.observed(), *u.expected(), *u.pi()),
            (*v.observed(), *v.expected(), *v.pi())
        );
        let twice: Vec<Vec<u64>> = t.iter().chain(&t).cloned().collect();
        let w = many_coders(&twice, 4).unwrap();
        assert_eq!(
            (*w.observed(), *w.expected(), *w.pi()),
            (*v.observed(), *v.expected(), *v.pi())
        );
        // The fold: any order and grouping, add_count as repeated add, labels in any order.
        let (mut a, mut b, mut c) = (
            ManyCodersFold::new(3, 4).unwrap(),
            ManyCodersFold::new(3, 4).unwrap(),
            ManyCodersFold::new(3, 4).unwrap(),
        );
        for row in &t[..2] {
            a.add(row).unwrap();
        }
        for row in &t[2..] {
            b.add(row).unwrap();
        }
        b.merge(&a).unwrap();
        c.add_count(&t[0], 0).unwrap();
        for row in t.iter().rev() {
            c.add_count(row, 1).unwrap();
        }
        assert_eq!(b, c);
        assert_eq!(b.result().unwrap(), v);
        assert_eq!(
            (
                b.categories(),
                b.coders(),
                b.items(),
                b.counts(),
                b.agreeing()
            ),
            (3, 4, 5, &[7, 6, 7][..], 36)
        );
        let mut d = ManyCodersFold::new(3, 4).unwrap();
        d.add_count(&[2, 2, 0], 3).unwrap();
        let mut e = ManyCodersFold::new(3, 4).unwrap();
        for _ in 0..3 {
            e.add_labels(&[1, 0, 1, 0]).unwrap();
        }
        assert_eq!(d, e);
    }

    #[test]
    fn the_refusals_in_their_order() {
        // 1 and 2: new.
        outside(ManyCodersFold::new(0, 3));
        outside(ManyCodersFold::new(MANY_CODERS_CATEGORIES + 1, 3));
        assert!(ManyCodersFold::new(MANY_CODERS_CATEGORIES, 2).is_ok());
        outside(ManyCodersFold::new(2, 1));
        outside(ManyCodersFold::new(2, 0));
        overflow(ManyCodersFold::new(2, (1 << 32) + 1));
        overflow(ManyCodersFold::new(2, u64::MAX));
        assert!(ManyCodersFold::new(2, 1 << 32).is_ok());
        // 3 and 4, each leaving the fold as it was.
        let mut f = ManyCodersFold::new(2, 3).unwrap();
        f.add(&[1, 2]).unwrap();
        let before = f.clone();
        outside(f.add(&[2, 0]));
        outside(f.add(&[u64::MAX, 1]));
        outside(f.add(&[1, 1, 1]));
        outside(f.add_count(&[2, 0], 5));
        outside(f.add_labels(&[0, 1]));
        outside(f.add_labels(&[0, 1, 2]));
        assert_eq!(f, before);
        // 5: the pair bound.
        let mut two = ManyCodersFold::new(2, 2).unwrap();
        two.add_count(&[2, 0], (1 << 63) - 2).unwrap();
        let kept = two.clone();
        overflow(two.add_count(&[2, 0], 2));
        assert_eq!(two, kept);
        two.add(&[0, 2]).unwrap(); // 2^63 − 1 items, the most for two coders
        let kept = two.clone();
        overflow(two.add_labels(&[0, 1]));
        overflow(two.add(&[1, 1]));
        assert_eq!(two, kept);
        let mut wide = ManyCodersFold::new(2, 1 << 32).unwrap();
        wide.add(&[(1 << 32) - 1, 1]).unwrap();
        let kept = wide.clone();
        overflow(wide.add(&[1 << 32, 0]));
        assert_eq!(wide, kept);
        let other = wide.clone();
        overflow(wide.merge(&other));
        // 6 before 5 in merge.
        let mut small = ManyCodersFold::new(2, 3).unwrap();
        small.add(&[3, 0]).unwrap();
        outside(wide.clone().merge(&small));
        outside(ManyCodersFold::new(2, 4).unwrap().merge(&small));
        outside(ManyCodersFold::new(3, 3).unwrap().merge(&small));
        // 7: result.
        outside(ManyCodersFold::new(2, 3).unwrap().result());
        outside(many_coders(&[vec![3, 0], vec![3, 0]], 3));
        outside(many_coders(&[vec![5]], 5));
        // 8: the table; rows of unequal length.
        outside(many_coders(&[], 3));
        outside(many_coders(&[vec![]], 3));
        outside(many_coders(&[vec![3, 0], vec![1, 1, 1]], 3));
        // 9: the value's constructor.
        let (z, one) = (Rational::ZERO, Rational::ONE);
        outside(ManyCoders::new(1, 1, vec![1], 0, z, z, z));
        outside(ManyCoders::new(2, 0, vec![1], 0, z, z, z));
        outside(ManyCoders::new(2, 1, vec![], 0, z, z, z));
        outside(ManyCoders::new(
            2,
            1,
            vec![0; MANY_CODERS_CATEGORIES + 1],
            0,
            z,
            z,
            z,
        ));
        assert!(ManyCoders::new(2, 1, vec![2], 99, one, z, one).is_ok());
    }

    #[test]
    fn the_checker_refuses_as_the_method_refuses() {
        let tables: [(Vec<Vec<u64>>, u64); 8] = [
            (vec![], 3),
            (vec![vec![]], 3),
            (vec![vec![3, 0]], 1),
            (vec![vec![3, 0], vec![1, 1, 1]], 3),
            (vec![vec![3, 0], vec![2, 0]], 3),
            (vec![vec![3, 0], vec![3, 0]], 3),
            (vec![vec![2, 0]], u64::MAX),
            (vec![vec![2, 0]; 2], 1 << 33),
        ];
        let any = many_coders(&[vec![2, 1]], 3).unwrap();
        for (t, c) in &tables {
            let (m, v) = (many_coders(t, *c), verify_many_coders(t, *c, &any));
            assert_eq!(
                format!("{:?}", m.unwrap_err()),
                format!("{:?}", v.unwrap_err())
            );
        }
        let wide = vec![vec![1, 0]; 2];
        let m = many_coders(&wide, 1 << 32).unwrap_err();
        let v = verify_many_coders(&wide, 1 << 32, &any).unwrap_err();
        assert_eq!(format!("{m:?}"), format!("{v:?}"));
    }

    /// A refusal names its categories in plain words: "1 category", "2 categories".
    #[test]
    fn the_refusals_name_their_categories_in_plain_words() {
        let words = |e: Error| match e {
            Error::OutsideDomain { reason, .. } => reason,
            e => panic!("{e:?}"),
        };
        let mut one = ManyCodersFold::new(1, 3).unwrap();
        let mut two = ManyCodersFold::new(2, 3).unwrap();
        assert_eq!(
            words(one.add(&[2, 1]).unwrap_err()),
            "a row of 2 for 1 category"
        );
        assert_eq!(
            words(two.add(&[3]).unwrap_err()),
            "a row of 1 for 2 categories"
        );
        let past = words(two.add_labels(&[0, 2, 1]).unwrap_err());
        assert_eq!(past, "the label 2 is past the 2 categories");
        let merged = words(two.merge(&one).unwrap_err());
        let said = "a fold of 1 category and 3 coders merged into one of 2 categories and 3 coders";
        assert_eq!(merged, said);
        let table = [vec![3], vec![2, 1]];
        let value = many_coders(&[vec![2, 1]], 3).unwrap();
        let v = words(verify_many_coders(&table, 3, &value).unwrap_err());
        assert_eq!(v, "a row of 2 for 1 category");
        let none = ManyCodersFold::new(MANY_CODERS_CATEGORIES + 1, 3).unwrap_err();
        assert_eq!(
            words(none),
            format!(
                "{} categories; at most {}",
                MANY_CODERS_CATEGORIES + 1,
                MANY_CODERS_CATEGORIES
            )
        );
    }

    /// An item judged once is "judged 1 time", never "1 times", in the method and the checker.
    #[test]
    fn an_item_judged_once_is_said_in_plain_words() {
        let words = |e: Error| match e {
            Error::OutsideDomain { reason, .. } => reason,
            e => panic!("{e:?}"),
        };
        let mut three = ManyCodersFold::new(2, 3).unwrap();
        let said = "an item judged 1 time by 3 coders: a gap, or a judgement too many";
        assert_eq!(words(three.add(&[1, 0]).unwrap_err()), said);
        assert_eq!(words(many_coders(&[vec![0, 1]], 3).unwrap_err()), said);
        let value = many_coders(&[vec![2, 1]], 3).unwrap();
        let checked = verify_many_coders(&[vec![1, 0]], 3, &value).unwrap_err();
        assert_eq!(words(checked), said);
        let twice = "an item judged 2 times by 3 coders: a gap, or a judgement too many";
        assert_eq!(words(three.add(&[1, 1]).unwrap_err()), twice);
        let none = "an item judged 0 times by 3 coders: a gap, or a judgement too many";
        assert_eq!(words(three.add(&[0, 0]).unwrap_err()), none);
        let past = verify_many_coders(&[vec![u64::MAX, 1]], 3, &value).unwrap_err();
        let said = "an item judged past 2^64 times by 3 coders: a gap, or a judgement too many";
        assert_eq!(words(past), said);
    }

    #[test]
    fn the_extremes_of_the_pair_bound() {
        // F9: two coders, 2^63 − 1 items, the most.
        let mut f = ManyCodersFold::new(2, 2).unwrap();
        f.add_count(&[2, 0], 1 << 62).unwrap();
        f.add_count(&[0, 2], (1 << 62) - 1).unwrap();
        let v = f.result().unwrap();
        assert_eq!(v.agreeing(), 18446744073709551614);
        assert_eq!((*v.observed(), *v.pi()), (Rational::ONE, Rational::ONE));
        let e = "42535295865117307923698453892116250625/85070591730234615847396907784232501249";
        assert_eq!(v.expected().to_string(), e);
        overflow(f.add(&[2, 0]));
        // F10.
        let mut g = ManyCodersFold::new(2, 2).unwrap();
        g.add_count(&[2, 0], (1 << 63) - 2).unwrap();
        g.add(&[1, 1]).unwrap();
        let v = g.result().unwrap();
        assert_eq!(
            v.observed().to_string(),
            "9223372036854775806/9223372036854775807"
        );
        let e = "170141183460469231676347071494755450885/170141183460469231694793815568465002498";
        assert_eq!(v.expected().to_string(), e);
        assert_eq!(v.pi().to_string(), "-1/18446744073709551613");
        // F11: 2^32 coders.
        let mut h = ManyCodersFold::new(2, 1 << 32).unwrap();
        h.add(&[(1 << 32) - 1, 1]).unwrap();
        let v = h.result().unwrap();
        assert_eq!(v.agreeing(), 18446744060824649730);
        assert_eq!(*v.observed(), q(2147483647, 2147483648));
        assert_eq!(*v.expected(), q(9223372032559808513, 9223372036854775808));
        assert_eq!(*v.pi(), q(-1, 4294967295));
        overflow(h.add(&[1 << 32, 0]));
        // F12: three coders, 3074457345618258602 items, the most for three.
        let mut k = ManyCodersFold::new(2, 3).unwrap();
        k.add_count(&[3, 0], 1537228672809129301).unwrap();
        k.add_count(&[0, 3], 1537228672809129301).unwrap();
        let v = k.result().unwrap();
        assert_eq!(
            (*v.observed(), *v.expected(), *v.pi()),
            (Rational::ONE, q(1, 2), Rational::ONE)
        );
        overflow(k.add(&[3, 0]));
    }

    #[test]
    fn every_forged_field_is_refused() {
        let t = vec![
            vec![4, 0, 0],
            vec![2, 2, 0],
            vec![1, 1, 2],
            vec![0, 3, 1],
            vec![0, 0, 4],
        ];
        let v = many_coders(&t, 4).unwrap();
        let (o, e, p) = (*v.observed(), *v.expected(), *v.pi());
        let n = v.counts().to_vec();
        let forged = [
            ManyCoders::new(5, 5, n.clone(), 36, o, e, p).unwrap(),
            ManyCoders::new(4, 6, n.clone(), 36, o, e, p).unwrap(),
            ManyCoders::new(4, 5, vec![6, 7, 7], 36, o, e, p).unwrap(),
            ManyCoders::new(4, 5, vec![7, 6, 7, 0], 36, o, e, p).unwrap(),
            ManyCoders::new(4, 5, n.clone(), 37, o, e, p).unwrap(),
            ManyCoders::new(4, 5, n.clone(), 36, e, e, p).unwrap(),
            ManyCoders::new(4, 5, n.clone(), 36, o, o, p).unwrap(),
            ManyCoders::new(4, 5, n.clone(), 36, o, e, p.checked_neg().unwrap()).unwrap(),
            many_coders(&[vec![2, 1]], 3).unwrap(),
        ];
        for f in &forged {
            assert!(!verify_many_coders(&t, 4, f).unwrap().is_empty(), "{f:?}");
        }
        assert!(verify_many_coders(&t, 4, &v).unwrap().is_empty());
    }
}

#[cfg(test)]
mod block_test_tests {
    use super::*;

    fn r(n: i128) -> Rational {
        Rational::integer(n)
    }

    fn q(n: i128, d: i128) -> Rational {
        Rational::new(n, d).unwrap()
    }

    fn ints(xs: &[i128]) -> Vec<Rational> {
        xs.iter().map(|x| r(*x)).collect()
    }

    fn run(
        v: &[Rational],
        w: &[Rational],
        b: &[usize],
        tail: Tail,
        draws: usize,
        seed: u64,
        name: &str,
    ) -> BlockTest {
        let t = block_test(v, w, b, tail, draws, Seed(seed), name).unwrap();
        assert!(verify_block_test(v, w, &t).unwrap().is_empty(), "{t:?}");
        t
    }

    fn found(t: &BlockTest) -> (Rational, usize, usize, Rational) {
        (*t.observed(), t.extreme(), t.arrangements(), *t.p())
    }

    fn outside(r: Result<impl std::fmt::Debug, Error>) -> String {
        match r {
            Err(Error::OutsideDomain { operation, reason }) => {
                assert_eq!(operation, BLOCK_TEST);
                reason
            }
            other => panic!("not OutsideDomain: {other:?}"),
        }
    }

    fn overflow(r: Result<impl std::fmt::Debug, Error>) {
        assert!(matches!(r, Err(Error::Overflow { .. })), "{r:?}");
    }

    #[test]
    fn three_pairs_every_tail_and_the_bytes() {
        // B1.
        let (v, w) = (ints(&[5, 3, 4, 1, 6, 2]), ints(&[1, -1, 1, -1, 1, -1]));
        let up = run(&v, &w, &[2, 2, 2], Tail::Upper, 100, 1, "example");
        assert!(up.exact());
        assert_eq!(found(&up), (r(9), 0, 7, q(1, 8)));
        assert_eq!(
            up.data(),
            "916889151bde91a85c6977a8a2a6570e7631d59b163a9619aedee27a1d96454b"
        );
        let bytes = "record 10\nblock-test\nblocks 5\n2 2 2\ntail 5\nupper\ndraws 3\n100\nseed 1\n1\nstream 7\nexample\ndata 64\n916889151bde91a85c6977a8a2a6570e7631d59b163a9619aedee27a1d96454b\nobserved 1\n9\nextreme 1\n0\narrangements 1\n7\nexact 3\nyes\np 3\n1/8\n";
        assert_eq!(up.bytes(), bytes.as_bytes());
        assert_eq!(up.bytes().len(), 222);
        assert_eq!(
            up.digest(),
            "25eda16d29af240f277ebf6687ca5e332024f12b78b3fbc8f651e25dad1ae60c"
        );
        let data = "record 10\nblock-data\nblocks 5\n2 2 2\nvalues 11\n5 3 4 1 6 2\nweights 14\n1 -1 1 -1 1 -1\n";
        assert_eq!(data.len(), 84);
        assert_eq!(hex(&sha256(data.as_bytes())), up.data());
        let low = run(&v, &w, &[2, 2, 2], Tail::Lower, 100, 1, "example");
        assert_eq!(found(&low), (r(9), 7, 7, Rational::ONE));
        assert_eq!(
            low.digest(),
            "778646f7c3481aa09057d6499a0921260783a06af37628765124857e103a6db2"
        );
        let both = run(&v, &w, &[2, 2, 2], Tail::Both, 100, 1, "example");
        assert_eq!(found(&both), (r(9), 1, 7, q(1, 4)));
        assert_eq!(
            both.digest(),
            "f6bcf99dd962d01b0db9f3cd6be47b88cc9e22e94c9b1ef0183737527e461b05"
        );
        assert_eq!(
            (
                up.blocks(),
                up.units(),
                up.tail(),
                up.draws(),
                up.seed(),
                up.name()
            ),
            (&[2, 2, 2][..], 6, Tail::Upper, 100, Seed(1), "example")
        );
        // B6: exact, so the seed, the name and draws past N − 1 change nothing but the key.
        let other = run(&v, &w, &[2, 2, 2], Tail::Upper, 7, 99, "another");
        assert_eq!(found(&other), found(&up));
    }

    #[test]
    fn the_worked_tests() {
        // B2.
        let (v, w) = (ints(&[1, 2, 3, 5]), ints(&[1, 1, -1, -1]));
        assert_eq!(
            found(&run(&v, &w, &[4], Tail::Upper, 23, 0, "t")),
            (r(-5), 23, 23, Rational::ONE)
        );
        assert_eq!(
            found(&run(&v, &w, &[4], Tail::Lower, 23, 0, "t")),
            (r(-5), 3, 23, q(1, 6))
        );
        assert_eq!(
            found(&run(&v, &w, &[4], Tail::Both, 23, 0, "t")),
            (r(-5), 7, 23, q(1, 3))
        );
        // B3: blocks of one unit, nothing to judge.
        let b3 = run(
            &ints(&[7, -2, 9]),
            &ints(&[1, 1, 1]),
            &[1, 1, 1],
            Tail::Upper,
            1,
            5,
            "x",
        );
        assert!(b3.exact());
        assert_eq!(found(&b3), (r(14), 0, 0, Rational::ONE));
        // B4: fractions.
        let (v, w) = (vec![q(1, 2), q(1, 3), q(1, 6)], ints(&[1, 0, -1]));
        assert_eq!(
            found(&run(&v, &w, &[3], Tail::Upper, 5, 9, "fractions")),
            (q(1, 3), 0, 5, q(1, 6))
        );
        assert_eq!(
            found(&run(&v, &w, &[3], Tail::Lower, 5, 9, "fractions")),
            (q(1, 3), 5, 5, Rational::ONE)
        );
        assert_eq!(
            found(&run(&v, &w, &[3], Tail::Both, 5, 9, "fractions")),
            (q(1, 3), 1, 5, q(1, 3))
        );
    }

    #[test]
    fn two_groups_of_five_give_the_papers_252() {
        // B5: Phipson & Smyth, p. 9. Twice 36,287,990 steps: left to the release build.
        if cfg!(debug_assertions) {
            return;
        }
        let w = ints(&[1, 1, 1, 1, 1, -1, -1, -1, -1, -1]);
        let v = ints(&[6, 7, 8, 9, 10, 1, 2, 3, 4, 5]);
        let t = run(&v, &w, &[10], Tail::Upper, 3_628_799, 0, "two.groups");
        assert_eq!(found(&t), (r(25), 14_399, 3_628_799, q(1, 252)));
        assert_eq!(t.bytes().len(), 240);
        assert_eq!(
            t.digest(),
            "4a493b2682f8c06e196507883555848b1d2041482e137dae19b7d325a593ff47"
        );
        let v = ints(&[10, 9, 8, 7, 5, 6, 4, 3, 2, 1]);
        let t = run(&v, &w, &[10], Tail::Upper, 3_628_799, 0, "two.groups");
        assert_eq!(found(&t), (r(23), 28_799, 3_628_799, q(1, 126)));
    }

    #[test]
    fn drawn_tests_deal_the_released_arrangements() {
        // D1.
        let (v, w) = (ints(&[3, 1, 2, 5, 4]), ints(&[1, 0, -1, 1, -1]));
        let p = Permutations::new(&[3, 2], 5, Seed(7), "block.test").unwrap();
        let dealt: Vec<Vec<usize>> = (0..5).map(|k| p.arrangement(k).unwrap()).collect();
        assert_eq!(
            dealt,
            [
                [1, 2, 0, 3, 4],
                [1, 0, 2, 4, 3],
                [2, 0, 1, 3, 4],
                [1, 0, 2, 3, 4],
                [1, 0, 2, 4, 3]
            ]
        );
        let up = run(&v, &w, &[3, 2], Tail::Upper, 5, 7, "block.test");
        assert!(!up.exact());
        assert_eq!(found(&up), (r(2), 1, 5, q(1, 3)));
        let stats: Vec<Rational> = dealt.iter().map(|a| weighted(&v, &w, a).unwrap()).collect();
        assert_eq!(stats, ints(&[-1, -2, 2, 0, -2]));
        let released = p.p_value(&r(2), &stats).unwrap();
        assert_eq!(
            (
                released.extreme,
                released.arrangements,
                released.p,
                released.exact
            ),
            (1, 5, q(1, 3), false)
        );
        let bytes = "record 10\nblock-test\nblocks 3\n3 2\ntail 5\nupper\ndraws 1\n5\nseed 1\n7\nstream 10\nblock.test\ndata 64\n3eb9e3c531cdd1275494546e5c071fd8768520f93e46ca3cdcf6499e1be26900\nobserved 1\n2\nextreme 1\n1\narrangements 1\n5\nexact 2\nno\np 3\n1/3\n";
        assert_eq!(up.bytes(), bytes.as_bytes());
        assert_eq!(
            up.digest(),
            "670edd4c6022e50371db8698ed6a2785b585b7f19f93560e2c3cd73c03b66438"
        );
        assert_eq!(
            found(&run(&v, &w, &[3, 2], Tail::Lower, 5, 7, "block.test")),
            (r(2), 5, 5, Rational::ONE)
        );
        assert_eq!(
            found(&run(&v, &w, &[3, 2], Tail::Both, 5, 7, "block.test")),
            (r(2), 3, 5, q(2, 3))
        );
        // D2: seed u64::MAX.
        let (v, w) = (
            ints(&[5, 3, 4, 1, 6, 2, 9, 8]),
            ints(&[1, -1, 1, -1, 1, -1, 1, -1]),
        );
        let up = run(&v, &w, &[2, 2, 2, 2], Tail::Upper, 6, u64::MAX, "pairs");
        assert_eq!(found(&up), (r(10), 0, 6, q(1, 7)));
        assert_eq!(
            up.digest(),
            "535d2e477187bc5c94a13865aa740aaf5fb7e2ce5fe78b17ad2d9b4145228ab4"
        );
        assert_eq!(
            found(&run(
                &v,
                &w,
                &[2, 2, 2, 2],
                Tail::Lower,
                6,
                u64::MAX,
                "pairs"
            )),
            (r(10), 6, 6, Rational::ONE)
        );
        assert_eq!(
            found(&run(
                &v,
                &w,
                &[2, 2, 2, 2],
                Tail::Both,
                6,
                u64::MAX,
                "pairs"
            )),
            (r(10), 1, 6, q(2, 7))
        );
    }

    #[test]
    fn the_tails_mirror_and_scale() {
        // B4 and B5 on every cut of 1 to 4 units and small values, with B1 by a direct count.
        let (vs, ws) = ([-1i128, 0, 1, 2], [-1i128, 0, 1]);
        for blocks in [
            &[1][..],
            &[2],
            &[1, 1],
            &[3],
            &[2, 1],
            &[1, 2],
            &[4],
            &[2, 2],
            &[3, 1],
            &[1, 3],
            &[2, 1, 1],
        ] {
            let n: usize = blocks.iter().sum();
            for code in 0..(4usize.pow(n as u32) * 3usize.pow(n as u32)).min(600) {
                let (mut c, mut v, mut w) = (code, Vec::new(), Vec::new());
                for _ in 0..n {
                    v.push(r(vs[c % 4]));
                    c /= 4;
                    w.push(r(ws[c % 3]));
                    c /= 3;
                }
                let neg: Vec<Rational> = w.iter().map(|x| x.checked_neg().unwrap()).collect();
                let u = run(&v, &w, blocks, Tail::Upper, 100, 3, "b");
                let l = run(&v, &w, blocks, Tail::Lower, 100, 3, "b");
                let b = run(&v, &w, blocks, Tail::Both, 100, 3, "b");
                assert_eq!(
                    l.extreme(),
                    run(&v, &neg, blocks, Tail::Upper, 100, 3, "b").extreme()
                );
                let t = *u.observed();
                if t >= Rational::ZERO {
                    assert!(b.extreme() >= u.extreme());
                }
                if t <= Rational::ZERO {
                    assert!(b.extreme() >= l.extreme());
                }
                let mut ties = 0;
                let mut order: Vec<usize> = (0..n).collect();
                let mut inside = 0;
                loop {
                    let s = weighted(&v, &w, &order).unwrap();
                    ties += usize::from(s == t);
                    inside += usize::from(s >= t);
                    if !next_within(&mut order, blocks) {
                        break;
                    }
                }
                assert_eq!(u.extreme() + l.extreme() - u.arrangements(), ties - 1);
                assert_eq!(*u.p(), q(inside as i128, u.arrangements() as i128 + 1));
                let doubled: Vec<Rational> =
                    w.iter().map(|x| x.checked_mul(&q(3, 2)).unwrap()).collect();
                let d = run(&v, &doubled, blocks, Tail::Upper, 100, 3, "b");
                assert_eq!(
                    (d.extreme(), *d.p(), *d.observed()),
                    (u.extreme(), *u.p(), t.checked_mul(&q(3, 2)).unwrap())
                );
                let mut moved = v.clone();
                for x in &mut moved[..blocks[0]] {
                    *x = x.checked_add(&r(7)).unwrap();
                }
                let m = run(&moved, &w, blocks, Tail::Lower, 100, 3, "b");
                assert_eq!((m.extreme(), *m.p()), (l.extreme(), *l.p()));
            }
        }
    }

    #[test]
    fn the_refusals_in_their_order() {
        assert_eq!(
            outside("two-sided".parse::<Tail>().map(|t| t.name())),
            r#""two-sided" is no tail; the tails are upper, lower and both"#
        );
        assert_eq!(
            Tail::ALL.map(|t| t.name().parse::<Tail>().unwrap()),
            Tail::ALL
        );
        let (one, z) = (ints(&[1]), Rational::ZERO);
        outside(block_test(
            &ints(&[1, 2, 3]),
            &ints(&[1, 1]),
            &[3],
            Tail::Upper,
            1,
            Seed(0),
            "x",
        ));
        let many = vec![z; BLOCK_TEST_UNITS + 1];
        outside(block_test(
            &many,
            &many,
            &[BLOCK_TEST_UNITS + 1],
            Tail::Upper,
            1,
            Seed(0),
            "x",
        ));
        outside(block_test(&[], &[], &[], Tail::Upper, 1, Seed(0), "x"));
        outside(block_test(&one, &one, &[], Tail::Upper, 1, Seed(0), "x"));
        outside(block_test(
            &one,
            &one,
            &[1, 0],
            Tail::Upper,
            1,
            Seed(0),
            "x",
        ));
        outside(block_test(&one, &one, &[1], Tail::Upper, 0, Seed(0), "x"));
        overflow(block_test(
            &one,
            &one,
            &[usize::MAX, 1],
            Tail::Upper,
            1,
            Seed(0),
            "x",
        ));
        outside(block_test(
            &ints(&[1, 2, 3, 4, 5]),
            &ints(&[1, 2, 3, 4, 5]),
            &[2, 2],
            Tail::Upper,
            1,
            Seed(0),
            "x",
        ));
        let sixteen = vec![z; 16];
        // Exactly 2^26 steps: left to the release build.
        if !cfg!(debug_assertions) {
            let most = block_test(
                &sixteen,
                &sixteen,
                &[16],
                Tail::Upper,
                4_194_304,
                Seed(0),
                "x",
            );
            assert!(most.is_ok());
        }
        outside(block_test(
            &sixteen,
            &sixteen,
            &[16],
            Tail::Upper,
            4_194_305,
            Seed(0),
            "x",
        ));
        let eleven = vec![z; 11];
        outside(block_test(
            &eleven,
            &eleven,
            &[11],
            Tail::Upper,
            39_916_799,
            Seed(0),
            "x",
        ));
        let twenty_one = vec![z; 21];
        outside(block_test(
            &twenty_one,
            &twenty_one,
            &[21],
            Tail::Upper,
            usize::MAX,
            Seed(0),
            "x",
        ));
        // 7: the arithmetic.
        let (max, min) = (r(i128::MAX), r(i128::MIN));
        overflow(block_test(
            &[max, r(1)],
            &ints(&[1, 1]),
            &[2],
            Tail::Upper,
            9,
            Seed(0),
            "x",
        ));
        overflow(block_test(
            &[max, max],
            &ints(&[1, 1]),
            &[2],
            Tail::Upper,
            9,
            Seed(0),
            "x",
        ));
        overflow(block_test(&[min], &one, &[1], Tail::Both, 9, Seed(0), "x"));
        for tail in Tail::ALL {
            overflow(block_test(
                &[min],
                &ints(&[-1]),
                &[1],
                tail,
                9,
                Seed(0),
                "x",
            ));
            assert_eq!(
                found(&run(&[max], &one, &[1], tail, 1, 0, "x")),
                (max, 0, 0, Rational::ONE)
            );
            let t = run(&[max, r(-1)], &ints(&[1, 1]), &[2], tail, 9, 0, "x");
            assert_eq!(found(&t), (r(i128::MAX - 1), 1, 1, Rational::ONE));
        }
        for tail in [Tail::Upper, Tail::Lower] {
            assert_eq!(*run(&[min], &one, &[1], tail, 1, 0, "x").p(), Rational::ONE);
        }
        // 8: the value's constructor.
        let d = "0".repeat(64);
        outside(BlockTest::new(
            vec![],
            Tail::Upper,
            1,
            Seed(0),
            "x",
            &d,
            z,
            0,
            0,
            true,
            z,
        ));
        outside(BlockTest::new(
            vec![1, 0],
            Tail::Upper,
            1,
            Seed(0),
            "x",
            &d,
            z,
            0,
            0,
            true,
            z,
        ));
        outside(BlockTest::new(
            vec![BLOCK_TEST_UNITS, 1],
            Tail::Upper,
            1,
            Seed(0),
            "x",
            &d,
            z,
            0,
            0,
            true,
            z,
        ));
        outside(BlockTest::new(
            vec![usize::MAX, 1],
            Tail::Upper,
            1,
            Seed(0),
            "x",
            &d,
            z,
            0,
            0,
            true,
            z,
        ));
        outside(BlockTest::new(
            vec![1],
            Tail::Upper,
            0,
            Seed(0),
            "x",
            &d,
            z,
            0,
            0,
            true,
            z,
        ));
        outside(BlockTest::new(
            vec![1],
            Tail::Upper,
            1,
            Seed(0),
            "x",
            "xyz",
            z,
            0,
            0,
            true,
            z,
        ));
        // Upper-case hex is 64 hex digits: what is refused is the case, and the reason says so.
        let upper = outside(BlockTest::new(
            vec![1],
            Tail::Upper,
            1,
            Seed(0),
            "x",
            &"A".repeat(64),
            z,
            0,
            0,
            true,
            z,
        ));
        assert!(
            upper.ends_with("is not 64 hex digits in lower case"),
            "{upper}"
        );
        assert!(
            BlockTest::new(vec![1], Tail::Upper, 1, Seed(0), "x", &d, z, 5, 5, false, z).is_ok()
        );
        // Not refusals: blocks of one unit; draws far above N − 1.
        let all_one = vec![z; BLOCK_TEST_UNITS];
        let t = run(
            &all_one,
            &all_one,
            &vec![1; BLOCK_TEST_UNITS],
            Tail::Upper,
            1,
            0,
            "x",
        );
        assert_eq!((t.arrangements(), *t.p()), (0, Rational::ONE));
        let t = run(
            &ints(&[1, 2, 3, 4]),
            &ints(&[1, 0, 1, 0]),
            &[2, 2],
            Tail::Upper,
            usize::MAX,
            0,
            "x",
        );
        assert!(t.exact() && t.arrangements() == 3);
    }

    #[test]
    fn the_checker_refuses_as_the_method_refuses() {
        let (v, w) = (ints(&[5, 3, 4, 1, 6, 2]), ints(&[1, -1, 1, -1, 1, -1]));
        let t = block_test(&v, &w, &[2, 2, 2], Tail::Upper, 100, Seed(1), "example").unwrap();
        let checked = |a: &[Rational], b: &[Rational], blocks: &[usize]| {
            (
                format!(
                    "{:?}",
                    block_test(a, b, blocks, Tail::Upper, 100, Seed(1), "example").unwrap_err()
                ),
                format!("{:?}", verify_block_test(a, b, &t).unwrap_err()),
            )
        };
        let (m, c) = checked(&v, &w[..5], &[2, 2, 2]);
        assert_eq!(m, c);
        let (m, c) = checked(&v[..5], &w[..5], &[2, 2, 2]);
        assert_eq!(m, c);
        let many = vec![Rational::ZERO; BLOCK_TEST_UNITS + 1];
        assert_eq!(
            format!(
                "{:?}",
                block_test(&many, &many, &[2, 2, 2], Tail::Upper, 1, Seed(0), "x").unwrap_err()
            ),
            format!("{:?}", verify_block_test(&many, &many, &t).unwrap_err())
        );
        let twenty_one = vec![Rational::ZERO; 21];
        let wide = BlockTest::new(
            vec![21],
            Tail::Upper,
            usize::MAX,
            Seed(0),
            "x",
            &"0".repeat(64),
            Rational::ZERO,
            0,
            0,
            false,
            Rational::ONE,
        )
        .unwrap();
        assert_eq!(
            format!(
                "{:?}",
                block_test(
                    &twenty_one,
                    &twenty_one,
                    &[21],
                    Tail::Upper,
                    usize::MAX,
                    Seed(0),
                    "x"
                )
                .unwrap_err()
            ),
            format!(
                "{:?}",
                verify_block_test(&twenty_one, &twenty_one, &wide).unwrap_err()
            )
        );
    }

    #[test]
    fn every_forged_field_is_refused() {
        let (v, w) = (ints(&[5, 3, 4, 1, 6, 2]), ints(&[1, -1, 1, -1, 1, -1]));
        let up = block_test(&v, &w, &[2, 2, 2], Tail::Upper, 100, Seed(1), "example").unwrap();
        let forge = |tail: Tail,
                     seed: u64,
                     name: &str,
                     data: &str,
                     o: Rational,
                     e: usize,
                     m: usize,
                     x: bool,
                     p: Rational| {
            BlockTest::new(
                vec![2, 2, 2],
                tail,
                100,
                Seed(seed),
                name,
                data,
                o,
                e,
                m,
                x,
                p,
            )
            .unwrap()
        };
        let d = up.data().to_string();
        let other = "1".repeat(64);
        let forged = [
            forge(Tail::Upper, 1, "example", &other, r(9), 0, 7, true, q(1, 8)),
            forge(Tail::Upper, 1, "example", &d, r(8), 0, 7, true, q(1, 8)),
            forge(Tail::Upper, 1, "example", &d, r(9), 1, 7, true, q(1, 8)),
            forge(Tail::Upper, 1, "example", &d, r(9), 0, 6, true, q(1, 8)),
            forge(Tail::Upper, 1, "example", &d, r(9), 0, 7, false, q(1, 8)),
            forge(Tail::Upper, 1, "example", &d, r(9), 0, 7, true, q(1, 7)),
            forge(Tail::Lower, 1, "example", &d, r(9), 0, 7, true, q(1, 8)),
            forge(Tail::Both, 1, "example", &d, r(9), 0, 7, true, q(1, 8)),
            forge(
                Tail::Upper,
                1,
                "example",
                &d,
                r(9),
                usize::MAX,
                7,
                true,
                q(1, 8),
            ),
            forge(
                Tail::Upper,
                1,
                "example",
                &d,
                r(9),
                0,
                usize::MAX,
                true,
                q(1, 8),
            ),
        ];
        for f in &forged {
            assert!(!verify_block_test(&v, &w, f).unwrap().is_empty(), "{f:?}");
        }
        let mut turned = v.clone();
        turned.swap(0, 2);
        assert!(!verify_block_test(&turned, &w, &up).unwrap().is_empty());
        // A drawn test: another seed or name whose true count differs is refused; seed 8 is the control.
        let (v, w) = (ints(&[3, 1, 2, 5, 4]), ints(&[1, 0, -1, 1, -1]));
        let d1 = block_test(&v, &w, &[3, 2], Tail::Upper, 5, Seed(7), "block.test").unwrap();
        let again = |seed: u64, name: &str| {
            BlockTest::new(
                vec![3, 2],
                Tail::Upper,
                5,
                Seed(seed),
                name,
                d1.data(),
                r(2),
                1,
                5,
                false,
                q(1, 3),
            )
            .unwrap()
        };
        assert_eq!(
            block_test(&v, &w, &[3, 2], Tail::Upper, 5, Seed(2), "block.test")
                .unwrap()
                .extreme(),
            0
        );
        assert_eq!(
            block_test(&v, &w, &[3, 2], Tail::Upper, 5, Seed(7), "block.tests")
                .unwrap()
                .extreme(),
            3
        );
        assert!(!verify_block_test(&v, &w, &again(2, "block.test"))
            .unwrap()
            .is_empty());
        assert!(!verify_block_test(&v, &w, &again(7, "block.tests"))
            .unwrap()
            .is_empty());
        for seed in [4, 5, 6, 8, 10] {
            assert!(
                verify_block_test(&v, &w, &again(seed, "block.test"))
                    .unwrap()
                    .is_empty(),
                "{seed}"
            );
        }
        assert!(verify_block_test(&v, &w, &again(7, "x"))
            .unwrap()
            .is_empty());
    }
}
