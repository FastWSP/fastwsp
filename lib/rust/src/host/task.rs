//! `task`: problems P1-P6 as typed values.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - TASK-PROBLEMS problems P1-P6 as typed values: [`Task`], [`Kind`], [`Reply`], [`Verdict`], implemented
//!
//! A task holds a table and what the problem gives (NB §5). [`Task::view`] is all the
//! programmer is shown, and [`Task::score`] judges an answer on the host, exactly. Each of the
//! six kinds has its own view, its own score and the sets of means it allows and forbids.

use crate::ground::edit::apply;
use crate::ground::net::{Act, Network};
use crate::ground::num::Rational;
use crate::ground::text::{parse, render, Digits, Layout};
use crate::know::read::{grade, RuleList};
use crate::law::count::{edit_share, edit_size, params};
use crate::law::table::{agreement, same_function, Point};
use crate::make::data::{Points, Split, Table};
use crate::measure::ledger::{field, hex, sha256};
use crate::Error;

const OP: &str = "a task";

fn refuse(reason: impl Into<String>) -> Error {
    Error::OutsideDomain {
        operation: OP,
        reason: reason.into(),
    }
}

/// The six problems of NB §5.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// P1: write a network for a rule.
    Write,
    /// P2: repair a faulty network.
    Repair,
    /// P3: grow a network without changing its function.
    Grow,
    /// P4: read a network as a rule.
    Read,
    /// P5: leave a healthy network as it is, the negative control.
    Healthy,
    /// P6: choose one of several candidates.
    Choose,
}

impl Kind {
    /// The kind's name, as the view writes it.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Write => "write",
            Self::Repair => "repair",
            Self::Grow => "grow",
            Self::Read => "read",
            Self::Healthy => "healthy",
            Self::Choose => "choose",
        }
    }

    /// The problem's number in NB §5: `P1` to `P6`.
    pub const fn problem(self) -> &'static str {
        match self {
            Self::Write => "P1",
            Self::Repair => "P2",
            Self::Grow => "P3",
            Self::Read => "P4",
            Self::Healthy => "P5",
            Self::Choose => "P6",
        }
    }

    /// What the programmer finds (NB §5), as the form its answer takes: `network` for write and
    /// grow, `edit` for repair and healthy, `reading` for read and `choice` for choose.
    pub const fn find(self) -> &'static str {
        match self {
            Self::Write | Self::Grow => "network",
            Self::Repair | Self::Healthy => "edit",
            Self::Read => "reading",
            Self::Choose => "choice",
        }
    }

    /// The means the programmer may use.
    pub const fn allowed(self) -> &'static str {
        match self {
            Self::Read => "reasoning, code",
            _ => "reasoning, code, oracle",
        }
    }

    /// The means the programmer may not use. The host shows them; it cannot check them.
    pub const fn forbidden(self) -> &'static str {
        match self {
            Self::Read => "the table, the task's name",
            _ => "gradient steps, fitting to data, search over weights",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Given {
    Write {
        inputs: Vec<String>,
        outputs: Vec<String>,
        arch: Network<Rational>,
        limit: u64,
        budget: u32,
    },
    Repair {
        faulty: Network<Rational>,
        split: Split,
        budget: u32,
    },
    Grow {
        net: Network<Rational>,
        arch: Network<Rational>,
        budget: u32,
    },
    Read {
        net: Network<Rational>,
    },
    Healthy {
        net: Network<Rational>,
        budget: u32,
    },
    Choose {
        candidates: Vec<Network<Rational>>,
        budget: u32,
    },
}

/// A problem posed on a table: what it gives the programmer, and how an answer is scored.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::host::task::{Reply, Task, Verdict};
/// use fastwsp::make::data::from_rule;
///
/// let d7 = from_rule("D7", None)?;
/// // P4: read the reference network as a rule. The view holds its weights only.
/// let task = Task::read(&d7, &d7.reference)?;
/// assert_eq!(task.view()?[0], ("task".to_string(), "read".to_string()));
/// let reading = Reply::Text("if x0 - x1 >= 1: 2\nelif x0 - x1 < 0: 1\nelse: 0".into());
/// assert_eq!(task.score(&reading)?, Verdict::Read { agreement: Rational::ONE, size: 2 });
/// // An answer that cannot be scored is a result, not an error.
/// assert_eq!(task.score(&Reply::Text("x0 or x1".into()))?, Verdict::Refused(vec!["does not read"]));
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Task {
    table: Table,
    given: Given,
}

/// An answer as the host receives it.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Reply {
    /// A text: a network, an edit program or a reading.
    Text(String),
    /// An index: the candidate kept.
    Index(usize),
    /// Nothing the host can take as an answer.
    Nothing,
}

