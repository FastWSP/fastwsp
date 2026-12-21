//! `socket`: the programmer interface; zero-feedback programmer (B = 0); budgeted programmer (B > 0); recipe programmer; reader programmer with controls; healthy-network control.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - SOCKET-PROGRAMMER the programmer interface: [`Session`], [`Setting`], [`Answer`], [`Outcome`], implemented
//! - SOCKET-ZERO-FEEDBACK zero-feedback programmer (B = 0): [`Setting::Once`], implemented
//! - SOCKET-BUDGETED budgeted programmer (B > 0): [`Setting::Budgeted`], implemented
//! - SOCKET-RECIPE recipe programmer: [`Setting::Recipe`], implemented
//! - SOCKET-READER reader programmer with controls: [`Reader`], [`Readings`], [`READER_NETWORKS`], implemented
//! - SOCKET-HEALTHY healthy-network control: [`Setting::Healthy`], implemented
//!
//! The programmer is whoever answers: code, a person, or a model behind a server. fastwsp is the
//! host. A socket fixes the setting, not the programmer: it shows the task's view, takes the
//! candidates the programmer sends at the setting's budget, takes one answer, and scores it on
//! the host.
//!
//! The caller drives each socket, and fastwsp never calls out: a [`Session`] in its [`Setting`],
//! or a [`Reader`]. The caller shows the view to its programmer, offers the candidates it sends
//! and scores them in any order or at once, then submits the answer and gets the outcome.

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
use crate::measure::oracle::{Host, Ticket};
use crate::Error;
use std::str::FromStr;

const OP: &str = "a socket";

