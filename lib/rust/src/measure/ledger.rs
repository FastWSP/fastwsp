//! `ledger`: append-only chained record; replay to identical bytes.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - LEDGER-HASH-CHAIN append-only chained record: [`Ledger::append`], [`Chain`], [`Record`], [`sha256`], [`first_break`], [`Ledger`], [`field`], [`fields`], [`hex`], [`ZERO`], implemented
//! - LEDGER-REPLAY replay to identical bytes: [`replay`], [`Session`], [`Session::offer`], [`Session::commit`], [`Evaluated`], [`Declared`], [`Divergence`], implemented
//!
//! **Bytes.** A record is its fields in a fixed order, each written `<name> SP <byte length> LF
//! <value> LF`, so a value may hold any bytes, newlines included. The order is `kind`, `prev`,
//! `streams`, then the kind's `in.*` and `out.*` fields in the order the kind declares them.
//! `prev` is the lowercase hex [`sha256`] of the record before, and 64 zeros for the first; the
//! head is the hash of the last record. A ledger ends with a record of kind `end` whose
//! `out.records` counts the records before it, so a cut ledger is not a valid one.
//!
//! **Values.** A whole number in decimal; a fraction `p/q` in lowest terms, the sign on `p`; a
//! network as its grammar text; gate names joined by commas; an absent value or an empty list
//! as `-`; an answer verbatim; streams as `name@before..after` for each stream drawn, joined by
//! commas, or `-`.
//!
//! **A session** records an oracle session (NB §11) and [`replay`] recomputes it from the
//! header's seed and settings and the recorded answers: every byte but the answers is derived
//! again, and the first field that differs is reported. A session may be driven by offers whose
//! answers are committed in any order: its records are chained in offer order, so its ledger is
//! the one the same answers give one by one.

use crate::ground::gate::{Candidate, Gate};
use crate::ground::net::Mode;
use crate::ground::num::Rational;
use crate::ground::seed::Seed;
use crate::ground::text;
use crate::make::data::{from_rule, split, MINIMUM};
use crate::measure::oracle::{Batch, Budget, Host, Ticket};
use crate::measure::stat::SuccessRule;
use crate::Error;
use std::collections::VecDeque;

/// SHA-256 (FIPS 180-4), implemented in the crate.
pub fn sha256(bytes: &[u8]) -> [u8; 32] {
    text::sha256(bytes)
}

/// A digest in lowercase hex.
pub fn hex(digest: &[u8; 32]) -> String {
    text::hex(digest)
}

/// The `prev` of the first record: 64 zeros.
pub const ZERO: &str = "0000000000000000000000000000000000000000000000000000000000000000";

/// One field's bytes: `<name> SP <byte length> LF <value> LF`.
pub fn field(name: &str, value: &str) -> Vec<u8> {
    text::field(name, value)
}

/// A record before it is chained: its kind, the streams its step drew, and its `in.*` and
/// `out.*` fields in the kind's order.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Record {
    /// The kind, such as `evaluate`.
    pub kind: String,
    /// `name@before..after` for each stream drawn, joined by commas, or `-`.
    pub streams: String,
    /// The fields after `kind`, `prev` and `streams`.
    pub fields: Vec<(String, String)>,
}

impl Record {
    /// A record of `kind` with its fields.
    pub fn new(kind: &str, streams: &str, fields: &[(&str, String)]) -> Self {
        Self {
            kind: kind.into(),
            streams: streams.into(),
            fields: fields
                .iter()
                .map(|(n, v)| ((*n).to_string(), v.clone()))
                .collect(),
        }
    }

    /// Every field in order, `kind`, `prev` and `streams` first.
    pub fn all(&self, prev: &str) -> Vec<(String, String)> {
        let mut out = vec![
            ("kind".to_string(), self.kind.clone()),
            ("prev".to_string(), prev.to_string()),
            ("streams".to_string(), self.streams.clone()),
        ];
        out.extend(self.fields.iter().cloned());
        out
    }

    /// The canonical bytes after `prev`.
    pub fn bytes(&self, prev: &str) -> Vec<u8> {
        self.all(prev)
            .iter()
            .flat_map(|(n, v)| field(n, v))
            .collect()
    }
}

/// The fields of a record's bytes, or `None` when they do not read.
pub fn fields(bytes: &[u8]) -> Option<Vec<(String, String)>> {
    text::fields(bytes)
}

/// A ledger passing through: it keeps only its head, the number of records chained and whether
/// it has ended, and hands back each record's bytes for the caller to keep where it likes.
///
/// **Law.** The bytes it hands back, joined, are [`Ledger::bytes`] for the same records, and its
/// head is the ledger's [`Ledger::head`]. It refuses what [`Ledger::append`] and [`Ledger::end`]
/// refuse, in the same words; a [`Ledger`] is this chain keeping every record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chain {
    head: String,
    count: usize,
    ended: bool,
}

impl Default for Chain {
    fn default() -> Self {
        Self::new()
    }
}

impl Chain {
    /// A chain of no records: its head is [`ZERO`].
    pub fn new() -> Self {
        Self {
            head: ZERO.into(),
            count: 0,
            ended: false,
        }
    }

