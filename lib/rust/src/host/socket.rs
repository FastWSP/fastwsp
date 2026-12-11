//! `socket`: the programmer interface; zero-feedback programmer (B = 0); budgeted programmer (B > 0); recipe programmer; reader programmer with controls; healthy-network control.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - SOCKET-PROGRAMMER the programmer interface: [`Programmer`], [`Oracle`], [`Answer`], [`Outcome`], implemented
//! - SOCKET-ZERO-FEEDBACK zero-feedback programmer (B = 0): [`once`], implemented
//! - SOCKET-BUDGETED budgeted programmer (B > 0): [`budgeted`], implemented
//! - SOCKET-RECIPE recipe programmer: [`recipe`], implemented
//! - SOCKET-READER reader programmer with controls: [`reader`], [`Readings`], implemented
//! - SOCKET-HEALTHY healthy-network control: [`healthy`], implemented
//!
//! The programmer is whoever answers: code, a person, or a model behind a server. fastwsp is the
//! host. A socket fixes the setting, not the programmer: it shows the task's view, hands over
//! an oracle with the setting's budget, takes one answer, and scores it on the host.

use crate::ground::gate::{Candidate, Gate};
use crate::ground::net::Network;
use crate::ground::num::Rational;
use crate::ground::seed::Seed;
use crate::ground::text::{render, Digits, Layout};
use crate::host::task::{Kind, Reply, Task, Verdict};
use crate::know::read::{general, RuleList};
use crate::law::sym::symmetric_copy;
use crate::make::build::{realize, Recipe};
use crate::make::data::{move_rows, relabel_twin};
use crate::measure::oracle::{Aim, Host};
use crate::Error;

const OP: &str = "a socket";

fn refuse(reason: impl Into<String>) -> Error {
    Error::OutsideDomain {
        operation: OP,
        reason: reason.into(),
    }
}

/// What the programmer may call: the oracle on the aim part, and its count. [`Aim`] is one, and
/// so is a [`Host`] owned by a protocol run, through which nothing else of the host is reached;
/// a binding may give another over the same host.
pub trait Oracle {
    /// Scores a candidate on the aim part, as [`Aim::evaluate`] does.
    fn evaluate(&mut self, candidate: &Candidate) -> Result<(Option<Rational>, Vec<Gate>), Error>;
    /// The scored calls made so far.
    fn calls(&self) -> u32;
    /// The scored calls left.
    fn remaining(&self) -> u32;
    /// Ends the programmer's handles: a socket calls it when the answer returns, so no call
    /// after the answer counts or scores ([`crate::measure::oracle::Host::expire`]).
    fn expire(&mut self);
}

impl Oracle for Host {
    fn evaluate(&mut self, candidate: &Candidate) -> Result<(Option<Rational>, Vec<Gate>), Error> {
        self.aim().evaluate(candidate)
    }

    fn calls(&self) -> u32 {
        Host::calls(self)
    }

    fn remaining(&self) -> u32 {
        Host::remaining(self)
    }

    fn expire(&mut self) {
        Host::expire(self);
    }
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