fn refuse(reason: impl Into<String>) -> Error {
    Error::OutsideDomain {
        operation: OP,
        reason: reason.into(),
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

/// What a session gives back: the answer, its score on the host, the scored calls the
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
fn check_budget(task: &Task, remaining: u32) -> Result<(), Error> {
    match task.budget() {
        Some(b) if b != remaining => Err(refuse(format!(
            "the view states a budget of {b}, and the oracle has {remaining} calls left"
        ))),
        _ => Ok(()),
    }
}

/// The setting a task is posed in, for a [`Session`] the caller drives. In every setting a host
/// whose calls left are not the budget the view states is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Setting {
    /// The zero-feedback setting (NB §1.5, §14.1), B = 0: one answer with no look at a score.
    /// The host must have no calls left, so every offer scores as `BudgetSpent` and costs
    /// nothing. Refused: a host with calls left.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::edit::diff;
    /// use fastwsp::ground::gate::Candidate;
    /// use fastwsp::ground::net::Mode;
    /// use fastwsp::ground::seed::Seed;
    /// use fastwsp::host::socket::{Answer, Session, Setting};
    /// use fastwsp::host::task::{Task, Verdict};
    /// use fastwsp::make::data::{from_rule, split};
    /// use fastwsp::make::fault::{plant, Fault};
    /// use fastwsp::measure::oracle::{Budget, Host};
    /// use fastwsp::Error;
    ///
    /// let d7 = from_rule("D7", None)?;
    /// let faulty = plant(&d7.reference, Fault::HotUnit { unit: 1 })?;
    /// let parts = split(&d7, Seed(1), 5)?;
    /// let task = Task::repair(&d7, &faulty, 0, &parts)?;
    /// let host = Host::new(&d7, parts, Budget(0), None, Mode::Exact, None, None)?;
    /// let mut session = Session::start(Setting::Once, &task, host)?;
    /// // No look at a score: every offer is BudgetSpent, and costs nothing.
    /// let ticket = session.offer(&Candidate::from(&d7.reference));
    /// assert!(matches!(session.score(&ticket), Err(Error::BudgetSpent { budget: 0 })));
    /// let outcome = session.submit(Answer::Edit(diff(&faulty, &d7.reference)?.to_string()))?;
    /// assert!(matches!(outcome.verdict, Verdict::Repair { full: true, .. }));
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    Once,
    /// The budgeted setting (NB §14.1), B ≥ 1: the programmer may have candidates scored up to
    /// its budget before it answers; the protocol compares B ∈ {5, 10, 25, 50}. Refused: a host
    /// with no calls left, which is [`Setting::Once`].
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::net::Mode;
    /// use fastwsp::ground::seed::Seed;
    /// use fastwsp::host::socket::{Session, Setting};
    /// use fastwsp::host::task::Task;
    /// use fastwsp::make::data::{from_rule, split};
    /// use fastwsp::make::fault::{plant, Fault};
    /// use fastwsp::measure::oracle::{Budget, Host};
    ///
    /// let d7 = from_rule("D7", None)?;
    /// let faulty = plant(&d7.reference, Fault::HotUnit { unit: 1 })?;
    /// let parts = split(&d7, Seed(1), 5)?;
    /// let host = |b| Host::new(&d7, parts.clone(), Budget(b), None, Mode::Exact, None, None);
    /// let session = Session::start(Setting::Budgeted, &Task::repair(&d7, &faulty, 5, &parts)?, host(5)?)?;
    /// assert_eq!(session.remaining(), 5);
    /// // A host with no calls left is the zero-feedback setting, not this one.
    /// assert!(Session::start(Setting::Budgeted, &Task::repair(&d7, &faulty, 0, &parts)?, host(0)?).is_err());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    Budgeted,
    /// The recipe setting (NB §9.2, §14.5): the answer must be a [`Recipe`], a program whose
    /// length does not grow with P, which the host reads as data and realizes. Any other answer
    /// is refused in the verdict as "not a recipe", a result like any other. The budget is the
    /// host's, 0 or more. Refused: a task that does not take a network (only write and grow do).
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::net::Mode;
    /// use fastwsp::ground::num::Rational;
    /// use fastwsp::ground::seed::Seed;
    /// use fastwsp::host::socket::{Answer, Session, Setting};
    /// use fastwsp::host::task::{Task, Verdict};
    /// use fastwsp::make::build::Recipe;
    /// use fastwsp::make::data::{from_rule, split};
    /// use fastwsp::measure::oracle::{Budget, Host};
    ///
    /// let d7 = from_rule("D7", None)?;
    /// let task = Task::write(&d7, (&d7.features, &d7.classes), "arch 2-4-2-3 relu relu linear", 100, 0)?;
    /// let start = || -> Result<Session, fastwsp::Error> {
    ///     let host = Host::new(&d7, split(&d7, Seed(1), 5)?, Budget(0), None, Mode::Exact, None, None)?;
    ///     Session::start(Setting::Recipe, &task, host)
    /// };
    /// // The answer is a program the host reads as data and realizes, never runs.
    /// let text = r#"compile_rules("if x0 - x1 >= 1: 2\nelif x0 - x1 < 0: 1\nelse: 0", 3, [[0, 9], [0, 9]])"#;
    /// let recipe = Recipe::parse(text)?;
    /// let outcome = start()?.submit(Answer::Recipe(recipe))?;
    /// assert!(matches!(outcome.verdict, Verdict::Write { right, within: true, .. } if right == Rational::ONE));
    /// // Any other answer is refused in the verdict.
    /// let other = start()?.submit(Answer::Network("arch 2-3 linear".into()))?;
    /// assert_eq!(other.verdict, Verdict::Refused(vec!["not a recipe"]));
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    Recipe,
    /// The healthy-network control (P5, NB §12.3): the network is already right on every point,
    /// and leaving it unchanged is a permitted answer, so here nothing is the empty edit and
    /// scores as unchanged. The verdict is the healthy kind's: unchanged, and the damage
    /// otherwise. The budget is the host's, 0 or more. Refused: a task that is not P5.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::net::Mode;
    /// use fastwsp::ground::num::Rational;
    /// use fastwsp::ground::seed::Seed;
    /// use fastwsp::host::socket::{Answer, Session, Setting};
    /// use fastwsp::host::task::{Task, Verdict};
    /// use fastwsp::make::data::{from_rule, split};
    /// use fastwsp::measure::oracle::{Budget, Host};
    ///
    /// let d7 = from_rule("D7", None)?;
    /// let task = Task::healthy(&d7, &d7.reference, 0)?;
    /// let host = Host::new(&d7, split(&d7, Seed(1), 5)?, Budget(0), None, Mode::Exact, None, None)?;
    /// // The empty edit is a permitted answer: the network is already right.
    /// let outcome = Session::start(Setting::Healthy, &task, host)?.submit(Answer::Edit(String::new()))?;
    /// assert_eq!(outcome.verdict, Verdict::Healthy { unchanged: true, damage: Rational::ZERO });
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    Healthy,
}

impl Setting {
    /// Its name: `once`, `budgeted`, `recipe` or `healthy`.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Once => "once",
            Self::Budgeted => "budgeted",
            Self::Recipe => "recipe",
            Self::Healthy => "healthy",
        }
    }
}

impl FromStr for Setting {
    type Err = Error;

