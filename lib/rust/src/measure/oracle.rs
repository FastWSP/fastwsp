//! `oracle`: budget; free gates; evaluate, keeps, report; fresh batches with replacement; two modes, exact re-score.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - ORACLE-BUDGET budget: [`Budget`], implemented
//! - ORACLE-FREE-GATES free gates: [`Aim::evaluate`] (refusals), implemented
//! - ORACLE-HOST evaluate, keeps, report: [`Aim::evaluate`], [`Host::keeps`], [`Host::report`], [`Host::record`], implemented
//! - ORACLE-BATCH fresh batches with replacement: [`Batch`], implemented
//! - ORACLE-RESCORE two modes, exact re-score: [`rescore_exact`], implemented
//!
//! The host holds a table's three parts (NB §1.5, §11). The programmer holds only an [`Aim`],
//! which borrows the host: through it a candidate is scored on the aim part, at most `B` times.
//! The host alone reads the select part, to keep a candidate or not, and the report part is read
//! once. **The separations are kept by the types**: nothing reachable from an [`Aim`] reads the
//! select or the report part.
//!
//! [`Aim::evaluate`] works in this order:
//! 1. **Gates.** The four validity gates run first, with the table's inputs, the reference's
//!    outputs and, unless the host was given another limit, the reference's parameter count as
//!    the size limit. A candidate that fails them is answered with the gates it fails and **costs
//!    no call** (NB §7.3, §11.1).
//! 2. **Budget.** The call after the `B`th is refused with `BudgetSpent`.
//! 3. **Score.** On the whole aim part, or on a fresh batch of `n` points drawn **with
//!    replacement** from it, each `below(|aim|)` on the stream `oracle.batch`, one counter running
//!    through the host's calls. A refused call draws nothing. A batch score counts repeats.

use crate::ground::gate::{check, Candidate, Gate};
use crate::ground::net::{Mode, Network};
use crate::ground::num::Rational;
use crate::ground::seed::{Seed, Stream};
use crate::law::count::params;
use crate::law::table::{agreement, score, Point, Row};
use crate::make::data::{Points, Split, Table};
use crate::Error;

fn refuse(operation: &'static str, reason: impl Into<String>) -> Error {
    Error::OutsideDomain {
        operation,
        reason: reason.into(),
    }
}

/// The budget: at most `B` scored calls (NB §1.5). `Budget(0)` is the zero-feedback setting.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Budget(pub u32);

/// Fresh batches of `n` points, drawn with replacement from the aim part (NB §11.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Batch(usize);

impl Batch {
    /// Batches of `n ≥ 1` points. `n` may exceed the aim part, since the draw is with replacement.
    pub fn new(n: usize) -> Result<Self, Error> {
        if n == 0 {
            return Err(refuse("a batch", "a batch holds at least one point"));
        }
        Ok(Self(n))
    }

    /// Its size.
    pub const fn size(self) -> usize {
        self.0
    }
}

/// The share of the points the network gets right in the mode: decisions for classes, exact
/// values for a curve.
fn share(net: &Network<Rational>, points: &Points, mode: Mode) -> Result<Rational, Error> {
    match points {
        Points::Classes(p) => agreement(net, p, mode),
        Points::Values(p) => {
            let rows: Vec<Row> = p.iter().map(|(x, y)| (x.clone(), vec![*y])).collect();
            score(net, &rows)
        }
    }
}

/// The host of one table: its parts, the budget and the calls made, whether the report was read,
/// the mode of arithmetic and the batches.
#[derive(Debug)]
pub struct Host {
    parts: Split,
    inputs: usize,
    outputs: usize,
    max_params: u128,
    budget: u32,
    calls: u32,
    report_read: bool,
    mode: Mode,
    batch: Option<(usize, Stream)>,
    reference: Network<Rational>,
    generation: u64,
}