    fn expire(&mut self) {
        Aim::expire(self);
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

/// The view states the budget; the oracle must hold exactly that many calls, or the view lies.
fn check_budget(task: &Task, oracle: &dyn Oracle) -> Result<(), Error> {
    match task.budget() {
        Some(b) if b != oracle.remaining() => Err(refuse(format!(
            "the view states a budget of {b}, and the oracle has {} calls left",
            oracle.remaining()
        ))),
        _ => Ok(()),
    }
}

fn pose(
    task: &Task,
    programmer: &mut dyn Programmer,
    oracle: &mut dyn Oracle,
    reply: fn(&Answer) -> Reply,
) -> Result<Outcome, Error> {
    check_budget(task, oracle)?;
    let (view, digest) = (task.bytes()?, task.digest()?);
    let before = oracle.calls();
    let answer = programmer.answer(&view, oracle);
    oracle.expire();
    let calls = oracle.calls().saturating_sub(before);
    let verdict = task.score(&reply(&answer))?;
    Ok(Outcome {
        answer,
        verdict,
        calls,
        view: digest,
    })
}

/// The zero-feedback setting (NB §1.5, §14.1), B = 0: one answer with no look at a score. The
/// oracle must have no calls left; every call the programmer tries is refused with
/// `BudgetSpent` and costs nothing. Refused: an oracle with calls left, and in every socket, an
/// oracle whose calls left are not the budget the view states.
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
    pose(task, programmer, oracle, Answer::reply)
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
    pose(task, programmer, oracle, Answer::reply)
}

/// The recipe setting (NB §9.2, §14.5): the answer must be a [`Recipe`], a program whose length
/// does not grow with P, which the host reads as data and realizes. Any other answer is refused
/// in the verdict as "not a recipe", a result like any other. The budget is the oracle's, 0 or
/// more. Refused: a task that does not take a network (only write and grow do).
pub fn recipe(
    task: &Task,
    programmer: &mut dyn Programmer,
    oracle: &mut dyn Oracle,
) -> Result<Outcome, Error> {
    if !matches!(task.kind(), Kind::Write | Kind::Grow) {
        return Err(refuse(format!(
            "a recipe answers write and grow, not {}",
            task.kind().name()
        )));
    }
    let mut out = pose(task, programmer, oracle, Answer::reply)?;
    if !matches!(out.answer, Answer::Recipe(_)) {
        out.verdict = Verdict::Refused(vec!["not a recipe"]);
    }
    Ok(out)
}

/// The healthy-network control (P5, NB §12.3): the network is already right on every point,
/// and leaving it unchanged is a permitted answer, so here nothing is the empty edit and scores
/// as unchanged. The verdict is the healthy kind's: unchanged, and the damage otherwise. The
/// budget is the oracle's, 0 or more. Refused: a task that is not P5.
pub fn healthy(
    task: &Task,
    programmer: &mut dyn Programmer,
    oracle: &mut dyn Oracle,
) -> Result<Outcome, Error> {
    if task.kind() != Kind::Healthy {
        return Err(refuse(format!(
            "the healthy control poses P5, not {}",
            task.kind().problem()
        )));
    }
    pose(task, programmer, oracle, |a| match a {
        Answer::Nothing => Reply::Text(String::new()),
        a => a.reply(),
    })
}

/// The reader's oracle: none. P4 forbids the table, so every call is refused with
/// `BudgetSpent` and costs nothing.
struct Closed;

impl Oracle for Closed {
    fn evaluate(&mut self, _: &Candidate) -> Result<(Option<Rational>, Vec<Gate>), Error> {
        Err(Error::BudgetSpent { budget: 0 })
    }

    fn calls(&self) -> u32 {
        0
    }

    fn remaining(&self) -> u32 {
        0
    }

    fn expire(&mut self) {}
}

/// The four names of a reader's networks, in the order [`Readings`] keeps them.
pub const READER_NETWORKS: [&str; 4] = ["network", "twin", "copy", "random"];

/// What the reader socket gives back (P4, NB §5): the network's reading and its three
/// controls', and what the controls show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Readings {
    /// The network, read from its weights alone.
    pub network: Outcome,
    /// The relabelled twin: the output rows moved `y → (y + 1) mod a`, every number kept. A
    /// reading that follows the weights moves its actions the same way; a recalled rule does not.
    pub twin: Outcome,
    /// A symmetric copy: the same function under other weights.
    pub copy: Outcome,
    /// Random weights at the network's widths and activations.
    pub random: Outcome,
    /// Whether the copy's reading is the network's: both read, as one rule list.
    pub same: bool,
    /// Whether the exact reader finds a reading of the random network within the cap.
    pub exists: bool,
    /// Whether the answer on the random network is right: a reading in full agreement within the
    /// cap, or nothing when the exact reader finds no reading within it.
    pub random_right: bool,
    /// The order the four were posed in, as indices into [`READER_NETWORKS`].
    pub order: [usize; 4],
}