    /// A chain that goes on from `count` records whose last has the hash `head`, as a chain's
    /// [`Chain::head`] and [`Chain::count`] give them. Refused with `OutsideDomain`: a head that
    /// is not 64 lowercase hex digits, and a count of 0 with a head that is not [`ZERO`], or the
    /// reverse.
    pub fn resume(head: &str, count: usize) -> Result<Self, Error> {
        let refuse = |reason: &str| Error::OutsideDomain {
            operation: "a chain",
            reason: reason.into(),
        };
        if head.len() != 64 || !head.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
            return Err(refuse("a head is 64 lowercase hex digits"));
        }
        if (count == 0) != (head == ZERO) {
            return Err(refuse(
                "a chain of no records has the head of 64 zeros, and only it",
            ));
        }
        Ok(Self {
            head: head.into(),
            count,
            ended: false,
        })
    }

    /// Chains a record to the one before and gives its bytes. Refused as [`Ledger::append`]
    /// refuses.
    pub fn append(&mut self, record: &Record) -> Result<Vec<u8>, Error> {
        let refuse = |reason: String| Error::OutsideDomain {
            operation: "a ledger record",
            reason,
        };
        if self.ended {
            return Err(refuse("the ledger has ended".into()));
        }
        if record.kind == "end" {
            return Err(refuse("a ledger is ended by Ledger::end".into()));
        }
        let bad = |s: &str| s.is_empty() || s.contains([' ', '\n']);
        if bad(&record.kind) || record.fields.iter().any(|(n, _)| bad(n)) {
            return Err(refuse(
                "a kind or a field name is empty or holds a space or a line break".into(),
            ));
        }
        Ok(self.push(record))
    }

    fn push(&mut self, record: &Record) -> Vec<u8> {
        let bytes = record.bytes(&self.head);
        self.head = hex(&sha256(&bytes));
        self.count += 1;
        bytes
    }

    /// Ends the chain with the record `end`, whose `out.records` counts the records before it,
    /// and gives its bytes. Ending twice is refused.
    pub fn end(&mut self) -> Result<Vec<u8>, Error> {
        if self.ended {
            return Err(Error::OutsideDomain {
                operation: "a ledger record",
                reason: "the ledger has ended".into(),
            });
        }
        let n = self.count.to_string();
        let bytes = self.push(&Record::new("end", "-", &[("out.records", n)]));
        self.ended = true;
        Ok(bytes)
    }

    /// The hash of the last record, or [`ZERO`] before the first.
    pub fn head(&self) -> &str {
        &self.head
    }

    /// The number of records chained, the end included.
    pub const fn count(&self) -> usize {
        self.count
    }

    /// True once the chain has ended.
    pub const fn ended(&self) -> bool {
        self.ended
    }
}

/// An append-only chain of records: a [`Chain`] that keeps every record.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ledger {
    records: Vec<Vec<u8>>,
    chain: Chain,
}

impl Ledger {
    /// An empty ledger.
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends a record, chained to the one before. Refused with `OutsideDomain` once the ledger
    /// has ended, for the kind `end` (see [`Ledger::end`]), and for a kind or a field name that is
    /// empty or holds a space or a line break.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::measure::ledger::{first_break, Ledger, Record};
    ///
    /// let mut ledger = Ledger::new();
    /// ledger.append(&Record::new("note", "-", &[("text", "first".to_string())]))?;
    /// ledger.append(&Record::new("note", "-", &[("text", "second".to_string())]))?;
    /// ledger.end()?;
    /// assert_eq!(ledger.records().len(), 3);
    /// assert_eq!(first_break(ledger.records()), None);
    /// // Change one byte of the first record, and the second no longer chains to it.
    /// let mut records = ledger.records().to_vec();
    /// let at = records[0].windows(5).position(|w| w == b"first").expect("the text");
    /// records[0][at] = b'F';
    /// assert_eq!(first_break(&records), Some(1));
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn append(&mut self, record: &Record) -> Result<(), Error> {
        let bytes = self.chain.append(record)?;
        self.records.push(bytes);
        Ok(())
    }

    /// Chains a record the session builds itself, its kind and names fixed by the crate.
    fn push(&mut self, record: &Record) {
        let bytes = self.chain.push(record);
        self.records.push(bytes);
    }

    /// Ends the ledger with the record `end`, whose `out.records` counts the records before it.
    /// Ending twice is refused.
    pub fn end(&mut self) -> Result<(), Error> {
        let bytes = self.chain.end()?;
        self.records.push(bytes);
        Ok(())
    }

    /// The records' bytes, in order.
    pub fn records(&self) -> &[Vec<u8>] {
        &self.records
    }

    /// The hash of the last record, or [`ZERO`] for an empty ledger.
    pub fn head(&self) -> String {
        self.chain.head().to_string()
    }

    /// All the records' bytes, one after another.
    pub fn bytes(&self) -> Vec<u8> {
        self.records.concat()
    }
}

/// The first record whose `prev` is not the hash of the record before it, or `None` when the
/// chain holds.
pub fn first_break(records: &[Vec<u8>]) -> Option<usize> {
    records.iter().enumerate().position(|(i, r)| {
        let want = if i == 0 {
            ZERO.to_string()
        } else {
            hex(&sha256(&records[i - 1]))
        };
        fields(r).and_then(|f| f.get(1).cloned()) != Some(("prev".to_string(), want))
    })
}

fn mode_name(mode: Mode) -> &'static str {
    match mode {
        Mode::Float => "float",
        _ => "exact",
    }
}

fn header(
    task: &str,
    seed: Seed,
    budget: Budget,
    batch: Option<Batch>,
    mode: Mode,
    declared: &Declared,
) -> Result<(Record, Host), Error> {
    if let Some(v) = &declared.view {
        if v.len() != 64
            || !v
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        {
            return Err(Error::OutsideDomain {
                operation: "a session",
                reason: format!("the view digest {v:?} is not 64 lowercase hex digits"),
            });
        }
    }
    let table = from_rule(task, Some(seed))?;
    let parts = split(&table, seed, MINIMUM)?;
    let host = Host::new(&table, parts, budget, batch, mode, Some(seed), None)?;
    let mut streams = Vec::new();
    if from_rule(task, None).is_err() {
        streams.push(format!("data.{task}"));
    }
    streams.push("data.split".to_string());
    if batch.is_some() {
        streams.push("oracle.batch".to_string());
    }
    let mut fields = vec![
        ("in.seed", seed.0.to_string()),
        ("in.task", task.to_string()),
        ("in.budget", budget.0.to_string()),
        (
            "in.batch",
            batch.map_or("-".into(), |b| b.size().to_string()),
        ),
        ("in.mode", mode_name(mode).into()),
        ("in.streams", streams.join(",")),
    ];
    if let Some(rule) = &declared.rule {
        fields.push(("in.rule", rule.text()));
    }
    if let Some(view) = &declared.view {
        fields.push(("in.view", view.clone()));
    }
    if let Some(before) = declared.before {
        fields.push(("in.before", before.to_string()));
    }
    let record = Record::new("header", "-", &fields);
    Ok((record, host))
}

