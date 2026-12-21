//! `protocol`: arms x controls x repeats.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - PROTOCOL-RUN arms x controls x repeats: [`plan`], [`Plan`], [`judge`], [`order`], [`replay`], [`Record`], [`Call`], [`Planned`], [`Judgement`], [`Replay`], implemented
//!
//! A run calls each arm once in every repeat, in a counterbalanced order, and records where
//! each call sat. A read task's call is a triple: the network, a symmetric copy of it, and its
//! relabelled twin. A served programmer need not repeat itself: its answer may depend on how many
//! calls its server answered before, which no seed controls. So the order is balanced, each
//! call's position is recorded, and the calls answered before the run are declared. After the
//! last call comes one report pass, where every answer is scored and judged by the success
//! rule fixed before the run (`measure::stat::judge`). A run is its [`plan`], each call a
//! [`socket::Session`] the caller drives, in any order or at once, then [`judge`].

use crate::error::amount;
use crate::ground::edit::apply;
use crate::ground::net::{decide, Network};
use crate::ground::num::Rational;
use crate::ground::seed::Seed;
use crate::ground::text::Fields;
use crate::host::socket;
use crate::host::task::{Kind, Reply, Task, Verdict as Score};
use crate::know::read::RuleList;
use crate::law::count::{edit_size, params};
use crate::law::sym::symmetric_copy;
use crate::law::table::{tabulate, Point};
use crate::make::build::Rule;
use crate::make::data::{move_rows, relabel_twin, split, Points, Split, MINIMUM};
use crate::measure::ledger::{field, hex, sha256};
use crate::measure::oracle::{Budget, Host};
use crate::measure::stat::{self, Bits, Evidence, SuccessRule, Verdict, CONDITIONS, TAGS};
use crate::search::arm::{placebo, random_search};
use crate::Error;

const OP: &str = "a protocol run";

fn refuse(reason: impl Into<String>) -> Error {
    Error::OutsideDomain {
        operation: OP,
        reason: reason.into(),
    }
}

/// One call: where it sat, which arm made it, and the digests of what it saw and gave.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Call {
    /// The repeat, from 0.
    pub repeat: usize,
    /// The slot within the repeat, from 0.
    pub slot: usize,
    /// The calls the programmer's server had answered before this one: the run's `before` plus
    /// the call's index in the run.
    pub position: u64,
    /// The arm's name.
    pub arm: String,
    /// The digest of the view the arm was shown.
    pub view: String,
    /// The digest of the answer: SHA-256 of the field `text` or `index` with its value, or `-`
    /// for nothing.
    pub answer: String,
    /// The scored calls the answer spent on its own host.
    pub spent: u32,
    /// For a read task, which member of the repeat's triple the call read: `network`, `copy` or
    /// `twin`.
    pub member: Option<&'static str>,
}

/// How an arm's repeats were judged.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Judgement {
    /// P1 and P3: each repeat judged alone. The successes, the repeats, and the first reason a
    /// repeat failed.
    Tally {
        /// The repeats that succeeded.
        successes: usize,
        /// The repeats.
        repeats: usize,
        /// The first failing repeat's first reason.
        first: Option<String>,
    },
    /// P2, P5 and P6: the repeats judged together.
    Verdict(Verdict),
    /// P4: each repeat's triple judged alone, as in [`Judgement::Tally`], and the repeats in which
    /// each member's reading was right on its own: agreement 1 within the size bound.
    Members {
        /// The repeats that succeeded.
        successes: usize,
        /// The repeats.
        repeats: usize,
        /// The first failing repeat's first reason.
        first: Option<String>,
        /// The repeats whose network reading was right.
        network: usize,
        /// The repeats whose copy reading was right.
        copy: usize,
        /// The repeats whose twin reading was right.
        twin: usize,
    },
}

/// A run: its seed, the declared calls before it, the order, every call, and each arm's
/// judgement in the order the arms were given.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Record {
    /// The run's seed.
    pub seed: Seed,
    /// The calls the programmers' server answered before the run, as declared.
    pub before: u64,
    /// The arms' order in each repeat, as indices into the arms.
    pub order: Vec<Vec<usize>>,
    /// Every call, in the order made.
    pub calls: Vec<Call>,
    /// Each arm's name and judgement.
    pub judgements: Vec<(String, Judgement)>,
}

/// The arms' order in each repeat, a cyclic Latin square: repeat `r` takes the arms rotated left
/// by `(o + r) mod k`, with `o` one draw below `k` from the stream `protocol.order`. Each arm
/// takes each slot exactly `repeats / k` times. Refused: no arms, and repeats that are not a
/// whole multiple of `k`, or none.
pub fn order(seed: Seed, k: usize, repeats: usize) -> Result<Vec<Vec<usize>>, Error> {
    if k == 0 {
        return Err(refuse("there are no arms"));
    }
    if repeats == 0 || !repeats.is_multiple_of(k) {
        return Err(refuse(format!(
            "{repeats} repeats are not a whole multiple of the {k} arms"
        )));
    }
    let o = seed.stream("protocol.order").below(k as u64)? as usize;
    Ok((0..repeats)
        .map(|r| (0..k).map(|j| (o + r + j) % k).collect())
        .collect())
}

fn answer_digest(a: &Reply) -> String {
    match a {
        Reply::Text(t) => hex(&sha256(&field("text", t))),
        Reply::Index(i) => hex(&sha256(&field("index", &i.to_string()))),
        Reply::Nothing => "-".into(),
    }
}

fn classes(p: &Points) -> Result<&[Point], Error> {
    match p {
        Points::Classes(p) => Ok(p),
        Points::Values(_) => Err(refuse("the points are a curve's")),
    }
}

fn bits(net: &Network<Rational>, points: &[Point]) -> Result<Bits, Error> {
    points
        .iter()
        .map(|(x, y)| decide(net, x).map(|d| d == *y))
        .collect()
}

fn outputs(net: &Network<Rational>, domain: &[Vec<Rational>]) -> Result<Vec<Vec<Rational>>, Error> {
    Ok(tabulate(net, domain)?.into_iter().map(|(_, y)| y).collect())
}

fn first_reason(v: &Verdict) -> Option<String> {
    v.unmet.first().map(|(_, reason)| reason.clone())
}

/// Each repeat judged alone, for P1 and P3.
fn tally(per_repeat: Vec<Result<Verdict, String>>) -> Judgement {
    let repeats = per_repeat.len();
    let mut successes = 0;
    let mut first = None;
    for v in per_repeat {
        match v {
            Ok(v) if v.tag == "success" => successes += 1,
            Ok(v) => {
                first = first.or_else(|| first_reason(&v));
            }
            Err(reason) => first = first.or(Some(reason)),
        }
    }
    Judgement::Tally {
        successes,
        repeats,
        first,
    }
}

/// One call of a [`Plan`]: where it sits, which arm makes it, and the digest of the view it
/// shows. A run's [`Call`] adds the answer and the calls it spent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Planned {
    /// The repeat, from 0.
    pub repeat: usize,
    /// The slot within the repeat, from 0.
    pub slot: usize,
    /// The calls the programmer's server had answered before this one.
    pub position: u64,
    /// The arm's name.
    pub arm: String,
    /// The digest of the view the call shows.
    pub view: String,
    /// For a read task, the member of the repeat's triple: `network`, `copy` or `twin`.
    pub member: Option<&'static str>,
    index: usize,
}

/// A run settled before its first call (§6.14): every refusal, the order, each call's place,
/// arm, member and view, and for P4 the copies and the twin. Each call is then a
/// [`socket::Session`] the caller drives, in any order or at once, and [`judge`] makes the record
/// from their outcomes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    task: Task,
    rule: SuccessRule,
    recorded: String,
    arms: Vec<String>,
    repeats: usize,
    seed: Seed,
    before: u64,
    order: Vec<Vec<usize>>,
    calls: Vec<Planned>,
    parts: Split,
    gate: Option<u128>,
    allowed: u32,
    copies: Vec<Task>,
    twin: Option<Task>,
}

impl Plan {
    /// Every call, in the order a run makes them.
    pub fn calls(&self) -> &[Planned] {
        &self.calls
    }

    /// The arms' order in each repeat, as indices into the arms.
    pub fn order(&self) -> &[Vec<usize>] {
        &self.order
    }

    /// A fresh host for a call: the task's split, or the one the plan drew, at the task's
    /// budget, with the size gate of the task's architecture for write and grow and the
    /// reference's otherwise. No call's host is another's.
    pub fn host(&self) -> Result<Host, Error> {
        Host::new(
            self.task.table(),
            self.parts.clone(),
            Budget(self.allowed),
            None,
            crate::ground::net::Mode::Exact,
            None,
            self.gate,
        )
    }

    /// The task call `call` poses: the run's task, or for P4 the repeat's copy or the twin.
    /// Refused with `OutsideDomain`: a call the plan does not have.
    pub fn task(&self, call: usize) -> Result<&Task, Error> {
        let c = self.calls.get(call).ok_or_else(|| {
            refuse(format!(
                "the plan has {} calls, and {call} is not one",
                self.calls.len()
            ))
        })?;
        Ok(match (c.member, self.copies.get(c.repeat), &self.twin) {
            (Some("copy"), Some(copy), _) => copy,
            (Some("twin"), _, Some(twin)) => twin,
            _ => &self.task,
        })
    }

    /// The session of call `call`: its task posed on a fresh [`Plan::host`], in the zero-feedback
    /// setting at budget 0 and the budgeted one otherwise. Refused with `OutsideDomain`: a call
    /// the plan does not have.
    pub fn start(&self, call: usize) -> Result<socket::Session, Error> {
        let setting = if self.allowed == 0 {
            socket::Setting::Once
        } else {
            socket::Setting::Budgeted
        };
        socket::Session::start(setting, self.task(call)?, self.host()?)
    }
}