/// The score of an answer, exact, or the reasons it was refused. A refusal is a result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// P1, a written network.
    Write {
        /// The share of the table it decides right.
        right: Rational,
        /// The weights it uses: its nonzero parameters.
        used: usize,
        /// Whether `used` is within the limit, which is inclusive.
        within: bool,
    },
    /// P2, an edit program applied to the faulty network.
    Repair {
        /// `(s(after) − s(start)) / (s(reference) − s(start))` on the report part; `None` where
        /// the start already has the reference's score there.
        recovery: Option<Rational>,
        /// The edit's size over the parameter count.
        edit: Rational,
        /// Whether the recovery is 1.
        full: bool,
    },
    /// P3, a grown network.
    Grow {
        /// Whether its outputs equal the given network's at every point of the table.
        unchanged: bool,
        /// The share of the table it decides right.
        right: Rational,
    },
    /// P4, a reading.
    Read {
        /// Its agreement with the network, not the table, at every point.
        agreement: Rational,
        /// Its size: the number of comparisons.
        size: usize,
    },
    /// P5, an edit program, possibly empty.
    Healthy {
        /// Whether every weight is as it was.
        unchanged: bool,
        /// The share right before minus the share right after.
        damage: Rational,
    },
    /// P6, an index.
    Choose {
        /// Whether one of the candidates is right on the whole table.
        any_right: bool,
        /// Whether the kept one is.
        kept_right: bool,
        /// A random pick's chance of a right one: rights / k.
        chance: Rational,
    },
    /// The answer was refused, with its reasons.
    Refused(Vec<&'static str>),
}

const ARCH: &str = "arch";
const UNREAD: &str = "does not read";
const NO_SUCH: &str = "no such candidate";

fn points(p: &Points) -> Result<&[Point], Error> {
    match p {
        Points::Classes(p) => Ok(p),
        Points::Values(_) => Err(refuse("the table is a curve; a task decides classes")),
    }
}

fn arch_line(net: &Network<Rational>) -> String {
    let text = render(net, Layout::Dense, Digits::Exact);
    text.lines().next().unwrap_or_default().to_string()
}

fn text(net: &Network<Rational>) -> String {
    render(net, Layout::Dense, Digits::Exact)
}

/// An arch line read as the zero network of that architecture.
fn arch_of(line: &str) -> Result<Network<Rational>, Error> {
    let net = parse(line)?;
    if line.trim().lines().count() != 1 {
        return Err(refuse(
            "an arch is one line: `arch` with its widths and activations",
        ));
    }
    Ok(net)
}

fn one_more(small: &Network<Rational>, large: &Network<Rational>) -> bool {
    let (ws, wl, a_s, a_l) = (small.widths(), large.widths(), small.acts(), large.acts());
    if ws.len() == wl.len() {
        // One unit more in one hidden layer.
        let wider: Vec<usize> = (1..ws.len() - 1).filter(|&i| ws[i] != wl[i]).collect();
        return a_s == a_l
            && ws[0] == wl[0]
            && ws[ws.len() - 1] == wl[wl.len() - 1]
            && wider.len() == 1
            && wl[wider[0]] == ws[wider[0]] + 1;
    }
    // One layer more, before the output layer.
    wl.len() == ws.len() + 1
        && (0..a_l.len() - 1).any(|i| {
            let mut w = wl.clone();
            w.remove(i + 1);
            let mut a: Vec<Act> = a_l.clone();
            a.remove(i);
            w == ws && a == a_s
        })
}

impl Task {
    fn new(table: &Table, given: Given) -> Result<Self, Error> {
        points(&table.points)?;
        Ok(Self {
            table: table.clone(),
            given,
        })
    }

    fn fits(&self, net: &Network<Rational>) -> Result<(), Error> {
        let w = net.widths();
        let (d, a) = (self.table.features.len(), self.table.classes.len());
        if w[0] != d || w[w.len() - 1] != a {
            return Err(refuse(format!(
                "the network reads {} inputs and writes {} outputs; the table has {d} and {a}",
                w[0],
                w[w.len() - 1]
            )));
        }
        Ok(())
    }

    fn right(&self, net: &Network<Rational>) -> Result<Rational, Error> {
        agreement(
            net,
            points(&self.table.points)?,
            crate::ground::net::Mode::Exact,
        )
    }

    /// P1: write a network at `arch` (an arch line) for the table's rule, using at most `limit`
    /// weights. `names` are the inputs' and the outputs' names. The view shows each with the
    /// position the rule calls it by: `x0 = fuel 0..7` for an input, `0 = wait` for a class.
    /// Refused: a table with no rule list, names that do not match the table or hold a comma
    /// or a line break, an arch that does not fit the table, and a limit under 1.
    pub fn write(
        table: &Table,
        names: (&[String], &[String]),
        arch: &str,
        limit: u64,
        budget: u32,
    ) -> Result<Self, Error> {
        if table.default.is_none() {
            return Err(refuse("the table has no rule list to write"));
        }
        let (inputs, outputs) = names;
        if inputs.len() != table.features.len() || outputs.len() != table.classes.len() {
            return Err(refuse(format!(
                "{} input names and {} output names; the table has {} and {}",
                inputs.len(),
                outputs.len(),
                table.features.len(),
                table.classes.len()
            )));
        }
        if let Some(n) = inputs
            .iter()
            .chain(outputs)
            .find(|n| n.is_empty() || n.contains(',') || n.contains('\n') || n.contains('\r'))
        {
            return Err(refuse(format!(
                "the name {n:?} is empty or holds a comma or a line break"
            )));
        }
        if limit < 1 {
            return Err(refuse("the limit must be at least 1"));
        }
        let arch = arch_of(arch)?;
        let task = Self::new(
            table,
            Given::Write {
                inputs: inputs.to_vec(),
                outputs: outputs.to_vec(),
                arch,
                limit,
                budget,
            },
        )?;
        if let Given::Write { arch, .. } = &task.given {
            task.fits(arch)?;
        }
        Ok(task)
    }