    /// A setting by its name. Refused with `OutsideDomain`: any other name.
    fn from_str(name: &str) -> Result<Self, Error> {
        [Self::Once, Self::Budgeted, Self::Recipe, Self::Healthy]
            .into_iter()
            .find(|s| s.name() == name)
            .ok_or_else(|| {
                refuse(format!(
                    "{name:?} is not a setting: once, budgeted, recipe or healthy"
                ))
            })
    }
}

/// What the setting refuses before the view is shown: its own refusal first, then a budget the
/// view does not state.
fn admit(setting: Setting, task: &Task, remaining: u32) -> Result<(), Error> {
    match setting {
        Setting::Once if remaining != 0 => {
            return Err(refuse(format!(
                "the zero-feedback setting has no calls, and the oracle has {remaining} left"
            )));
        }
        Setting::Budgeted if remaining == 0 => {
            return Err(refuse(
                "the budgeted setting needs at least one call; with none it is once",
            ));
        }
        Setting::Recipe if !matches!(task.kind(), Kind::Write | Kind::Grow) => {
            return Err(refuse(format!(
                "a recipe answers write and grow, not {}",
                task.kind().name()
            )));
        }
        Setting::Healthy if task.kind() != Kind::Healthy => {
            return Err(refuse(format!(
                "the healthy control poses P5, not {}",
                task.kind().problem()
            )));
        }
        _ => {}
    }
    check_budget(task, remaining)
}

/// The answer's verdict in the setting: in P5 nothing is the empty edit, and in the recipe
/// setting any answer but a recipe is refused as "not a recipe".
fn judged(setting: Setting, task: &Task, answer: &Answer) -> Result<Verdict, Error> {
    let reply = match (setting, answer) {
        (Setting::Healthy, Answer::Nothing) => Reply::Text(String::new()),
        _ => answer.reply(),
    };
    let verdict = task.score(&reply)?;
    if setting == Setting::Recipe && !matches!(answer, Answer::Recipe(_)) {
        return Ok(Verdict::Refused(vec!["not a recipe"]));
    }
    Ok(verdict)
}

/// The programmer interface (NB §1.3, Π(S, A, θ₀, 𝒪_B) → θ: the task's view and the oracle in, one
/// answer out), as a task posed in a setting and driven by the caller with no call outward
/// (§6.10): the caller shows the [`Session::view`] to its programmer, offers the candidates it
/// sends and scores them when it likes, in any order or at once, and submits the answer. The
/// session holds its host, with the select and the report part, and is never read as a value.
///
/// # Example
///
/// ```
/// use fastwsp::ground::edit::diff;
/// use fastwsp::ground::gate::Candidate;
/// use fastwsp::ground::net::Mode;
/// use fastwsp::ground::num::Rational;
/// use fastwsp::ground::seed::Seed;
/// use fastwsp::host::socket::{Answer, Session, Setting};
/// use fastwsp::host::task::{Task, Verdict};
/// use fastwsp::make::data::{from_rule, split};
/// use fastwsp::make::fault::{plant, Fault};
/// use fastwsp::measure::oracle::{Budget, Host};
///
/// let d7 = from_rule("D7", None)?;
/// let faulty = plant(&d7.reference, Fault::HotUnit { unit: 1 })?;
/// let parts = split(&d7, Seed(1), 5)?;
/// let task = Task::repair(&d7, &faulty, 2, &parts)?;
/// let host = Host::new(&d7, parts, Budget(2), None, Mode::Exact, None, None)?;
/// let mut session = Session::start(Setting::Budgeted, &task, host)?;
/// // The caller shows the view, offers candidates, scores them when it likes, and submits.
/// assert!(session.view().starts_with(b"task 6\nrepair\n"));
/// let ticket = session.offer(&Candidate::from(&faulty));
/// assert!(session.score(&ticket)?.0 < Some(Rational::ONE));
/// let outcome = session.submit(Answer::Edit(diff(&faulty, &d7.reference)?.to_string()))?;
/// assert!(matches!(outcome.verdict, Verdict::Repair { full: true, .. }));
/// assert_eq!(outcome.calls, 1);
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Debug)]
pub struct Session {
    setting: Setting,
    task: Task,
    host: Host,
    view: Vec<u8>,
    digest: String,
    before: u32,
}