/// The plan of a run (NB §14.1–§14.3): every refusal, before any call, and everything the calls
/// do not decide. `arms` are the arms' names, in the order their judgements are given. Each
/// repeat calls every arm once, in [`order`]'s order, with the task's view; a call's position is
/// `before` plus its index in the run.
///
/// Every call is a [`socket::Session`] on a fresh host of its own ([`Plan::start`]), at the
/// task's budget `B`: in the zero-feedback setting for `B = 0` and the budgeted one otherwise, so
/// a repeat is a replicate and no call's oracle informs another's. The host holds the task's
/// split, or for a task without one the split `make::data::split(table, seed, 16)`, the same for
/// every call; its size gate is the task's architecture for write and grow, and the reference's
/// otherwise. The caller drives each session, in any order or at once, and its outcome records
/// the calls it spent. Since a fresh host always holds exactly the task's budget, the choice
/// between the two settings is not observable from outside a run.
///
/// Then [`judge`] makes one report pass: it scores every answer and judges each arm by `rule`, on
/// its own repeats:
/// - **P1** and **P3**, each repeat alone ([`Judgement::Tally`]). P3 compares the outputs at
///   every point of the table.
/// - **P5**, the repeats together. An answer that does not read leaves the network as it is.
/// - **P2**, the repeats together, against controls the run makes itself: in repeat `r`, one
///   placebo and one random search at the rule's budget, both at the size of the arm's own
///   edit in `r` (at least 1), on the seed drawn `r`-th below 2³² from `protocol.controls`. An
///   answer that does not read is no edit. The arm's calls are those its call spent.
/// - **P6**, the repeats together: in each, whether a right candidate is among them, whether the
///   one kept is right, and the random pick's chance. An answer that names no candidate keeps
///   none, so it is not kept right.
/// - **P4**, each repeat's triple alone ([`Judgement::Members`]). An arm's slot is three adjacent
///   calls: the network; its symmetric copy `law::sym::symmetric_copy(net, s)`, with `s` drawn
///   `r`-th below 2³² from `protocol.copy`, so every arm in repeat `r` reads the same copy; and
///   its twin, the network with every decision `y` moved to `(y + 1) mod a` on the relabelled
///   table, which needs no seed. The members go in the order network, copy, twin, rotated left
///   by `r mod 3`, by the repeat and never by the slot, so each member is first in a third of the
///   repeats. The network's reading gives the agreement and the size; `same` holds when it and
///   the copy's both parse and are equal in normal form; and the twin's reading must equal the
///   network's with every decision relabelled, in normal form. A copy catches a reader keyed on
///   the text it is given, and the twin one that recalls the task. Each member is also counted
///   right on its own when its reading would pass with `same` granted.
///
/// Refused before any call: a rule that is not the recorded one, a rule for another problem,
/// fewer repeats than the rule's, no arms or a name twice, repeats that are not a whole multiple
/// of the arms, for P2 a task budget that is not the rule's, for P4 repeats that are not a whole
/// multiple of 3, and for P6 candidates of which none is right.
///
/// # Example
///
/// ```
/// use fastwsp::ground::edit::diff;
/// use fastwsp::ground::seed::Seed;
/// use fastwsp::host::protocol::{judge, plan, Judgement};
/// use fastwsp::host::socket::Answer;
/// use fastwsp::host::task::Task;
/// use fastwsp::make::data::from_rule;
/// use fastwsp::make::fault::{plant, Fault};
/// use fastwsp::measure::stat::SuccessRule;
///
/// let d7 = from_rule("D7", None)?;
/// // P5, the healthy control: leaving the network as it is is allowed.
/// let task = Task::healthy(&d7, &d7.reference, 0)?;
/// let rule = SuccessRule::new("P5", &[])?;
/// // Two arms, 4 repeats: every refusal comes now, before any call.
/// let run = plan(&task, &rule, &rule.digest(), &["keep", "break"], 4, Seed(1), 0)?;
/// let harm = diff(&d7.reference, &plant(&d7.reference, Fault::HotUnit { unit: 1 })?)?.to_string();
/// let mut outcomes = Vec::new();
/// for (i, call) in run.calls().iter().enumerate() {
///     let answer = if call.arm == "keep" { Answer::Edit(String::new()) } else { Answer::Edit(harm.clone()) };
///     outcomes.push(run.start(i)?.submit(answer)?);
/// }
/// let record = judge(&run, &outcomes)?;
/// assert_eq!(record.calls.len(), 8);
/// // Each arm judged by the rule, its repeats together.
/// let tags: Vec<&str> = record.judgements.iter().map(|(_, j)| match j {
///     Judgement::Verdict(v) => v.tag,
///     _ => "-",
/// }).collect();
/// assert_eq!(tags, ["success", "failed"]);
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[allow(clippy::too_many_arguments)]
pub fn plan(
    task: &Task,
    rule: &SuccessRule,
    recorded: &str,
    arms: &[&str],
    repeats: usize,
    seed: Seed,
    before: u64,
) -> Result<Plan, Error> {
    // Every refusal comes before the first call.
    if rule.digest() != recorded {
        return Err(refuse("the rule is not the one recorded before the run"));
    }
    let kind = task.kind();
    match kind {
        Kind::Read if !repeats.is_multiple_of(3) => {
            return Err(refuse(format!(
                "{repeats} repeats: P4 needs a whole multiple of 3, so that each member of the triple goes first in a third"
            )));
        }
        Kind::Choose if task.odds()?.is_some_and(|(any, _)| !any) => {
            return Err(refuse(
                "no candidate is right: P6 judges a choice among candidates of which one is right",
            ));
        }
        _ => {}
    }
    if rule.problem() != kind.problem() {
        return Err(refuse(format!(
            "the rule is for {}, and the task is {}, {}",
            rule.problem(),
            kind.name(),
            kind.problem()
        )));
    }
    let value = |name: &str| {
        rule.values()
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, v)| *v)
    };
    if let Some(least) = value("repeats") {
        if Rational::integer(repeats as i128) < least {
            return Err(refuse(format!(
                "{}, fewer than the rule's repeats {least}",
                amount(repeats, "repeat")
            )));
        }
    }
    if arms.is_empty() {
        return Err(refuse("there are no arms"));
    }
    for (i, name) in arms.iter().enumerate() {
        if arms[..i].contains(name) {
            return Err(refuse(format!("the arm name {name:?} is given twice")));
        }
    }
    let budget = value("budget");
    if kind == Kind::Repair {
        let given = task.budget().map(|b| Rational::integer(i128::from(b)));
        if given != budget {
            return Err(refuse(format!(
                "the task's budget {} is not the rule's budget {}",
                task.budget().unwrap_or(0),
                budget.unwrap_or(Rational::ZERO)
            )));
        }
    }
    let order = order(seed, arms.len(), repeats)?;
    let digest = task.digest()?;
    let table = task.table();
    let parts = match task.split() {
        Some(s) => s.clone(),
        None => split(table, seed, MINIMUM)?,
    };
    let gate = match task.arch() {
        Some(arch) => Some(params(
            &arch.widths().iter().map(|&w| w as u64).collect::<Vec<_>>(),
        )?),
        None => None,
    };
    let allowed = task.budget().unwrap_or(0);
    // For a read task, each repeat's symmetric copy, and the twin, with their digests.
    let mut copies = Vec::new();
    let mut twin = None;
    if let (Kind::Read, Some(net)) = (kind, task.network()) {
        let mut draws = seed.stream("protocol.copy");
        for _ in 0..repeats {
            let copy = Task::read(table, &symmetric_copy(net, Seed(draws.below(1 << 32)?))?)?;
            let d = copy.digest()?;
            copies.push((copy, d));
        }
        let a = table.classes.len();
        let to: Vec<usize> = (0..a).map(|y| (y + 1) % a).collect();
        let t = Task::read(&relabel_twin(table, None)?, &move_rows(net, &to)?)?;
        let d = t.digest()?;
        twin = Some((t, d));
    }
    // The calls.
    let mut calls =
        Vec::with_capacity(repeats * arms.len() * if copies.is_empty() { 1 } else { 3 });
    for (r, row) in order.iter().enumerate() {
        let members: Vec<(Option<&'static str>, &String)> = match (copies.get(r), &twin) {
            (Some((_, d)), Some((_, td))) => {
                let mut m = vec![
                    (Some("network"), &digest),
                    (Some("copy"), d),
                    (Some("twin"), td),
                ];
                m.rotate_left(r % 3);
                m
            }
            _ => vec![(None, &digest)],
        };
        for (slot, &a) in row.iter().enumerate() {
            for &(member, view) in &members {
                let position = before
                    .checked_add(calls.len() as u64)
                    .ok_or(Error::Overflow { operation: OP })?;
                calls.push(Planned {
                    repeat: r,
                    slot,
                    position,
                    arm: arms[a].to_string(),
                    view: view.clone(),
                    member,
                    index: a,
                });
            }
        }
    }
    Ok(Plan {
        task: task.clone(),
        rule: rule.clone(),
        recorded: recorded.to_string(),
        arms: arms.iter().map(|n| (*n).to_string()).collect(),
        repeats,
        seed,
        before,
        order,
        calls,
        parts,
        gate,
        allowed,
        copies: copies.into_iter().map(|(c, _)| c).collect(),
        twin: twin.map(|(t, _)| t),
    })
}