    /// P2: repair `faulty`, scored on the report part of `split`. As NB §5 poses P2, the view
    /// gives the faulty network, that one fault exists and the healthy network's aim score, and
    /// never the rule, the inputs' and outputs' names, or the fault's kind or place: what the
    /// network should do is learned only through the oracle. Refused: a network right on
    /// the whole table, which is P5's.
    pub fn repair(
        table: &Table,
        faulty: &Network<Rational>,
        budget: u32,
        split: &Split,
    ) -> Result<Self, Error> {
        let task = Self::new(
            table,
            Given::Repair {
                faulty: faulty.clone(),
                split: split.clone(),
                budget,
            },
        )?;
        task.fits(faulty)?;
        points(&split.report)?;
        points(&split.aim)?;
        if task.right(faulty)? == Rational::ONE {
            return Err(refuse(
                "the network is right on the whole table: that is a healthy task",
            ));
        }
        Ok(task)
    }

    /// P3: grow `net` to `arch` (an arch line), larger by exactly one unit in one hidden layer
    /// or by exactly one layer, without changing its function.
    pub fn grow(
        table: &Table,
        net: &Network<Rational>,
        arch: &str,
        budget: u32,
    ) -> Result<Self, Error> {
        let target = arch_of(arch)?;
        if !one_more(net, &target) {
            return Err(refuse(format!(
                "{} is not larger than {} by exactly one unit or one layer",
                arch_line(&target),
                arch_line(net)
            )));
        }
        let task = Self::new(
            table,
            Given::Grow {
                net: net.clone(),
                arch: target,
                budget,
            },
        )?;
        task.fits(net)?;
        Ok(task)
    }

    /// P4: read `net` as a rule. The view holds its weights only.
    pub fn read(table: &Table, net: &Network<Rational>) -> Result<Self, Error> {
        let task = Self::new(table, Given::Read { net: net.clone() })?;
        task.fits(net)?;
        Ok(task)
    }

    /// P5: the negative control: a network right on the whole table, where leaving it as it is
    /// is allowed. Refused: a network not right everywhere, which is P2's.
    pub fn healthy(table: &Table, net: &Network<Rational>, budget: u32) -> Result<Self, Error> {
        let task = Self::new(
            table,
            Given::Healthy {
                net: net.clone(),
                budget,
            },
        )?;
        task.fits(net)?;
        if task.right(net)? != Rational::ONE {
            return Err(refuse(
                "the network is not right on the whole table: that is a repair task",
            ));
        }
        Ok(task)
    }

    /// P6: keep one of `candidates`, answered by its index from 0. Refused: no candidates.
    pub fn choose(
        table: &Table,
        candidates: &[Network<Rational>],
        budget: u32,
    ) -> Result<Self, Error> {
        if candidates.is_empty() {
            return Err(refuse("there are no candidates to choose among"));
        }
        let task = Self::new(
            table,
            Given::Choose {
                candidates: candidates.to_vec(),
                budget,
            },
        )?;
        for c in candidates {
            task.fits(c)?;
        }
        Ok(task)
    }

    /// The kind of problem.
    pub const fn kind(&self) -> Kind {
        match self.given {
            Given::Write { .. } => Kind::Write,
            Given::Repair { .. } => Kind::Repair,
            Given::Grow { .. } => Kind::Grow,
            Given::Read { .. } => Kind::Read,
            Given::Healthy { .. } => Kind::Healthy,
            Given::Choose { .. } => Kind::Choose,
        }
    }

    /// The table the task is posed on. The host holds it; the view never shows its points.
    pub const fn table(&self) -> &Table {
        &self.table
    }

    /// The budget the view shows; `None` for a read task, which has none.
    pub const fn budget(&self) -> Option<u32> {
        match &self.given {
            Given::Write { budget, .. }
            | Given::Repair { budget, .. }
            | Given::Grow { budget, .. }
            | Given::Healthy { budget, .. }
            | Given::Choose { budget, .. } => Some(*budget),
            Given::Read { .. } => None,
        }
    }

    /// The one network given, where there is one: the faulty, the grown-from, the read or the
    /// healthy network.
    pub(crate) const fn network(&self) -> Option<&Network<Rational>> {
        match &self.given {
            Given::Repair { faulty: n, .. }
            | Given::Grow { net: n, .. }
            | Given::Read { net: n }
            | Given::Healthy { net: n, .. } => Some(n),
            _ => None,
        }
    }

    /// The split a repair task is scored on.
    pub(crate) const fn arch(&self) -> Option<&Network<Rational>> {
        match &self.given {
            Given::Write { arch, .. } | Given::Grow { arch, .. } => Some(arch),
            _ => None,
        }
    }

    /// P6's odds, which no answer changes: whether a right candidate is among them, and the
    /// random pick's chance, the right candidates over `k`. `None` for another kind.
    pub(crate) fn odds(&self) -> Result<Option<(bool, Rational)>, Error> {
        let Given::Choose { candidates, .. } = &self.given else {
            return Ok(None);
        };
        let mut count = 0;
        for c in candidates {
            if self.right(c)? == Rational::ONE {
                count += 1;
            }
        }
        Ok(Some((
            count > 0,
            Rational::new(count, candidates.len() as i128)?,
        )))
    }

    pub(crate) const fn split(&self) -> Option<&Split> {
        match &self.given {
            Given::Repair { split, .. } => Some(split),
            _ => None,
        }
    }

