//! `protocol`: arms x controls x repeats.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - PROTOCOL-RUN arms x controls x repeats: [`run`], [`order`], [`replay`], implemented
//!
//! A run calls each arm once in every repeat, in a counterbalanced order, and records where
//! each call sat. A served programmer need not repeat itself: its answer may depend on how many
//! calls its server answered before, which no seed controls. So the order is balanced, each
//! call's position is recorded, and the calls answered before the run are declared. After the
//! last call comes one report pass, where every answer is scored and judged by the success
//! rule fixed before the run (`measure::stat::judge`).

use crate::ground::edit::apply;
use crate::ground::net::{decide, Network};
use crate::ground::num::Rational;
use crate::ground::seed::Seed;
use crate::host::task::{Kind, Reply, Task, Verdict as Score};
use crate::law::count::{edit_size, params};
use crate::law::table::{tabulate, Point};
use crate::make::data::Points;
use crate::measure::ledger::{field, hex, sha256};
use crate::measure::oracle::{Budget, Host};
use crate::measure::stat::{judge, Bits, Evidence, SuccessRule, Verdict};
use crate::search::arm::{placebo, random_search};
use crate::Error;

const OP: &str = "a protocol run";

fn refuse(reason: impl Into<String>) -> Error {
    Error::OutsideDomain {
        operation: OP,
        reason: reason.into(),
    }
}

/// A programmer as a run calls it: the view's bytes in, an answer out.
pub type Programmer<'a> = &'a mut dyn FnMut(&[u8]) -> Reply;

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
}

/// How an arm's repeats were judged.
#[derive(Clone, Debug, PartialEq, Eq)]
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
    /// P2 and P5: the repeats judged together.
    Verdict(Verdict),
}

/// A run: its seed, the declared calls before it, the order, every call, and each arm's
/// judgement in the order the arms were given.
#[derive(Clone, Debug, PartialEq, Eq)]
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

