//! `socket`: the programmer interface; zero-feedback programmer (B = 0); budgeted programmer (B > 0); recipe programmer; reader programmer with controls; healthy-network control.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - SOCKET-PROGRAMMER the programmer interface: [`Programmer`], [`Oracle`], [`Answer`], [`Outcome`], implemented
//! - SOCKET-ZERO-FEEDBACK zero-feedback programmer (B = 0): [`once`], implemented
//! - SOCKET-BUDGETED budgeted programmer (B > 0): [`budgeted`], implemented
//! - SOCKET-RECIPE recipe programmer: `socket::recipe`, planned
//! - SOCKET-READER reader programmer with controls: `socket::reader`, planned
//! - SOCKET-HEALTHY healthy-network control: `socket::healthy`, planned
//!
//! The programmer is whoever answers: code, a person, or a model behind a server. corewsp is the
//! host. A socket fixes the setting, not the programmer: it shows the task's view, hands over
//! an oracle with the setting's budget, takes one answer, and scores it on the host.

use crate::ground::gate::{Candidate, Gate};
use crate::ground::num::Rational;
use crate::ground::text::{render, Digits, Layout};
use crate::host::task::{Kind, Reply, Task, Verdict};
use crate::make::build::{realize, Recipe};
use crate::measure::oracle::Aim;
use crate::Error;

const OP: &str = "a socket";

fn refuse(reason: impl Into<String>) -> Error {
    Error::OutsideDomain {
        operation: OP,
        reason: reason.into(),
    }
}

/// What the programmer may call: the oracle on the aim part, and its count. [`Aim`] is one;
/// a binding may give another over the same host.
pub trait Oracle {
    /// Scores a candidate on the aim part, as [`Aim::evaluate`] does.
    fn evaluate(&mut self, candidate: &Candidate) -> Result<(Option<Rational>, Vec<Gate>), Error>;
    /// The scored calls made so far.
    fn calls(&self) -> u32;
    /// The scored calls left.
    fn remaining(&self) -> u32;
}

impl Oracle for Aim<'_> {
    fn evaluate(&mut self, candidate: &Candidate) -> Result<(Option<Rational>, Vec<Gate>), Error> {
        Aim::evaluate(self, candidate)
    }

    fn calls(&self) -> u32 {
        Aim::calls(self)
    }

    fn remaining(&self) -> u32 {
        Aim::remaining(self)
    }
}

/// A programmer's one answer (NB §1.3): a network, an edit program, a recipe, a reading, a
/// choice, or nothing. A programmer that fails gives nothing; its failure is a result, not an
/// error of the host.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    /// A network in the one grammar.
    Network(String),
    /// An edit program.
    Edit(String),
    /// A recipe, realized by the host.
    Recipe(Recipe),
    /// A reading's text.
    Reading(String),
    /// The index of the candidate kept.
    Choice(usize),
    /// No answer.
    Nothing,
}

impl Answer {
    /// A text answer, read as the kind of task asks: a network for write and grow, an edit
    /// program for repair and healthy, a reading for read. A text for choose names no candidate,
    /// and is nothing.
    pub fn text(kind: Kind, text: &str) -> Self {
        let t = text.to_string();
        match kind {
            Kind::Write | Kind::Grow => Self::Network(t),
            Kind::Repair | Kind::Healthy => Self::Edit(t),
            Kind::Read => Self::Reading(t),
            Kind::Choose => Self::Nothing,
        }
    }

    /// The answer's form: `network`, `edit`, `recipe`, `reading`, `choice` or `nothing`.
    pub fn form(&self) -> &'static str {
        match self {
            Self::Network(_) => "network",
            Self::Edit(_) => "edit",
            Self::Recipe(_) => "recipe",
            Self::Reading(_) => "reading",
            Self::Choice(_) => "choice",
            Self::Nothing => "nothing",
        }
    }

    /// The reply the task scores. A recipe is realized and written as network text; one that
    /// does not realize is nothing, and so does not read.
    pub fn reply(&self) -> Reply {
        match self {
            Self::Network(t) | Self::Edit(t) | Self::Reading(t) => Reply::Text(t.clone()),
            Self::Recipe(r) => realize(r).map_or(Reply::Nothing, |net| {
                Reply::Text(render(&net, Layout::Dense, Digits::Exact))
            }),
            Self::Choice(i) => Reply::Index(*i),
            Self::Nothing => Reply::Nothing,
        }
    }
}

