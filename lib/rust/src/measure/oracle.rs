//! `oracle`: budget; free gates; evaluate, keeps, report; fresh batches with replacement; two modes, exact re-score.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - ORACLE-BUDGET budget: [`Budget`], implemented
//! - ORACLE-FREE-GATES free gates: [`Aim::evaluate`] (refusals), implemented
//! - ORACLE-HOST evaluate, keeps, report: [`Aim::evaluate`], [`Host::offer`], [`Host::score`], [`Ticket`], [`Host::keeps`], [`Host::report`], [`Host::record`], [`Host`], [`Aim`], [`Run`], implemented
//! - ORACLE-BATCH fresh batches with replacement: [`Batch`], [`Batch::draw`], implemented
//! - ORACLE-RESCORE two modes, exact re-score: [`rescore_exact`], implemented
//! - ORACLE-RUN-BYTES an arm's run as ledger fields: [`Run::bytes`], [`Run::read`], [`Run::digest`], implemented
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
//!    through the host's calls. A refused call draws nothing. A batch score counts repeats. A call
//!    past the gates and the budget is counted, even when its score cannot be computed.
//!
//! [`Aim::evaluate`] is [`Host::offer`], which decides steps 1 and 2, counts the call and draws its
//! batch, then [`Host::score`], which takes step 3 and changes nothing. Offered calls may be scored
//! in any order, or at once, and answer as the same calls made one by one.

use crate::ground::gate::{check, Candidate, Gate};
use crate::ground::net::{Mode, Network};
use crate::ground::num::Rational;
use crate::ground::seed::{Seed, Stream};
use crate::ground::text::{field, hex, joined, render, sha256, Digits, Fields, Layout};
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
///
/// # Example
///
/// ```
/// use fastwsp::ground::gate::Candidate;
/// use fastwsp::ground::net::Mode;
/// use fastwsp::ground::seed::Seed;
/// use fastwsp::make::data::{from_rule, split};
/// use fastwsp::measure::oracle::{Budget, Host};
/// use fastwsp::Error;
///
/// let d7 = from_rule("D7", None)?;
/// // Budget(0): the zero-feedback setting. The first scored call is refused.
/// let mut host = Host::new(&d7, split(&d7, Seed(1), 5)?, Budget(0), None, Mode::Exact, None, None)?;
/// let refused = host.aim().evaluate(&Candidate::from(&d7.reference));
/// assert!(matches!(refused, Err(Error::BudgetSpent { budget: 0 })));
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Budget(pub u32);