fn streams(host: &Host, before: Option<u64>) -> String {
    match (before, host.draws()) {
        (Some(b), Some(a)) if a > b => format!("oracle.batch@{b}..{a}"),
        _ => "-".into(),
    }
}

/// What a call answers: `(score, gates failed)`, or its refusal.
pub type Evaluated = Result<(Option<Rational>, Vec<Gate>), Error>;

/// The record of a call: the answer verbatim, the streams its offer drew, the scored calls after
/// its offer, and what it answered.
fn evaluate_record(answer: &str, streams: &str, calls: u32, result: &Evaluated) -> Record {
    let dash = || "-".to_string();
    let (score, failed, refused) = match result {
        Ok((s, g)) => {
            let names: Vec<&str> = g.iter().map(|g| g.name()).collect();
            let failed = if names.is_empty() {
                dash()
            } else {
                names.join(",")
            };
            (s.map_or_else(dash, |s| s.to_string()), failed, dash())
        }
        Err(e) => (dash(), dash(), e.name().to_string()),
    };
    Record::new(
        "evaluate",
        streams,
        &[
            ("in.candidate", answer.to_string()),
            ("out.score", score),
            ("out.failed", failed),
            ("out.refused", refused),
            ("out.calls", calls.to_string()),
        ],
    )
}

/// An offer on `host`: its ticket, and its record's streams and scored calls.
fn offer_step(host: &mut Host, answer: &str) -> (Ticket, String, u32) {
    let before = host.draws();
    let ticket = host.offer(&Candidate::read(answer));
    (ticket, streams(host, before), host.calls())
}

fn evaluate_step(host: &mut Host, answer: &str) -> (Record, Evaluated) {
    let (ticket, streams, calls) = offer_step(host, answer);
    let result = host.score(&ticket);
    (evaluate_record(answer, &streams, calls, &result), result)
}

fn report_step(host: &mut Host, answer: &str) -> (Record, Result<Rational, Error>) {
    let result = Candidate::read(answer)
        .network()
        .and_then(|n| host.report(&n));
    let (score, refused) = match &result {
        Ok(s) => (s.to_string(), "-".to_string()),
        Err(e) => ("-".to_string(), e.name().to_string()),
    };
    let record = Record::new(
        "report",
        "-",
        &[
            ("in.network", answer.to_string()),
            ("out.score", score),
            ("out.refused", refused),
        ],
    );
    (record, result)
}

/// What a session's header may also fix before any answer, each optional and absent by default,
/// so a header without them keeps its bytes:
/// - `rule`, as `in.rule`: the success rule the run will be judged by, as its text;
/// - `view`, as `in.view`: the digest of the view the programmer is given (`host::task`), 64
///   lowercase hex digits;
/// - `before`, as `in.before`: the calls the programmer's server answered before the session,
///   which the host cannot see and the caller declares.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Declared {
    /// The success rule.
    pub rule: Option<SuccessRule>,
    /// The view's digest.
    pub view: Option<String>,
    /// The calls answered before.
    pub before: Option<u64>,
}

/// An oracle session that records itself: a header with the seed, the task and the settings;
/// one record for each call, the answer verbatim, whatever the oracle answers, refusals
/// included; and an end. The one seed fixes the table's draws, the split and the batches.
#[derive(Debug)]
pub struct Session {
    host: Host,
    ledger: Ledger,
    waiting: VecDeque<Offered>,
}

/// An offer not yet chained: its ticket, its answer, the streams it drew, the scored calls after
/// it, and its result once committed.
#[derive(Debug)]
struct Offered {
    ticket: Ticket,
    answer: String,
    streams: String,
    calls: u32,
    result: Option<Evaluated>,
}

fn misuse(reason: &str) -> Error {
    Error::OutsideDomain {
        operation: "a session",
        reason: reason.into(),
    }
}

impl Session {
    /// A session on the table `task` (`D1` to `D8`), with its parts split from `seed`, and a host
    /// with `budget`, `batch` and `mode` whose batches are drawn from `seed`.
    pub fn new(
        task: &str,
        seed: Seed,
        budget: Budget,
        batch: Option<Batch>,
        mode: Mode,
    ) -> Result<Self, Error> {
        Self::declared(task, seed, budget, batch, mode, &Declared::default())
    }

    /// A session as [`Session::new`] gives, whose header also fixes the success `rule` it will be
    /// judged by, as `in.rule`, the rule's text: the rule is in the same chain as the run, before
    /// any answer.
    pub fn with_rule(
        task: &str,
        seed: Seed,
        budget: Budget,
        batch: Option<Batch>,
        mode: Mode,
        rule: &SuccessRule,
    ) -> Result<Self, Error> {
        let declared = Declared {
            rule: Some(rule.clone()),
            ..Declared::default()
        };
        Self::declared(task, seed, budget, batch, mode, &declared)
    }

    /// A session as [`Session::new`] gives, whose header also fixes what `declared` holds, in the
    /// order `in.rule`, `in.view`, `in.before`. A view digest that is not 64 lowercase hex digits
    /// is refused.
    pub fn declared(
        task: &str,
        seed: Seed,
        budget: Budget,
        batch: Option<Batch>,
        mode: Mode,
        declared: &Declared,
    ) -> Result<Self, Error> {
        let (record, host) = header(task, seed, budget, batch, mode, declared)?;
        let mut ledger = Ledger::new();
        ledger.push(&record);
        Ok(Self {
            host,
            ledger,
            waiting: VecDeque::new(),
        })
    }

    /// Scores an answer on the aim part, as the oracle does, and records it: [`Session::offer`],
    /// then [`Session::score`], then [`Session::commit`]. Its record is chained after every offer
    /// before it.
    pub fn evaluate(&mut self, answer: &str) -> Evaluated {
        let ticket = self.offer(answer);
        let result = self.score(&ticket);
        // The ticket was offered just now and waits for its answer, so the commit is not refused.
        let _ = self.commit(&ticket, result.clone());
        result
    }