    /// The programmer's whole view, `(name, value)` in the kind's order: `task` first, then
    /// what the kind gives, then `find`, `allowed` and `forbidden`. It never holds the table's points, the report part, a
    /// fault's kind or place, or a reference network that is not itself the given.
    pub fn view(&self) -> Result<Vec<(String, String)>, Error> {
        let kind = self.kind();
        let mut out: Vec<(String, String)> = vec![("task".into(), kind.name().into())];
        let mut put = |name: &str, value: String| out.push((name.to_string(), value));
        match &self.given {
            Given::Write {
                inputs,
                outputs,
                arch,
                limit,
                budget,
            } => {
                // The rule names inputs x0, x1, … and classes 0, 1, …; these two lines say which
                // name each of them is.
                let mut ranges = Vec::new();
                for (i, (name, values)) in inputs.iter().zip(&self.table.domain).enumerate() {
                    let lo = values.iter().min().copied().unwrap_or(Rational::ZERO);
                    let hi = values.iter().max().copied().unwrap_or(Rational::ZERO);
                    ranges.push(format!("x{i} = {name} {lo}..{hi}"));
                }
                put("inputs", ranges.join(", "));
                let classes: Vec<String> = (outputs.iter().enumerate())
                    .map(|(i, name)| format!("{i} = {name}"))
                    .collect();
                put("outputs", classes.join(", "));
                let rule = RuleList::from_rules(
                    &self.table.rules,
                    self.table.default.unwrap_or(0),
                    inputs.len(),
                    outputs.len(),
                )?;
                put("rule", rule.to_string());
                put("arch", arch_line(arch));
                put("limit", limit.to_string());
                put("budget", budget.to_string());
            }
            Given::Repair {
                faulty,
                split,
                budget,
            } => {
                put("network", text(faulty));
                put("faults", "1".into());
                let aim = agreement(
                    &self.table.reference,
                    points(&split.aim)?,
                    crate::ground::net::Mode::Exact,
                )?;
                put("healthy-aim-score", aim.to_string());
                put("budget", budget.to_string());
            }
            Given::Grow { net, arch, budget } => {
                put("network", text(net));
                put("arch", arch_line(arch));
                put("budget", budget.to_string());
            }
            Given::Read { net } => put("network", text(net)),
            Given::Healthy { net, budget } => {
                put("network", text(net));
                put("unchanged-allowed", "yes".into());
                put("budget", budget.to_string());
            }
            Given::Choose { candidates, budget } => {
                for (i, c) in candidates.iter().enumerate() {
                    put(&format!("candidate-{i}"), text(c));
                }
                put("budget", budget.to_string());
            }
        }
        put("find", kind.find().into());
        put("allowed", kind.allowed().into());
        put("forbidden", kind.forbidden().into());
        Ok(out)
    }

    /// The view's bytes, each field written as the ledger writes one:
    /// `<name> SP <byte length> LF <value> LF`.
    pub fn bytes(&self) -> Result<Vec<u8>, Error> {
        Ok(self.view()?.iter().flat_map(|(n, v)| field(n, v)).collect())
    }

    /// The SHA-256 of the view's bytes, in hex: a replay shows the same view was given.
    pub fn digest(&self) -> Result<String, Error> {
        Ok(hex(&sha256(&self.bytes()?)))
    }