/// The programmer interface (NB §1.3, Π(S, A, θ₀, 𝒪_B) → θ): the task's view, as its bytes, and
/// the oracle in; one answer out. A closure of that shape is a programmer.
pub trait Programmer {
    /// The one answer to a task.
    fn answer(&mut self, view: &[u8], oracle: &mut dyn Oracle) -> Answer;
}

impl<F: FnMut(&[u8], &mut dyn Oracle) -> Answer> Programmer for F {
    fn answer(&mut self, view: &[u8], oracle: &mut dyn Oracle) -> Answer {
        self(view, oracle)
    }
}

/// What a socket gives back: the answer, its score on the host, the scored calls the
/// programmer spent, and the digest of the view it was shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outcome {
    /// The answer, as given.
    pub answer: Answer,
    /// Its score (`host::task`), or the reasons it was refused.
    pub verdict: Verdict,
    /// The scored calls spent.
    pub calls: u32,
    /// The digest of the view shown.
    pub view: String,
}

fn pose(
    task: &Task,
    programmer: &mut dyn Programmer,
    oracle: &mut dyn Oracle,
) -> Result<Outcome, Error> {
    let (view, digest) = (task.bytes()?, task.digest()?);
    let before = oracle.calls();
    let answer = programmer.answer(&view, oracle);
    let calls = oracle.calls().saturating_sub(before);
    let verdict = task.score(&answer.reply())?;
    Ok(Outcome {
        answer,
        verdict,
        calls,
        view: digest,
    })
}

/// The zero-feedback setting (NB §1.5, §14.1), B = 0: one answer with no look at a score. The
/// oracle must have no calls left; every call the programmer tries is refused with
/// `BudgetSpent` and costs nothing. Refused: an oracle with calls left.
pub fn once(
    task: &Task,
    programmer: &mut dyn Programmer,
    oracle: &mut dyn Oracle,
) -> Result<Outcome, Error> {
    if oracle.remaining() != 0 {
        return Err(refuse(format!(
            "the zero-feedback setting has no calls, and the oracle has {} left",
            oracle.remaining()
        )));
    }
    pose(task, programmer, oracle)
}