    /// Offers an answer for a call ([`Host::offer`]): the gates, the budget, the call's count and
    /// its batch are fixed now, in offer order, and its record waits for [`Session::commit`].
    pub fn offer(&mut self, answer: &str) -> Ticket {
        let (ticket, streams, calls) = offer_step(&mut self.host, answer);
        self.waiting.push_back(Offered {
            ticket: ticket.clone(),
            answer: answer.to_string(),
            streams,
            calls,
            result: None,
        });
        ticket
    }

    /// The answer to an offered call ([`Host::score`]). It changes nothing, so tickets may be
    /// scored in any order, at once, or on the host's side elsewhere.
    pub fn score(&self, ticket: &Ticket) -> Evaluated {
        self.host.score(ticket)
    }

    /// Commits an offered call's answer, and chains every record that no longer waits: records
    /// are chained in offer order, so the ledger is the one the same answers give one by one. It
    /// gives how many records it chained. The answer is taken as given; a false one is found by
    /// [`replay`]. Refused with `OutsideDomain`: a ticket that is not an offer of this session
    /// waiting for its answer.
    pub fn commit(&mut self, ticket: &Ticket, result: Evaluated) -> Result<usize, Error> {
        let first = self.waiting.front().map(|o| o.ticket.offer());
        let at = first
            .and_then(|f| ticket.offer().checked_sub(f))
            .and_then(|i| usize::try_from(i).ok());
        let slot = at
            .and_then(|i| self.waiting.get_mut(i))
            .filter(|o| o.result.is_none() && o.ticket == *ticket)
            .ok_or_else(|| {
                misuse("the ticket is not an offer of this session waiting for its answer")
            })?;
        slot.result = Some(result);
        let mut chained = 0;
        while self.waiting.front().is_some_and(|o| o.result.is_some()) {
            if let Some(o) = self.waiting.pop_front() {
                self.chain(o);
                chained += 1;
            }
        }
        Ok(chained)
    }

    fn chain(&mut self, o: Offered) {
        let result = match o.result {
            Some(r) => r,
            None => self.host.score(&o.ticket),
        };
        let record = evaluate_record(&o.answer, &o.streams, o.calls, &result);
        self.ledger.push(&record);
    }

    /// Reads the report part for an answer, as the oracle does, and records it. Refused with
    /// `OutsideDomain`, and not recorded, while an offer waits for its commit: the report comes
    /// after every call.
    pub fn report(&mut self, answer: &str) -> Result<Rational, Error> {
        if !self.waiting.is_empty() {
            return Err(misuse(
                "an offered call is not committed yet, and the report comes after every call",
            ));
        }
        let (record, result) = report_step(&mut self.host, answer);
        self.ledger.push(&record);
        result
    }

    /// The ledger so far.
    pub fn ledger(&self) -> &Ledger {
        &self.ledger
    }

    /// Ends the session, and gives its ledger. Every offer not yet chained is chained first, in
    /// offer order, with its committed answer, or scored on the host when none was committed.
    pub fn finish(mut self) -> Ledger {
        while let Some(o) = self.waiting.pop_front() {
            self.chain(o);
        }
        // A session's ledger has not ended before this.
        let _ = self.ledger.end();
        self.ledger
    }
}

/// Where a replay first differs from the ledger.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Divergence {
    /// The first field, of the record at this index, whose bytes differ.
    At {
        /// The record's index, the header being 0.
        record: usize,
        /// The field's name, or `bytes` when the record does not read.
        field: String,
    },
    /// The ledger has no `end` record.
    NoEnd,
}

fn at(record: usize, field: &str) -> Divergence {
    Divergence::At {
        record,
        field: field.to_string(),
    }
}

fn first_difference(
    i: usize,
    want: &[(String, String)],
    got: &[(String, String)],
) -> Option<Divergence> {
    (0..want.len().max(got.len())).find_map(|k| match (want.get(k), got.get(k)) {
        (Some(w), Some(g)) if w == g => None,
        (Some(w), _) => Some(at(i, &w.0)),
        (None, Some(g)) => Some(at(i, &g.0)),
        (None, None) => None,
    })
}