/// Fresh batches of `n` points, drawn with replacement from the aim part (NB §11.2).
///
/// # Example
///
/// ```
/// use fastwsp::ground::seed::Seed;
/// use fastwsp::measure::oracle::Batch;
///
/// let batch = Batch::new(3)?;
/// let mut stream = Seed(1).stream("oracle.batch");
/// let picks = batch.draw(&mut stream, 2)?;
/// // Drawn with replacement, so a batch may be larger than the part it is drawn from.
/// assert_eq!(picks.len(), 3);
/// assert!(picks.iter().all(|&i| i < 2));
/// assert!(Batch::new(0).is_err());
/// # Ok::<(), fastwsp::Error>(())
/// ```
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

    /// One batch: its size in picks from `0..points`, each `below(points)` on `stream`, in
    /// order, so a point may be picked more than once and the size may exceed `points`. The
    /// stream moves on past the draws, and the next batch starts where this one stopped. The host
    /// draws each call's batch this way from its stream `oracle.batch`, with `points` the size of
    /// its aim part.
    ///
    /// Refused with `OutsideDomain` when `points` is 0, since there is nothing to draw from; the
    /// stream is then left where it was.
    pub fn draw(self, stream: &mut Stream, points: usize) -> Result<Vec<usize>, Error> {
        (0..self.0)
            .map(|_| stream.below(points as u64).map(|k| k as usize))
            .collect()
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
    batch: Option<(Batch, Stream)>,
    reference: Network<Rational>,
    offers: u64,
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
            (Some(b), Some(s)) => Some((b, s.stream("oracle.batch"))),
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
            offers: 0,
        })
    }

    /// The programmer's handle: it scores on the aim part and nothing else.
    pub fn aim(&mut self) -> Aim<'_> {
        Aim { host: self }
    }

    /// The scored calls made so far.
    pub const fn calls(&self) -> u32 {
        self.calls
    }

    /// The scored calls left.
    pub const fn remaining(&self) -> u32 {
        self.budget - self.calls
    }

    /// The size gate's limit: the most parameters a candidate may have, as given to the host,
    /// and the reference's parameter count otherwise. For an observed table the reference is its
    /// majority lookup, whose size grows with the inputs seen, so the limit says how much the gate
    /// admits.
    pub const fn max_params(&self) -> u128 {
        self.max_params
    }

    /// The batches' draws taken so far on the stream `oracle.batch`, or `None` without batches.
    pub fn draws(&self) -> Option<u64> {
        self.batch.as_ref().map(|(_, s)| s.position())
    }

    /// Offers a candidate for a call (§6.9): everything that fixes the call is decided here, in
    /// offer order, and the ticket carries it to [`Host::score`].
    /// - **Gates.** A candidate that fails them is answered at once with the gates it fails, and
    ///   costs no call.
    /// - **Budget.** The offer after the `B`th call is refused at once with `BudgetSpent`, and costs
    ///   and draws nothing.
    /// - **The call.** Otherwise the call is counted and its batch drawn from `oracle.batch`, one
    ///   counter running through the host's offers, whatever its score turns out to be.
    pub fn offer(&mut self, candidate: &Candidate) -> Ticket {
        let offer = self.offers;
        self.offers += 1;
        let answered = |answer| Ticket {
            offer,
            call: None,
            fixed: Fixed::Answered(answer),
        };
        let failed = check(candidate, self.inputs, self.outputs, self.max_params);
        if !failed.is_empty() {
            return answered(Ok((None, failed)));
        }
        if self.calls >= self.budget {
            return answered(Err(Error::BudgetSpent {
                budget: self.budget,
            }));
        }
        let net = match candidate.network() {
            Ok(net) => net,
            Err(e) => return answered(Err(e)),
        };
        let picks = match &mut self.batch {
            None => None,
            Some((batch, stream)) => match Batch::draw(*batch, stream, self.parts.aim.len()) {
                Ok(picks) => Some(picks),
                Err(e) => return answered(Err(e)),
            },
        };
        self.calls += 1;
        Ticket {
            offer,
            call: Some(self.calls),
            fixed: Fixed::Score { net, picks },
        }
    }

    /// The answer to an offered call: `(Some(score), [])` on the aim part or the ticket's batch,
    /// or what the offer fixed, `(None, gates)` or its refusal. It reads the aim part and nothing
    /// else, changes nothing, and gives the same answer whenever and however often it is asked,
    /// so tickets may be scored in any order or at once. A ticket whose batch does not index this
    /// host's aim part is refused with `OutsideDomain`.
    pub fn score(&self, ticket: &Ticket) -> Result<(Option<Rational>, Vec<Gate>), Error> {
        let (net, picks) = match &ticket.fixed {
            Fixed::Answered(answer) => return answer.clone(),
            Fixed::Score { net, picks } => (net, picks),
        };
        let aim = &self.parts.aim;
        let s = match picks {
            None => share(net, aim, self.mode)?,
            Some(picks) => {
                let foreign =
                    || refuse("a ticket", "its batch does not index this host's aim part");
                let drawn = match aim {
                    Points::Classes(p) => Points::Classes(
                        picks
                            .iter()
                            .map(|&k| p.get(k).cloned().ok_or_else(foreign))
                            .collect::<Result<Vec<Point>, _>>()?,
                    ),
                    Points::Values(p) => Points::Values(
                        picks
                            .iter()
                            .map(|&k| p.get(k).cloned().ok_or_else(foreign))
                            .collect::<Result<Vec<_>, _>>()?,
                    ),
                };
                share(net, &drawn, self.mode)?
            }
        };
        Ok((Some(s), Vec::new()))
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

const RUN_BYTES: &str = "an arm's run read from bytes";

fn pair(f: &Fields, name: &str, value: &str) -> Result<(Rational, Rational), Error> {
    match f.rationals(name, value)?[..] {
        [a, b] => Ok((a, b)),
        _ => Err(f.unread(format!("`{name}` is not two exact numbers: {value:?}"))),
    }
}

impl Run {
    /// The run as ledger fields, each `<name> SP <byte length> LF <value> LF`, in this order:
    /// `record arm-run`; `calls`; `seen`, the first and the best score seen joined by a space, or
    /// `-`; `aim` and `held-out`, the scores of `start` and of `best` joined by a space;
    /// `reported`; `ceiling`; and `start`, `best` and `final`, each a network in its grammar.
    /// Scores are exact, `p/q` in lowest terms, in either mode: a score counts the points decided
    /// right, and float mode changes only how each decision is taken. [`Run::read`] reads the
    /// bytes back.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::net::Mode;
    /// use fastwsp::ground::seed::Seed;
    /// use fastwsp::make::data::{from_rule, split};
    /// use fastwsp::measure::oracle::{Budget, Host, Run};
    ///
    /// let d7 = from_rule("D7", None)?;
    /// let mut host = Host::new(&d7, split(&d7, Seed(1), 5)?, Budget(0), None, Mode::Exact, None, None)?;
    /// let start = d7.reference.zeros_like();
    /// let run = host.record(&start, &d7.reference, &d7.reference, None)?;
    /// assert_eq!(run.reported, run.ceiling);
    /// let bytes = run.bytes();
    /// assert!(bytes.starts_with(b"record 7\narm-run\n"));
    /// assert_eq!(Run::read(&bytes)?, run);
    /// // The record was the host's one reading of the report part.
    /// assert!(host.report(&start).is_err());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn bytes(&self) -> Vec<u8> {
        let two = |(a, b): (Rational, Rational)| joined(&[a, b]);
        let net = |n: &Network<Rational>| render(n, Layout::Dense, Digits::Exact);
        let mut out = field("record", "arm-run");
        out.extend(field("calls", &self.calls.to_string()));
        out.extend(field("seen", &self.seen.map_or_else(|| "-".into(), two)));
        out.extend(field("aim", &two(self.aim)));
        out.extend(field("held-out", &two(self.held_out)));
        out.extend(field("reported", &self.reported.to_string()));
        out.extend(field("ceiling", &self.ceiling.to_string()));
        out.extend(field("start", &net(&self.start)));
        out.extend(field("best", &net(&self.best)));
        out.extend(field("final", &net(&self.r#final)));
        out
    }

    /// The SHA-256 of [`Run::bytes`], in hex.
    pub fn digest(&self) -> String {
        hex(&sha256(&self.bytes()))
    }

    /// A run read back from [`Run::bytes`]. Refused with `OutsideDomain`, naming the first field
    /// that does not read: bytes that are not ledger fields; a field missing or out of place; a
    /// number or a network that does not read; and a run that does not write back to the same
    /// bytes.
    pub fn read(bytes: &[u8]) -> Result<Self, Error> {
        let mut f = Fields::of(bytes, RUN_BYTES)?;
        f.header("arm-run")?;
        let calls = f.number("calls")?;
        let seen = match f.take("seen")?.as_str() {
            "-" => None,
            v => Some(pair(&f, "seen", v)?),
        };
        let aim = f.take("aim")?;
        let aim = pair(&f, "aim", &aim)?;
        let held_out = f.take("held-out")?;
        let held_out = pair(&f, "held-out", &held_out)?;
        let reported = f.rational("reported")?;
        let ceiling = f.rational("ceiling")?;
        let run = Self {
            start: f.network("start")?,
            best: f.network("best")?,
            r#final: f.network("final")?,
            calls,
            seen,
            aim,
            held_out,
            reported,
            ceiling,
        };
        f.end()?;
        f.written_back(&run.bytes(), bytes)?;
        Ok(run)
    }
}

/// One call as [`Host::offer`] fixed it: its place among the host's offers, its place among the
/// scored calls, and what [`Host::score`] needs. It holds the candidate and, with batches, the
/// indices drawn into the aim part; never the select or the report part.
#[derive(Clone, Debug, PartialEq)]
pub struct Ticket {
    offer: u64,
    call: Option<u32>,
    fixed: Fixed,
}

#[derive(Clone, Debug, PartialEq)]
enum Fixed {
    /// Answered at the offer: the gates it fails, or its refusal.
    Answered(Result<(Option<Rational>, Vec<Gate>), Error>),
    /// A scored call: the network, and the batch's indices into the aim part, or `None` for the
    /// whole aim part.
    Score {
        net: Network<Rational>,
        picks: Option<Vec<usize>>,
    },
}

impl Ticket {
    /// Its place among the host's offers, from 0.
    pub const fn offer(&self) -> u64 {
        self.offer
    }

    /// The scored calls when it was offered, itself included: `Some(n)` for the `n`th call, or
    /// `None` for an offer answered at once, which costs nothing.
    pub const fn call(&self) -> Option<u32> {
        self.call
    }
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
    /// `BudgetSpent`. It is [`Host::offer`], then [`Host::score`].
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::gate::{Candidate, Gate};
    /// use fastwsp::ground::net::Mode;
    /// use fastwsp::ground::num::Rational;
    /// use fastwsp::ground::seed::Seed;
    /// use fastwsp::make::data::{from_rule, split};
    /// use fastwsp::measure::oracle::{Budget, Host};
    /// use fastwsp::Error;
    ///
    /// let d7 = from_rule("D7", None)?;
    /// let mut host = Host::new(&d7, split(&d7, Seed(1), 5)?, Budget(1), None, Mode::Exact, None, None)?;
    /// let mut aim = host.aim();
    /// // A candidate that fails a gate is told which, and costs no call.
    /// assert_eq!(aim.evaluate(&Candidate::read("not a network"))?, (None, vec![Gate::Shape]));
    /// assert_eq!(aim.calls(), 0);
    /// // A scored call: the reference gets every point of the aim part right.
    /// assert_eq!(aim.evaluate(&Candidate::from(&d7.reference))?, (Some(Rational::ONE), vec![]));
    /// assert_eq!(aim.remaining(), 0);
    /// let again = aim.evaluate(&Candidate::from(&d7.reference));
    /// assert!(matches!(again, Err(Error::BudgetSpent { budget: 1 })));
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn evaluate(
        &mut self,
        candidate: &Candidate,
    ) -> Result<(Option<Rational>, Vec<Gate>), Error> {
        let ticket = self.host.offer(candidate);
        self.host.score(&ticket)
    }

    /// The scored calls made so far.
    pub fn calls(&self) -> u32 {
        self.host.calls
    }

    /// The scored calls left.
    pub fn remaining(&self) -> u32 {
        self.host.remaining()
    }
}

/// The exact score of a network on points (NB §11.3): the re-score that checks a float-mode
/// result.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::ground::text::parse;
/// use fastwsp::measure::oracle::rescore_exact;
///
/// // Two outputs, x and −x: the decision is 0 for x > 0 and 1 for x < 0.
/// let net = parse("arch 1-2 linear\nL1.W[:, :] = [1, -1]\nL1.b[:] = [0, 0]")?;
/// let r = Rational::integer;
/// let points = [(vec![r(1)], 0), (vec![r(2)], 0), (vec![r(-1)], 1), (vec![r(-3)], 0)];
/// assert_eq!(rescore_exact(&net, &points)?, Rational::new(3, 4)?);
/// # Ok::<(), fastwsp::Error>(())
/// ```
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

    /// An arm's run reads back from its bytes, its scores exact in either mode, with a seen score
    /// and without, and its digest is the SHA-256 of those bytes.
    #[test]
    fn a_run_reads_back_from_its_bytes() {
        let (t, parts) = d5();
        let hot = plant(&t.reference, Fault::HotUnit { unit: 3 }).unwrap();
        for (mode, seen) in [
            (Mode::Exact, Some((q(109, 255), Rational::ONE))),
            (Mode::Float, None),
        ] {
            let mut h = Host::new(&t, parts.clone(), Budget(2), None, mode, None, None).unwrap();
            h.aim().evaluate(&c(&hot)).unwrap();
            let run = h.record(&hot, &t.reference, &t.reference, seen).unwrap();
            let bytes = run.bytes();
            let back = Run::read(&bytes).unwrap();
            assert_eq!(back, run);
            assert_eq!(back.bytes(), bytes);
            assert_eq!(run.digest(), hex(&sha256(&bytes)));
        }
        let mut h = host(2).1;
        let bytes = h.record(&hot, &hot, &hot, None).unwrap().bytes();
        let mut list = crate::ground::text::fields(&bytes).unwrap();
        let refused = |list: &[(String, String)]| {
            let b: Vec<u8> = list.iter().flat_map(|(n, v)| field(n, v)).collect();
            match Run::read(&b) {
                Err(Error::OutsideDomain { operation, reason }) if operation == RUN_BYTES => reason,
                other => panic!("{other:?}"),
            }
        };
        list[2].1 = "1/2".into();
        assert_eq!(refused(&list), "`seen` is not two exact numbers: \"1/2\"");
        list[2].1 = "-".into();
        list[1].1 = "two".into();
        assert_eq!(refused(&list), "`calls` is not a whole number: \"two\"");
        list[1].1 = "0".into();
        list[9].1 = "arch 3".into();
        assert_eq!(refused(&list), "`final` is not a network");
        list[9].1 = list[8].1.clone();
        list.swap(7, 8);
        list[7].0 = "best".into();
        list[8].0 = "start".into();
        assert_eq!(refused(&list), "field 7 is `best` where `start` belongs");
    }

    /// The size gate's limit is the one given, and the reference's size otherwise; for an observed
    /// table that is its lookup's size.
    #[test]
    fn the_size_gate_reports_its_limit() {
        let (t, parts) = d5();
        let size = |net: &Network<Rational>| {
            let w: Vec<u64> = net.widths().iter().map(|&n| n as u64).collect();
            params(&w).unwrap()
        };
        assert_eq!(host(0).1.max_params(), size(&t.reference));
        let given = Host::new(&t, parts, Budget(0), None, Mode::Exact, None, Some(57)).unwrap();
        assert_eq!(given.max_params(), 57);
        let points = match &t.points {
            Points::Classes(p) => p.clone(),
            Points::Values(_) => unreachable!(),
        };
        let o = crate::make::data::from_points(&t.domain, &t.classes, &points).unwrap();
        let parts = split(&o.table, SEED, MINIMUM).unwrap();
        let h = Host::new(&o.table, parts, Budget(0), None, Mode::Exact, None, None).unwrap();
        assert_eq!(h.max_params(), size(&o.table.reference));
        assert!(h.max_params() > size(&t.reference));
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
    fn a_batch_is_its_size_in_draws_below_the_points_on_the_stream_it_is_given() {
        let mut stream = Seed(9).stream("oracle.batch");
        let mut again = Seed(9).stream("oracle.batch");
        let picks = Batch::new(40).unwrap().draw(&mut stream, 3).unwrap();
        let want: Vec<usize> = (0..40).map(|_| again.below(3).unwrap() as usize).collect();
        assert_eq!(picks, want);
        assert_eq!(stream.position(), again.position());
        assert!(picks.iter().all(|&k| k < 3));
        // With replacement: more picks than points, and every point drawn.
        assert!((0..3).all(|k| picks.contains(&k)));
        // The next batch goes on from where the last stopped.
        let next = Batch::new(2).unwrap().draw(&mut stream, 3).unwrap();
        assert_eq!(
            next,
            [
                again.below(3).unwrap() as usize,
                again.below(3).unwrap() as usize
            ]
        );
        // One point is drawn every time.
        assert_eq!(Batch::new(4).unwrap().draw(&mut stream, 1).unwrap(), [0; 4]);
        // The widest count of points is a count like any other.
        let wide = Batch::new(3)
            .unwrap()
            .draw(&mut stream, usize::MAX)
            .unwrap();
        assert!(wide.iter().all(|&k| k < usize::MAX));
        // Nothing to draw from is refused, and moves nothing.
        let at = stream.position();
        assert!(matches!(
            Batch::new(1).unwrap().draw(&mut stream, 0),
            Err(Error::OutsideDomain { .. })
        ));
        assert_eq!(stream.position(), at);
    }

    #[test]
    fn a_hosts_batch_is_the_batchs_draw_on_its_stream_of_the_seed() {
        let (t, parts) = d5();
        let batch = Batch::new(8).unwrap();
        let mut h = Host::new(
            &t,
            parts.clone(),
            Budget(3),
            Some(batch),
            Mode::Exact,
            Some(SEED),
            None,
        )
        .unwrap();
        let mut stream = SEED.stream("oracle.batch");
        for _ in 0..3 {
            let ticket = h.offer(&c(&t.reference));
            let Fixed::Score { picks, .. } = ticket.fixed else {
                panic!("the offer was answered");
            };
            assert_eq!(
                picks,
                Some(batch.draw(&mut stream, parts.aim.len()).unwrap())
            );
        }
        assert_eq!(h.draws(), Some(stream.position()));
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

    /// Batched hosts on D5 at budget 3: one to drive by offers, one by plain calls.
    fn batched() -> (Table, Host, Host) {
        let (t, parts) = d5();
        let new = || {
            Host::new(
                &t,
                parts.clone(),
                Budget(3),
                Some(Batch::new(8).unwrap()),
                Mode::Exact,
                Some(SEED),
                None,
            )
            .unwrap()
        };
        let (a, b) = (new(), new());
        (t, a, b)
    }

    #[test]
    fn offers_scored_in_any_order_answer_as_calls_made_one_by_one() {
        let (t, mut offered, mut called) = batched();
        let hot = plant(&t.reference, Fault::HotUnit { unit: 3 }).unwrap();
        let huge = apply(&t.reference, "L1.W[0, 0] = 10000000").unwrap();
        let candidates = [
            c(&t.reference),
            c(&hot),
            c(&huge),
            Candidate::read("not a network"),
            c(&hot),
            c(&t.reference),
        ];
        let tickets: Vec<Ticket> = candidates.iter().map(|x| offered.offer(x)).collect();
        // Everything is fixed at the offer: the calls counted, the batches drawn.
        assert_eq!((offered.calls(), offered.draws()), (3, Some(24)));
        assert_eq!(
            tickets.iter().map(Ticket::offer).collect::<Vec<_>>(),
            [0, 1, 2, 3, 4, 5]
        );
        assert_eq!(
            tickets.iter().map(Ticket::call).collect::<Vec<_>>(),
            [Some(1), Some(2), None, None, Some(3), None]
        );
        let mut backwards: Vec<_> = tickets.iter().rev().map(|k| offered.score(k)).collect();
        backwards.reverse();
        let one_by_one: Vec<_> = candidates
            .iter()
            .map(|x| called.aim().evaluate(x))
            .collect();
        assert_eq!(backwards, one_by_one);
        assert_eq!(
            one_by_one[5].clone().unwrap_err(),
            Error::BudgetSpent { budget: 3 }
        );
        assert_eq!((called.calls(), called.draws()), (3, Some(24)));
        // A ticket scores the same however often it is scored, and on no other host's points.
        assert_eq!(offered.score(&tickets[1]), one_by_one[1]);
        let (_, mut whole) = host(3);
        let elsewhere = whole.offer(&c(&t.reference));
        assert!(offered.score(&elsewhere).is_ok());
        let (_, _, mut wide) = batched();
        let mut tickets = Vec::new();
        for _ in 0..3 {
            tickets.push(wide.offer(&c(&t.reference)));
        }
        let (small, _) = {
            let s = from_rule("D1", Some(SEED)).unwrap();
            let parts = split(&s, SEED, MINIMUM).unwrap();
            let h = Host::new(&s, parts, Budget(1), None, Mode::Exact, None, None).unwrap();
            (h, s)
        };
        assert_eq!(
            small.score(&tickets[0]).unwrap_err().name(),
            "OutsideDomain"
        );
    }

    #[test]
    fn a_call_past_the_gates_and_the_budget_counts_even_when_its_score_overflows() {
        let (t, mut h) = host(2);
        // Every weight within the bound, but their denominators overflow an exact score.
        let edits = "L1.W[0, 0] = 1/170141183460469231731687303715884105727\nL1.W[0, 1] = 1/2305843009213693951\nL1.W[0, 2] = 1/618970019642690137449562111";
        let tiny = apply(&t.reference, edits).unwrap();
        let ticket = h.offer(&c(&tiny));
        assert_eq!((ticket.call(), h.calls()), (Some(1), 1));
        assert_eq!(h.score(&ticket).unwrap_err().name(), "Overflow");
        // Called one by one it is the same: the call is counted, and its refusal is its answer.
        let (_, mut g) = host(2);
        assert_eq!(g.aim().evaluate(&c(&tiny)).unwrap_err().name(), "Overflow");
        assert_eq!(g.calls(), 1);
    }
}