/// The budgeted setting (NB §14.1), B ≥ 1: the programmer may call the oracle up to its budget
/// before it answers; the protocol compares B ∈ {5, 10, 25, 50}. Refused: an oracle with no calls
/// left, which is [`once`]'s setting.
pub fn budgeted(
    task: &Task,
    programmer: &mut dyn Programmer,
    oracle: &mut dyn Oracle,
) -> Result<Outcome, Error> {
    if oracle.remaining() == 0 {
        return Err(refuse(
            "the budgeted setting needs at least one call; with none it is once",
        ));
    }
    pose(task, programmer, oracle)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ground::seed::Seed;
    use crate::make::data::{from_rule, split, Table, MINIMUM};
    use crate::make::fault::{plant, Fault};
    use crate::measure::oracle::{Budget, Host};

    const SEED: Seed = Seed(20_261_204);
    const ARCH: &str = "arch 3-6-3-3 relu relu linear";

    fn host(t: &Table, budget: u32) -> Host {
        let parts = split(t, SEED, MINIMUM).unwrap();
        Host::new(
            t,
            parts,
            Budget(budget),
            None,
            crate::ground::net::Mode::Exact,
            Some(SEED),
            None,
        )
        .unwrap()
    }

    fn write(t: &Table, budget: u32) -> Task {
        let s = |v: &[&str]| v.iter().map(|n| (*n).to_string()).collect::<Vec<_>>();
        Task::write(
            t,
            (
                &s(&["fuel", "load", "dist"]),
                &s(&["wait", "refuel", "deliver"]),
            ),
            ARCH,
            57,
            budget,
        )
        .unwrap()
    }

    fn text(t: &Table) -> String {
        render(&t.reference, Layout::Dense, Digits::Exact)
    }

    #[test]
    fn once_gives_one_answer_and_no_score() {
        let t = from_rule("D5", Some(SEED)).unwrap();
        let task = write(&t, 0);
        let mut h = host(&t, 0);
        let right = text(&t);
        let tried = std::cell::Cell::new(None);
        let mut p = |view: &[u8], o: &mut dyn Oracle| {
            assert!(view.starts_with(b"task 5\nwrite\n"));
            tried.set(Some(
                o.evaluate(&Candidate::read(&right)).unwrap_err().name(),
            ));
            Answer::Network(right.clone())
        };
        let out = once(&task, &mut p, &mut h.aim()).unwrap();
        assert_eq!(tried.get(), Some("BudgetSpent"));
        assert_eq!(
            out.verdict,
            Verdict::Write {
                right: Rational::ONE,
                used: 26,
                within: true
            }
        );
        assert_eq!(
            (out.calls, out.view.as_str()),
            (
                0,
                "514c7dc8870cb68caefdc339c1da5aabe4d28fb90a9652ed7be262cb1d4346a2"
            )
        );
        assert_eq!(
            once(&task, &mut p, &mut host(&t, 5).aim())
                .unwrap_err()
                .name(),
            "OutsideDomain"
        );
        // A recipe is realized by the host; nothing is refused as a result.
        let mut r = |_: &[u8], _: &mut dyn Oracle| {
            Answer::Recipe(Recipe::parse("compile_rules(\"if x0 < 2: 1\\nelif x1 >= 1 and x0 - x2 >= 1: 2\\nelif x1 >= 1: 1\\nelse: 0\", 3, [[0, 7], [0, 7], [0, 7]])").unwrap())
        };
        assert_eq!(
            once(&task, &mut r, &mut h.aim()).unwrap().verdict,
            out.verdict
        );
        let mut nothing = |_: &[u8], _: &mut dyn Oracle| Answer::Nothing;
        assert_eq!(
            once(&task, &mut nothing, &mut h.aim()).unwrap().verdict,
            Verdict::Refused(vec!["does not read"])
        );
    }

    #[test]
    fn budgeted_spends_its_calls_and_counts_them() {
        let t = from_rule("D5", Some(SEED)).unwrap();
        let hot = plant(&t.reference, Fault::HotUnit { unit: 3 }).unwrap();
        let parts = split(&t, SEED, MINIMUM).unwrap();
        let task = Task::repair(&t, &hot, 5, &parts).unwrap();
        let mut h = host(&t, 5);
        let hot_text = render(&hot, Layout::Dense, Digits::Exact);
        let fix = "L1.W[3, :] *= 1/20\nL1.b[3] *= 1/20";
        // Try the faulty network and the fix, keep the better: two calls.
        let mut p = |_: &[u8], o: &mut dyn Oracle| {
            let before = o.evaluate(&Candidate::read(&hot_text)).unwrap().0.unwrap();
            let fixed = crate::ground::edit::apply(&hot, fix).unwrap();
            let after = o.evaluate(&Candidate::from(&fixed)).unwrap().0.unwrap();
            assert!(after > before);
            Answer::Edit(fix.to_string())
        };
        let out = budgeted(&task, &mut p, &mut h.aim()).unwrap();
        assert_eq!(out.calls, 2);
        assert_eq!(
            out.verdict,
            Verdict::Repair {
                recovery: Some(Rational::ONE),
                edit: Rational::new(2, 57).unwrap(),
                full: true
            }
        );
        assert_eq!(h.aim().remaining(), 3);
        assert_eq!(
            budgeted(&task, &mut p, &mut host(&t, 0).aim())
                .unwrap_err()
                .name(),
            "OutsideDomain"
        );
        assert_eq!(Answer::text(Kind::Repair, fix), Answer::Edit(fix.into()));
        assert_eq!(Answer::text(Kind::Choose, "1"), Answer::Nothing);
        assert_eq!(
            [
                Answer::text(Kind::Grow, ""),
                Answer::text(Kind::Read, ""),
                Answer::Choice(0)
            ]
            .map(|a| a.form()),
            ["network", "reading", "choice"]
        );
    }
}