/// Replays a session's ledger (LEDGER-REPLAY's law: byte for byte). It reads the seed, the task
/// and the settings from the header and the answers from the records, derives every other byte
/// again, and gives the first [`Divergence`], or `None` when every byte is reproduced.
///
/// # Example
///
/// ```
/// use fastwsp::ground::net::Mode;
/// use fastwsp::ground::num::Rational;
/// use fastwsp::ground::seed::Seed;
/// use fastwsp::ground::text::{render, Digits, Layout};
/// use fastwsp::make::data::from_rule;
/// use fastwsp::measure::ledger::{replay, Divergence, Session};
/// use fastwsp::measure::oracle::Budget;
///
/// let answer = render(&from_rule("D7", None)?.reference, Layout::Dense, Digits::Exact);
/// let mut session = Session::new("D7", Seed(1), Budget(2), None, Mode::Exact)?;
/// assert_eq!(session.evaluate(&answer)?.0, Some(Rational::ONE));
/// session.evaluate("not a network")?;
/// let ledger = session.finish();
/// // From the seed, the task, the settings and the answers, every byte is derived again.
/// assert_eq!(replay(ledger.records()), None);
/// let cut = &ledger.records()[..ledger.records().len() - 1];
/// assert_eq!(replay(cut), Some(Divergence::NoEnd));
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn replay(records: &[Vec<u8>]) -> Option<Divergence> {
    let Some(first) = records.first() else {
        return Some(Divergence::NoEnd);
    };
    let Some(got) = fields(first) else {
        return Some(at(0, "bytes"));
    };
    let get = |f: &[(String, String)], name: &str| {
        f.iter().find(|(n, _)| n == name).map(|(_, v)| v.clone())
    };
    let value = |name: &str| get(&got, name).ok_or_else(|| at(0, name));
    let settings = (|| -> Result<(Record, Host), Divergence> {
        let seed = Seed(value("in.seed")?.parse().map_err(|_| at(0, "in.seed"))?);
        let task = value("in.task")?;
        let budget = Budget(
            value("in.budget")?
                .parse()
                .map_err(|_| at(0, "in.budget"))?,
        );
        let batch = match value("in.batch")?.as_str() {
            "-" => None,
            n => Some(
                n.parse()
                    .ok()
                    .and_then(|n| Batch::new(n).ok())
                    .ok_or_else(|| at(0, "in.batch"))?,
            ),
        };
        let mode = match value("in.mode")?.as_str() {
            "exact" => Mode::Exact,
            "float" => Mode::Float,
            _ => return Err(at(0, "in.mode")),
        };
        let rule = match get(&got, "in.rule") {
            None => None,
            Some(text) => Some(SuccessRule::read(&text).ok_or_else(|| at(0, "in.rule"))?),
        };
        let before = match get(&got, "in.before") {
            None => None,
            Some(n) => Some(
                n.parse::<u64>()
                    .ok()
                    .filter(|v| v.to_string() == n)
                    .ok_or_else(|| at(0, "in.before"))?,
            ),
        };
        let declared = Declared {
            rule,
            view: get(&got, "in.view"),
            before,
        };
        header(&task, seed, budget, batch, mode, &declared).map_err(|e| match e {
            Error::OutsideDomain {
                operation: "a session",
                ..
            } => at(0, "in.view"),
            _ => at(0, "in.task"),
        })
    })();
    let (record, mut host) = match settings {
        Ok(s) => s,
        Err(d) => return Some(d),
    };
    if let Some(d) = first_difference(0, &record.all(ZERO), &got) {
        return Some(d);
    }
    for (i, bytes) in records.iter().enumerate().skip(1) {
        let Some(got) = fields(bytes) else {
            return Some(at(i, "bytes"));
        };
        let prev = hex(&sha256(&records[i - 1]));
        let answer = |name: &str| get(&got, name).ok_or_else(|| at(i, name));
        let want = match get(&got, "kind").as_deref() {
            Some("evaluate") => match answer("in.candidate") {
                Ok(a) => evaluate_step(&mut host, &a).0,
                Err(d) => return Some(d),
            },
            Some("report") => match answer("in.network") {
                Ok(a) => report_step(&mut host, &a).0,
                Err(d) => return Some(d),
            },
            Some("end") => Record::new("end", "-", &[("out.records", i.to_string())]),
            _ => return Some(at(i, "kind")),
        };
        if let Some(d) = first_difference(i, &want.all(&prev), &got) {
            return Some(d);
        }
        if want.kind == "end" {
            return (i + 1 < records.len()).then(|| at(i + 1, "kind"));
        }
    }
    Some(Divergence::NoEnd)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ground::edit::apply;
    use crate::ground::text::{render, Digits, Layout};
    use crate::make::fault::{plant, Fault};

    /// A chain hands back the bytes a ledger keeps, record by record, with the ledger's head,
    /// and goes on from its head and count as if it had never stopped.
    #[test]
    fn a_chain_hands_back_the_bytes_a_ledger_keeps() {
        let records = [
            Record::new(
                "evaluate",
                "oracle.batch@0..8",
                &[("in.candidate", "x".into()), ("out.score", "5/8".into())],
            ),
            Record::new("report", "-", &[("out.score", "1".into())]),
        ];
        let (mut ledger, mut chain, mut out) = (Ledger::new(), Chain::new(), Vec::new());
        assert_eq!(
            (chain.head(), chain.count(), chain.ended()),
            (ZERO, 0, false)
        );
        for r in &records {
            ledger.append(r).unwrap();
            out.extend(chain.append(r).unwrap());
            assert_eq!(chain.head(), ledger.head());
        }
        let mut resumed = Chain::resume(chain.head(), chain.count()).unwrap();
        assert_eq!(resumed, chain);
        ledger.end().unwrap();
        out.extend(resumed.end().unwrap());
        assert_eq!(out, ledger.bytes());
        assert_eq!(
            (resumed.head(), resumed.count(), resumed.ended()),
            (ledger.head().as_str(), 3, true)
        );
        assert_eq!(Chain::resume(ZERO, 0).unwrap(), Chain::new());
        let refusal = |r: Result<Vec<u8>, Error>| match r {
            Err(Error::OutsideDomain { reason, .. }) => reason,
            other => panic!("{other:?}"),
        };
        assert_eq!(refusal(resumed.append(&records[0])), "the ledger has ended");
        assert_eq!(refusal(resumed.end()), "the ledger has ended");
        assert_eq!(
            refusal(Chain::new().append(&Record::new("end", "-", &[]))),
            "a ledger is ended by Ledger::end"
        );
        assert_eq!(
            refusal(Chain::new().append(&Record::new("a kind", "-", &[]))),
            "a kind or a field name is empty or holds a space or a line break"
        );
        for (head, count, why) in [
            ("abc", 1, "a head is 64 lowercase hex digits"),
            (
                &ZERO.to_uppercase().replace('0', "A")[..],
                1,
                "a head is 64 lowercase hex digits",
            ),
            (
                ZERO,
                1,
                "a chain of no records has the head of 64 zeros, and only it",
            ),
            (
                chain.head(),
                0,
                "a chain of no records has the head of 64 zeros, and only it",
            ),
        ] {
            match Chain::resume(head, count) {
                Err(Error::OutsideDomain { reason, .. }) => assert_eq!(reason, why),
                other => panic!("{other:?}"),
            }
        }
    }

    #[test]
    fn sha256_gives_the_published_vectors() {
        let h = |b: &[u8]| hex(&sha256(b));
        assert_eq!(
            h(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            h(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            h(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
        assert_eq!(
            h(&vec![b'a'; 1_000_000]),
            "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
        );
        // The 896-bit message of FIPS 180-2's examples: 112 bytes, its padding a block of its own.
        assert_eq!(
            h(b"abcdefghbcdefghicdefghijdefghijkefghijklfghijklmghijklmnhijklmnoijklmnopjklmnopqklmnopqrlmnopqrsmnopqrstnopqrstu"),
            "cf5b16a778af8380036ce59e7b0492370b249b11e8f07a51afac45037afee9d1"
        );
    }

    #[test]
    fn sha256_fed_in_any_pieces_is_the_digest_of_the_whole() {
        let data: Vec<u8> = (0..700_u32).map(|i| (i * 104_729 % 253) as u8).collect();
        for n in [0, 1, 55, 56, 63, 64, 65, 127, 128, 129, 700] {
            for cut in [1, 3, 63, 64, 65, 200] {
                let mut hasher = crate::ground::text::Sha256::new();
                for piece in data[..n].chunks(cut) {
                    hasher.update(piece);
                    hasher.update(&[]);
                }
                assert_eq!(
                    hasher.finish(),
                    sha256(&data[..n]),
                    "{n} bytes in pieces of {cut}"
                );
            }
        }
    }

    #[test]
    fn sha256_pads_every_tail_as_the_whole_message_padded_would() {
        // The message padded whole, as FIPS 180-4 §5.1.1 writes it, then hashed a block at a time
        // by the published compression, which the vectors above check.
        fn padded_whole(bytes: &[u8]) -> Vec<u8> {
            let mut m = bytes.to_vec();
            m.push(0x80);
            while m.len() % 64 != 56 {
                m.push(0);
            }
            m.extend_from_slice(&(bytes.len() as u64 * 8).to_be_bytes());
            m
        }
        let data: Vec<u8> = (0..1_000_u32).map(|i| (i * 7919 % 251) as u8).collect();
        for n in (0..=300).chain([511, 512, 513, 999, 1000]) {
            let m = padded_whole(&data[..n]);
            assert_eq!(m.len() % 64, 0);
            let mut h: [u32; 8] = [
                0x6a09_e667,
                0xbb67_ae85,
                0x3c6e_f372,
                0xa54f_f53a,
                0x510e_527f,
                0x9b05_688c,
                0x1f83_d9ab,
                0x5be0_cd19,
            ];
            for block in m.as_chunks::<64>().0 {
                crate::ground::text::sha256_block(&mut h, block);
            }
            let want: Vec<u8> = h.iter().flat_map(|w| w.to_be_bytes()).collect();
            assert_eq!(sha256(&data[..n]).to_vec(), want, "{n} bytes");
        }
    }

    #[test]
    fn fields_count_bytes_and_records_chain() {
        assert_eq!(field("in.candidate", "a\nb"), b"in.candidate 3\na\nb\n");
        assert_eq!(
            field("in.candidate", "½ x"),
            b"in.candidate 4\n\xc2\xbd x\n"
        );
        let q = |n, d| Rational::new(n, d).unwrap().to_string();
        assert_eq!([q(3, 4), q(-3, 4), q(4, 2)], ["3/4", "-3/4", "2"]);
        let r = Record::new(
            "evaluate",
            "oracle.batch@0..8",
            &[("in.candidate", "x".into()), ("out.score", q(5, 8))],
        );
        let mut want = b"kind 8\nevaluate\nprev 64\n".to_vec();
        want.extend_from_slice(ZERO.as_bytes());
        want.extend_from_slice(
            b"\nstreams 17\noracle.batch@0..8\nin.candidate 1\nx\nout.score 3\n5/8\n",
        );
        assert_eq!(r.bytes(ZERO), want);
        assert_eq!(
            fields(&want).unwrap()[3],
            ("in.candidate".to_string(), "x".to_string())
        );
        let mut l = Ledger::new();
        l.append(&r).unwrap();
        l.append(&r).unwrap();
        l.end().unwrap();
        assert!(l.append(&r).is_err() && l.end().is_err());
        assert_eq!(first_break(l.records()), None);
        assert_eq!(
            fields(&l.records()[2]).unwrap()[3],
            ("out.records".to_string(), "2".to_string())
        );
        assert!(Ledger::new().append(&Record::new("a b", "-", &[])).is_err());
    }

    fn session() -> (Ledger, Vec<String>) {
        let t = from_rule("D5", None).unwrap();
        let d5 = &t.reference;
        let text =
            |n: &crate::ground::net::Network<Rational>| render(n, Layout::Dense, Digits::Exact);
        let hot = text(&plant(d5, Fault::HotUnit { unit: 3 }).unwrap());
        let bound = text(&apply(d5, "L1.W[0, 0] = 10000000").unwrap());
        let answers = vec![
            text(d5),
            hot.clone(),
            bound,
            "not a network".to_string(),
            hot,
        ];
        let mut s = Session::new(
            "D5",
            Seed(20_261_204),
            Budget(2),
            Some(Batch::new(8).unwrap()),
            Mode::Exact,
        )
        .unwrap();
        for a in &answers {
            let _ = s.evaluate(a);
        }
        s.report(&text(d5)).unwrap();
        (s.finish(), answers)
    }

    fn rechain(records: &[Vec<u8>]) -> Vec<Vec<u8>> {
        let mut out: Vec<Vec<u8>> = Vec::new();
        for r in records {
            let mut f = fields(r).unwrap();
            f[1].1 = out
                .last()
                .map_or_else(|| ZERO.to_string(), |p| hex(&sha256(p)));
            out.push(f.iter().flat_map(|(n, v)| field(n, v)).collect());
        }
        out
    }

    fn with(records: &[Vec<u8>], i: usize, name: &str, value: &str) -> Vec<Vec<u8>> {
        let mut out = records.to_vec();
        let mut f = fields(&out[i]).unwrap();
        f.iter_mut().find(|(n, _)| n == name).unwrap().1 = value.to_string();
        out[i] = f.iter().flat_map(|(n, v)| field(n, v)).collect();
        out
    }

    #[test]
    fn a_session_replays_byte_for_byte() {
        let (ledger, _) = session();
        let r = ledger.records();
        assert_eq!(r.len(), 8);
        let get = |i: usize, name: &str| {
            fields(&r[i])
                .unwrap()
                .into_iter()
                .find(|(n, _)| n == name)
                .unwrap()
                .1
        };
        let rows: Vec<[String; 5]> = (1..6)
            .map(|i| {
                [
                    "out.score",
                    "out.failed",
                    "out.refused",
                    "out.calls",
                    "streams",
                ]
                .map(|n| get(i, n))
            })
            .collect();
        let s = |v: [&str; 5]| v.map(String::from);
        assert_eq!(
            rows,
            [
                s(["1", "-", "-", "1", "oracle.batch@0..8"]),
                s(["1/2", "-", "-", "2", "oracle.batch@8..16"]),
                s(["-", "bound", "-", "2", "-"]),
                s(["-", "shape", "-", "2", "-"]),
                s(["-", "-", "BudgetSpent", "2", "-"]),
            ]
        );
        assert_eq!(
            (get(6, "out.score"), get(7, "out.records")),
            ("1".to_string(), "7".to_string())
        );
        assert_eq!(get(0, "in.streams"), "data.split,oracle.batch");
        assert_eq!(first_break(r), None);
        assert_eq!(replay(r), None);
        assert_eq!(session().0.head(), ledger.head());
    }

    #[test]
    fn tampering_is_found() {
        let (ledger, _) = session();
        let r = ledger.records();
        let changed = with(r, 2, "out.score", "3/4");
        assert_eq!(first_break(&changed), Some(3));
        assert_eq!(replay(&changed), Some(at(2, "out.score")));
        let rechained = rechain(&changed);
        assert_eq!(first_break(&rechained), None);
        assert_eq!(replay(&rechained), Some(at(2, "out.score")));
        let answer = get_answer(r, 3).replace("10000000", "10000001");
        assert_eq!(replay(&rechain(&with(r, 3, "in.candidate", &answer))), None);
        assert_eq!(replay(&r[..6]), Some(Divergence::NoEnd));
        let mut cut = r.to_vec();
        cut.remove(4);
        assert_eq!(replay(&rechain(&cut)), Some(at(6, "out.records")));
        let seeded = with(r, 0, "in.seed", "20261205");
        assert_eq!(replay(&seeded), Some(at(1, "prev")));
        assert_eq!(replay(&rechain(&seeded)), Some(at(2, "out.score")));
        let mut extra = r.to_vec();
        extra.push(r[1].clone());
        assert_eq!(replay(&extra), Some(at(8, "kind")));
    }

    fn get_answer(r: &[Vec<u8>], i: usize) -> String {
        fields(&r[i])
            .unwrap()
            .into_iter()
            .find(|(n, _)| n == "in.candidate")
            .unwrap()
            .1
    }

    #[test]
    fn a_rule_in_the_header_is_fixed_before_any_answer() {
        let t = from_rule("D5", None).unwrap();
        let rule = SuccessRule::new("P2", &[("budget", Rational::integer(2))]).unwrap();
        let mut s = Session::with_rule(
            "D5",
            Seed(20_261_204),
            Budget(2),
            Some(Batch::new(8).unwrap()),
            Mode::Exact,
            &rule,
        )
        .unwrap();
        let _ = s.evaluate(&render(&t.reference, Layout::Dense, Digits::Exact));
        let ledger = s.finish();
        let records = ledger.records();
        let header = fields(&records[0]).unwrap();
        assert_eq!(
            header.last().unwrap(),
            &("in.rule".to_string(), rule.text())
        );
        assert_eq!(SuccessRule::read(&rule.text()), Some(rule.clone()));
        assert_eq!(replay(records), None);
        assert_eq!(records[0].len(), 292);
        assert_eq!(
            hex(&sha256(&records[0])),
            "6959bc166faa26230dd1093c898436423df260ecf9f75be21d3d8d0451bfeac2"
        );
        // A rule that does not read is a divergence of the header.
        let broken = rechain(&with(records, 0, "in.rule", "rule P2\nbudget 2\n"));
        assert_eq!(replay(&broken), Some(at(0, "in.rule")));
        // Without a rule the header is as before.
        let plain = fields(&session().0.records()[0]).unwrap();
        assert!(plain.iter().all(|(n, _)| n != "in.rule"));
    }

    #[test]
    fn a_view_and_the_calls_before_are_fixed_in_the_header() {
        let view = "dda9966beaf90ba50a9c2d11691a58a67f5e6df21a56a88be452313ddb3f64ea";
        let declared = Declared {
            rule: Some(SuccessRule::new("P1", &[("size-limit", Rational::integer(57))]).unwrap()),
            view: Some(view.to_string()),
            before: Some(3),
        };
        let open = |d: &Declared| {
            Session::declared("D5", Seed(20_261_204), Budget(0), None, Mode::Exact, d)
        };
        let ledger = open(&declared).unwrap().finish();
        let records = ledger.records();
        let header = fields(&records[0]).unwrap();
        let names: Vec<&str> = header
            .iter()
            .rev()
            .take(3)
            .map(|(n, _)| n.as_str())
            .collect();
        assert_eq!(names, ["in.before", "in.view", "in.rule"]);
        assert_eq!(header.last().unwrap().1, "3");
        assert_eq!(replay(records), None);
        for (field, value) in [
            ("in.view", "not a digest"),
            ("in.before", "-1"),
            ("in.before", "03"),
        ] {
            let broken = rechain(&with(records, 0, field, value));
            assert_eq!(replay(&broken), Some(at(0, field)), "{field} {value}");
        }
        let only = Declared {
            before: Some(0),
            ..Declared::default()
        };
        let one = open(&only).unwrap().finish();
        assert_eq!(
            fields(&one.records()[0]).unwrap().last().unwrap(),
            &("in.before".to_string(), "0".to_string())
        );
        assert_eq!(replay(one.records()), None);
        let upper = Declared {
            view: Some(view.to_uppercase()),
            ..Declared::default()
        };
        assert_eq!(open(&upper).unwrap_err().name(), "OutsideDomain");
    }

    #[test]
    fn bytes_that_are_not_fields_do_not_read() {
        assert_eq!(
            fields(b"a 2\nbc\n"),
            Some(vec![("a".to_string(), "bc".to_string())])
        );
        for bytes in [
            &b" 2\nbc\n"[..],
            b"a \nbc\n",
            b"a 2x\nbc\n",
            b"a 2\nbcd\n",
            b"a 2",
            b"a 2\nbc",
        ] {
            assert_eq!(fields(bytes), None, "{:?}", String::from_utf8_lossy(bytes));
        }
        let mut l = Ledger::new();
        assert_eq!(
            l.append(&Record::new("end", "-", &[])).unwrap_err(),
            Error::OutsideDomain {
                operation: "a ledger record",
                reason: "a ledger is ended by Ledger::end".into()
            }
        );
        l.append(&Record::new("a", "-", &[])).unwrap();
        l.end().unwrap();
        assert_eq!(l.bytes(), l.records().concat());
        assert_eq!(l.records().len(), 2);
    }

    #[test]
    fn a_float_session_on_a_drawn_table_records_its_stream_and_replays() {
        let seed = Seed(20_261_204);
        let t = from_rule("D1", Some(seed)).unwrap();
        let mut s = Session::new("D1", seed, Budget(1), None, Mode::Float).unwrap();
        let answer = render(&t.reference, Layout::Dense, Digits::Exact);
        assert_eq!(s.evaluate(&answer), Ok((Some(Rational::ONE), Vec::new())));
        assert_eq!(
            s.report("not a network").unwrap_err().name(),
            "OutsideDomain"
        );
        assert_eq!(s.ledger().records().len(), 3);
        let ledger = s.finish();
        let r = ledger.records();
        let header = fields(&r[0]).unwrap();
        let get = |name: &str| header.iter().find(|(n, _)| n == name).unwrap().1.clone();
        assert_eq!(
            (get("in.streams"), get("in.mode")),
            ("data.D1,data.split".to_string(), "float".to_string())
        );
        let report = fields(&r[2]).unwrap();
        assert!(report.contains(&("out.refused".to_string(), "OutsideDomain".to_string())));
        assert_eq!(replay(r), None);
    }

    fn renamed(records: &[Vec<u8>], i: usize, from: &str, to: &str) -> Vec<Vec<u8>> {
        let mut out = records.to_vec();
        let mut f = fields(&out[i]).unwrap();
        f.iter_mut().find(|(n, _)| n == from).unwrap().0 = to.to_string();
        out[i] = f.iter().flat_map(|(n, v)| field(n, v)).collect();
        out
    }

    #[test]
    fn a_ledger_that_does_not_read_or_differs_is_found_at_its_first_difference() {
        let (ledger, _) = session();
        let r = ledger.records();
        assert_eq!(replay(&[]), Some(Divergence::NoEnd));
        let mut junk = r.to_vec();
        junk[0] = b"junk".to_vec();
        assert_eq!(replay(&junk), Some(at(0, "bytes")));
        let mut junk = r.to_vec();
        junk[3] = b"junk".to_vec();
        assert_eq!(replay(&junk), Some(at(3, "bytes")));
        let cases = [
            (
                rechain(&with(r, 0, "in.mode", "interval")),
                at(0, "in.mode"),
            ),
            (rechain(&with(r, 0, "in.task", "D9")), at(0, "in.task")),
            (rechain(&with(r, 0, "in.batch", "0")), at(0, "in.batch")),
            (
                rechain(&with(r, 0, "in.streams", "data.split")),
                at(0, "in.streams"),
            ),
            (rechain(&with(r, 1, "kind", "guess")), at(1, "kind")),
            (
                rechain(&renamed(r, 1, "in.candidate", "in.answer")),
                at(1, "in.candidate"),
            ),
            (
                rechain(&renamed(r, 6, "in.network", "in.answer")),
                at(6, "in.network"),
            ),
        ];
        for (records, want) in cases {
            assert_eq!(replay(&records), Some(want));
        }
        // A field the replay does not make is a difference at that field.
        let mut extra = r.to_vec();
        extra[0].extend_from_slice(&field("in.extra", "x"));
        assert_eq!(replay(&rechain(&extra)), Some(at(0, "in.extra")));
    }

    /// The answers of [`session`], and a fresh session for them.
    fn opened() -> (Session, Vec<String>, String) {
        let (_, answers) = session();
        let t = from_rule("D5", None).unwrap();
        let d5 = render(&t.reference, Layout::Dense, Digits::Exact);
        let s = Session::new(
            "D5",
            Seed(20_261_204),
            Budget(2),
            Some(Batch::new(8).unwrap()),
            Mode::Exact,
        )
        .unwrap();
        (s, answers, d5)
    }

    #[test]
    fn offers_committed_in_any_order_write_the_sequential_bytes() {
        let (want, _) = session();
        let (mut s, answers, d5) = opened();
        let tickets: Vec<Ticket> = answers.iter().map(|a| s.offer(a)).collect();
        let results: Vec<Evaluated> = tickets.iter().map(|t| s.score(t)).collect();
        // A commit chains its record once every offer before it is chained.
        let mut chained = Vec::new();
        for i in [4, 2, 0, 3, 1] {
            chained.push(s.commit(&tickets[i], results[i].clone()).unwrap());
        }
        assert_eq!(chained, [0, 0, 1, 0, 4]);
        assert_eq!(s.report(&d5).unwrap(), Rational::ONE);
        assert_eq!(s.finish().bytes(), want.bytes());
        // A ticket is committed once; a report waits for every offer.
        let (mut s, answers, d5) = opened();
        let first = s.offer(&answers[0]);
        let second = s.offer(&answers[1]);
        assert_eq!(s.report(&d5).unwrap_err().name(), "OutsideDomain");
        let r = s.score(&second);
        assert_eq!(s.commit(&second, r.clone()), Ok(0));
        assert_eq!(s.commit(&second, r).unwrap_err().name(), "OutsideDomain");
        assert_eq!(s.ledger().records().len(), 1);
        // Evaluating is offering, scoring and committing: it chains after the offers before it.
        for a in &answers[2..] {
            let _ = s.evaluate(a);
        }
        assert_eq!(s.ledger().records().len(), 1);
        let r = s.score(&first);
        assert_eq!(s.commit(&first, r), Ok(5));
        s.report(&d5).unwrap();
        assert_eq!(s.finish().bytes(), want.bytes());
        // Finishing scores on the host every offer not yet committed.
        let (mut s, answers, d5) = opened();
        let tickets: Vec<Ticket> = answers.iter().map(|a| s.offer(a)).collect();
        let r = s.score(&tickets[3]);
        s.commit(&tickets[3], r).unwrap();
        let ended = s.finish();
        let (mut plain, _, _) = opened();
        for a in &answers {
            let _ = plain.evaluate(a);
        }
        assert_eq!(ended.bytes(), plain.finish().bytes());
        let _ = d5;
    }
}