impl Host {
    /// A host for `table` and its `parts`.
    ///
    /// - The gates use the table's inputs, the reference's outputs and `max_params`, by default
    ///   the reference's parameter count, so a candidate may not be larger than the reference.
    /// - `mode` is [`Mode::Exact`] or [`Mode::Float`]; every score the host takes uses it.
    /// - With a `batch`, each call scores on a fresh batch drawn from the stream `oracle.batch`
    ///   of `seed`; without one, on the whole aim part.
    ///
    /// Refused with `OutsideDomain`: an interval mode; a batch without a seed; float mode on a
    /// curve, whose values are scored exactly.
    pub fn new(
        table: &Table,
        parts: Split,
        budget: Budget,
        batch: Option<Batch>,
        mode: Mode,
        seed: Option<Seed>,
        max_params: Option<u128>,
    ) -> Result<Self, Error> {
        const OP: &str = "a host";
        if matches!(mode, Mode::Interval(_)) {
            return Err(refuse(OP, "a host scores in exact or float mode"));
        }
        if matches!(table.points, Points::Values(_)) && mode != Mode::Exact {
            return Err(refuse(OP, "a curve is scored in exact mode only"));
        }
        let batch = match (batch, seed) {
            (None, _) => None,
            (Some(b), Some(s)) => Some((b.size(), s.stream("oracle.batch"))),
            (Some(_), None) => return Err(refuse(OP, "a batch is drawn from a seed; give one")),
        };
        let widths: Vec<u64> = table.reference.widths().iter().map(|&w| w as u64).collect();
        let max_params = match max_params {
            Some(m) => m,
            None => params(&widths)?,
        };
        Ok(Self {
            parts,
            inputs: table.features.len(),
            outputs: table.reference.widths().last().copied().unwrap_or(0),
            max_params,
            budget: budget.0,
            calls: 0,
            report_read: false,
            mode,
            batch,
            reference: table.reference.clone(),
            generation: 0,
        })
    }

    /// The programmer's handle: it scores on the aim part and nothing else.
    pub fn aim(&mut self) -> Aim<'_> {
        Aim { host: self }
    }

    /// The handles' generation: it starts at 0, and [`Host::expire`] moves it on.
    pub const fn generation(&self) -> u64 {
        self.generation
    }

    /// Expires every handle made before now: a socket calls it when the answer returns, so a
    /// handle kept past its answer scores nothing. In Rust the borrow already ends there; a
    /// binding's handle, which cannot borrow, carries its generation to [`Host::aim_at`].
    pub const fn expire(&mut self) {
        self.generation = self.generation.saturating_add(1);
    }

    /// The handle of `generation`, if it is the current one. Refused with `OutsideDomain`: a
    /// handle that expired when its answer returned. The refusal costs no call and counts for
    /// nothing.
    pub fn aim_at(&mut self, generation: u64) -> Result<Aim<'_>, Error> {
        if generation != self.generation {
            return Err(refuse(
                "a handle",
                "the handle expired: its answer has returned",
            ));
        }
        Ok(self.aim())
    }

    /// The scored calls made so far.
    pub const fn calls(&self) -> u32 {
        self.calls
    }

    /// The scored calls left.
    pub const fn remaining(&self) -> u32 {
        self.budget - self.calls
    }

    /// The batches' draws taken so far on the stream `oracle.batch`, or `None` without batches.
    pub fn draws(&self) -> Option<u64> {
        self.batch.as_ref().map(|(_, s)| s.position())
    }

    /// True when `candidate` is no worse than `incumbent` on the select part (NB §11.2): its
    /// score there is at least the incumbent's. It costs nothing, changes no count, and its
    /// answer never reaches the programmer.
    pub fn keeps(
        &self,
        candidate: &Network<Rational>,
        incumbent: &Network<Rational>,
    ) -> Result<bool, Error> {
        let select = &self.parts.select;
        Ok(share(candidate, select, self.mode)? >= share(incumbent, select, self.mode)?)
    }

    /// The free gates `candidate` fails, as an answer to this host: shape, finiteness, bound and
    /// size (NB §11.2). It costs no call.
    pub(crate) fn gates(&self, candidate: &Candidate) -> Vec<Gate> {
        check(candidate, self.inputs, self.outputs, self.max_params)
    }

    /// The aim part with its answers, for an arm that is given labels instead of calls.
    #[cfg(feature = "trained")]
    pub(crate) fn aim_points(&self) -> &Points {
        &self.parts.aim
    }

    /// The score on the select part, which the host keeps and the programmer never sees. It costs
    /// no call.
    pub(crate) fn select(&self, net: &Network<Rational>) -> Result<Rational, Error> {
        share(net, &self.parts.select, self.mode)
    }

    /// The score on the report part. It costs no call and may be read after the budget is spent,
    /// but only once: the second reading is refused with `ReportRead`, whatever the network.
    pub fn report(&mut self, net: &Network<Rational>) -> Result<Rational, Error> {
        if self.report_read {
            return Err(Error::ReportRead);
        }
        let s = share(net, &self.parts.report, self.mode)?;
        self.report_read = true;
        Ok(s)
    }

    /// The experimenter's record of a run (NB §12.2): the networks it `start`ed from, found
    /// `best` and left in place `final`, the calls spent and the `seen` scores, with the scores the
    /// gains need. It is the host's one reading of the report part, so it is refused with
    /// `ReportRead` once the report part has been read, and the report part cannot be read after.
    pub fn record(
        &mut self,
        start: &Network<Rational>,
        best: &Network<Rational>,
        r#final: &Network<Rational>,
        seen: Option<(Rational, Rational)>,
    ) -> Result<Run, Error> {
        if self.report_read {
            return Err(Error::ReportRead);
        }
        let (aim, report, mode) = (&self.parts.aim, &self.parts.report, self.mode);
        let run = Run {
            start: start.clone(),
            best: best.clone(),
            r#final: r#final.clone(),
            calls: self.calls,
            seen,
            aim: (share(start, aim, mode)?, share(best, aim, mode)?),
            held_out: (share(start, report, mode)?, share(best, report, mode)?),
            reported: share(r#final, report, mode)?,
            ceiling: share(&self.reference, report, mode)?,
        };
        self.report_read = true;
        Ok(run)
    }

    /// The commonest class of the aim part, the lowest on a tie; `None` for a curve. For the
    /// majority arm: nothing outside the crate reads the aim part's labels.
    pub(crate) fn commonest(&self) -> Option<usize> {
        let Points::Classes(points) = &self.parts.aim else {
            return None;
        };
        let mut counts = vec![0usize; self.outputs];
        for (_, c) in points {
            if let Some(n) = counts.get_mut(*c) {
                *n += 1;
            }
        }
        let most = *counts.iter().max()?;
        counts.iter().position(|&n| n == most)
    }
}