/// The record of a planned run from its calls' outcomes, one for each call in [`Plan::calls`]'s
/// order, however they were made: the one report pass [`plan`] describes, with the controls it
/// runs itself and each arm's judgement. Refused with `OutsideDomain`: an outcome missing or extra,
/// one whose view is not its call's, and one that spent more calls than the task's budget.
pub fn judge(plan: &Plan, outcomes: &[socket::Outcome]) -> Result<Record, Error> {
    if outcomes.len() != plan.calls.len() {
        return Err(refuse(format!(
            "{} for the plan's {}",
            amount(outcomes.len(), "outcome"),
            amount(plan.calls.len(), "call")
        )));
    }
    let (task, rule, recorded, repeats, seed) = (
        &plan.task,
        &plan.rule,
        plan.recorded.as_str(),
        plan.repeats,
        plan.seed,
    );
    let kind = task.kind();
    let k = plan.arms.len();
    let mut calls = Vec::with_capacity(outcomes.len());
    let mut answers: Vec<Vec<(Reply, u32)>> = vec![Vec::with_capacity(repeats); k];
    let mut copy_answers: Vec<Vec<Reply>> = vec![Vec::with_capacity(repeats); k];
    let mut twin_answers: Vec<Vec<Reply>> = vec![Vec::with_capacity(repeats); k];
    for (i, (planned, outcome)) in plan.calls.iter().zip(outcomes).enumerate() {
        if outcome.view != planned.view {
            return Err(refuse(format!(
                "outcome {i} was given another view than its call's"
            )));
        }
        if outcome.calls > plan.allowed {
            return Err(refuse(format!(
                "outcome {i} spent {}, over the task's budget of {}",
                amount(outcome.calls as usize, "call"),
                plan.allowed
            )));
        }
        let answer = outcome.answer.reply();
        calls.push(Call {
            repeat: planned.repeat,
            slot: planned.slot,
            position: planned.position,
            arm: planned.arm.clone(),
            view: planned.view.clone(),
            answer: answer_digest(&answer),
            spent: outcome.calls,
            member: planned.member,
        });
        let a = planned.index;
        match planned.member {
            Some("copy") => copy_answers[a].push(answer),
            Some("twin") => twin_answers[a].push(answer),
            _ => answers[a].push((answer, outcome.calls)),
        }
    }
    // The one report pass.
    let mut judgements = Vec::with_capacity(k);
    for (a, name) in plan.arms.iter().enumerate() {
        let judged = match kind {
            Kind::Write => {
                let mut per = Vec::with_capacity(repeats);
                for (answer, _) in &answers[a] {
                    per.push(match (task.score(answer)?, answer) {
                        (Score::Write { right, .. }, Reply::Text(t)) => {
                            let net = crate::ground::text::parse(t)?;
                            let widths: Vec<u64> = net.widths().iter().map(|&w| w as u64).collect();
                            let evidence = Evidence::Write {
                                agreement: right,
                                params: params(&widths)?,
                            };
                            Ok(stat::judge(rule, &evidence, recorded)?)
                        }
                        (Score::Refused(r), _) => Err(r.join(", ")),
                        _ => Err("does not read".to_string()),
                    });
                }
                tally(per)
            }
            Kind::Grow => {
                let given = task.network().ok_or_else(|| refuse("no network"))?;
                let domain = &task.table().domain;
                let before_outputs = outputs(given, domain)?;
                let mut per = Vec::with_capacity(repeats);
                for (answer, _) in &answers[a] {
                    per.push(match (task.score(answer)?, answer) {
                        (Score::Grow { .. }, Reply::Text(t)) => {
                            let grown = crate::ground::text::parse(t)?;
                            let evidence = Evidence::Grow {
                                before: before_outputs.clone(),
                                after: outputs(&grown, domain)?,
                            };
                            Ok(stat::judge(rule, &evidence, recorded)?)
                        }
                        (Score::Refused(r), _) => Err(r.join(", ")),
                        _ => Err("does not read".to_string()),
                    });
                }
                tally(per)
            }
            Kind::Healthy => {
                let net = task.network().ok_or_else(|| refuse("no network"))?;
                let changed = answers[a]
                    .iter()
                    .map(|(answer, _)| match answer {
                        Reply::Text(t) => apply(net, t.as_str()).is_ok_and(|after| after != *net),
                        _ => false,
                    })
                    .collect();
                Judgement::Verdict(stat::judge(rule, &Evidence::Healthy { changed }, recorded)?)
            }
            Kind::Repair => {
                let faulty = task.network().ok_or_else(|| refuse("no network"))?;
                let split = task.split().ok_or_else(|| refuse("no split"))?;
                let table = task.table();
                let report = classes(&split.report)?;
                let count = |b: &Bits| b.iter().filter(|v| **v).count();
                let start = count(&bits(faulty, report)?);
                let ceiling = count(&bits(&table.reference, report)?);
                let budget = task.budget().unwrap_or(0);
                let mut controls = Seed(seed.0).stream("protocol.controls");
                let (mut arm, mut search, mut placebos) = (vec![], vec![], vec![]);
                for (answer, spent) in &answers[a] {
                    let after = match answer {
                        Reply::Text(t) => {
                            apply(faulty, t.as_str()).unwrap_or_else(|_| faulty.clone())
                        }
                        _ => faulty.clone(),
                    };
                    let size = edit_size(faulty, &after)?.max(1);
                    let s = Seed(controls.below(1 << 32)?);
                    let host = || {
                        Host::new(
                            table,
                            split.clone(),
                            Budget(budget),
                            None,
                            crate::ground::net::Mode::Exact,
                            None,
                            None,
                        )
                    };
                    let p = placebo(&mut host()?, faulty, size, s)?;
                    let q = random_search(&mut host()?, faulty, size, s)?;
                    arm.push((bits(&after, report)?, *spent));
                    search.push((bits(&q.r#final, report)?, q.calls));
                    placebos.push(bits(&p.r#final, report)?);
                }
                let evidence = Evidence::Repair {
                    m: report.len(),
                    start,
                    ceiling,
                    arm,
                    search,
                    placebo: placebos,
                };
                Judgement::Verdict(stat::judge(rule, &evidence, recorded)?)
            }
            Kind::Choose => {
                let (any, chance) = task.odds()?.ok_or_else(|| refuse("no candidates"))?;
                let mut kept = Vec::with_capacity(repeats);
                for (answer, _) in &answers[a] {
                    let right = matches!(
                        task.score(answer)?,
                        Score::Choose {
                            kept_right: true,
                            ..
                        }
                    );
                    kept.push((any, right, chance));
                }
                Judgement::Verdict(stat::judge(
                    rule,
                    &Evidence::Choose { repeats: kept },
                    recorded,
                )?)
            }
            Kind::Read => {
                let net = task.network().ok_or_else(|| refuse("no network"))?;
                let w = net.widths();
                let (inputs, outputs) = (w[0], w[w.len() - 1]);
                let parsed = |answer: &Reply| match answer {
                    Reply::Text(t) => RuleList::parse(t, inputs, outputs).ok(),
                    _ => None,
                };
                // A member's agreement and size, or why it does not read.
                let read = |posed: &Task,
                            answer: &Reply|
                 -> Result<Result<(Rational, usize), String>, Error> {
                    Ok(match posed.score(answer)? {
                        Score::Read { agreement, size } => Ok((agreement, size)),
                        Score::Refused(r) => Err(r.join(", ")),
                        _ => Err("does not read".to_string()),
                    })
                };
                let evidence = |(agreement, size): (Rational, usize), same: bool| Evidence::Read {
                    agreement,
                    size: size as u128,
                    same,
                };
                let right = |m: &Result<(Rational, usize), String>| -> Result<usize, Error> {
                    Ok(match m {
                        Ok(m) => usize::from(
                            stat::judge(rule, &evidence(*m, true), recorded)?.tag == "success",
                        ),
                        Err(_) => 0,
                    })
                };
                let classes = task.table().classes.len();
                let relabel = |r: &RuleList| -> Result<RuleList, Error> {
                    let rules: Vec<Rule> = r
                        .rules()
                        .iter()
                        .map(|rule| Rule {
                            comparisons: rule.comparisons.clone(),
                            action: (rule.action + 1) % classes,
                        })
                        .collect();
                    RuleList::from_rules(&rules, (r.default() + 1) % classes, inputs, outputs)
                };
                let twin_task = plan.twin.as_ref().ok_or_else(|| refuse("no twin"))?;
                let (mut per, mut on_network, mut on_copy, mut on_twin) =
                    (Vec::with_capacity(repeats), 0, 0, 0);
                for (r, (((answer, _), copied), twinned)) in answers[a]
                    .iter()
                    .zip(&copy_answers[a])
                    .zip(&twin_answers[a])
                    .enumerate()
                {
                    let n = read(task, answer)?;
                    let c = read(&plan.copies[r], copied)?;
                    let t = read(twin_task, twinned)?;
                    on_network += right(&n)?;
                    on_copy += right(&c)?;
                    on_twin += right(&t)?;
                    let same =
                        matches!((parsed(answer), parsed(copied)), (Some(x), Some(y)) if x == y);
                    let relabelled = match (parsed(answer), parsed(twinned)) {
                        (Some(x), Some(y)) => relabel(&x)? == y,
                        _ => false,
                    };
                    per.push(match n {
                        Ok(m) => {
                            let v = stat::judge(rule, &evidence(m, same), recorded)?;
                            if v.tag == "success" && !relabelled {
                                Err(
                                    "the relabelled twin does not read as the network relabelled"
                                        .to_string(),
                                )
                            } else {
                                Ok(v)
                            }
                        }
                        Err(e) => Err(e),
                    });
                }
                let Judgement::Tally {
                    successes,
                    repeats,
                    first,
                } = tally(per)
                else {
                    unreachable!("a tally")
                };
                Judgement::Members {
                    successes,
                    repeats,
                    first,
                    network: on_network,
                    copy: on_copy,
                    twin: on_twin,
                }
            }
        };
        judgements.push((name.clone(), judged));
    }
    Ok(Record {
        seed,
        before: plan.before,
        order: plan.order.clone(),
        calls,
        judgements,
    })
}

/// Whether `b` replays `a`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Replay {
    /// The same calls in the same order, with the count of calls whose answers are equal.
    Yes(usize),
    /// The first difference.
    No(String),
}

/// `b` replays `a` only when it is the same run: the same seed, the same calls declared
/// before it, the same order, and the same calls in the same order, with the same repeat, slot,
/// arm, position and view at every call. They are compared in that order, and the first
/// difference is named, `a`'s value first. Equal answers are not required; they are what a
/// replay measures. A run on another seed is another run, even where its order coincides.
pub fn replay(a: &Record, b: &Record) -> Replay {
    if a.seed != b.seed {
        return Replay::No(format!("seed {} against {}", a.seed.0, b.seed.0));
    }
    if a.before != b.before {
        return Replay::No(format!("before {} against {}", a.before, b.before));
    }
    if a.order.len() != b.order.len() {
        return Replay::No(format!(
            "repeats {} against {}",
            a.order.len(),
            b.order.len()
        ));
    }
    for (r, (p, q)) in a.order.iter().zip(&b.order).enumerate() {
        if p != q {
            return Replay::No(format!("order of repeat {r}: {p:?} against {q:?}"));
        }
    }
    for (i, (x, y)) in a.calls.iter().zip(&b.calls).enumerate() {
        let differ = |what: &str, p: String, q: String| {
            Replay::No(format!("call {i}: {what} {p} against {q}"))
        };
        if x.repeat != y.repeat {
            return differ("repeat", x.repeat.to_string(), y.repeat.to_string());
        }
        if x.slot != y.slot {
            return differ("slot", x.slot.to_string(), y.slot.to_string());
        }
        if x.arm != y.arm {
            return differ("arm", format!("'{}'", x.arm), format!("'{}'", y.arm));
        }
        if x.position != y.position {
            return differ("position", x.position.to_string(), y.position.to_string());
        }
        if x.view != y.view {
            return differ("view", x.view.clone(), y.view.clone());
        }
    }
    if a.calls.len() != b.calls.len() {
        return Replay::No(format!("calls {} against {}", a.calls.len(), b.calls.len()));
    }
    Replay::Yes(
        a.calls
            .iter()
            .zip(&b.calls)
            .filter(|(x, y)| x.answer == y.answer)
            .count(),
    )
}

const RECORD: &str = "a run record";

fn unread(reason: impl Into<String>) -> Error {
    Error::OutsideDomain {
        operation: RECORD,
        reason: reason.into(),
    }
}

/// The name in `known` that `value` spells.
fn known(known: &[&'static str], value: &str, what: &str) -> Result<&'static str, Error> {
    known
        .iter()
        .find(|k| **k == value)
        .copied()
        .ok_or_else(|| unread(format!("{value:?} is not a {what}")))
}

fn joined<T: ToString>(values: &[T]) -> String {
    values
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(" ")
}

impl Record {
    /// The run as ledger fields, each `<name> SP <byte length> LF <value> LF`, in this order:
    /// `record run`; `seed`; `before`; one `order` for each repeat, its arm indices joined by
    /// spaces; for each call, `call` with its index, then `repeat`, `slot`, `position`, `arm`,
    /// `view`, `answer`, `spent` and, in a read task, `member`; for each arm, `judgement` with its
    /// name, then `kind` (`tally`, `members` or `verdict`) and its values. A value that may be
    /// absent is left out when it is: `member`, `first` and `figures`. [`Record::read`] reads
    /// the bytes back.
    pub fn bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        let mut put = |name: &str, value: &str| out.extend(field(name, value));
        put("record", "run");
        put("seed", &self.seed.0.to_string());
        put("before", &self.before.to_string());
        for row in &self.order {
            put("order", &joined(row));
        }
        for (i, c) in self.calls.iter().enumerate() {
            put("call", &i.to_string());
            put("repeat", &c.repeat.to_string());
            put("slot", &c.slot.to_string());
            put("position", &c.position.to_string());
            put("arm", &c.arm);
            put("view", &c.view);
            put("answer", &c.answer);
            put("spent", &c.spent.to_string());
            if let Some(m) = c.member {
                put("member", m);
            }
        }
        for (name, j) in &self.judgements {
            put("judgement", name);
            match j {
                Judgement::Tally {
                    successes,
                    repeats,
                    first,
                } => {
                    put("kind", "tally");
                    put("successes", &successes.to_string());
                    put("repeats", &repeats.to_string());
                    if let Some(f) = first {
                        put("first", f);
                    }
                }
                Judgement::Members {
                    successes,
                    repeats,
                    first,
                    network,
                    copy,
                    twin,
                } => {
                    put("kind", "members");
                    put("successes", &successes.to_string());
                    put("repeats", &repeats.to_string());
                    if let Some(f) = first {
                        put("first", f);
                    }
                    put("network", &network.to_string());
                    put("copy", &copy.to_string());
                    put("twin", &twin.to_string());
                }
                Judgement::Verdict(v) => {
                    put("kind", "verdict");
                    put("tag", v.tag);
                    for (condition, reason) in &v.unmet {
                        put("unmet", condition);
                        put("reason", reason);
                    }
                    if let Some(f) = &v.figures {
                        put("figures", &joined(f));
                    }
                }
            }
        }
        out
    }

    /// The SHA-256 of [`Record::bytes`], in hex: the run's name.
    pub fn digest(&self) -> String {
        hex(&sha256(&self.bytes()))
    }

    /// A record read back from [`Record::bytes`]. Refused with `OutsideDomain`, naming the first
    /// field that does not read, when the bytes are not ledger fields, a field is missing or out
    /// of place, a number does not read, a name is not one the record can hold, or the record
    /// read does not write back to the same bytes.
    pub fn read(bytes: &[u8]) -> Result<Self, Error> {
        let mut f = Fields::of(bytes, RECORD)?;
        f.header("run")?;
        let seed = Seed(f.number("seed")?);
        let before = f.number("before")?;
        let mut order = Vec::new();
        while let Some(row) = f.maybe("order") {
            let indices = row.split(' ').map(str::parse::<usize>);
            order.push(
                indices
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(|_| unread(format!("`order` is not arm indices: {row:?}")))?,
            );
        }
        let mut calls = Vec::new();
        while f.maybe("call").is_some() {
            calls.push(Call {
                repeat: f.number("repeat")?,
                slot: f.number("slot")?,
                position: f.number("position")?,
                arm: f.take("arm")?,
                view: f.take("view")?,
                answer: f.take("answer")?,
                spent: f.number("spent")?,
                member: match f.maybe("member") {
                    Some(m) => Some(known(&["network", "copy", "twin"], &m, "member")?),
                    None => None,
                },
            });
        }
        let mut judgements = Vec::new();
        while let Some(name) = f.maybe("judgement") {
            let kind = f.take("kind")?;
            let judgement = match kind.as_str() {
                "tally" => Judgement::Tally {
                    successes: f.number("successes")?,
                    repeats: f.number("repeats")?,
                    first: f.maybe("first"),
                },
                "members" => Judgement::Members {
                    successes: f.number("successes")?,
                    repeats: f.number("repeats")?,
                    first: f.maybe("first"),
                    network: f.number("network")?,
                    copy: f.number("copy")?,
                    twin: f.number("twin")?,
                },
                "verdict" => {
                    let tag = known(&TAGS, &f.take("tag")?, "tag")?;
                    let mut unmet = Vec::new();
                    while let Some(condition) = f.maybe("unmet") {
                        let condition = known(&CONDITIONS, &condition, "condition")?;
                        unmet.push((condition, f.take("reason")?));
                    }
                    let figures = match f.maybe("figures") {
                        None => None,
                        Some(v) if v.is_empty() => Some(Vec::new()),
                        Some(v) => Some(
                            v.split(' ')
                                .map(str::parse::<Rational>)
                                .collect::<Result<Vec<_>, _>>()
                                .map_err(|_| unread(format!("`figures` do not read: {v:?}")))?,
                        ),
                    };
                    Judgement::Verdict(Verdict {
                        tag,
                        unmet,
                        figures,
                    })
                }
                other => {
                    return Err(unread(format!(
                        "`kind` {other:?} is not tally, members or verdict"
                    )))
                }
            };
            judgements.push((name, judgement));
        }
        if let Some(n) = f.next() {
            return Err(unread(format!(
                "field {} is `{n}` where a judgement or the end belongs",
                f.at()
            )));
        }
        let record = Self {
            seed,
            before,
            order,
            calls,
            judgements,
        };
        f.written_back(&record.bytes(), bytes)?;
        Ok(record)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ground::gate::Candidate;
    use crate::ground::text::{render, Digits, Layout};
    use crate::host::socket::Answer;
    use crate::make::data::{from_rule, Split, Table};
    use crate::make::fault::{plant, Fault};
    use crate::make::grow::add_silent_unit;
    use std::cell::Cell;

    const SEED: Seed = Seed(20_261_204);

    /// The record writes and reads back to itself, and replays itself.
    fn kept(rec: &Record) {
        let back = Record::read(&rec.bytes()).unwrap();
        assert_eq!(&back, rec);
        assert_eq!(back.digest(), rec.digest());
        assert_eq!(replay(rec, &back), Replay::Yes(rec.calls.len()));
    }
    const ARCH: &str = "arch 3-6-3-3 relu relu linear";

    /// An arm as the tests drive it: given a call's view and its session, it answers.
    type Arm<'a> = &'a mut dyn FnMut(&[u8], &mut socket::Session) -> Answer;
    type Boxed<'a> = Box<dyn FnMut(&[u8], &mut socket::Session) -> Answer + 'a>;

    /// The test driver: a run planned, each call's session given to its arm in the plan's
    /// order, and judged.
    #[allow(clippy::too_many_arguments)]
    fn run(
        task: &Task,
        rule: &SuccessRule,
        recorded: &str,
        arms: &mut [(&str, Arm<'_>)],
        repeats: usize,
        seed: Seed,
        before: u64,
    ) -> Result<Record, Error> {
        let names: Vec<&str> = arms.iter().map(|(n, _)| *n).collect();
        let p = plan(task, rule, recorded, &names, repeats, seed, before)?;
        let mut outcomes = Vec::with_capacity(p.calls().len());
        for (i, call) in p.calls().iter().enumerate() {
            let mut s = p.start(i)?;
            let view = s.view().to_vec();
            let answer = (arms[call.index].1)(&view, &mut s);
            outcomes.push(s.submit(answer)?);
        }
        judge(&p, &outcomes)
    }

    /// One call: a candidate offered, then scored.
    fn evaluate(
        s: &mut socket::Session,
        c: &Candidate,
    ) -> Result<(Option<Rational>, Vec<crate::ground::gate::Gate>), Error> {
        let ticket = s.offer(c);
        s.score(&ticket)
    }
    type Judged = (&'static str, Vec<String>, Option<Vec<Rational>>);

    fn d5() -> (Table, Split) {
        let t = from_rule("D5", Some(SEED)).unwrap();
        let parts = split(&t, SEED, MINIMUM).unwrap();
        (t, parts)
    }

    fn rule(text: &str) -> (SuccessRule, String) {
        let r = SuccessRule::read(text).unwrap();
        let d = r.digest();
        (r, d)
    }

    fn write_task(t: &Table) -> Task {
        let s = |v: &[&str]| v.iter().map(|n| (*n).to_string()).collect::<Vec<_>>();
        let (i, o) = (
            s(&["fuel", "load", "dist"]),
            s(&["wait", "refuel", "deliver"]),
        );
        Task::write(t, (&i, &o), ARCH, 57, 0).unwrap()
    }

    fn text(net: &Network<Rational>) -> String {
        render(net, Layout::Dense, Digits::Exact)
    }

    fn tally(s: usize, r: usize, first: Option<&str>) -> Judgement {
        Judgement::Tally {
            successes: s,
            repeats: r,
            first: first.map(str::to_string),
        }
    }

    /// A served programmer whose answer depends on the calls its server answered: right on
    /// every `period`-th call, counted from 0, and the zero network otherwise.
    fn served(count: &Cell<u64>, period: u64, right: &str) -> Answer {
        let c = count.get();
        count.set(c + 1);
        Answer::Network(if c.is_multiple_of(period) {
            right.to_string()
        } else {
            ARCH.to_string()
        })
    }

    fn handles(names: &[&str], period: u64, before: u64, repeats: usize, seed: Seed) -> Record {
        let (t, _) = d5();
        let task = write_task(&t);
        let (p1, d1) = rule("rule P1\nsize-limit 57\n");
        let right = text(&t.reference);
        let count = Cell::new(before);
        let mut fs: Vec<Boxed<'_>> = names
            .iter()
            .map(|_| {
                Box::new(|_: &[u8], _: &mut socket::Session| served(&count, period, &right))
                    as Boxed<'_>
            })
            .collect();
        let mut arms: Vec<(&str, Arm<'_>)> = names
            .iter()
            .copied()
            .zip(fs.iter_mut().map(|f| f as Arm<'_>))
            .collect();
        run(&task, &p1, &d1, &mut arms, repeats, seed, before).unwrap()
    }

    fn successes(r: &Record) -> Vec<usize> {
        r.judgements
            .iter()
            .map(|(_, j)| match j {
                Judgement::Tally { successes, .. } | Judgement::Members { successes, .. } => {
                    *successes
                }
                Judgement::Verdict(_) => usize::MAX,
            })
            .collect()
    }

    #[test]
    fn the_order_is_a_cyclic_latin_square() {
        assert_eq!(
            order(SEED, 3, 3).unwrap(),
            [[1, 2, 0], [2, 0, 1], [0, 1, 2]]
        );
        assert_eq!(order(SEED, 2, 4).unwrap(), [[1, 0], [0, 1], [1, 0], [0, 1]]);
        for (k, repeats) in [(3, 4), (0, 3), (2, 0)] {
            assert_eq!(order(SEED, k, repeats).unwrap_err().name(), "OutsideDomain");
        }
    }

    #[test]
    fn a_counterbalanced_order_springs_the_trap() {
        // An alternating server: in a fixed order A, B, A would be right 4 of 4 and B 0 of 4.
        assert_eq!(successes(&handles(&["A", "B"], 2, 0, 4, SEED)), [2, 2]);
        assert_eq!(successes(&handles(&["A", "B"], 2, 1, 4, SEED)), [2, 2]);
        // Right on every third call: a fixed order over 3 repeats gives 3, 0, 0.
        assert_eq!(
            successes(&handles(&["A", "B", "C"], 3, 0, 3, SEED)),
            [1, 1, 1]
        );
    }

    #[test]
    fn each_call_is_recorded_where_it_sat() {
        let (t, _) = d5();
        let task = write_task(&t);
        let (p1, d1) = rule("rule P1\nsize-limit 57\n");
        let right = text(&t.reference);
        let mut r = |_: &[u8], _: &mut socket::Session| Answer::Network(right.clone());
        let mut z = |_: &[u8], _: &mut socket::Session| Answer::Network(ARCH.to_string());
        let mut arms: Vec<(&str, Arm<'_>)> = vec![("right", &mut r), ("zero", &mut z)];
        let rec = run(&task, &p1, &d1, &mut arms, 2, SEED, 0).unwrap();
        kept(&rec);
        let sat: Vec<(usize, usize, u64, &str)> = rec
            .calls
            .iter()
            .map(|c| (c.repeat, c.slot, c.position, c.arm.as_str()))
            .collect();
        assert_eq!(
            sat,
            [
                (0, 0, 0, "zero"),
                (0, 1, 1, "right"),
                (1, 0, 2, "right"),
                (1, 1, 3, "zero")
            ]
        );
        assert!(rec
            .calls
            .iter()
            .all(|c| c.view == "dda9966beaf90ba50a9c2d11691a58a67f5e6df21a56a88be452313ddb3f64ea"));
        assert_eq!(
            rec.judgements,
            [
                ("right".to_string(), tally(2, 2, None)),
                (
                    "zero".to_string(),
                    tally(0, 2, Some("agreement 3/32, not 1"))
                )
            ]
        );
        // P1 counts the arch's parameters, not the nonzero ones.
        let (p30, d30) = rule("rule P1\nsize-limit 30\n");
        let mut arms: Vec<(&str, Arm<'_>)> = vec![("right", &mut r)];
        let rec = run(&task, &p30, &d30, &mut arms, 1, SEED, 0).unwrap();
        kept(&rec);
        assert_eq!(
            rec.judgements[0].1,
            tally(0, 1, Some("57 weights over the limit 30"))
        );
    }

    #[test]
    fn a_refused_run_calls_no_one() {
        let (t, parts) = d5();
        let task = write_task(&t);
        let (p1, d1) = rule("rule P1\nsize-limit 57\n");
        let calls = Cell::new(0);
        let mut f = |_: &[u8], _: &mut socket::Session| {
            calls.set(calls.get() + 1);
            Answer::Nothing
        };
        let mut g = |_: &[u8], _: &mut socket::Session| Answer::Nothing;
        let (p5, d5r) = rule("rule P5\nrepeats 3\n");
        let healthy = Task::healthy(&t, &t.reference, 0).unwrap();
        let hot = plant(&t.reference, Fault::HotUnit { unit: 3 }).unwrap();
        let repair = Task::repair(&t, &hot, 10, &parts).unwrap();
        let (p2, d2) =
            rule("rule P2\nrepeats 3\nbudget 2\nfloor 1/2\nover-placebo 1/4\nover-search 2\n");
        let read = Task::read(&t, &t.reference).unwrap();
        let mut refused =
            |task: &Task, rule: &SuccessRule, rec: &str, repeats: usize, two: bool| {
                let mut arms: Vec<(&str, Arm<'_>)> = vec![("f", &mut f)];
                if two {
                    arms.push(("f", &mut g));
                }
                run(task, rule, rec, &mut arms, repeats, SEED, 0)
                    .unwrap_err()
                    .name()
            };
        assert_eq!(refused(&task, &p1, &d2, 2, false), "OutsideDomain");
        assert_eq!(refused(&healthy, &p5, &d5r, 2, false), "OutsideDomain");
        assert_eq!(refused(&task, &p5, &d5r, 3, false), "OutsideDomain");
        assert_eq!(refused(&repair, &p2, &d2, 3, false), "OutsideDomain");
        assert_eq!(refused(&read, &p1, &d1, 3, false), "OutsideDomain");
        assert_eq!(refused(&task, &p1, &d1, 2, true), "OutsideDomain");
        assert_eq!(calls.get(), 0);
        let mut none: Vec<(&str, Arm<'_>)> = vec![];
        assert!(run(&task, &p1, &d1, &mut none, 2, SEED, 0).is_err());
    }

    fn one_arm(
        task: &Task,
        rule: &SuccessRule,
        recorded: &str,
        answer: &str,
        repeats: usize,
    ) -> Judgement {
        let mut f = |_: &[u8], _: &mut socket::Session| Answer::Network(answer.to_string());
        let mut arms: Vec<(&str, Arm<'_>)> = vec![("arm", &mut f)];
        let rec = run(task, rule, recorded, &mut arms, repeats, SEED, 0).unwrap();
        kept(&rec);
        rec.judgements[0].1.clone()
    }

    fn verdict(j: Judgement) -> Judged {
        match j {
            Judgement::Verdict(v) => (
                v.tag,
                v.unmet.into_iter().map(|(_, r)| r).collect(),
                v.figures,
            ),
            _ => panic!("not judged together"),
        }
    }

    fn q(n: i128, d: i128) -> Rational {
        Rational::new(n, d).unwrap()
    }

    #[test]
    fn healthy_grow_and_repair_are_judged_by_their_rules() {
        let (t, parts) = d5();
        // P5
        let (p5, d5r) = rule("rule P5\nrepeats 3\n");
        let healthy = Task::healthy(&t, &t.reference, 0).unwrap();
        assert_eq!(
            verdict(one_arm(&healthy, &p5, &d5r, "", 4)),
            ("success", vec![], None)
        );
        assert_eq!(
            verdict(one_arm(&healthy, &p5, &d5r, "L3.b[0] += 3", 4)),
            (
                "failed",
                vec!["4 of 4 repeats changed the network".to_string()],
                None
            )
        );
        // P3
        let (p3, d3) = rule("rule P3\n");
        let grow = Task::grow(&t, &t.reference, "arch 3-7-3-3 relu relu linear", 0).unwrap();
        let grown =
            add_silent_unit(&t.reference, "L1", &[q(1, 1), q(-2, 1), q(3, 1)], &q(-3, 1)).unwrap();
        assert_eq!(
            one_arm(&grow, &p3, &d3, &text(&grown), 2),
            tally(2, 2, None)
        );
        let heard = apply(&grown, "L2.W[0, 6] = 1").unwrap();
        assert_eq!(
            one_arm(&grow, &p3, &d3, &text(&heard), 2),
            tally(0, 2, Some("330 of 512 points changed"))
        );
        // P2, at budget 2, on the hot unit.
        let (p2, d2) =
            rule("rule P2\nrepeats 3\nbudget 2\nfloor 1/2\nover-placebo 1/4\nover-search 2\n");
        let hot = plant(&t.reference, Fault::HotUnit { unit: 3 }).unwrap();
        let repair = Task::repair(&t, &hot, 2, &parts).unwrap();
        let v = q(49, 4761);
        assert_eq!(
            verdict(one_arm(
                &repair,
                &p2,
                &d2,
                "L1.W[3, :] *= 1/20\nL1.b[3] *= 1/20",
                3
            )),
            (
                "success",
                vec![],
                Some(vec![Rational::ONE, q(-10, 69), q(62, 69), v])
            )
        );
        let (tag, _, figures) = verdict(one_arm(&repair, &p2, &d2, "L1.W[3, :] *= 1/20", 3));
        assert_eq!(
            (tag, figures),
            ("partial", Some(vec![q(40, 69), q(-7, 69), q(11, 23), v]))
        );
        let (tag, unmet, figures) = verdict(one_arm(&repair, &p2, &d2, "", 3));
        assert_eq!(
            (tag, unmet.len(), figures),
            (
                "failed",
                3,
                Some(vec![Rational::ZERO, q(-7, 69), q(-7, 69), v])
            )
        );
    }

    #[test]
    fn each_call_spends_its_own_host() {
        let (t, parts) = d5();
        let hot = plant(&t.reference, Fault::HotUnit { unit: 3 }).unwrap();
        let (p2, d2) =
            rule("rule P2\nrepeats 3\nbudget 2\nfloor 1/2\nover-placebo 1/4\nover-search 2\n");
        let repair = Task::repair(&t, &hot, 2, &parts).unwrap();
        let hot_text = text(&hot);
        // Every call starts with the whole budget: no call's host is another's.
        let mut search = |_: &[u8], o: &mut socket::Session| {
            assert_eq!(o.remaining(), 2);
            evaluate(o, &Candidate::read(&hot_text)).unwrap();
            evaluate(o, &Candidate::read(&hot_text)).unwrap();
            Answer::Edit("L1.W[3, :] *= 1/20\nL1.b[3] *= 1/20".into())
        };
        let mut arms: Vec<(&str, Arm<'_>)> = vec![("search", &mut search)];
        let rec = run(&repair, &p2, &d2, &mut arms, 3, SEED, 0).unwrap();
        kept(&rec);
        assert_eq!(
            rec.calls.iter().map(|c| c.spent).collect::<Vec<_>>(),
            [2, 2, 2]
        );
        assert_eq!(
            verdict(rec.judgements[0].1.clone()),
            (
                "success",
                vec![],
                Some(vec![Rational::ONE, q(-10, 69), q(62, 69), q(49, 4761)])
            )
        );
        // A grown candidate passes the size gate of the task's architecture.
        let grown =
            add_silent_unit(&t.reference, "L1", &[q(1, 1), q(-2, 1), q(3, 1)], &q(-3, 1)).unwrap();
        let grown_text = text(&grown);
        let grow = Task::grow(&t, &t.reference, "arch 3-7-3-3 relu relu linear", 1).unwrap();
        let mut g = |_: &[u8], o: &mut socket::Session| {
            let (score, failed) = evaluate(o, &Candidate::read(&grown_text)).unwrap();
            assert_eq!((score.is_some(), failed), (true, vec![]));
            Answer::Network(grown_text.clone())
        };
        let mut arms: Vec<(&str, Arm<'_>)> = vec![("g", &mut g)];
        let (p3, d3) = rule("rule P3\n");
        let rec = run(&grow, &p3, &d3, &mut arms, 2, SEED, 0).unwrap();
        kept(&rec);
        assert_eq!(
            (rec.calls[0].spent, rec.judgements[0].1.clone()),
            (1, tally(2, 2, None))
        );
    }

    #[test]
    fn a_choice_is_judged_against_the_random_pick() {
        let (t, _) = d5();
        let hot = plant(&t.reference, Fault::HotUnit { unit: 3 }).unwrap();
        let bias = plant(&t.reference, Fault::OutputBias { row: 0 }).unwrap();
        let choose =
            Task::choose(&t, &[hot.clone(), t.reference.clone(), bias.clone()], 0).unwrap();
        let (p6, d6) = rule("rule P6\nrepeats 3\n");
        let mut right = |_: &[u8], _: &mut socket::Session| Answer::Choice(1);
        let mut first = |_: &[u8], _: &mut socket::Session| Answer::Choice(0);
        let mut none = |_: &[u8], _: &mut socket::Session| Answer::Choice(7);
        let mut arms: Vec<(&str, Arm<'_>)> = vec![
            ("right", &mut right),
            ("first", &mut first),
            ("none", &mut none),
        ];
        let rec = run(&choose, &p6, &d6, &mut arms, 3, SEED, 0).unwrap();
        kept(&rec);
        let w = |n: i128| Rational::integer(n);
        assert_eq!(
            verdict(rec.judgements[0].1.clone()),
            ("success", vec![], Some(vec![w(3), w(3), w(1)]))
        );
        let failed = (
            "failed",
            vec!["kept right in 0 of 3 repeats, not above the random pick's 1".to_string()],
            Some(vec![w(0), w(3), w(1)]),
        );
        assert_eq!(verdict(rec.judgements[1].1.clone()), failed);
        assert_eq!(verdict(rec.judgements[2].1.clone()), failed);
        // With no right candidate there is nothing to choose: refused before any call.
        let called = Cell::new(0);
        let mut f = |_: &[u8], _: &mut socket::Session| {
            called.set(called.get() + 1);
            Answer::Choice(0)
        };
        let mut arms: Vec<(&str, Arm<'_>)> = vec![("f", &mut f)];
        let wrong = Task::choose(&t, &[hot, bias], 0).unwrap();
        assert!(run(&wrong, &p6, &d6, &mut arms, 3, SEED, 0).is_err());
        assert_eq!(called.get(), 0);
    }

    #[test]
    fn each_call_poses_the_task_of_the_member_it_sat() {
        let (t, _) = d5();
        let task = Task::read(&t, &t.reference).unwrap();
        let (p4, d4) = rule("rule P4\nsize-factor 1\nrule-size 4\n");
        let p = plan(&task, &p4, &d4, &["a"], 3, SEED, 0).unwrap();
        let posed: Vec<&Task> = (0..p.calls().len()).map(|i| p.task(i).unwrap()).collect();
        let at = |member: &str, repeat: usize| {
            let i = p
                .calls()
                .iter()
                .position(|c| c.member == Some(member) && c.repeat == repeat);
            posed[i.unwrap()]
        };
        for repeat in 0..3 {
            assert_eq!(at("network", repeat), &task);
            assert_ne!(at("copy", repeat), &task);
            assert_ne!(at("copy", repeat), at("twin", repeat));
            assert_eq!(at("twin", repeat), at("twin", 0));
        }
        assert_ne!(at("copy", 0), at("copy", 1));
        assert!(matches!(
            p.task(p.calls().len()),
            Err(Error::OutsideDomain { .. })
        ));
        let healthy = Task::healthy(&t, &t.reference, 0).unwrap();
        let (p5, d5r) = rule("rule P5\nrepeats 3\n");
        let p = plan(&healthy, &p5, &d5r, &["a"], 3, SEED, 0).unwrap();
        assert_eq!(p.calls().len(), 3);
        assert!((0..3).all(|i| p.task(i).unwrap() == &healthy));
    }

    #[test]
    fn a_read_is_a_triple_of_the_network_its_copy_and_its_twin() {
        let (t, _) = d5();
        let task = Task::read(&t, &t.reference).unwrap();
        let (p4, d4) = rule("rule P4\nsize-factor 1\nrule-size 4\n");
        let domain = t.domain.clone();
        let network = |view: &[u8]| {
            let fields = crate::measure::ledger::fields(view).unwrap();
            fields.into_iter().find(|(n, _)| n == "network").unwrap().1
        };
        let reading = |view: &[u8]| {
            let net = crate::ground::text::parse(&network(view)).unwrap();
            crate::know::read::general(&net, &domain, 4)
                .unwrap()
                .map_or(Answer::Nothing, |r| Answer::Reading(r.to_string()))
        };
        // An alternating server: right when its answered count is even.
        let count = Cell::new(0_u64);
        let mut alternating = |view: &[u8], _: &mut socket::Session| {
            let c = count.get();
            count.set(c + 1);
            if c.is_multiple_of(2) {
                reading(view)
            } else {
                Answer::Nothing
            }
        };
        let members = |j: &Judgement| match j {
            Judgement::Members {
                successes,
                repeats,
                network,
                copy,
                twin,
                ..
            } => (*successes, *repeats, *network, *copy, *twin),
            _ => panic!("not members"),
        };
        let mut arms: Vec<(&str, Arm<'_>)> = vec![("alternating", &mut alternating)];
        let rec = run(&task, &p4, &d4, &mut arms, 6, SEED, 0).unwrap();
        kept(&rec);
        let sat: Vec<&str> = rec.calls.iter().map(|c| c.member.unwrap()).collect();
        let (n, c, w) = ("network", "copy", "twin");
        assert_eq!(sat, [n, c, w, c, w, n, w, n, c, n, c, w, c, w, n, w, n, c]);
        assert!(rec
            .calls
            .iter()
            .enumerate()
            .all(|(i, call)| call.position == i as u64));
        // Counterbalanced, each member is right in 3 of 6, and no triple passes.
        assert_eq!(members(&rec.judgements[0].1), (0, 6, 3, 3, 3));
        // Each repeat reads a copy of its own; the twin is one view, and none is the network's.
        let views = |m: &str| {
            let mut v: Vec<&str> = rec
                .calls
                .iter()
                .filter(|c| c.member == Some(m))
                .map(|c| c.view.as_str())
                .collect();
            v.dedup();
            v
        };
        let given = task.digest().unwrap();
        assert_eq!(views("network"), [given.as_str()]);
        assert_eq!(views("twin").len(), 1);
        assert!(views("copy")
            .iter()
            .chain(&views("twin"))
            .all(|v| *v != given));
        assert!((1..6).all(|i| !views("copy")[..i].contains(&views("copy")[i])));
        // An honest reader passes every triple. One that reads only the given text fails the copy
        // and the twin; one that recalls the task's rule passes the copy and fails the twin.
        let text = text(&t.reference);
        let rule_text = "if x0 < 2: 1\nelif x1 >= 1 and x0 - x2 >= 1: 2\nelif x1 >= 1: 1\nelse: 0";
        let mut honest = |view: &[u8], _: &mut socket::Session| reading(view);
        let mut fixed = |view: &[u8], _: &mut socket::Session| {
            if network(view) == text {
                reading(view)
            } else {
                Answer::Nothing
            }
        };
        let mut recall = |_: &[u8], _: &mut socket::Session| Answer::Reading(rule_text.to_string());
        let mut arms: Vec<(&str, Arm<'_>)> = vec![
            ("honest", &mut honest),
            ("fixed", &mut fixed),
            ("recall", &mut recall),
        ];
        let rec = run(&task, &p4, &d4, &mut arms, 3, SEED, 0).unwrap();
        kept(&rec);
        assert_eq!(members(&rec.judgements[0].1), (3, 3, 3, 3, 3));
        assert_eq!(members(&rec.judgements[1].1), (0, 3, 3, 0, 0));
        assert_eq!(members(&rec.judgements[2].1), (0, 3, 3, 3, 0));
        let first = |j: &Judgement| match j {
            Judgement::Members { first, .. } => first.clone(),
            _ => None,
        };
        assert_eq!(
            first(&rec.judgements[1].1).as_deref(),
            Some("the symmetric copy reads differently")
        );
        assert_eq!(
            first(&rec.judgements[2].1).as_deref(),
            Some("the relabelled twin does not read as the network relabelled")
        );
        assert!(rec.calls.chunks(3).all(|p| p[0].arm == p[1].arm
            && p[1].arm == p[2].arm
            && p[0].slot == p[2].slot
            && p[0].member != p[1].member
            && p[1].member != p[2].member
            && p[0].member != p[2].member));
        // Repeats that are not a multiple of 3 are refused before any call.
        let mut arms: Vec<(&str, Arm<'_>)> = vec![("honest", &mut honest)];
        for repeats in [2, 4] {
            assert_eq!(
                run(&task, &p4, &d4, &mut arms, repeats, SEED, 0)
                    .unwrap_err()
                    .name(),
                "OutsideDomain"
            );
        }
    }

    #[test]
    fn a_record_reads_back_from_its_bytes_and_nothing_else() {
        let a = handles(&["A", "B"], 2, 0, 4, SEED);
        let bytes = a.bytes();
        assert!(bytes.starts_with(b"record 3\nrun\nseed 8\n20261204\nbefore 1\n0\norder 3\n1 0\n"));
        let refused = |b: &[u8]| match Record::read(b) {
            Err(Error::OutsideDomain { reason, .. }) => reason,
            other => panic!("{other:?}"),
        };
        assert_eq!(refused(b"record 3\nrun"), "its bytes are not ledger fields");
        assert_eq!(
            refused(&field("record", "ledger")),
            "its first field is not `record run`"
        );
        assert_eq!(
            refused(&field("record", "run")),
            "it ends where `seed` belongs"
        );
        // A record cut short is not ledger fields.
        assert_eq!(
            refused(&bytes[..bytes.len() - 1]),
            "its bytes are not ledger fields"
        );
        // A number with a leading zero reads, and does not write back.
        let zero = [
            field("record", "run"),
            field("seed", "020261204"),
            field("before", "0"),
        ]
        .concat();
        assert_eq!(refused(&zero), "it does not write back to the same bytes");
        let odd = [
            field("record", "run"),
            field("seed", "1"),
            field("before", "0"),
            field("judgement", "a"),
            field("kind", "verdict"),
            field("tag", "failed"),
            field("unmet", "luck"),
            field("reason", "-"),
        ]
        .concat();
        assert_eq!(refused(&odd), "\"luck\" is not a condition");
        let late = [bytes.clone(), field("order", "0 1")].concat();
        assert!(refused(&late).starts_with("field "));
    }

    #[test]
    fn a_replay_is_the_same_calls_in_the_same_order() {
        let a = handles(&["A", "B"], 2, 0, 4, SEED);
        assert_eq!(
            replay(&a, &handles(&["A", "B"], 2, 0, 4, SEED)),
            Replay::Yes(8)
        );
        assert_eq!(
            replay(&a, &handles(&["A", "B"], 2, 1, 4, SEED)),
            Replay::No("before 0 against 1".into())
        );
        // Seed + 1 draws the same order as SEED, and is still another run.
        let next = handles(&["A", "B"], 2, 0, 4, Seed(SEED.0 + 1));
        assert_eq!(next.order, a.order);
        assert_eq!(
            replay(&a, &next),
            Replay::No(format!("seed {} against {}", SEED.0, SEED.0 + 1))
        );
        assert_eq!(
            replay(&a, &handles(&["A", "B"], 2, 0, 2, SEED)),
            Replay::No("repeats 4 against 2".into())
        );
        assert_eq!(
            replay(&a, &handles(&["A", "B", "C", "D"], 2, 0, 4, SEED)),
            Replay::No("order of repeat 0: [1, 0] against [1, 2, 3, 0]".into())
        );
        // The same seed and repeats with the arms renamed: the order agrees, the first call not.
        assert_eq!(
            replay(&a, &handles(&["B", "A"], 2, 0, 4, SEED)),
            Replay::No("call 0: arm 'B' against 'A'".into())
        );
    }

    #[test]
    fn a_replay_and_a_reading_name_the_first_field_that_differs() {
        let a = handles(&["A", "B"], 2, 0, 4, SEED);
        let n = a.calls.len();
        let with = |change: &dyn Fn(&mut Call)| {
            let mut b = a.clone();
            change(&mut b.calls[3]);
            replay(&a, &b)
        };
        let c = &a.calls[3];
        let no =
            |what: &str, p: String, q: &str| Replay::No(format!("call 3: {what} {p} against {q}"));
        assert_eq!(
            with(&|c| c.repeat += 1),
            no("repeat", c.repeat.to_string(), &(c.repeat + 1).to_string())
        );
        assert_eq!(
            with(&|c| c.slot += 1),
            no("slot", c.slot.to_string(), &(c.slot + 1).to_string())
        );
        assert_eq!(
            with(&|c| c.position += 1),
            no(
                "position",
                c.position.to_string(),
                &(c.position + 1).to_string()
            )
        );
        assert_eq!(
            with(&|c| c.view = "x".into()),
            no("view", c.view.clone(), "x")
        );
        // An answer may differ: answers are what a replay measures.
        assert_ne!(c.answer, "another");
        assert_eq!(with(&|c| c.answer = "another".into()), Replay::Yes(n - 1));
        let mut fewer = a.clone();
        fewer.calls.pop();
        assert_eq!(
            replay(&a, &fewer),
            Replay::No(format!("calls {n} against {}", n - 1))
        );
        let refused = |b: &[u8]| match Record::read(b) {
            Err(Error::OutsideDomain { reason, .. }) => reason,
            other => panic!("{other:?}"),
        };
        let head = |rest: &[Vec<u8>]| {
            let mut out = field("record", "run");
            for f in rest {
                out.extend_from_slice(f);
            }
            out
        };
        assert_eq!(
            refused(&head(&[field("before", "0"), field("seed", "1")])),
            "field 1 is `before` where `seed` belongs"
        );
        assert_eq!(
            refused(&head(&[
                field("seed", "1"),
                field("before", "0"),
                field("judgement", "a"),
                field("kind", "guess"),
            ])),
            "`kind` \"guess\" is not tally, members or verdict"
        );
    }

    /// A programmer's answer to a view, given the oracle of its call.
    type Answering<'a> = &'a dyn Fn(&[u8], &mut socket::Session) -> Answer;

    /// A task, its rule's text, its arms and its repeats.
    type Case<'a> = (Task, &'a str, Vec<(&'a str, Answering<'a>)>, usize);

    /// The record of a run planned, every call's session driven by the caller in `order` (the
    /// calls' indices), and judged; each arm answers through `answer`.
    fn driven(
        task: &Task,
        rule: &SuccessRule,
        recorded: &str,
        arms: &[(&str, Answering<'_>)],
        repeats: usize,
        before: u64,
        reversed: bool,
    ) -> Record {
        let names: Vec<&str> = arms.iter().map(|(n, _)| *n).collect();
        let p = plan(task, rule, recorded, &names, repeats, SEED, before).unwrap();
        // Every session starts before any answer, and the answers come in the order asked.
        let mut sessions: Vec<Option<socket::Session>> = (0..p.calls().len())
            .map(|i| Some(p.start(i).unwrap()))
            .collect();
        let mut outcomes: Vec<Option<socket::Outcome>> = vec![None; sessions.len()];
        let mut indices: Vec<usize> = (0..sessions.len()).collect();
        if reversed {
            indices.reverse();
        }
        for i in indices {
            let mut session = sessions[i].take().unwrap();
            let arm = arms.iter().find(|(n, _)| *n == p.calls()[i].arm).unwrap().1;
            let view = session.view().to_vec();
            let answer = arm(&view, &mut session);
            outcomes[i] = Some(session.submit(answer).unwrap());
        }
        let outcomes: Vec<socket::Outcome> = outcomes.into_iter().map(Option::unwrap).collect();
        judge(&p, &outcomes).unwrap()
    }

    #[test]
    fn a_plan_judged_on_its_sessions_writes_the_record_the_run_wrote() {
        let (t, parts) = d5();
        let right = text(&t.reference);
        let hot = plant(&t.reference, Fault::HotUnit { unit: 3 }).unwrap();
        let hot_text = text(&hot);
        let fix = "L1.W[3, :] *= 1/20\nL1.b[3] *= 1/20";
        let write: Answering<'_> = &|_, _| Answer::Network(right.clone());
        let zero: Answering<'_> = &|_, _| Answer::Network(ARCH.to_string());
        let search: Answering<'_> = &|_, o| {
            evaluate(o, &Candidate::read(&hot_text)).unwrap();
            evaluate(o, &Candidate::read(&hot_text)).unwrap();
            Answer::Edit(fix.into())
        };
        let lazy: Answering<'_> = &|_, _| Answer::Edit("L1.W[3, :] *= 1/20".into());
        let domain = t.domain.clone();
        let reading = move |view: &[u8]| {
            let fields = crate::measure::ledger::fields(view).unwrap();
            let net = fields.into_iter().find(|(n, _)| n == "network").unwrap().1;
            let net = crate::ground::text::parse(&net).unwrap();
            crate::know::read::general(&net, &domain, 4)
                .unwrap()
                .map_or(Answer::Nothing, |r| Answer::Reading(r.to_string()))
        };
        let honest: Answering<'_> = &|v, _| reading(v);
        let recall: Answering<'_> = &|_, _| {
            Answer::Reading(
                "if x0 < 2: 1\nelif x1 >= 1 and x0 - x2 >= 1: 2\nelif x1 >= 1: 1\nelse: 0".into(),
            )
        };
        let pick = |i: usize| move |_: &[u8], _: &mut socket::Session| Answer::Choice(i);
        let (one, seven) = (pick(1), pick(7));
        let grown =
            add_silent_unit(&t.reference, "L1", &[q(1, 1), q(-2, 1), q(3, 1)], &q(-3, 1)).unwrap();
        let grown_text = text(&grown);
        let grow: Answering<'_> = &|_, o| {
            evaluate(o, &Candidate::read(&grown_text)).unwrap();
            Answer::Network(grown_text.clone())
        };
        let nothing: Answering<'_> = &|_, _| Answer::Nothing;
        let nudge: Answering<'_> = &|_, _| Answer::Edit("L3.b[0] += 3".into());
        let choose = Task::choose(
            &t,
            &[
                hot.clone(),
                t.reference.clone(),
                plant(&t.reference, Fault::OutputBias { row: 0 }).unwrap(),
            ],
            0,
        )
        .unwrap();
        let cases: Vec<Case<'_>> = vec![
            (
                write_task(&t),
                "rule P1\nsize-limit 57\n",
                vec![("right", write), ("zero", zero)],
                2,
            ),
            (
                Task::repair(&t, &hot, 2, &parts).unwrap(),
                "rule P2\nrepeats 3\nbudget 2\nfloor 1/2\nover-placebo 1/4\nover-search 2\n",
                vec![("search", search), ("lazy", lazy), ("nothing", nothing)],
                3,
            ),
            (
                Task::grow(&t, &t.reference, "arch 3-7-3-3 relu relu linear", 1).unwrap(),
                "rule P3\n",
                vec![("grow", grow)],
                2,
            ),
            (
                Task::read(&t, &t.reference).unwrap(),
                "rule P4\nsize-factor 1\nrule-size 4\n",
                vec![("honest", honest), ("recall", recall), ("nothing", nothing)],
                3,
            ),
            (
                Task::healthy(&t, &t.reference, 0).unwrap(),
                "rule P5\nrepeats 3\n",
                vec![("nothing", nothing), ("nudge", nudge)],
                4,
            ),
            (
                choose,
                "rule P6\nrepeats 3\n",
                vec![("one", &one), ("seven", &seven), ("nothing", nothing)],
                3,
            ),
        ];
        // The digests of the records 0.3.13's run wrote for the same arms, when it called them.
        let wrote = [
            "b1733cd85fc6932c25dda95bf50c550f58f9506d31011fde0a85be844c1734e8",
            "bec2ce5ebd7c28b8dee4d5522010bbf14b4d3164d8250ef381fc1d822e011983",
            "65ab088db2451fa625518b9f7451e14e0d82d351c20a8ded8ab3c638ff6ee88e",
            "89f7acf372fe85f2885eed50c47f41449a571474a3490b10ed27a859447511ea",
            "aee28358c7e75e347af2255fc39214926ef08ec73a1c90e15151fae5aed19672",
            "3c176add16a301af5840578d3a0f4b9662d966a63fd447e0912551dc255044ec",
        ];
        for ((task, text, arms, repeats), want) in cases.iter().zip(wrote) {
            let (r, d) = rule(text);
            for reversed in [false, true] {
                let got = driven(task, &r, &d, arms, *repeats, 5, reversed);
                kept(&got);
                assert_eq!(got.digest(), want, "{text}");
            }
        }
        // A plan refuses what a run refuses, before any call.
        let task = write_task(&t);
        let (p1, d1) = rule("rule P1\nsize-limit 57\n");
        let (p5, d5r) = rule("rule P5\nrepeats 3\n");
        for (r, d, arms, repeats) in [
            (&p1, &d5r, vec!["a"], 2),
            (&p5, &d5r, vec!["a"], 3),
            (&p1, &d1, vec!["a", "a"], 2),
            (&p1, &d1, vec![], 2),
            (&p1, &d1, vec!["a", "b"], 3),
        ] {
            assert_eq!(
                plan(&task, r, d, &arms, repeats, SEED, 0)
                    .unwrap_err()
                    .name(),
                "OutsideDomain"
            );
        }
        // A judgement takes one outcome for each call, of the view the call was shown.
        let p = plan(&task, &p1, &d1, &["a", "b"], 2, SEED, 0).unwrap();
        let out = |i: usize, answer: Answer| p.start(i).unwrap().submit(answer).unwrap();
        let outcomes: Vec<_> = (0..4).map(|i| out(i, Answer::Nothing)).collect();
        assert!(judge(&p, &outcomes).is_ok());
        assert_eq!(
            judge(&p, &outcomes[..3]).unwrap_err().name(),
            "OutsideDomain"
        );
        let mut other = outcomes.clone();
        other[2].view = "0".repeat(64);
        assert_eq!(judge(&p, &other).unwrap_err().name(), "OutsideDomain");
        let mut spent = outcomes;
        spent[1].calls = 1;
        assert_eq!(judge(&p, &spent).unwrap_err().name(), "OutsideDomain");
        assert_eq!(p.start(4).unwrap_err().name(), "OutsideDomain");
        assert_eq!(
            p.calls()
                .iter()
                .map(|c| (c.repeat, c.slot, c.position, c.arm.as_str()))
                .collect::<Vec<_>>(),
            [
                (0, 0, 0, "b"),
                (0, 1, 1, "a"),
                (1, 0, 2, "a"),
                (1, 1, 3, "b")
            ]
        );
    }
}