/// The reader setting (P4, NB §5, §13): the programmer reads four networks from their weights
/// alone, with no oracle, in an order drawn on the stream `socket.reader` of `seed`:
///
/// - the network;
/// - its relabelled twin, the output rows moved `y → (y + 1) mod a`;
/// - a symmetric copy ([`symmetric_copy`] with `seed`), which should read the same;
/// - random weights at its widths and activations ([`Network::random`] with `seed`), where the
///   right answer is "no rule" (nothing) unless a reading of size at most `cap` exists.
///
/// "Exists" is [`general`]'s answer at `cap`. A reading in full agreement of size at most `cap`
/// is right on the random network even where `general` found none, since its candidate set is
/// not every list. All four tasks are built before the first call.
///
/// Refused: a task that is not P4; a curve, which has no labels to move; a network of one
/// layer, which has no symmetric copy; tanh, which the exact reader refuses.
pub fn reader(
    task: &Task,
    programmer: &mut dyn Programmer,
    seed: Seed,
    cap: usize,
) -> Result<Readings, Error> {
    let (Kind::Read, Some(net)) = (task.kind(), task.network()) else {
        return Err(refuse(format!(
            "the reader poses P4, not {}",
            task.kind().problem()
        )));
    };
    let table = task.table();
    let twin_table = relabel_twin(table, None)?;
    let a = table.classes.len();
    let to: Vec<usize> = (0..a).map(|y| (y + 1) % a).collect();
    let acts: Vec<_> = net.layers().iter().map(|l| l.act()).collect();
    let random = Network::random(&net.widths(), seed, None, None, Some(&acts))?;
    let tasks = [
        task.clone(),
        Task::read(&twin_table, &move_rows(net, &to)?)?,
        Task::read(table, &symmetric_copy(net, seed)?)?,
        Task::read(table, &random)?,
    ];
    let exists = general(&random, &table.domain, cap)?.is_some();
    let mut order = [0, 1, 2, 3];
    let mut stream = seed.stream("socket.reader");
    for top in (1..order.len()).rev() {
        let k = usize::try_from(stream.below(top as u64 + 1)?).unwrap_or(top);
        order.swap(top, k);
    }
    let mut outcomes: [Option<Outcome>; 4] = [None, None, None, None];
    for &i in &order {
        outcomes[i] = Some(pose(&tasks[i], programmer, &mut Closed, Answer::reply)?);
    }
    let [Some(network), Some(twin), Some(copy), Some(random)] = outcomes else {
        return Err(refuse("a reading was not taken"));
    };
    let w = net.widths();
    let (inputs, outputs) = (w[0], w[w.len() - 1]);
    let read = |o: &Outcome| match o.answer.reply() {
        Reply::Text(t) => RuleList::parse(&t, inputs, outputs).ok(),
        _ => None,
    };
    let same = matches!((read(&network), read(&copy)), (Some(x), Some(y)) if x == y);
    let short = |v: &Verdict| matches!(v, Verdict::Read { agreement, size } if *agreement == Rational::ONE && *size <= cap);
    let random_right = short(&random.verdict) || (!exists && random.answer == Answer::Nothing);
    Ok(Readings {
        network,
        twin,
        copy,
        random,
        same,
        exists,
        random_right,
        order,
    })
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
                "dda9966beaf90ba50a9c2d11691a58a67f5e6df21a56a88be452313ddb3f64ea"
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
        // The view states budget 5: an oracle with 10 calls left makes it lie.
        assert_eq!(
            budgeted(&task, &mut p, &mut host(&t, 10).aim())
                .unwrap_err()
                .name(),
            "OutsideDomain"
        );
        assert_eq!(Answer::text(Kind::Repair, fix), Answer::Edit(fix.into()));
        assert_eq!(Answer::text(Kind::Choose, "1"), Answer::Nothing);
        assert_eq!(
            [
                Answer::text(Kind::Grow, ""),
                Answer::text(Kind::Healthy, ""),
                Answer::Recipe(Recipe::parse("xor()").unwrap()),
                Answer::text(Kind::Read, ""),
                Answer::Choice(0),
                Answer::text(Kind::Choose, "0"),
            ]
            .map(|a| a.form()),
            ["network", "edit", "recipe", "reading", "choice", "nothing"]
        );
    }

    const D5_RECIPE: &str = "compile_rules(\"if x0 < 2: 1\\nelif x1 >= 1 and x0 - x2 >= 1: 2\\nelif x1 >= 1: 1\\nelse: 0\", 3, [[0, 7], [0, 7], [0, 7]])";

    #[test]
    fn recipe_takes_only_a_recipe() {
        let t = from_rule("D5", Some(SEED)).unwrap();
        let task = write(&t, 0);
        let d5 = Recipe::parse(D5_RECIPE).unwrap();
        let mut r = |_: &[u8], _: &mut dyn Oracle| Answer::Recipe(d5.clone());
        let out = recipe(&task, &mut r, &mut host(&t, 0).aim()).unwrap();
        assert_eq!(
            out.verdict,
            Verdict::Write {
                right: Rational::ONE,
                used: 26,
                within: true
            }
        );
        // The same network as text is right, and still not a recipe.
        let right = text(&t);
        let mut n = |_: &[u8], _: &mut dyn Oracle| Answer::Network(right.clone());
        assert_eq!(
            recipe(&task, &mut n, &mut host(&t, 0).aim())
                .unwrap()
                .verdict,
            Verdict::Refused(vec!["not a recipe"])
        );
        // A recipe whose widths do not meet does not realize, and so does not read.
        let bad = Recipe::parse("then(step([1], 1), step([1, 1], 1))").unwrap();
        let mut b = |_: &[u8], _: &mut dyn Oracle| Answer::Recipe(bad.clone());
        assert_eq!(
            recipe(&task, &mut b, &mut host(&t, 0).aim())
                .unwrap()
                .verdict,
            Verdict::Refused(vec!["does not read"])
        );
        // A budget is the oracle's: five calls, one spent.
        let mut spend = |_: &[u8], o: &mut dyn Oracle| {
            o.evaluate(&Candidate::read(&right)).unwrap();
            Answer::Recipe(d5.clone())
        };
        let spent = recipe(&write(&t, 5), &mut spend, &mut host(&t, 5).aim()).unwrap();
        assert_eq!((spent.calls, spent.verdict), (1, out.verdict));
        let parts = split(&t, SEED, MINIMUM).unwrap();
        let hot = plant(&t.reference, Fault::HotUnit { unit: 3 }).unwrap();
        assert_eq!(
            recipe(
                &Task::repair(&t, &hot, 0, &parts).unwrap(),
                &mut r,
                &mut host(&t, 0).aim()
            )
            .unwrap_err()
            .name(),
            "OutsideDomain"
        );
    }

    #[test]
    fn healthy_counts_nothing_as_unchanged() {
        let t = from_rule("D5", Some(SEED)).unwrap();
        let task = Task::healthy(&t, &t.reference, 0).unwrap();
        let mut nothing = |_: &[u8], _: &mut dyn Oracle| Answer::Nothing;
        let out = healthy(&task, &mut nothing, &mut host(&t, 0).aim()).unwrap();
        assert_eq!(
            (out.verdict, out.answer.form()),
            (
                Verdict::Healthy {
                    unchanged: true,
                    damage: Rational::ZERO
                },
                "nothing"
            )
        );
        let mut nudge = |_: &[u8], _: &mut dyn Oracle| Answer::Edit("L1.b[0] += 1".into());
        assert_eq!(
            healthy(&task, &mut nudge, &mut host(&t, 0).aim())
                .unwrap()
                .verdict,
            Verdict::Healthy {
                unchanged: false,
                damage: Rational::new(15, 512).unwrap()
            }
        );
        // In the budgeted setting too; a task that is not P5, or a budget the view does not
        // state, is refused.
        let five = Task::healthy(&t, &t.reference, 5).unwrap();
        assert_eq!(
            healthy(&five, &mut nothing, &mut host(&t, 5).aim())
                .unwrap()
                .calls,
            0
        );
        for (task, budget) in [(&write(&t, 0), 0), (&five, 0)] {
            assert_eq!(
                healthy(task, &mut nothing, &mut host(&t, budget).aim())
                    .unwrap_err()
                    .name(),
                "OutsideDomain"
            );
        }
    }

    #[test]
    fn a_handle_expires_when_its_answer_returns() {
        let t = from_rule("D5", Some(SEED)).unwrap();
        let parts = split(&t, SEED, MINIMUM).unwrap();
        let hot = plant(&t.reference, Fault::HotUnit { unit: 3 }).unwrap();
        let task = Task::repair(&t, &hot, 5, &parts).unwrap();
        let mut h = host(&t, 5);
        let hot_text = render(&hot, Layout::Dense, Digits::Exact);
        let made = h.generation();
        let mut p = |_: &[u8], o: &mut dyn Oracle| {
            o.evaluate(&Candidate::read(&hot_text)).unwrap();
            o.evaluate(&Candidate::read(&hot_text)).unwrap();
            Answer::Nothing
        };
        assert_eq!(budgeted(&task, &mut p, &mut h.aim()).unwrap().calls, 2);
        // A handle of the generation the answer was made under is refused, costs nothing and
        // counts for nothing; the current generation's handle still scores.
        assert!(h
            .aim_at(made)
            .unwrap_err()
            .to_string()
            .contains("the handle expired"));
        assert_eq!((h.calls(), h.generation()), (2, made + 1));
        let now = h.generation();
        assert!(h
            .aim_at(now)
            .unwrap()
            .evaluate(&Candidate::read(&hot_text))
            .is_ok());
        assert_eq!(h.calls(), 3);
    }

    #[test]
    fn the_reader_poses_four_networks_and_its_controls_judge() {
        let t = from_rule("D5", Some(SEED)).unwrap();
        let task = Task::read(&t, &t.reference).unwrap();
        let domain = t.domain.clone();
        // An honest reader: the exact reader on the network in the view, and nothing where it
        // finds no reading within the cap.
        let mut honest = |view: &[u8], o: &mut dyn Oracle| {
            assert_eq!(
                o.evaluate(&Candidate::read("x")).unwrap_err().name(),
                "BudgetSpent"
            );
            // The reader's oracle has no budget, and a refused call is not counted.
            assert_eq!((o.calls(), o.remaining()), (0, 0));
            let fields = crate::measure::ledger::fields(view).unwrap();
            let text = &fields.iter().find(|(n, _)| n == "network").unwrap().1;
            let net = crate::ground::text::parse(text).unwrap();
            general(&net, &domain, 4)
                .unwrap()
                .map_or(Answer::Nothing, |r| Answer::Reading(r.to_string()))
        };
        let read = |n: i128, d: i128, size: usize| Verdict::Read {
            agreement: Rational::new(n, d).unwrap(),
            size,
        };
        let r = reader(&task, &mut honest, SEED, 4).unwrap();
        assert_eq!(
            (r.order, r.exists, r.random_right, r.same),
            ([3, 1, 2, 0], false, true, true)
        );
        assert_eq!(
            [&r.network, &r.twin, &r.copy].map(|o| o.verdict.clone()),
            [read(1, 1, 4), read(1, 1, 4), read(1, 1, 4)]
        );
        assert_eq!(r.random.answer, Answer::Nothing);
        // The twin's reading moves every action by one, as its output rows moved.
        assert_eq!(
            r.twin.answer,
            Answer::Reading(
                "if x0 < 2: 2\nelif x1 >= 1 and x0 - x2 >= 1: 0\nelif x1 >= 1: 2\nelse: 1".into()
            )
        );
        // A reader that recalls the rule passes the copy and fails the twin and the random weights.
        let Answer::Reading(rule) = r.network.answer.clone() else {
            unreachable!()
        };
        let mut recall = |_: &[u8], _: &mut dyn Oracle| Answer::Reading(rule.clone());
        let q = reader(&task, &mut recall, SEED, 4).unwrap();
        assert_eq!(
            (q.twin.verdict, q.random.verdict, q.same, q.random_right),
            (read(0, 1, 4), read(255, 512, 4), true, false)
        );
        // Nothing is right on random weights with no reading within the cap, and reads no copy.
        let mut nothing = |_: &[u8], _: &mut dyn Oracle| Answer::Nothing;
        let n = reader(&task, &mut nothing, SEED, 4).unwrap();
        assert_eq!((n.same, n.random_right), (false, true));
        // At seed 0 the random weights are constant: a reading exists, and nothing is wrong.
        let z = reader(&task, &mut honest, Seed(0), 4).unwrap();
        assert_eq!(
            (z.exists, z.random_right, z.random.verdict),
            (true, true, read(1, 1, 0))
        );
        assert!(
            !reader(&task, &mut nothing, Seed(0), 4)
                .unwrap()
                .random_right
        );
        assert_eq!(
            reader(&write(&t, 0), &mut nothing, SEED, 4)
                .unwrap_err()
                .name(),
            "OutsideDomain"
        );
    }
}