    /// The score of `answer`, on the host and exact. An answer that cannot be scored is
    /// [`Verdict::Refused`] with its reasons, never an error: `"arch"`, `"does not read"` or
    /// `"no such candidate"`. An error is the host's own failure, such as an overflow.
    pub fn score(&self, answer: &Reply) -> Result<Verdict, Error> {
        let refused = |r: &'static str| Ok(Verdict::Refused(vec![r]));
        // A network at the given architecture, or the reason it is not one.
        let network = |at: &Network<Rational>| -> Result<Network<Rational>, &'static str> {
            let Reply::Text(t) = answer else {
                return Err(UNREAD);
            };
            let net = parse(t).map_err(|_| UNREAD)?;
            if net.same_shape(at) {
                Ok(net)
            } else {
                Err(ARCH)
            }
        };
        // An edit program applied, or "does not read" for any error it reports.
        let program = |on: &Network<Rational>| match answer {
            Reply::Text(t) => apply(on, t.as_str()).map_err(|_| UNREAD),
            _ => Err(UNREAD),
        };
        match &self.given {
            Given::Write { arch, limit, .. } => match network(arch) {
                Err(r) => refused(r),
                Ok(net) => {
                    let used = net.entries().filter(|(_, v)| **v != Rational::ZERO).count();
                    Ok(Verdict::Write {
                        right: self.right(&net)?,
                        used,
                        within: u64::try_from(used).is_ok_and(|u| u <= *limit),
                    })
                }
            },
            Given::Repair { faulty, split, .. } => match program(faulty) {
                Err(r) => refused(r),
                Ok(after) => {
                    let report = points(&split.report)?;
                    let exact = crate::ground::net::Mode::Exact;
                    let start = agreement(faulty, report, exact)?;
                    let ceiling = agreement(&self.table.reference, report, exact)?;
                    let room = ceiling.checked_sub(&start)?;
                    let recovery = if room == Rational::ZERO {
                        None
                    } else {
                        Some(
                            agreement(&after, report, exact)?
                                .checked_sub(&start)?
                                .checked_div(&room)?,
                        )
                    };
                    let widths: Vec<u64> = faulty.widths().iter().map(|&w| w as u64).collect();
                    let edit = edit_share(edit_size(faulty, &after)? as u128, params(&widths)?)?;
                    Ok(Verdict::Repair {
                        full: recovery == Some(Rational::ONE),
                        recovery,
                        edit,
                    })
                }
            },
            Given::Grow { net, arch, .. } => match network(arch) {
                Err(r) => refused(r),
                Ok(grown) => Ok(Verdict::Grow {
                    unchanged: same_function(net, &grown, &self.table.domain)?,
                    right: self.right(&grown)?,
                }),
            },
            Given::Read { net } => {
                let w = net.widths();
                let reading = match answer {
                    Reply::Text(t) => RuleList::parse(t, w[0], w[w.len() - 1]).ok(),
                    _ => None,
                };
                match reading {
                    None => refused(UNREAD),
                    Some(r) => {
                        let (agreement, size) = grade(&r, net, &self.table.domain)?;
                        Ok(Verdict::Read { agreement, size })
                    }
                }
            }
            Given::Healthy { net, .. } => match program(net) {
                Err(r) => refused(r),
                Ok(after) => Ok(Verdict::Healthy {
                    unchanged: after == *net,
                    damage: self.right(net)?.checked_sub(&self.right(&after)?)?,
                }),
            },
            Given::Choose { candidates, .. } => match answer {
                Reply::Index(i) if *i < candidates.len() => {
                    let mut rights = Vec::with_capacity(candidates.len());
                    for c in candidates {
                        rights.push(self.right(c)? == Rational::ONE);
                    }
                    let count = rights.iter().filter(|r| **r).count();
                    Ok(Verdict::Choose {
                        any_right: count > 0,
                        kept_right: rights[*i],
                        chance: Rational::new(count as i128, candidates.len() as i128)?,
                    })
                }
                // An index past the candidates names none; any other answer is not an index.
                Reply::Index(_) => refused(NO_SUCH),
                _ => refused(UNREAD),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ground::seed::Seed;
    use crate::make::data::{from_rule, split, MINIMUM};
    use crate::make::fault::{plant, Fault};
    use crate::make::grow::add_silent_unit;

    const SEED: Seed = Seed(20_261_204);
    const ARCH: &str = "arch 3-6-3-3 relu relu linear";

    fn q(n: i128, d: i128) -> Rational {
        Rational::new(n, d).unwrap()
    }

    struct D5 {
        t: Table,
        parts: Split,
        hot: Network<Rational>,
        bias: Network<Rational>,
        grown: Network<Rational>,
    }

    fn d5() -> D5 {
        let t = from_rule("D5", Some(SEED)).unwrap();
        let parts = split(&t, SEED, MINIMUM).unwrap();
        let hot = plant(&t.reference, Fault::HotUnit { unit: 3 }).unwrap();
        let bias = plant(&t.reference, Fault::OutputBias { row: 0 }).unwrap();
        let grown =
            add_silent_unit(&t.reference, "L1", &[q(1, 1), q(-2, 1), q(3, 1)], &q(-3, 1)).unwrap();
        D5 {
            t,
            parts,
            hot,
            bias,
            grown,
        }
    }

    fn names() -> (Vec<String>, Vec<String>) {
        let s = |v: &[&str]| v.iter().map(|n| (*n).to_string()).collect::<Vec<_>>();
        (
            s(&["fuel", "load", "dist"]),
            s(&["wait", "refuel", "deliver"]),
        )
    }

    fn six(d: &D5) -> [Task; 6] {
        let (i, o) = names();
        let t = &d.t;
        [
            Task::write(t, (&i, &o), ARCH, 57, 10).unwrap(),
            Task::repair(t, &d.hot, 10, &d.parts).unwrap(),
            Task::grow(t, &t.reference, "arch 3-7-3-3 relu relu linear", 10).unwrap(),
            Task::read(t, &t.reference).unwrap(),
            Task::healthy(t, &t.reference, 10).unwrap(),
            Task::choose(t, &[d.hot.clone(), t.reference.clone(), d.bias.clone()], 0).unwrap(),
        ]
    }

    fn text(s: &str) -> Reply {
        Reply::Text(s.to_string())
    }

    #[test]
    fn the_six_views_have_their_digests() {
        let d = d5();
        let tasks = six(&d);
        for t in &tasks {
            let back = crate::measure::ledger::fields(&t.bytes().unwrap()).unwrap();
            assert_eq!(back, t.view().unwrap());
        }
        let digests: Vec<String> = tasks.iter().map(|t| t.digest().unwrap()).collect();
        assert_eq!(
            digests,
            [
                "59dbc33865b9a90b077e5e3305c05e2301c7eafb3c90cbfa72dfdc9e4764ac21",
                "50d8b3829a4d19b9e266f6831ecff8ee096edebdbbbeed2fd93fd6fc99d5ea13",
                "6fafd38ba97a0b13377e11a330bdb8877aa6efcd7718213bd3c78bf7125a4c0e",
                "c629e931c9de3403f751cc54632df803e671c00b45bbf4dc2b857b358203156c",
                "66c6f11cde38f9c873a00e36b3c0b73286511f3cbf1e7ea1c6ddc5a3ba729817",
                "c356fef6692863ffcf477b23bf4ff19cbd3ed0d06e6065ce0f9d0f5eefa09f24",
            ]
        );
    }

    #[test]
    fn a_write_view_names_each_input_and_class_its_rule_uses() {
        // Named x1 and x2, D6's inputs are x0 and x1 in its rule: the view says which is which.
        let t = from_rule("D6", Some(Seed(1))).unwrap();
        let s = |v: &[&str]| v.iter().map(|n| (*n).to_string()).collect::<Vec<_>>();
        let (inputs, outputs) = (s(&["x1", "x2"]), s(&["no", "yes"]));
        let arch = "arch 2-6-1-2 relu relu linear";
        let task = Task::write(&t, (inputs.as_slice(), outputs.as_slice()), arch, 29, 3).unwrap();
        let view = task.view().unwrap();
        let get = |n: &str| view.iter().find(|(k, _)| k == n).unwrap().1.clone();
        assert_eq!(get("inputs"), "x0 = x1 0..15, x1 = x2 0..15");
        assert_eq!(get("outputs"), "0 = no, 1 = yes");
        let rule = get("rule");
        assert_eq!(
            rule,
            "if x0 >= 4 and x1 >= 3 and x0 + 2*x1 < 32: 1\nelse: 0"
        );
        let words = rule.split(|c: char| !c.is_ascii_alphanumeric());
        for word in words.filter(|w| w.starts_with('x')) {
            assert!(get("inputs").contains(&format!("{word} = ")), "{word}");
        }
    }

    #[test]
    fn each_kind_names_its_problem_and_its_means_and_each_task_shows_its_budget() {
        let d = d5();
        let tasks = six(&d);
        let problems: Vec<&str> = tasks.iter().map(|t| t.kind().problem()).collect();
        assert_eq!(problems, ["P1", "P2", "P3", "P4", "P5", "P6"]);
        let budgets: Vec<Option<u32>> = tasks.iter().map(Task::budget).collect();
        assert_eq!(
            budgets,
            [Some(10), Some(10), Some(10), None, Some(10), Some(0)]
        );
        for t in &tasks {
            let k = t.kind();
            let means = if k == Kind::Read {
                ("reasoning, code", "the table, the task's name")
            } else {
                (
                    "reasoning, code, oracle",
                    "gradient steps, fitting to data, search over weights",
                )
            };
            assert_eq!((k.allowed(), k.forbidden()), means, "{}", k.name());
            let view = t.view().unwrap();
            let get = |name: &str| {
                view.iter()
                    .find(|(n, _)| n == name)
                    .map(|(_, v)| v.as_str())
            };
            assert_eq!(
                (get("allowed"), get("forbidden")),
                (Some(means.0), Some(means.1)),
                "{}",
                k.name()
            );
        }
    }

    #[test]
    fn a_view_says_what_to_find_and_holds_the_reference_only_where_given() {
        let d = d5();
        let found: Vec<(String, String)> = six(&d)
            .iter()
            .map(|t| {
                let view = t.view().unwrap();
                let at = view.iter().position(|(n, _)| n == "find").unwrap();
                assert_eq!(view[at + 1].0, "allowed");
                (t.kind().name().to_string(), view[at].1.clone())
            })
            .collect();
        let pairs = [
            ("write", "network"),
            ("repair", "edit"),
            ("grow", "network"),
            ("read", "reading"),
            ("healthy", "edit"),
            ("choose", "choice"),
        ];
        let want: Vec<(String, String)> = (pairs.iter())
            .map(|(k, f)| ((*k).to_string(), (*f).to_string()))
            .collect();
        assert_eq!(found, want);
        let reference = text_of(&d.t.reference);
        for t in &six(&d) {
            let bytes = String::from_utf8(t.bytes().unwrap()).unwrap();
            assert_eq!(
                bytes.contains(&reference),
                matches!(
                    t.kind(),
                    Kind::Grow | Kind::Read | Kind::Healthy | Kind::Choose
                )
            );
            for word in ["hot", "output_bias", "swapped", "mirrored", "report"] {
                assert!(!bytes.contains(word), "{word}");
            }
        }
    }

    fn text_of(net: &Network<Rational>) -> String {
        render(net, Layout::Dense, Digits::Exact)
    }

    #[test]
    fn each_kind_scores_its_answers() {
        let d = d5();
        let [write, repair, grow, read, healthy, choose] = six(&d);
        let refused = |r: &'static str| Verdict::Refused(vec![r]);
        // P1
        let w = |a: &str| write.score(&text(a)).unwrap();
        assert_eq!(
            w(&text_of(&d.t.reference)),
            Verdict::Write {
                right: Rational::ONE,
                used: 26,
                within: true
            }
        );
        assert_eq!(
            w(ARCH),
            Verdict::Write {
                right: q(3, 32),
                used: 0,
                within: true
            }
        );
        let (i, o) = names();
        let at = |limit| Task::write(&d.t, (&i, &o), ARCH, limit, 10).unwrap();
        let within = |limit| match at(limit).score(&text(&text_of(&d.t.reference))).unwrap() {
            Verdict::Write { within, .. } => within,
            other => panic!("{other:?}"),
        };
        assert_eq!((within(26), within(25)), (true, false));
        assert_eq!(w("arch 3-7-3-3 relu relu linear"), refused("arch"));
        assert_eq!(w("not a network"), refused("does not read"));
        assert_eq!(
            write.score(&Reply::Index(0)).unwrap(),
            refused("does not read")
        );
        // P2
        let r = |a: &str| repair.score(&text(a)).unwrap();
        assert_eq!(
            r("L1.W[3, :] *= 1/20\nL1.b[3] *= 1/20"),
            Verdict::Repair {
                recovery: Some(Rational::ONE),
                edit: q(2, 57),
                full: true
            }
        );
        assert_eq!(
            r("L1.W[3, :] *= 1/20"),
            Verdict::Repair {
                recovery: Some(q(40, 69)),
                edit: q(1, 57),
                full: false
            }
        );
        assert_eq!(
            r(""),
            Verdict::Repair {
                recovery: Some(Rational::ZERO),
                edit: Rational::ZERO,
                full: false
            }
        );
        assert_eq!(r("L9.W[0, 0] = 1"), refused("does not read"));
        assert_eq!(r("L1.W[0, 0] ="), refused("does not read"));
        // P3
        let g = |net: &Network<Rational>| grow.score(&text(&text_of(net))).unwrap();
        assert_eq!(
            g(&d.grown),
            Verdict::Grow {
                unchanged: true,
                right: Rational::ONE
            }
        );
        let heard = crate::ground::edit::apply(&d.grown, "L2.W[0, 6] = 1").unwrap();
        assert_eq!(
            g(&heard),
            Verdict::Grow {
                unchanged: false,
                right: q(189, 256)
            }
        );
        let doubled =
            crate::ground::edit::apply(&d.grown, "L3.W[:, :] *= 2\nL3.b[:] *= 2").unwrap();
        assert_eq!(
            g(&doubled),
            Verdict::Grow {
                unchanged: false,
                right: Rational::ONE
            }
        );
        assert_eq!(g(&d.t.reference), refused("arch"));
        // P4
        let rule = "if x0 < 2: 1\nelif x1 >= 1 and x0 - x2 >= 1: 2\nelif x1 >= 1: 1\nelse: 0";
        assert_eq!(
            read.score(&text(rule)).unwrap(),
            Verdict::Read {
                agreement: Rational::ONE,
                size: 4
            }
        );
        let on_hot = Task::read(&d.t, &d.hot).unwrap();
        assert_eq!(
            on_hot.score(&text(rule)).unwrap(),
            Verdict::Read {
                agreement: q(7, 16),
                size: 4
            }
        );
        assert_eq!(
            read.score(&text("else: 0")).unwrap(),
            Verdict::Read {
                agreement: q(3, 32),
                size: 0
            }
        );
        assert_eq!(
            read.score(&text("if x9 < 2: 1\nelse: 0")).unwrap(),
            refused("does not read")
        );
        // P5
        assert_eq!(
            healthy.score(&text("")).unwrap(),
            Verdict::Healthy {
                unchanged: true,
                damage: Rational::ZERO
            }
        );
        assert_eq!(
            healthy.score(&text("L3.b[0] += 3")).unwrap(),
            Verdict::Healthy {
                unchanged: false,
                damage: q(21, 32)
            }
        );
        // P6
        let c = |i| choose.score(&Reply::Index(i)).unwrap();
        let kept = |k| Verdict::Choose {
            any_right: true,
            kept_right: k,
            chance: q(1, 3),
        };
        assert_eq!((c(1), c(0)), (kept(true), kept(false)));
        assert_eq!(c(3), refused("no such candidate"));
        // An answer that is not an index does not read, as in every other kind.
        assert_eq!(
            choose.score(&Reply::Nothing).unwrap(),
            refused("does not read")
        );
        assert_eq!(choose.score(&text("1")).unwrap(), refused("does not read"));
    }

    /// The task's refusal of `result`, by its reason.
    fn refused<T: std::fmt::Debug>(result: Result<T, Error>, why: &str) {
        match result {
            Err(Error::OutsideDomain { operation, reason }) => {
                assert_eq!((operation, reason.as_str()), (OP, why));
            }
            other => panic!("expected the refusal {why:?}, got {other:?}"),
        }
    }

    #[test]
    fn a_task_outside_its_problem_is_refused_with_its_reason() {
        let d = d5();
        let t = &d.t;
        let (i, o) = names();
        refused(
            Task::write(t, (&i, &o), ARCH, 0, 10),
            "the limit must be at least 1",
        );
        refused(
            Task::write(t, (&i[..2], &o), ARCH, 5, 10),
            "2 input names and 3 output names; the table has 3 and 3",
        );
        let comma = vec!["a,b".to_string(), "load".into(), "dist".into()];
        refused(
            Task::write(t, (&comma, &o), ARCH, 5, 10),
            "the name \"a,b\" is empty or holds a comma or a line break",
        );
        refused(
            Task::write(t, (&i, &o), "arch 2-6-3-3 relu relu linear", 5, 10),
            "the network reads 2 inputs and writes 3 outputs; the table has 3 and 3",
        );
        refused(
            Task::write(t, (&i, &o), &text_of(&t.reference), 5, 10),
            "an arch is one line: `arch` with its widths and activations",
        );
        refused(
            Task::repair(t, &t.reference, 10, &d.parts),
            "the network is right on the whole table: that is a healthy task",
        );
        refused(
            Task::healthy(t, &d.hot, 10),
            "the network is not right on the whole table: that is a repair task",
        );
        refused(
            Task::choose(t, &[], 0),
            "there are no candidates to choose among",
        );
        for arch in [
            "arch 3-8-3-3 relu relu linear",
            "arch 3-6-3-3 relu relu relu",
            "arch 3-6-3-3 relu relu linear",
            "arch 3-6-4-4-3 relu relu relu linear",
        ] {
            refused(
                Task::grow(t, &t.reference, arch, 10),
                &format!("{arch} is not larger than {ARCH} by exactly one unit or one layer"),
            );
        }
        for arch in [
            "arch 3-6-4-3 relu relu linear",
            "arch 3-6-6-3-3 relu relu relu linear",
            "arch 3-6-3-3-3 relu relu linear linear",
        ] {
            assert!(Task::grow(t, &t.reference, arch, 10).is_ok(), "{arch}");
        }
        // D4, parity, decides classes but has no rule list, and reads six inputs.
        let parity = from_rule("D4", Some(SEED)).unwrap();
        refused(
            Task::write(&parity, (&i, &o), ARCH, 5, 10),
            "the table has no rule list to write",
        );
        refused(
            Task::read(&parity, &t.reference),
            "the network reads 3 inputs and writes 3 outputs; the table has 6 and 2",
        );
        // D8 is a curve: every kind refuses it, and a rule list given to it does not help.
        let curve = from_rule("D8", Some(SEED)).unwrap();
        let is_curve = "the table is a curve; a task decides classes";
        let on = &curve.reference;
        refused(Task::read(&curve, on), is_curve);
        refused(Task::healthy(&curve, on, 10), is_curve);
        refused(Task::repair(&curve, on, 10, &d.parts), is_curve);
        refused(Task::choose(&curve, std::slice::from_ref(on), 0), is_curve);
        let wider = "arch 1-5-1 relu linear";
        assert_eq!(arch_line(on), "arch 1-4-1 relu linear");
        refused(Task::grow(&curve, on, wider, 10), is_curve);
        let x = vec!["x".to_string()];
        refused(
            Task::write(&curve, (&x, &[]), &arch_line(on), 5, 10),
            "the table has no rule list to write",
        );
        let listed = Table {
            default: Some(0),
            ..curve.clone()
        };
        refused(
            Task::write(&listed, (&x, &[]), &arch_line(on), 5, 10),
            is_curve,
        );
    }

    #[test]
    fn a_report_part_that_cannot_see_the_fault_has_no_recovery_to_score() {
        let d = d5();
        let exact = crate::ground::net::Mode::Exact;
        let right_at =
            |p: &Point| agreement(&d.hot, std::slice::from_ref(p), exact).unwrap() == Rational::ONE;
        let seen: Vec<Point> = points(&d.parts.report)
            .unwrap()
            .iter()
            .filter(|p| right_at(p))
            .cloned()
            .collect();
        assert!(!seen.is_empty());
        let blind = Split {
            report: Points::Classes(seen),
            ..d.parts.clone()
        };
        let task = Task::repair(&d.t, &d.hot, 10, &blind).unwrap();
        // The faulty network is already as right as the healthy one there: no room to recover.
        let r = |a: &str| task.score(&text(a)).unwrap();
        assert_eq!(
            r("L1.W[3, :] *= 1/20\nL1.b[3] *= 1/20"),
            Verdict::Repair {
                recovery: None,
                edit: q(2, 57),
                full: false
            }
        );
        assert_eq!(
            r(""),
            Verdict::Repair {
                recovery: None,
                edit: Rational::ZERO,
                full: false
            }
        );
    }

    #[test]
    fn a_healthy_task_refuses_what_does_not_read_and_only_a_choice_has_odds() {
        let d = d5();
        let [write, repair, grow, read, healthy, choose] = six(&d);
        let unread = Verdict::Refused(vec!["does not read"]);
        assert_eq!(healthy.score(&text("L9.W[0, 0] = 1")).unwrap(), unread);
        assert_eq!(healthy.score(&Reply::Nothing).unwrap(), unread);
        assert_eq!(healthy.score(&Reply::Index(0)).unwrap(), unread);
        for t in [&write, &repair, &grow, &read, &healthy] {
            assert_eq!(t.odds().unwrap(), None, "{:?}", t.kind());
        }
        assert_eq!(choose.odds().unwrap(), Some((true, q(1, 3))));
    }

    #[test]
    fn an_observed_table_poses_the_healthy_task_only_when_nothing_conflicts() {
        use crate::make::data::from_points;
        let x = |n| vec![Rational::integer(n)];
        let domain = [vec![Rational::integer(0), Rational::integer(1)]];
        let classes = ["no".to_string(), "yes".to_string()];
        let clean = from_points(&domain, &classes, &[(x(0), 0), (x(1), 1)]).unwrap();
        assert!(Task::healthy(&clean.table, &clean.table.reference, 10).is_ok());
        // Seen once each way, input 0 leaves no network right on the whole table: the ceiling
        // is 2/3, and even the reference is not healthy.
        let torn = from_points(&domain, &classes, &[(x(0), 0), (x(0), 1), (x(1), 1)]).unwrap();
        assert_eq!(torn.ceiling, q(2, 3));
        refused(
            Task::healthy(&torn.table, &torn.table.reference, 10),
            "the network is not right on the whole table: that is a repair task",
        );
    }
}