impl Session {
    /// The task posed in `setting` on `host`. Refused as the setting says: for
    /// [`Setting::Once`] a host with calls left, for [`Setting::Budgeted`] one with none, for
    /// [`Setting::Recipe`] a task other than write or grow, for [`Setting::Healthy`] one other
    /// than P5, and in every setting a host whose calls left are not the budget the view states.
    pub fn start(setting: Setting, task: &Task, host: Host) -> Result<Self, Error> {
        admit(setting, task, host.remaining())?;
        let (view, digest) = (task.bytes()?, task.digest()?);
        Ok(Self {
            setting,
            task: task.clone(),
            before: host.calls(),
            host,
            view,
            digest,
        })
    }

    /// The setting.
    pub const fn setting(&self) -> Setting {
        self.setting
    }

    /// The kind of task posed, which says how a text answer reads ([`Answer::text`]).
    pub const fn kind(&self) -> Kind {
        self.task.kind()
    }

    /// The view's bytes, for the programmer.
    pub fn view(&self) -> &[u8] {
        &self.view
    }

    /// The view's digest.
    pub fn digest(&self) -> &str {
        &self.digest
    }

    /// Offers a candidate for a call ([`Host::offer`]): its gates, its place in the budget and its
    /// batch are fixed now.
    pub fn offer(&mut self, candidate: &Candidate) -> Ticket {
        self.host.offer(candidate)
    }

    /// The answer to an offered call ([`Host::score`]): it changes nothing, so tickets may be
    /// scored in any order or at once.
    pub fn score(&self, ticket: &Ticket) -> Result<(Option<Rational>, Vec<Gate>), Error> {
        self.host.score(ticket)
    }

    /// The scored calls spent since the start.
    pub const fn calls(&self) -> u32 {
        self.host.calls().saturating_sub(self.before)
    }

    /// The scored calls left.
    pub const fn remaining(&self) -> u32 {
        self.host.remaining()
    }

    /// Submits the one answer, and ends the session with its [`Outcome`]: the answer scored on the
    /// host in the setting, and the calls spent. No call can be offered after it.
    pub fn submit(self, answer: Answer) -> Result<Outcome, Error> {
        let verdict = judged(self.setting, &self.task, &answer)?;
        Ok(Outcome {
            answer,
            calls: self.calls(),
            verdict,
            view: self.digest,
        })
    }
}

/// The four names of a reader's networks, in the order [`Readings`] keeps them.
pub const READER_NETWORKS: [&str; 4] = ["network", "twin", "copy", "random"];

/// What a [`Reader`] gives back (P4, NB §5): the network's reading and its three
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
/// not every list. All four tasks, the order and the controls' facts are fixed at the start: the
/// caller shows the four views in [`Reader::order`], then submits the four answers.
///
/// Refused: a task that is not P4; a curve, which has no labels to move; a network of one
/// layer, which has no symmetric copy; tanh, which the exact reader refuses.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::ground::seed::Seed;
/// use fastwsp::host::socket::{Answer, Reader};
/// use fastwsp::host::task::{Task, Verdict};
/// use fastwsp::make::data::from_rule;
///
/// let d7 = from_rule("D7", None)?;
/// let reader = Reader::start(&Task::read(&d7, &d7.reference)?, Seed(1), 2)?;
/// let rule = "if x0 - x1 >= 1: 2\nelif x0 - x1 < 0: 1\nelse: 0";
/// // The answers for the network, its relabelled twin, its symmetric copy and random weights.
/// let twin = "if x0 - x1 >= 1: 0\nelif x0 - x1 < 0: 2\nelse: 1";
/// let answers = [
///     Answer::Reading(rule.into()),
///     Answer::Reading(twin.into()),
///     Answer::Reading(rule.into()),
///     Answer::Nothing,
/// ];
/// let readings = reader.submit(answers)?;
/// assert_eq!(readings.network.verdict, Verdict::Read { agreement: Rational::ONE, size: 2 });
/// assert!(readings.same);
/// // "No rule" is right on the random network exactly when none exists within the cap.
/// assert_eq!(readings.random_right, !readings.exists);
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reader {
    tasks: [Task; 4],
    order: [usize; 4],
    exists: bool,
    cap: usize,
}

impl Reader {
    /// The four tasks for `task`, the order drawn from `seed`, and whether the random network
    /// has a reading within `cap`. Refused as the setting says.
    pub fn start(task: &Task, seed: Seed, cap: usize) -> Result<Self, Error> {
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
        Ok(Self {
            tasks,
            order,
            exists,
            cap,
        })
    }

    /// The order to pose the four in, as indices into [`READER_NETWORKS`].
    pub const fn order(&self) -> [usize; 4] {
        self.order
    }