/// What an arm leaves (NB §12.2): the network it started from, the best it saw and the one the
/// host left in place, the calls spent, and the scores the gains are made of, each taken in the
/// host's mode.
#[derive(Clone, Debug, PartialEq)]
pub struct Run {
    /// The network the arm started from.
    pub start: Network<Rational>,
    /// The best network seen.
    pub best: Network<Rational>,
    /// The network the host left in place.
    pub r#final: Network<Rational>,
    /// The host's scored calls when the run ended.
    pub calls: u32,
    /// The first and the best score seen on the aim part or its batches; `None` when the arm
    /// scored nothing.
    pub seen: Option<(Rational, Rational)>,
    /// The scores of `start` and of `best` on the whole aim part.
    pub aim: (Rational, Rational),
    /// The scores of `start` and of `best` on the report part.
    pub held_out: (Rational, Rational),
    /// The score of `final` on the report part.
    pub reported: Rational,
    /// The score of the table's reference network on the report part: the ceiling of a repair.
    pub ceiling: Rational,
}

/// The programmer's only handle on a [`Host`]: it borrows the host, scores on the aim part, and
/// reaches nothing else.
#[derive(Debug)]
pub struct Aim<'h> {
    host: &'h mut Host,
}

impl Aim<'_> {
    /// Scores a candidate on the aim part (NB §11.2): `(Some(score), [])`, or `(None, gates)`
    /// with the gates it fails, which costs nothing. The call after the `B`th is refused with
    /// `BudgetSpent`.
    pub fn evaluate(
        &mut self,
        candidate: &Candidate,
    ) -> Result<(Option<Rational>, Vec<Gate>), Error> {
        let h = &mut *self.host;
        let failed = check(candidate, h.inputs, h.outputs, h.max_params);
        if !failed.is_empty() {
            return Ok((None, failed));
        }
        if h.calls >= h.budget {
            return Err(Error::BudgetSpent { budget: h.budget });
        }
        let net = candidate.network()?;
        let aim = &h.parts.aim;
        let s = match &mut h.batch {
            None => share(&net, aim, h.mode)?,
            Some((n, stream)) => {
                let size = aim.len() as u64;
                let picks = (0..*n)
                    .map(|_| stream.below(size).map(|k| k as usize))
                    .collect::<Result<Vec<_>, _>>()?;
                let drawn = match aim {
                    Points::Classes(p) => {
                        Points::Classes(picks.iter().map(|&k| p[k].clone()).collect::<Vec<Point>>())
                    }
                    Points::Values(p) => {
                        Points::Values(picks.iter().map(|&k| p[k].clone()).collect())
                    }
                };
                share(&net, &drawn, h.mode)?
            }
        };
        h.calls += 1;
        Ok((Some(s), Vec::new()))
    }

    /// The scored calls made so far.
    pub fn calls(&self) -> u32 {
        self.host.calls
    }

    /// The scored calls left.
    pub fn remaining(&self) -> u32 {
        self.host.remaining()
    }

    /// Expires the host's handles, as [`Host::expire`]: a socket's last act on the handle.
    pub const fn expire(&mut self) {
        self.host.expire();
    }
}

