//! `stat`: standard error and paired SE; false gain from choosing; offer and choice; width against depth; four gains; success rules fixed before a run.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - STAT-STANDARD-ERROR standard error and paired SE: [`se`], [`se_paired`], [`se_variance`], [`se_paired_variance`], implemented
//! - STAT-OPTIMIZERS-CURSE false gain from choosing: [`selection_gain`], implemented
//! - STAT-OFFER offer and choice: [`offer`], [`random_pick`], [`random_pick_cases`], implemented
//! - STAT-WIDTH-DEPTH width against depth: [`width`], [`depth`], implemented
//! - STAT-GAINS four gains: [`gains`], [`Gains`], implemented
//! - STAT-PREREGISTERED success rules fixed before a run: `stat::SuccessRule, stat::judge`, planned
//!
//! The laws of NB §8, in exact arithmetic wherever the law is rational. The probabilities of
//! offer, choice, width and depth are exact, and so are the squares of the standard errors; a
//! standard error itself is a square root, and is a float. The false gain from choosing is
//! measured by simulation on the stream `stat.selection`, and the gain it measures is exact. The
//! four gains of a run are read from the host's record of it, and are exact.

use crate::ground::num::Rational;
use crate::ground::seed::Seed;
use crate::measure::oracle::Run;
use crate::Error;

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
            format!("{w} won and {l} lost is more than {m} items"),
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

#[cfg(test)]
mod tests {
    use super::*;

    fn q(n: i128, d: i128) -> Rational {
        Rational::new(n, d).unwrap()
    }

    fn outside(r: Result<impl std::fmt::Debug, Error>) -> bool {
        matches!(r, Err(Error::OutsideDomain { .. }))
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

    #[test]
    fn refusals() {
        assert!(outside(offer(&q(6, 5), 2)));
        assert!(outside(offer(&q(-1, 5), 2)));
        assert!(outside(offer(&q(1, 5), 0)));
        assert!(outside(se(&q(1, 2), 0)));
        assert!(outside(se(&q(3, 2), 10)));
        assert!(outside(se_paired(5, 6, 10)));
        assert!(outside(selection_gain(0, &q(1, 2), 4, 4, Seed(0))));
        assert!(outside(selection_gain(2, &q(1, 2), 4, 0, Seed(0))));
        assert!(outside(depth(&q(1, 5), &q(7, 5), 2)));
    }
}