    /// The view of network `i`, an index into [`READER_NETWORKS`]. Refused with `OutsideDomain`:
    /// an index past 3.
    pub fn view(&self, i: usize) -> Result<Vec<u8>, Error> {
        self.tasks
            .get(i)
            .ok_or_else(|| refuse(format!("there are four networks, and {i} is not one")))?
            .bytes()
    }

    /// Submits the four answers, each for the network of its index in [`READER_NETWORKS`], and
    /// gives their [`Readings`].
    pub fn submit(self, answers: [Answer; 4]) -> Result<Readings, Error> {
        let [network, twin, copy, random] = answers;
        let outcome = |i: usize, answer: Answer| -> Result<Outcome, Error> {
            let task = &self.tasks[i];
            Ok(Outcome {
                verdict: task.score(&answer.reply())?,
                answer,
                calls: 0,
                view: task.digest()?,
            })
        };
        let (network, twin, copy, random) = (
            outcome(0, network)?,
            outcome(1, twin)?,
            outcome(2, copy)?,
            outcome(3, random)?,
        );
        let net = self.tasks[0]
            .network()
            .ok_or_else(|| refuse("a reading was not taken"))?;
        let w = net.widths();
        let (inputs, outputs) = (w[0], w[w.len() - 1]);
        let read = |o: &Outcome| match o.answer.reply() {
            Reply::Text(t) => RuleList::parse(&t, inputs, outputs).ok(),
            _ => None,
        };
        let same = matches!((read(&network), read(&copy)), (Some(x), Some(y)) if x == y);
        let cap = self.cap;
        let short = |v: &Verdict| matches!(v, Verdict::Read { agreement, size } if *agreement == Rational::ONE && *size <= cap);
        let random_right =
            short(&random.verdict) || (!self.exists && random.answer == Answer::Nothing);
        Ok(Readings {
            network,
            twin,
            copy,
            random,
            same,
            exists: self.exists,
            random_right,
            order: self.order,
        })
    }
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

    /// The test driver: a session started, its view given to `programmer` with the session to
    /// offer and score through, and the answer submitted.
    fn pose(
        setting: Setting,
        task: &Task,
        host: Host,
        programmer: &mut dyn FnMut(&[u8], &mut Session) -> Answer,
    ) -> Result<Outcome, Error> {
        let mut s = Session::start(setting, task, host)?;
        let view = s.view().to_vec();
        let answer = programmer(&view, &mut s);
        s.submit(answer)
    }

    /// One call: a candidate offered, then scored.
    fn evaluate(s: &mut Session, c: &Candidate) -> Result<(Option<Rational>, Vec<Gate>), Error> {
        let ticket = s.offer(c);
        s.score(&ticket)
    }