/// The exact score of a network on points (NB §11.3): the re-score that checks a float-mode
/// result.
pub fn rescore_exact(net: &Network<Rational>, points: &[Point]) -> Result<Rational, Error> {
    agreement(net, points, Mode::Exact)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ground::edit::apply;
    use crate::make::data::{from_rule, split, MINIMUM};
    use crate::make::fault::{plant, Fault};
    use crate::make::grow::add_silent_unit;

    const SEED: Seed = Seed(20_261_204);

    fn q(n: i128, d: i128) -> Rational {
        Rational::new(n, d).unwrap()
    }

    fn d5() -> (Table, Split) {
        let t = from_rule("D5", None).unwrap();
        let parts = split(&t, SEED, MINIMUM).unwrap();
        (t, parts)
    }

    fn host(budget: u32) -> (Table, Host) {
        let (t, parts) = d5();
        let h = Host::new(&t, parts, Budget(budget), None, Mode::Exact, None, None).unwrap();
        (t, h)
    }

    fn c(net: &Network<Rational>) -> Candidate {
        Candidate::from(net)
    }

    #[test]
    fn the_budget_counts_scored_calls_only() {
        let (t, mut h) = host(5);
        let hot = plant(&t.reference, Fault::HotUnit { unit: 3 }).unwrap();
        let mut aim = h.aim();
        assert_eq!(aim.evaluate(&c(&hot)).unwrap(), (Some(q(109, 255)), vec![]));
        for _ in 0..4 {
            assert_eq!(
                aim.evaluate(&c(&t.reference)).unwrap(),
                (Some(Rational::ONE), vec![])
            );
        }
        assert_eq!(aim.remaining(), 0);
        assert_eq!(
            aim.evaluate(&c(&t.reference)).unwrap_err(),
            Error::BudgetSpent { budget: 5 }
        );
        assert_eq!(aim.calls(), 5);
        let (_, mut zero) = host(0);
        assert_eq!(
            zero.aim().evaluate(&c(&t.reference)).unwrap_err(),
            Error::BudgetSpent { budget: 0 }
        );
        assert_eq!(zero.calls(), 0);
    }

    #[test]
    fn the_gates_come_first_and_cost_nothing() {
        let (t, mut h) = host(1);
        let d5 = &t.reference;
        let Candidate::Layers(mut extra) = c(d5) else {
            panic!("layers")
        };
        let row = extra[1].w[0].clone();
        extra[1].w.push(row);
        let Candidate::Layers(mut nan) = c(d5) else {
            panic!("layers")
        };
        nan[0].w[0][0] = crate::ground::gate::Value::Float(f64::NAN);
        let candidates = [
            Candidate::Layers(extra),
            c(&apply(d5, "L1.W[0, 0] = 10000000").unwrap()),
            Candidate::Layers(nan),
            c(&add_silent_unit(
                d5,
                "L2",
                &[1, -2, 3, 0, -1, 2].map(Rational::integer),
                &Rational::integer(-3),
            )
            .unwrap()),
            Candidate::read("this is not a network"),
            Candidate::Unreadable,
        ];
        let mut aim = h.aim();
        let failed: Vec<Vec<Gate>> = candidates
            .iter()
            .map(|x| aim.evaluate(x).unwrap().1)
            .collect();
        assert_eq!(
            failed,
            [
                vec![Gate::Shape],
                vec![Gate::Bound],
                vec![Gate::Finite],
                vec![Gate::Size],
                vec![Gate::Shape],
                vec![Gate::Shape]
            ]
        );
        assert_eq!(aim.calls(), 0);
        aim.evaluate(&c(d5)).unwrap();
        // After the budget is spent the gates still answer, and first.
        assert_eq!(aim.evaluate(&candidates[3]).unwrap().1, vec![Gate::Size]);
        assert!(aim.evaluate(&c(d5)).is_err());
        assert_eq!(aim.calls(), 1);
        // A text that reads is a candidate like any other.
        let text = crate::ground::text::render(
            d5,
            crate::ground::text::Layout::Dense,
            crate::ground::text::Digits::Exact,
        );
        let (_, mut again) = host(1);
        assert_eq!(
            again.aim().evaluate(&Candidate::read(&text)).unwrap(),
            (Some(Rational::ONE), vec![])
        );
    }

    #[test]
    fn keeps_reads_the_select_part_and_report_reads_once() {
        let (t, mut h) = host(5);
        let d5 = &t.reference;
        let hot = plant(d5, Fault::HotUnit { unit: 3 }).unwrap();
        assert!(h.keeps(d5, &hot).unwrap() && !h.keeps(&hot, d5).unwrap());
        assert!(h.keeps(d5, d5).unwrap() && h.keeps(&hot, &hot).unwrap());
        // On the aim part mirror12 is better; on the select part hot1 is.
        let hot1 = plant(d5, Fault::HotUnit { unit: 1 }).unwrap();
        let mirror12 = plant(d5, Fault::MirroredInputs { columns: (1, 2) }).unwrap();
        assert!(h.keeps(&hot1, &mirror12).unwrap() && !h.keeps(&mirror12, &hot1).unwrap());
        let bias2 = plant(d5, Fault::OutputBias { row: 2 }).unwrap();
        assert!(h.keeps(&hot1, &bias2).unwrap() && h.keeps(&bias2, &hot1).unwrap());
        assert_eq!(h.calls(), 0);
        assert_eq!(h.report(&hot).unwrap(), q(61, 130));
        assert_eq!(h.report(d5).unwrap_err(), Error::ReportRead);
        assert_eq!(h.remaining(), 5);
        let (_, mut spent) = host(0);
        assert_eq!(spent.report(d5).unwrap(), Rational::ONE);
    }

    #[test]
    fn batches_are_drawn_with_replacement_on_one_counter() {
        let (t, parts) = d5();
        let hot = plant(&t.reference, Fault::HotUnit { unit: 3 }).unwrap();
        let make = |seed| {
            Host::new(
                &t,
                parts.clone(),
                Budget(400),
                Some(Batch::new(64).unwrap()),
                Mode::Exact,
                Some(seed),
                None,
            )
            .unwrap()
        };
        let mut h = make(SEED);
        let scores: Vec<Rational> = (0..5)
            .map(|_| h.aim().evaluate(&c(&hot)).unwrap().0.unwrap())
            .collect();
        assert_eq!(
            scores,
            [q(15, 32), q(27, 64), q(15, 32), q(29, 64), q(1, 2)]
        );
        assert_eq!(h.draws(), Some(320));
        // A refused call draws nothing.
        let bound = apply(&t.reference, "L1.W[0, 0] = 10000000").unwrap();
        let (mut a, mut b) = (make(SEED), make(SEED));
        a.aim().evaluate(&c(&hot)).unwrap();
        a.aim().evaluate(&c(&bound)).unwrap();
        a.aim().evaluate(&c(&hot)).unwrap();
        b.aim().evaluate(&c(&hot)).unwrap();
        b.aim().evaluate(&c(&hot)).unwrap();
        assert_eq!((a.draws(), a.calls()), (b.draws(), b.calls()));
        // The same seed gives the same scores.
        let (mut x, mut y) = (make(Seed(7)), make(Seed(7)));
        for _ in 0..20 {
            assert_eq!(
                x.aim().evaluate(&c(&hot)).unwrap(),
                y.aim().evaluate(&c(&hot)).unwrap()
            );
        }
        // A batch larger than the aim part is allowed.
        let mut big = Host::new(
            &t,
            parts.clone(),
            Budget(1),
            Some(Batch::new(1000).unwrap()),
            Mode::Exact,
            Some(SEED),
            None,
        )
        .unwrap();
        assert_eq!(
            big.aim().evaluate(&c(&t.reference)).unwrap().0,
            Some(Rational::ONE)
        );
        assert!(Batch::new(0).is_err());
        assert!(Host::new(
            &t,
            parts.clone(),
            Budget(1),
            Some(Batch::new(8).unwrap()),
            Mode::Exact,
            None,
            None
        )
        .is_err());
        assert!(Host::new(
            &t,
            parts,
            Budget(1),
            None,
            Mode::Interval(Rational::ZERO),
            None,
            None
        )
        .is_err());
    }

    #[test]
    fn float_mode_gives_the_exact_scores_on_whole_number_networks() {
        let (t, parts) = d5();
        let d5 = &t.reference;
        let nets = [
            d5.clone(),
            plant(d5, Fault::HotUnit { unit: 3 }).unwrap(),
            plant(d5, Fault::OutputBias { row: 0 }).unwrap(),
            plant(d5, Fault::SwappedOutputs { rows: (1, 2) }).unwrap(),
            plant(d5, Fault::MirroredInputs { columns: (0, 2) }).unwrap(),
        ];
        for net in &nets {
            for part in [&parts.aim, &parts.select, &parts.report] {
                let Points::Classes(p) = part else {
                    panic!("classes")
                };
                assert_eq!(
                    agreement(net, p, Mode::Float).unwrap(),
                    rescore_exact(net, p).unwrap()
                );
            }
        }
    }

    #[test]
    fn a_curve_is_hosted_in_exact_mode_and_scored_by_its_values() {
        let t = from_rule("D8", Some(SEED)).unwrap();
        let parts = split(&t, SEED, MINIMUM).unwrap();
        let new =
            |mode, batch| Host::new(&t, parts.clone(), Budget(3), batch, mode, Some(SEED), None);
        assert_eq!(
            new(Mode::Float, None).unwrap_err(),
            refuse("a host", "a curve is scored in exact mode only")
        );
        let Points::Values(aim) = &parts.aim else {
            panic!("values")
        };
        // The zero network is right exactly where the curve is 0.
        let zeros = aim.iter().filter(|(_, y)| *y == Rational::ZERO).count() as i128;
        let zero = t.reference.zeros_like();
        let mut whole = new(Mode::Exact, None).unwrap();
        assert_eq!(whole.commonest(), None);
        assert_eq!(
            whole.aim().evaluate(&c(&zero)).unwrap(),
            (Some(q(zeros, aim.len() as i128)), Vec::new())
        );
        // Batches of a curve are drawn as for classes, and the reference meets every value.
        let mut batched = new(Mode::Exact, Some(Batch::new(8).unwrap())).unwrap();
        assert_eq!(
            batched.aim().evaluate(&c(&t.reference)).unwrap(),
            (Some(Rational::ONE), Vec::new())
        );
        assert_eq!(batched.draws(), Some(8));
        let run = batched
            .record(&zero, &t.reference, &t.reference, None)
            .unwrap();
        assert_eq!(
            (run.aim.1, run.reported, run.ceiling, run.calls),
            (Rational::ONE, Rational::ONE, Rational::ONE, 1)
        );
        // The record is the one reading of the report part, so a second is refused.
        assert_eq!(
            batched.record(&zero, &zero, &zero, None).unwrap_err(),
            Error::ReportRead
        );
    }
}