/// The run (NB §14.1–§14.3). Each repeat calls every arm once, in [`order`]'s order, with the
/// task's view; a call's position is `before` plus its index in the run. Then one report pass
/// scores every answer and judges each arm by `rule`, on its own repeats:
/// - **P1** and **P3**, each repeat alone ([`Judgement::Tally`]). P3 compares the outputs at
///   every point of the table.
/// - **P5**, the repeats together. An answer that does not read leaves the network as it is.
/// - **P2**, the repeats together, against controls the run makes itself: in repeat `r`, one
///   placebo and one random search at the rule's budget, both at the size of the arm's own
///   edit in `r` (at least 1), on the seed drawn `r`-th below 2³² from `protocol.controls`. An
///   answer that does not read is no edit.
///
/// Refused before any call: a rule that is not the recorded one, a rule for another problem, a
/// read task (its paired call on the symmetric copy is not in this version) or a choose task
/// (P6 has no rule yet), fewer repeats than the rule's, no arms or a name twice, repeats that
/// are not a whole multiple of the arms, and for P2 a task budget that is not the rule's.
pub fn run(
    task: &Task,
    rule: &SuccessRule,
    recorded: &str,
    arms: &mut [(&str, Programmer<'_>)],
    repeats: usize,
    seed: Seed,
    before: u64,
) -> Result<Record, Error> {
    // Every refusal comes before the first call.
    if rule.digest() != recorded {
        return Err(refuse("the rule is not the one recorded before the run"));
    }
    let kind = task.kind();
    match kind {
        Kind::Read => {
            return Err(refuse(
                "a read task needs a paired call on the symmetric copy, not in this version",
            ))
        }
        Kind::Choose => return Err(refuse("P6 has no success rule yet")),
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
                "{repeats} repeats, fewer than the rule's {least}"
            )));
        }
    }
    if arms.is_empty() {
        return Err(refuse("there are no arms"));
    }
    for (i, (name, _)) in arms.iter().enumerate() {
        if arms[..i].iter().any(|(n, _)| n == name) {
            return Err(refuse(format!("the arm name {name:?} is given twice")));
        }
    }
    let budget = value("budget");
    if kind == Kind::Repair {
        let given = task.budget().map(|b| Rational::integer(i128::from(b)));
        if given != budget {
            return Err(refuse(format!(
                "the task's budget {} is not the rule's {}",
                task.budget().unwrap_or(0),
                budget.unwrap_or(Rational::ZERO)
            )));
        }
    }
    let order = order(seed, arms.len(), repeats)?;
    let (view, digest) = (task.bytes()?, task.digest()?);
    // The calls.
    let mut calls = Vec::with_capacity(repeats * arms.len());
    let mut answers: Vec<Vec<Reply>> = vec![Vec::with_capacity(repeats); arms.len()];
    for (r, row) in order.iter().enumerate() {
        for (slot, &a) in row.iter().enumerate() {
            let position = before
                .checked_add(calls.len() as u64)
                .ok_or(Error::Overflow { operation: OP })?;
            let (name, programmer) = &mut arms[a];
            let answer = programmer(&view);
            calls.push(Call {
                repeat: r,
                slot,
                position,
                arm: (*name).to_string(),
                view: digest.clone(),
                answer: answer_digest(&answer),
            });
            answers[a].push(answer);
        }
    }
    // The one report pass.
    let mut judgements = Vec::with_capacity(arms.len());
    for (a, (name, _)) in arms.iter().enumerate() {
        let judged = match kind {
            Kind::Write => {
                let mut per = Vec::with_capacity(repeats);
                for answer in &answers[a] {
                    per.push(match (task.score(answer)?, answer) {
                        (Score::Write { right, .. }, Reply::Text(t)) => {
                            let net = crate::ground::text::parse(t)?;
                            let widths: Vec<u64> = net.widths().iter().map(|&w| w as u64).collect();
                            let evidence = Evidence::Write {
                                agreement: right,
                                params: params(&widths)?,
                            };
                            Ok(judge(rule, &evidence, recorded)?)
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
                for answer in &answers[a] {
                    per.push(match (task.score(answer)?, answer) {
                        (Score::Grow { .. }, Reply::Text(t)) => {
                            let grown = crate::ground::text::parse(t)?;
                            let evidence = Evidence::Grow {
                                before: before_outputs.clone(),
                                after: outputs(&grown, domain)?,
                            };
                            Ok(judge(rule, &evidence, recorded)?)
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
                    .map(|answer| match answer {
                        Reply::Text(t) => apply(net, t.as_str()).is_ok_and(|after| after != *net),
                        _ => false,
                    })
                    .collect();
                Judgement::Verdict(judge(rule, &Evidence::Healthy { changed }, recorded)?)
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
                for answer in &answers[a] {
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
                    arm.push((bits(&after, report)?, 0));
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
                Judgement::Verdict(judge(rule, &evidence, recorded)?)
            }
            Kind::Read | Kind::Choose => unreachable!("refused before the first call"),
        };
        judgements.push(((*name).to_string(), judged));
    }
    Ok(Record {
        seed,
        before,
        order,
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

/// `b` replays `a` only when the two runs made the same calls in the same order: the same
/// repeat, slot, arm, position and view at every call, compared in that order. Equal answers
/// are not required; they are what a replay measures.
pub fn replay(a: &Record, b: &Record) -> Replay {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ground::text::{render, Digits, Layout};
    use crate::make::data::{from_rule, split, Split, Table, MINIMUM};
    use crate::make::fault::{plant, Fault};
    use crate::make::grow::add_silent_unit;
    use std::cell::Cell;

    const SEED: Seed = Seed(20_261_204);
    const ARCH: &str = "arch 3-6-3-3 relu relu linear";

    type Boxed<'a> = Box<dyn FnMut(&[u8]) -> Reply + 'a>;
    type Judged = (
        &'static str,
        Vec<String>,
        Option<(Rational, Rational, Rational, Rational)>,
    );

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
    fn served(count: &Cell<u64>, period: u64, right: &str) -> Reply {
        let c = count.get();
        count.set(c + 1);
        Reply::Text(if c.is_multiple_of(period) {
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
            .map(|_| Box::new(|_: &[u8]| served(&count, period, &right)) as Boxed<'_>)
            .collect();
        let mut arms: Vec<(&str, Programmer<'_>)> = names
            .iter()
            .copied()
            .zip(fs.iter_mut().map(|f| &mut **f as Programmer<'_>))
            .collect();
        run(&task, &p1, &d1, &mut arms, repeats, seed, before).unwrap()
    }

    fn successes(r: &Record) -> Vec<usize> {
        r.judgements
            .iter()
            .map(|(_, j)| match j {
                Judgement::Tally { successes, .. } => *successes,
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
        let mut r = |_: &[u8]| Reply::Text(right.clone());
        let mut z = |_: &[u8]| Reply::Text(ARCH.to_string());
        let mut arms: Vec<(&str, Programmer<'_>)> = vec![("right", &mut r), ("zero", &mut z)];
        let rec = run(&task, &p1, &d1, &mut arms, 2, SEED, 0).unwrap();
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
            .all(|c| c.view == "514c7dc8870cb68caefdc339c1da5aabe4d28fb90a9652ed7be262cb1d4346a2"));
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
        let mut arms: Vec<(&str, Programmer<'_>)> = vec![("right", &mut r)];
        let rec = run(&task, &p30, &d30, &mut arms, 1, SEED, 0).unwrap();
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
        let mut f = |_: &[u8]| {
            calls.set(calls.get() + 1);
            Reply::Nothing
        };
        let mut g = |_: &[u8]| Reply::Nothing;
        let (p5, d5r) = rule("rule P5\nrepeats 3\n");
        let healthy = Task::healthy(&t, &t.reference, 0).unwrap();
        let hot = plant(&t.reference, Fault::HotUnit { unit: 3 }).unwrap();
        let repair = Task::repair(&t, &hot, 10, &parts).unwrap();
        let (p2, d2) =
            rule("rule P2\nrepeats 3\nbudget 2\nfloor 1/2\nover-placebo 1/4\nover-search 2\n");
        let read = Task::read(&t, &t.reference).unwrap();
        let mut refused =
            |task: &Task, rule: &SuccessRule, rec: &str, repeats: usize, two: bool| {
                let mut arms: Vec<(&str, Programmer<'_>)> = vec![("f", &mut f)];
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
        let mut none: Vec<(&str, Programmer<'_>)> = vec![];
        assert!(run(&task, &p1, &d1, &mut none, 2, SEED, 0).is_err());
    }

    fn one_arm(
        task: &Task,
        rule: &SuccessRule,
        recorded: &str,
        answer: &str,
        repeats: usize,
    ) -> Judgement {
        let mut f = |_: &[u8]| Reply::Text(answer.to_string());
        let mut arms: Vec<(&str, Programmer<'_>)> = vec![("arm", &mut f)];
        let rec = run(task, rule, recorded, &mut arms, repeats, SEED, 0).unwrap();
        rec.judgements[0].1.clone()
    }

    fn verdict(j: Judgement) -> Judged {
        match j {
            Judgement::Verdict(v) => (
                v.tag,
                v.unmet.into_iter().map(|(_, r)| r).collect(),
                v.figures,
            ),
            Judgement::Tally { .. } => panic!("a tally"),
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
                Some((Rational::ONE, q(-10, 69), q(62, 69), v))
            )
        );
        let (tag, _, figures) = verdict(one_arm(&repair, &p2, &d2, "L1.W[3, :] *= 1/20", 3));
        assert_eq!(
            (tag, figures),
            ("partial", Some((q(40, 69), q(-7, 69), q(11, 23), v)))
        );
        let (tag, unmet, figures) = verdict(one_arm(&repair, &p2, &d2, "", 3));
        assert_eq!(
            (tag, unmet.len(), figures),
            ("failed", 3, Some((Rational::ZERO, q(-7, 69), q(-7, 69), v)))
        );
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
            Replay::No("call 0: position 0 against 1".into())
        );
        assert_eq!(
            replay(&a, &handles(&["A", "B"], 2, 0, 4, Seed(SEED.0 + 1))),
            Replay::Yes(8)
        );
        assert_eq!(
            replay(&a, &handles(&["A", "B"], 2, 0, 4, Seed(SEED.0 + 5))),
            Replay::No("call 0: arm 'B' against 'A'".into())
        );
        assert_eq!(
            replay(&a, &handles(&["A", "B"], 2, 0, 2, SEED)),
            Replay::No("calls 8 against 4".into())
        );
    }
}