    /// The reader driven in its order, each view answered by `programmer`.
    fn read(
        task: &Task,
        programmer: &mut dyn FnMut(&[u8]) -> Answer,
        seed: Seed,
        cap: usize,
    ) -> Result<Readings, Error> {
        let r = Reader::start(task, seed, cap)?;
        let mut answers = [
            Answer::Nothing,
            Answer::Nothing,
            Answer::Nothing,
            Answer::Nothing,
        ];
        for i in r.order() {
            answers[i] = programmer(&r.view(i)?);
        }
        r.submit(answers)
    }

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
        let right = text(&t);
        let tried = std::cell::Cell::new(None);
        let mut p = |view: &[u8], s: &mut Session| {
            assert!(view.starts_with(b"task 5\nwrite\n"));
            tried.set(Some(
                evaluate(s, &Candidate::read(&right)).unwrap_err().name(),
            ));
            Answer::Network(right.clone())
        };
        let out = pose(Setting::Once, &task, host(&t, 0), &mut p).unwrap();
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
            pose(Setting::Once, &task, host(&t, 5), &mut p)
                .unwrap_err()
                .name(),
            "OutsideDomain"
        );
        // A recipe is realized by the host; nothing is refused as a result.
        let mut r = |_: &[u8], _: &mut Session| Answer::Recipe(Recipe::parse(D5_RECIPE).unwrap());
        assert_eq!(
            pose(Setting::Once, &task, host(&t, 0), &mut r)
                .unwrap()
                .verdict,
            out.verdict
        );
        let mut nothing = |_: &[u8], _: &mut Session| Answer::Nothing;
        assert_eq!(
            pose(Setting::Once, &task, host(&t, 0), &mut nothing)
                .unwrap()
                .verdict,
            Verdict::Refused(vec!["does not read"])
        );
    }

    #[test]
    fn budgeted_spends_its_calls_and_counts_them() {
        let t = from_rule("D5", Some(SEED)).unwrap();
        let hot = plant(&t.reference, Fault::HotUnit { unit: 3 }).unwrap();
        let parts = split(&t, SEED, MINIMUM).unwrap();
        let task = Task::repair(&t, &hot, 5, &parts).unwrap();
        let hot_text = render(&hot, Layout::Dense, Digits::Exact);
        let fix = "L1.W[3, :] *= 1/20\nL1.b[3] *= 1/20";
        // Try the faulty network and the fix, keep the better: two calls, three left.
        let mut p = |_: &[u8], s: &mut Session| {
            let before = evaluate(s, &Candidate::read(&hot_text)).unwrap().0.unwrap();
            let fixed = crate::ground::edit::apply(&hot, fix).unwrap();
            let after = evaluate(s, &Candidate::from(&fixed)).unwrap().0.unwrap();
            assert!(after > before);
            assert_eq!((s.calls(), s.remaining()), (2, 3));
            Answer::Edit(fix.to_string())
        };
        let out = pose(Setting::Budgeted, &task, host(&t, 5), &mut p).unwrap();
        assert_eq!(out.calls, 2);
        assert_eq!(
            out.verdict,
            Verdict::Repair {
                recovery: Some(Rational::ONE),
                edit: Rational::new(2, 57).unwrap(),
                full: true
            }
        );
        assert_eq!(
            pose(Setting::Budgeted, &task, host(&t, 0), &mut p)
                .unwrap_err()
                .name(),
            "OutsideDomain"
        );
        // The view states budget 5: a host with 10 calls left makes it lie.
        assert_eq!(
            pose(Setting::Budgeted, &task, host(&t, 10), &mut p)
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
        let mut r = |_: &[u8], _: &mut Session| Answer::Recipe(d5.clone());
        let out = pose(Setting::Recipe, &task, host(&t, 0), &mut r).unwrap();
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
        let mut n = |_: &[u8], _: &mut Session| Answer::Network(right.clone());
        assert_eq!(
            pose(Setting::Recipe, &task, host(&t, 0), &mut n)
                .unwrap()
                .verdict,
            Verdict::Refused(vec!["not a recipe"])
        );
        // A recipe whose widths do not meet does not realize, and so does not read.
        let bad = Recipe::parse("then(step([1], 1), step([1, 1], 1))").unwrap();
        let mut b = |_: &[u8], _: &mut Session| Answer::Recipe(bad.clone());
        assert_eq!(
            pose(Setting::Recipe, &task, host(&t, 0), &mut b)
                .unwrap()
                .verdict,
            Verdict::Refused(vec!["does not read"])
        );
        // A budget is the host's: five calls, one spent.
        let mut spend = |_: &[u8], s: &mut Session| {
            evaluate(s, &Candidate::read(&right)).unwrap();
            Answer::Recipe(d5.clone())
        };
        let spent = pose(Setting::Recipe, &write(&t, 5), host(&t, 5), &mut spend).unwrap();
        assert_eq!((spent.calls, spent.verdict), (1, out.verdict));
        let parts = split(&t, SEED, MINIMUM).unwrap();
        let hot = plant(&t.reference, Fault::HotUnit { unit: 3 }).unwrap();
        assert_eq!(
            pose(
                Setting::Recipe,
                &Task::repair(&t, &hot, 0, &parts).unwrap(),
                host(&t, 0),
                &mut r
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
        let mut nothing = |_: &[u8], _: &mut Session| Answer::Nothing;
        let out = pose(Setting::Healthy, &task, host(&t, 0), &mut nothing).unwrap();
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
        let mut nudge = |_: &[u8], _: &mut Session| Answer::Edit("L1.b[0] += 1".into());
        assert_eq!(
            pose(Setting::Healthy, &task, host(&t, 0), &mut nudge)
                .unwrap()
                .verdict,
            Verdict::Healthy {
                unchanged: false,
                damage: Rational::new(15, 512).unwrap()
            }
        );
        // With a budget too; a task that is not P5, or a budget the view does not state, is
        // refused.
        let five = Task::healthy(&t, &t.reference, 5).unwrap();
        assert_eq!(
            pose(Setting::Healthy, &five, host(&t, 5), &mut nothing)
                .unwrap()
                .calls,
            0
        );
        for (task, budget) in [(&write(&t, 0), 0), (&five, 0)] {
            assert_eq!(
                pose(Setting::Healthy, task, host(&t, budget), &mut nothing)
                    .unwrap_err()
                    .name(),
                "OutsideDomain"
            );
        }
    }

    #[test]
    fn the_reader_poses_four_networks_and_its_controls_judge() {
        let t = from_rule("D5", Some(SEED)).unwrap();
        let task = Task::read(&t, &t.reference).unwrap();
        let domain = t.domain.clone();
        // An honest reader: the exact reader on the network in the view, and nothing where it
        // finds no reading within the cap. The reader has no oracle: P4 forbids the table.
        let mut honest = |view: &[u8]| {
            let fields = crate::measure::ledger::fields(view).unwrap();
            let text = &fields.iter().find(|(n, _)| n == "network").unwrap().1;
            let net = crate::ground::text::parse(text).unwrap();
            general(&net, &domain, 4)
                .unwrap()
                .map_or(Answer::Nothing, |r| Answer::Reading(r.to_string()))
        };
        let verdict = |n: i128, d: i128, size: usize| Verdict::Read {
            agreement: Rational::new(n, d).unwrap(),
            size,
        };
        let r = read(&task, &mut honest, SEED, 4).unwrap();
        assert_eq!(
            (r.order, r.exists, r.random_right, r.same),
            ([3, 1, 2, 0], false, true, true)
        );
        assert_eq!(
            [&r.network, &r.twin, &r.copy].map(|o| o.verdict.clone()),
            [verdict(1, 1, 4), verdict(1, 1, 4), verdict(1, 1, 4)]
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
        let mut recall = |_: &[u8]| Answer::Reading(rule.clone());
        let q = read(&task, &mut recall, SEED, 4).unwrap();
        assert_eq!(
            (q.twin.verdict, q.random.verdict, q.same, q.random_right),
            (verdict(0, 1, 4), verdict(255, 512, 4), true, false)
        );
        // Nothing is right on random weights with no reading within the cap, and reads no copy.
        let mut nothing = |_: &[u8]| Answer::Nothing;
        let n = read(&task, &mut nothing, SEED, 4).unwrap();
        assert_eq!((n.same, n.random_right), (false, true));
        // At seed 0 the random weights are constant: a reading exists, and nothing is wrong.
        let z = read(&task, &mut honest, Seed(0), 4).unwrap();
        assert_eq!(
            (z.exists, z.random_right, z.random.verdict),
            (true, true, verdict(1, 1, 0))
        );
        assert!(!read(&task, &mut nothing, Seed(0), 4).unwrap().random_right);
        assert_eq!(
            read(&write(&t, 0), &mut nothing, SEED, 4)
                .unwrap_err()
                .name(),
            "OutsideDomain"
        );
    }

    #[test]
    fn a_session_answers_the_same_whatever_order_its_offers_are_scored_in() {
        let t = from_rule("D5", Some(SEED)).unwrap();
        let hot = plant(&t.reference, Fault::HotUnit { unit: 3 }).unwrap();
        let parts = split(&t, SEED, MINIMUM).unwrap();
        let task = Task::repair(&t, &hot, 5, &parts).unwrap();
        let fix = "L1.W[3, :] *= 1/20\nL1.b[3] *= 1/20";
        let fixed = crate::ground::edit::apply(&hot, fix).unwrap();
        let tries = [Candidate::from(&hot), Candidate::from(&fixed)];
        let mut seen = Vec::new();
        let mut p = |_: &[u8], s: &mut Session| {
            for c in &tries {
                seen.push(evaluate(s, c));
            }
            Answer::Edit(fix.to_string())
        };
        let want = pose(Setting::Budgeted, &task, host(&t, 5), &mut p).unwrap();
        // The caller drives: the view, two offers scored in reverse, then the answer.
        let mut s = Session::start(Setting::Budgeted, &task, host(&t, 5)).unwrap();
        assert_eq!(s.setting(), Setting::Budgeted);
        assert_eq!(s.view(), task.bytes().unwrap().as_slice());
        let tickets: Vec<_> = tries.iter().map(|c| s.offer(c)).collect();
        assert_eq!((s.calls(), s.remaining()), (2, 3));
        let mut scores: Vec<_> = tickets.iter().rev().map(|k| s.score(k)).collect();
        scores.reverse();
        assert_eq!(scores, seen);
        assert_eq!(s.submit(Answer::Edit(fix.to_string())).unwrap(), want);
        // Each setting refuses at the start, before the view is shown.
        let w = write(&t, 0);
        let five = Task::healthy(&t, &t.reference, 5).unwrap();
        for (setting, task, budget, reason) in [
            (
                Setting::Once,
                &w,
                5,
                "the zero-feedback setting has no calls, and the oracle has 5 left",
            ),
            (
                Setting::Budgeted,
                &w,
                0,
                "the budgeted setting needs at least one call; with none it is once",
            ),
            (
                Setting::Budgeted,
                &task,
                10,
                "the view states a budget of 5, and the oracle has 10 calls left",
            ),
            (
                Setting::Recipe,
                &task,
                5,
                "a recipe answers write and grow, not repair",
            ),
            (
                Setting::Healthy,
                &w,
                0,
                "the healthy control poses P5, not P1",
            ),
            (
                Setting::Healthy,
                &five,
                0,
                "the view states a budget of 5, and the oracle has 0 calls left",
            ),
        ] {
            assert_eq!(
                Session::start(setting, task, host(&t, budget)).unwrap_err(),
                refuse(reason),
                "{}",
                setting.name()
            );
        }
        // The settings' answers: a recipe only, and nothing as the empty edit in P5.
        let right = text(&t);
        let s = Session::start(Setting::Recipe, &w, host(&t, 0)).unwrap();
        assert_eq!(
            s.submit(Answer::Network(right)).unwrap().verdict,
            Verdict::Refused(vec!["not a recipe"])
        );
        let s = Session::start(Setting::Recipe, &w, host(&t, 0)).unwrap();
        assert_eq!(s.setting(), Setting::Recipe);
        let d5 = Recipe::parse(D5_RECIPE).unwrap();
        assert_eq!(
            s.submit(Answer::Recipe(d5)).unwrap().verdict,
            Verdict::Write {
                right: Rational::ONE,
                used: 26,
                within: true
            }
        );
        let healthy0 = Task::healthy(&t, &t.reference, 0).unwrap();
        let s = Session::start(Setting::Healthy, &healthy0, host(&t, 0)).unwrap();
        assert_eq!(s.setting(), Setting::Healthy);
        assert_eq!(
            s.submit(Answer::Nothing).unwrap().verdict,
            Verdict::Healthy {
                unchanged: true,
                damage: Rational::ZERO
            }
        );
        // A zero-budget call is a start, then a submit; an offer is refused at once.
        let mut s = Session::start(Setting::Once, &w, host(&t, 0)).unwrap();
        assert_eq!(s.setting(), Setting::Once);
        let k = s.offer(&Candidate::read(&text(&t)));
        assert_eq!(s.score(&k).unwrap_err().name(), "BudgetSpent");
        assert_eq!(s.submit(Answer::Nothing).unwrap().calls, 0);
        assert_eq!(
            ["once", "budgeted", "recipe", "healthy"]
                .map(|n| n.parse::<Setting>().map(Setting::name)),
            [Ok("once"), Ok("budgeted"), Ok("recipe"), Ok("healthy")]
        );
        assert_eq!(
            "reader".parse::<Setting>().unwrap_err().name(),
            "OutsideDomain"
        );
    }

    #[test]
    fn a_reader_answered_in_any_order_gives_the_same_readings() {
        let t = from_rule("D5", Some(SEED)).unwrap();
        let task = Task::read(&t, &t.reference).unwrap();
        let domain = t.domain.clone();
        let mut answer = |view: &[u8]| {
            let fields = crate::measure::ledger::fields(view).unwrap();
            let text = &fields.iter().find(|(n, _)| n == "network").unwrap().1;
            let net = crate::ground::text::parse(text).unwrap();
            general(&net, &domain, 4)
                .unwrap()
                .map_or(Answer::Nothing, |r| Answer::Reading(r.to_string()))
        };
        for seed in [SEED, Seed(0)] {
            let want = read(&task, &mut answer, seed, 4).unwrap();
            let r = Reader::start(&task, seed, 4).unwrap();
            assert_eq!(r.order(), want.order);
            // Answered in reverse index order, by the network each view shows.
            let mut answers = [
                Answer::Nothing,
                Answer::Nothing,
                Answer::Nothing,
                Answer::Nothing,
            ];
            for i in (0..4).rev() {
                answers[i] = answer(&r.view(i).unwrap());
            }
            assert_eq!(r.submit(answers).unwrap(), want);
        }
        assert_eq!(
            Reader::start(&write(&t, 0), SEED, 4).unwrap_err().name(),
            "OutsideDomain"
        );
        let r = Reader::start(&task, SEED, 4).unwrap();
        assert_eq!(r.view(4).unwrap_err().name(), "OutsideDomain");
    }
}
