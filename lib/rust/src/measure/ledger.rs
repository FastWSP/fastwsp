//! `ledger`: append-only chained record; replay to identical bytes.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - LEDGER-HASH-CHAIN append-only chained record: [`Ledger::append`], [`Chain`], [`Record`], [`sha256`], [`first_break`], [`Ledger`], [`field`], [`fields`], [`hex`], [`ZERO`], implemented
//! - LEDGER-REPLAY replay to identical bytes: [`replay`], [`Session`], [`Session::offer`], [`Session::commit`], [`Evaluated`], [`Declared`], [`Divergence`], implemented
//! - LEDGER-CLAIM a claim, its certificate and its checker's verdict as one chained record: [`Claim`], [`Verdict`], [`verify_claim`], [`MAX_REASONS`], [`MAX_REASON_BYTES`], implemented
//! - LEDGER-SUPERSEDE the ruling in force for a key, or that its chain forks: [`Ruling`], [`Succession`], [`Standing`], [`in_force`], [`verify_in_force`], [`MAX_RULINGS`], implemented
//! - LEDGER-EXPOSURE the share of calls that fall where two routes can differ, or that the set is blind there: [`Exposure`], [`Sight`], [`exposure`], [`verify_exposure`], [`MAX_DIFFER`], [`MAX_RECOUNT`], implemented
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

use crate::error::amount;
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

// LEDGER-CLAIM

/// The most reasons one claim record carries.
pub const MAX_REASONS: usize = 1 << 12;

/// The most bytes of a checker's name and all its reasons together.
pub const MAX_REASON_BYTES: usize = 1 << 20;

const CLAIM: &str = "a claim record";
const RULING: &str = "a ruling";
const RULINGS: &str = "rulings";
const EXPOSURE: &str = "an exposure";

fn refuse_in(operation: &'static str, reason: impl Into<String>) -> Error {
    Error::OutsideDomain {
        operation,
        reason: reason.into(),
    }
}

/// True for 64 lowercase hex digits, the form of a digest.
fn is_digest(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// What a named checker said of a claim (LEDGER-CLAIM): its four answers, none folded into another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Verdict {
    /// The checker returned no reason.
    Holds,
    /// The checker returned these reasons.
    Refused,
    /// The checker found nothing to judge.
    Nothing,
    /// The checker could not judge: it refused, and the reasons hold that refusal.
    Unevaluated,
}

impl Verdict {
    /// The four verdicts, in the order of their words.
    pub const ALL: [Self; 4] = [Self::Holds, Self::Refused, Self::Nothing, Self::Unevaluated];

    /// The verdict's word: `holds`, `refused`, `nothing` or `unevaluated`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Holds => "holds",
            Self::Refused => "refused",
            Self::Nothing => "nothing",
            Self::Unevaluated => "unevaluated",
        }
    }

    /// The verdict of a word. Refused with `OutsideDomain` for any other word.
    pub fn read(word: &str) -> Result<Self, Error> {
        Self::ALL
            .into_iter()
            .find(|v| v.as_str() == word)
            .ok_or_else(|| {
                refuse_in(
                    CLAIM,
                    format!("{word:?} is no verdict; the verdicts are holds, refused, nothing and unevaluated"),
                )
            })
    }

    const fn carries_reasons(self) -> bool {
        matches!(self, Self::Refused | Self::Unevaluated)
    }
}

/// Refusal 2 of [`Claim::new`] and [`verify_claim`]: the checker's name and the reasons.
fn claim_admit(checker: &str, reasons: &[String]) -> Result<(), Error> {
    if checker.is_empty() {
        return Err(refuse_in(CLAIM, "a checker's name is empty"));
    }
    if reasons.len() > MAX_REASONS {
        return Err(refuse_in(
            CLAIM,
            format!("{} reasons; at most {MAX_REASONS}", reasons.len()),
        ));
    }
    let total = reasons
        .iter()
        .fold(checker.len() as u128, |n, r| n + r.len() as u128);
    if total > MAX_REASON_BYTES as u128 {
        return Err(refuse_in(
            CLAIM,
            format!("{total} bytes of the checker's name and reasons; at most {MAX_REASON_BYTES}"),
        ));
    }
    Ok(())
}

/// One check recorded (LEDGER-CLAIM): which claim and which certificate, by their SHA-256 digests
/// and lengths, which checker, and what it said. The library runs no checker: whoever ran it
/// hands the verdict in.
///
/// # Example
///
/// ```
/// use fastwsp::measure::ledger::{verify_claim, Claim, Verdict, ZERO};
///
/// let c = Claim::new(b"2 + 2 = 4", b"", "sum", Verdict::Holds, vec![])?;
/// assert_eq!(c.claim_bytes(), 9);
/// assert_eq!(c.bytes().len(), 355);
/// assert_eq!(c.digest(), "712b834b28c3c1f3eadfc220fef14df9c74a878524874b5d98723793364beec9");
/// let record = c.record().bytes(ZERO);
/// assert!(verify_claim(&record, b"2 + 2 = 4", b"", "sum", Verdict::Holds, &[])?.is_empty());
/// assert!(!verify_claim(&record, b"2 + 2 = 5", b"", "sum", Verdict::Holds, &[])?.is_empty());
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Claim {
    claim: String,
    claim_bytes: u64,
    certificate: String,
    certificate_bytes: u64,
    checker: String,
    verdict: Verdict,
    reasons: Vec<String>,
}

impl Claim {
    /// The record of a check. Refused with `OutsideDomain`, in this order: an empty checker's
    /// name; more than [`MAX_REASONS`] reasons; the name and the reasons together past
    /// [`MAX_REASON_BYTES`] bytes; `Holds` or `Nothing` with a reason, or `Refused` or
    /// `Unevaluated` with none. A claim or a certificate of no bytes is not refused.
    pub fn new(
        claim: &[u8],
        certificate: &[u8],
        checker: &str,
        verdict: Verdict,
        reasons: Vec<String>,
    ) -> Result<Self, Error> {
        claim_admit(checker, &reasons)?;
        if verdict.carries_reasons() == reasons.is_empty() {
            return Err(refuse_in(
                CLAIM,
                format!(
                    "{} with {}; holds and nothing carry none, refused and unevaluated one or more",
                    verdict.as_str(),
                    amount(reasons.len(), "reason")
                ),
            ));
        }
        Ok(Self {
            claim: hex(&sha256(claim)),
            claim_bytes: claim.len() as u64,
            certificate: hex(&sha256(certificate)),
            certificate_bytes: certificate.len() as u64,
            checker: checker.into(),
            verdict,
            reasons,
        })
    }

    /// The SHA-256 of the claim's bytes, 64 lowercase hex digits.
    pub fn claim(&self) -> &str {
        &self.claim
    }

    /// The number of the claim's bytes.
    pub const fn claim_bytes(&self) -> u64 {
        self.claim_bytes
    }

    /// The SHA-256 of the certificate's bytes.
    pub fn certificate(&self) -> &str {
        &self.certificate
    }

    /// The number of the certificate's bytes.
    pub const fn certificate_bytes(&self) -> u64 {
        self.certificate_bytes
    }

    /// The checker's name.
    pub fn checker(&self) -> &str {
        &self.checker
    }

    /// What the checker said.
    pub const fn verdict(&self) -> Verdict {
        self.verdict
    }

    /// The checker's reasons, in its order.
    pub fn reasons(&self) -> &[String] {
        &self.reasons
    }

    /// The record of kind `claim`, its streams `-`: `in.claim`, `in.claim.bytes`,
    /// `in.certificate`, `in.certificate.bytes`, `in.checker`, `out.verdict`, `out.reasons`, then
    /// `out.reason.0` to the last reason.
    pub fn record(&self) -> Record {
        let mut fields = vec![
            ("in.claim".to_string(), self.claim.clone()),
            ("in.claim.bytes".into(), self.claim_bytes.to_string()),
            ("in.certificate".into(), self.certificate.clone()),
            (
                "in.certificate.bytes".into(),
                self.certificate_bytes.to_string(),
            ),
            ("in.checker".into(), self.checker.clone()),
            ("out.verdict".into(), self.verdict.as_str().into()),
            ("out.reasons".into(), self.reasons.len().to_string()),
        ];
        for (i, r) in self.reasons.iter().enumerate() {
            fields.push((format!("out.reason.{i}"), r.clone()));
        }
        Record {
            kind: "claim".into(),
            streams: "-".into(),
            fields,
        }
    }

    /// The record's bytes after [`ZERO`].
    pub fn bytes(&self) -> Vec<u8> {
        self.record().bytes(ZERO)
    }

    /// The SHA-256 of [`Claim::bytes`] in lowercase hex.
    pub fn digest(&self) -> String {
        hex(&sha256(&self.bytes()))
    }
}

/// The names of a claim record's first ten fields, in order; its reasons follow them.
const CLAIM_NAMES: [&str; 10] = [
    "kind",
    "prev",
    "streams",
    "in.claim",
    "in.claim.bytes",
    "in.certificate",
    "in.certificate.bytes",
    "in.checker",
    "out.verdict",
    "out.reasons",
];

/// The reasons `record` is not the record of this check, empty when it is: the record of
/// `Claim::new(claim, certificate, checker, verdict, reasons)` after whatever `prev` it holds,
/// which is not judged (the chain is [`first_break`]'s). It builds no [`Claim`]. Refused as
/// [`Claim::new`] refuses the checker's name and the reasons; the shape of the verdict and a
/// record that does not read are reasons.
pub fn verify_claim(
    record: &[u8],
    claim: &[u8],
    certificate: &[u8],
    checker: &str,
    verdict: Verdict,
    reasons: &[String],
) -> Result<Vec<String>, Error> {
    // Every reason is held apart in memory, so the sum of their lengths cannot pass `usize`.
    let held = checker.len() + reasons.iter().map(String::len).sum::<usize>();
    let refused = if checker.is_empty() {
        "a checker's name is empty".to_string()
    } else if reasons.len() > MAX_REASONS {
        format!("{} reasons; at most {MAX_REASONS}", reasons.len())
    } else if held > MAX_REASON_BYTES {
        format!("{held} bytes of the checker's name and reasons; at most {MAX_REASON_BYTES}")
    } else {
        String::new()
    };
    if !refused.is_empty() {
        return Err(refuse_in(CLAIM, refused));
    }
    let written = |f: &Vec<(String, String)>| {
        f.iter()
            .flat_map(|(n, v)| field(n, v))
            .eq(record.iter().copied())
    };
    let Some(read) = fields(record).filter(written) else {
        return Ok(vec!["the record does not read in its one form".into()]);
    };
    let n = CLAIM_NAMES.len();
    let named = |(i, (name, _)): (usize, &(String, String))| match CLAIM_NAMES.get(i) {
        Some(want) => name == want,
        None => *name == format!("out.reason.{}", i - n),
    };
    if read.len() < n
        || !read.iter().enumerate().all(named)
        || read[0].1 != "claim"
        || read[2].1 != "-"
    {
        return Ok(vec!["the names, kind or streams are not a claim's".into()]);
    }
    let value = |i: usize| read[i].1.as_str();
    let mut out = Vec::new();
    for (at, name, bytes) in [(3, "claim", claim), (5, "certificate", certificate)] {
        if value(at) != hex(&sha256(bytes)) || value(at + 1) != bytes.len().to_string() {
            out.push(format!("in.{name} is not the {name}'s digest and length"));
        }
    }
    if value(7) != checker {
        out.push("in.checker is not the checker named".into());
    }
    let word = verdict.as_str();
    if value(8) != word {
        out.push(format!("out.verdict is {:?}, not {word}", value(8)));
    }
    let (r, given) = (reasons.len(), amount(reasons.len(), "reason"));
    if value(9) != r.to_string() || read.len() - n != r {
        out.push(format!("the record does not carry the {given} handed in"));
    } else {
        let changed = (0..r).filter(|&i| value(n + i) != reasons[i]);
        out.extend(changed.map(|i| format!("out.reason.{i} is not the reason handed in")));
    }
    if verdict.carries_reasons() == reasons.is_empty() {
        out.push(format!("{word} with {given} is no verdict's shape"));
    }
    Ok(out)
}

// LEDGER-SUPERSEDE

/// The most rulings of one list that carry one key.
pub const MAX_RULINGS: usize = 1 << 16;

/// A ruling (LEDGER-SUPERSEDE): for a key, a body, replacing the ruling it names by its id, or
/// none ([`ZERO`]). Its bytes hold the id of the one it replaces as `prev`, so a key's rulings are
/// linked as a ledger's records are; its id is the SHA-256 of its bytes.
///
/// # Example
///
/// ```
/// use fastwsp::measure::ledger::{in_force, Ruling, Standing, ZERO};
///
/// let first = Ruling::new("rate", ZERO, "1/4")?;
/// let next = Ruling::new("rate", &first.id(), "1/5")?;
/// let s = in_force(&[next.clone(), first.clone()], "rate")?;
/// assert_eq!(s.standing(), Standing::Chain);
/// assert_eq!(s.in_force(), Some(next.id().as_str()));
/// assert_eq!(Ruling::read(&next.bytes())?, next);
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Ruling {
    key: String,
    replaces: String,
    body: String,
}

impl Ruling {
    /// A ruling of `key` with `body` that replaces the ruling whose id is `replaces`, or
    /// [`ZERO`] for a first ruling. Refused with `OutsideDomain`: an empty key, then a `replaces`
    /// that is not 64 lowercase hex digits. A body of no bytes is not refused.
    pub fn new(key: &str, replaces: &str, body: &str) -> Result<Self, Error> {
        if key.is_empty() {
            return Err(refuse_in(RULING, "a ruling's key is empty"));
        }
        if !is_digest(replaces) {
            return Err(refuse_in(
                RULING,
                format!("replaces {replaces:?}: an id is 64 lowercase hex digits"),
            ));
        }
        Ok(Self {
            key: key.into(),
            replaces: replaces.into(),
            body: body.into(),
        })
    }

    /// The key.
    pub fn key(&self) -> &str {
        &self.key
    }

    /// The id of the ruling it replaces, or [`ZERO`].
    pub fn replaces(&self) -> &str {
        &self.replaces
    }

    /// The body.
    pub fn body(&self) -> &str {
        &self.body
    }

    /// The record of kind `ruling` with `in.key` and `in.body`, chained after the ruling it
    /// replaces: its `prev` is [`Ruling::replaces`].
    pub fn bytes(&self) -> Vec<u8> {
        Record::new(
            "ruling",
            "-",
            &[("in.key", self.key.clone()), ("in.body", self.body.clone())],
        )
        .bytes(&self.replaces)
    }

    /// The SHA-256 of [`Ruling::bytes`] in lowercase hex.
    pub fn id(&self) -> String {
        hex(&sha256(&self.bytes()))
    }

    /// The ruling whose [`Ruling::bytes`] these are. Refused with `OutsideDomain`: bytes that do
    /// not read as fields, or that read but are not those fields written in their one form; names
    /// that are not exactly `kind`, `prev`, `streams`, `in.key` and `in.body`, with the kind
    /// `ruling` and the streams `-`; then what [`Ruling::new`] refuses of the key and of `prev`.
    pub fn read(bytes: &[u8]) -> Result<Self, Error> {
        let read = fields(bytes)
            .filter(|f| {
                f.iter()
                    .flat_map(|(n, v)| field(n, v))
                    .eq(bytes.iter().copied())
            })
            .ok_or_else(|| {
                refuse_in(
                    RULING,
                    "the bytes do not read as fields written in their one form",
                )
            })?;
        let names = ["kind", "prev", "streams", "in.key", "in.body"];
        if read.len() != names.len()
            || read.iter().zip(names).any(|((n, _), want)| n != want)
            || read[0].1 != "ruling"
            || read[2].1 != "-"
        {
            return Err(refuse_in(
                RULING,
                "the bytes are not a ruling's: kind ruling, prev, streams -, in.key and in.body",
            ));
        }
        Self::new(&read[3].1, &read[1].1, &read[4].1)
    }
}

/// How a key stands in a list of rulings (LEDGER-SUPERSEDE).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Standing {
    /// No ruling carries the key.
    Absent,
    /// The key's rulings form one chain; its last is in force.
    Chain,
    /// Two or more rulings replace the same one.
    Fork,
    /// A ruling replaces one that is not in the list under the key.
    Missing,
}

impl Standing {
    /// The four standings, in the order of their words.
    pub const ALL: [Self; 4] = [Self::Absent, Self::Chain, Self::Fork, Self::Missing];

    /// The standing's word: `absent`, `chain`, `fork` or `missing`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Absent => "absent",
            Self::Chain => "chain",
            Self::Fork => "fork",
            Self::Missing => "missing",
        }
    }

    /// The standing of a word. Refused with `OutsideDomain` for any other word.
    pub fn read(word: &str) -> Result<Self, Error> {
        Self::ALL
            .into_iter()
            .find(|v| v.as_str() == word)
            .ok_or_else(|| {
                refuse_in(
                    RULINGS,
                    format!("{word:?} is no standing; the standings are absent, chain, fork and missing"),
                )
            })
    }
}

/// The answer of [`in_force`] for a key (LEDGER-SUPERSEDE): its standing, and its witness. A
/// chain lists every ruling of the key first to last, the last in force; a fork names the id two
/// or more rulings replace and those rulings, ascending; a missing link names the one ruling and
/// the id it replaces, which is not there.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Succession {
    key: String,
    standing: Standing,
    replaces: Option<String>,
    ids: Vec<String>,
}

impl Succession {
    /// A succession. Refused with `OutsideDomain`: an empty key; an id or a `replaces` that is not
    /// 64 lowercase hex digits; more than [`MAX_RULINGS`] ids; `Absent` with ids or a
    /// `replaces`; `Chain` with no id, a repeated id or a `replaces`; `Fork` with no `replaces`,
    /// fewer than two ids or ids not strictly ascending; `Missing` without exactly one id, with no
    /// `replaces` or with `replaces` [`ZERO`].
    pub fn new(
        key: &str,
        standing: Standing,
        replaces: Option<&str>,
        ids: Vec<String>,
    ) -> Result<Self, Error> {
        let refuse = |reason: &str| refuse_in(RULINGS, reason.to_string());
        if key.is_empty() {
            return Err(refuse("a succession's key is empty"));
        }
        if replaces.is_some_and(|r| !is_digest(r)) || ids.iter().any(|i| !is_digest(i)) {
            return Err(refuse("an id is 64 lowercase hex digits"));
        }
        if ids.len() > MAX_RULINGS {
            return Err(refuse_in(
                RULINGS,
                format!("{} ids; at most {MAX_RULINGS}", ids.len()),
            ));
        }
        let ascending = ids.windows(2).all(|w| w[0] < w[1]);
        let distinct = || {
            let mut sorted: Vec<&String> = ids.iter().collect();
            sorted.sort_unstable();
            sorted.windows(2).all(|w| w[0] != w[1])
        };
        let shaped = match standing {
            Standing::Absent => ids.is_empty() && replaces.is_none(),
            Standing::Chain => !ids.is_empty() && replaces.is_none() && distinct(),
            Standing::Fork => replaces.is_some() && ids.len() >= 2 && ascending,
            Standing::Missing => ids.len() == 1 && replaces.is_some_and(|r| r != ZERO),
        };
        if !shaped {
            return Err(refuse_in(
                RULINGS,
                format!(
                    "{} with {} and {} replaces is no succession's shape",
                    standing.as_str(),
                    amount(ids.len(), "id"),
                    if replaces.is_some() { "a" } else { "no" }
                ),
            ));
        }
        Ok(Self {
            key: key.into(),
            standing,
            replaces: replaces.map(str::to_string),
            ids,
        })
    }

    /// The key.
    pub fn key(&self) -> &str {
        &self.key
    }

    /// The standing.
    pub const fn standing(&self) -> Standing {
        self.standing
    }

    /// For a fork, the id both replace; for a missing link, the id that is not there.
    pub fn replaces(&self) -> Option<&str> {
        self.replaces.as_deref()
    }

    /// A chain's ids first to last; a fork's rulings, ascending; a missing link's one ruling.
    pub fn ids(&self) -> &[String] {
        &self.ids
    }

    /// The ruling in force: the last of a chain, and none for the other standings.
    pub fn in_force(&self) -> Option<&str> {
        match self.standing {
            Standing::Chain => self.ids.last().map(String::as_str),
            _ => None,
        }
    }

    /// The record of kind `succession`, its streams `-`: `in.key`, `out.standing`,
    /// `out.replaces` (an id or `-`) and `out.ids` (ids joined by commas, or `-`).
    pub fn record(&self) -> Record {
        let ids = if self.ids.is_empty() {
            "-".to_string()
        } else {
            self.ids.join(",")
        };
        Record::new(
            "succession",
            "-",
            &[
                ("in.key", self.key.clone()),
                ("out.standing", self.standing.as_str().into()),
                (
                    "out.replaces",
                    self.replaces.clone().unwrap_or_else(|| "-".into()),
                ),
                ("out.ids", ids),
            ],
        )
    }

    /// The record's bytes after [`ZERO`].
    pub fn bytes(&self) -> Vec<u8> {
        self.record().bytes(ZERO)
    }

    /// The SHA-256 of [`Succession::bytes`] in lowercase hex.
    pub fn digest(&self) -> String {
        hex(&sha256(&self.bytes()))
    }
}

/// Refusal 6 of [`in_force`] and [`verify_in_force`]: the key, and the rulings that carry it.
fn rulings_admit(rulings: &[Ruling], key: &str) -> Result<usize, Error> {
    if key.is_empty() {
        return Err(refuse_in(RULINGS, "the key is empty"));
    }
    let m = rulings.iter().filter(|r| r.key == key).count();
    if m > MAX_RULINGS {
        return Err(refuse_in(
            RULINGS,
            format!("{m} rulings carry the key; at most {MAX_RULINGS}"),
        ));
    }
    Ok(m)
}

fn digest_bytes(id: &str) -> [u8; 32] {
    let mut out = [0u8; 32];
    for (o, pair) in out.iter_mut().zip(id.as_bytes().as_chunks::<2>().0) {
        let half = |b: u8| match b {
            b'0'..=b'9' => b - b'0',
            _ => b - b'a' + 10,
        };
        *o = (half(pair[0]) << 4) | half(pair[1]);
    }
    out
}

/// A standing, what it reports as replaced, and its ids, as digests.
type Standing32 = (Standing, Option<[u8; 32]>, Vec<[u8; 32]>);

/// The standing of a set of (id, replaces) pairs, sorted by id with no repeat: the standing, what
/// it reports as replaced, and its ids. Refused where the pairs replace each other in a loop.
fn standing_of(pairs: &[([u8; 32], [u8; 32])]) -> Result<Standing32, Error> {
    if pairs.is_empty() {
        return Ok((Standing::Absent, None, Vec::new()));
    }
    // A second order, by (replaces, id), as indices.
    let mut by_replaces: Vec<u32> = (0..pairs.len() as u32).collect();
    by_replaces.sort_unstable_by_key(|&i| (pairs[i as usize].1, pairs[i as usize].0));
    let of = |i: u32| pairs[i as usize];
    if let Some(w) = by_replaces.windows(2).find(|w| of(w[0]).1 == of(w[1]).1) {
        let replaced = of(w[0]).1;
        let ids = by_replaces
            .iter()
            .map(|&i| of(i))
            .filter(|p| p.1 == replaced)
            .map(|p| p.0)
            .collect();
        return Ok((Standing::Fork, Some(replaced), ids));
    }
    let known = |id: &[u8; 32]| pairs.binary_search_by(|p| p.0.cmp(id)).is_ok();
    if let Some(p) = pairs.iter().find(|p| p.1 != [0; 32] && !known(&p.1)) {
        return Ok((Standing::Missing, Some(p.1), vec![p.0]));
    }
    // No fork and no missing link: walk from the ruling that replaces none.
    let next = |id: &[u8; 32]| {
        by_replaces
            .binary_search_by(|&i| of(i).1.cmp(id))
            .ok()
            .map(|at| of(by_replaces[at]).0)
    };
    let mut ids = Vec::with_capacity(pairs.len());
    let mut at = next(&[0; 32]);
    while let Some(id) = at {
        if ids.len() == pairs.len() {
            break;
        }
        ids.push(id);
        at = next(&id);
    }
    if ids.len() != pairs.len() {
        return Err(refuse_in(
            RULINGS,
            "the rulings replace each other in a loop",
        ));
    }
    Ok((Standing::Chain, None, ids))
}

/// How `key` stands in `rulings` (LEDGER-SUPERSEDE), a ruling given twice counted once: the
/// first of absent (no ruling carries it), a fork (two replace one id: the smallest such id,
/// [`ZERO`] first, and every ruling that replaces it, ascending), a missing link (a ruling
/// replaces an id that is not [`ZERO`] and not a ruling of the key: the smallest such ruling and
/// what it replaces) and a chain (every ruling of the key, first to last). Any order of the list,
/// and any ruling given again, gives the same answer. Refused with `OutsideDomain`: an empty key,
/// then more than [`MAX_RULINGS`] rulings carrying it, counted with repeats.
pub fn in_force(rulings: &[Ruling], key: &str) -> Result<Succession, Error> {
    let m = rulings_admit(rulings, key)?;
    let mut pairs = Vec::with_capacity(m);
    for r in rulings.iter().filter(|r| r.key == key) {
        pairs.push((sha256(&r.bytes()), digest_bytes(&r.replaces)));
    }
    pairs.sort_unstable();
    pairs.dedup_by(|a, b| a.0 == b.0);
    let (standing, replaces, ids) = standing_of(&pairs)?;
    drop(pairs);
    Succession::new(
        key,
        standing,
        replaces.map(|r| hex(&r)).as_deref(),
        ids.iter().map(hex).collect(),
    )
}

/// The reasons `succession` is not a true statement of how `key` stands in `rulings`, empty when
/// it is: for absent and a chain, every answer but [`in_force`]'s; for a fork, any two or more of
/// the rulings that replace one id; for a missing link, any ruling whose predecessor is not
/// there. It reads a ruling through [`Ruling::id`] and [`Ruling::replaces`] alone. Refused as
/// [`in_force`] refuses.
pub fn verify_in_force(
    rulings: &[Ruling],
    key: &str,
    succession: &Succession,
) -> Result<Vec<String>, Error> {
    if key.is_empty() {
        return Err(refuse_in(RULINGS, "the key is empty"));
    }
    let carried = rulings.iter().filter(|r| r.key() == key).count();
    if carried > MAX_RULINGS {
        return Err(refuse_in(
            RULINGS,
            format!("{carried} rulings carry the key; at most {MAX_RULINGS}"),
        ));
    }
    let mut seen: Vec<(String, &str)> = rulings
        .iter()
        .filter(|r| r.key() == key)
        .map(|r| (r.id(), r.replaces()))
        .collect();
    seen.sort_unstable();
    seen.dedup();
    let find = |id: &str| {
        seen.binary_search_by(|p| p.0.as_str().cmp(id))
            .ok()
            .map(|at| seen[at].1)
    };
    let mut out = Vec::new();
    if succession.key() != key {
        out.push(format!(
            "the succession is of the key {:?}",
            succession.key()
        ));
    }
    let ids = succession.ids();
    let unseen = ids.iter().filter(|i| find(i).is_none()).count();
    if unseen > 0 {
        let verb = if unseen == 1 { "is" } else { "are" };
        out.push(format!(
            "{} of the answer {verb} no ruling of the key",
            amount(unseen, "id")
        ));
    }
    match succession.standing() {
        Standing::Absent => {
            if !seen.is_empty() {
                out.push(format!(
                    "the key is carried by {}",
                    amount(seen.len(), "ruling")
                ));
            }
        }
        Standing::Chain => {
            let mut before = ZERO;
            for (i, id) in ids.iter().enumerate() {
                if find(id).is_some_and(|r| r != before) {
                    out.push(format!(
                        "the ruling at {i} does not replace the one before it"
                    ));
                }
                before = id;
            }
            if seen.len() != ids.len() {
                out.push(format!(
                    "the chain lists {} for {} of the key",
                    amount(ids.len(), "id"),
                    amount(seen.len(), "ruling")
                ));
            }
        }
        Standing::Fork | Standing::Missing => {
            let replaced = succession.replaces().unwrap_or(ZERO);
            if ids.iter().any(|id| find(id).is_some_and(|r| r != replaced)) {
                out.push("a ruling named does not replace the id given".into());
            }
            if succession.standing() == Standing::Missing && find(replaced).is_some() {
                out.push("the id given as missing is a ruling of the key".into());
            }
        }
    }
    Ok(out)
}

// LEDGER-EXPOSURE

/// The most differing arguments [`exposure`] reads.
pub const MAX_DIFFER: usize = 1 << 15;

/// The most calls times differing arguments [`exposure`] and [`verify_exposure`] read.
pub const MAX_RECOUNT: u64 = 1 << 30;

/// Whether a set of calls met the arguments where two routes differ (LEDGER-EXPOSURE).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Sight {
    /// At least one call fell where the routes differ.
    Exposed,
    /// The routes can differ, and no call fell where they do.
    Blind,
    /// The routes cannot differ: no differing argument was given.
    Nothing,
}

impl Sight {
    /// The three sights, in the order of their words.
    pub const ALL: [Self; 3] = [Self::Exposed, Self::Blind, Self::Nothing];

    /// The sight's word: `exposed`, `blind` or `nothing`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Exposed => "exposed",
            Self::Blind => "blind",
            Self::Nothing => "nothing",
        }
    }

    /// The sight of a word. Refused with `OutsideDomain` for any other word.
    pub fn read(word: &str) -> Result<Self, Error> {
        Self::ALL
            .into_iter()
            .find(|v| v.as_str() == word)
            .ok_or_else(|| {
                refuse_in(
                    EXPOSURE,
                    format!("{word:?} is no sight; the sights are exposed, blind and nothing"),
                )
            })
    }
}

/// How often a set of calls fell where two routes can differ (LEDGER-EXPOSURE): the number of
/// calls, the digests of the two lists, and one count for each differing argument, in the order
/// given. The sum, the arguments met, the sight and the share are formed from these.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::measure::ledger::{exposure, verify_exposure, Sight};
///
/// let calls = [b"a".to_vec(), b"b".to_vec(), b"a".to_vec(), b"c".to_vec()];
/// let differ = [b"a".to_vec(), b"z".to_vec()];
/// let e = exposure(&calls, &differ)?;
/// assert_eq!((e.counts(), e.exposed(), e.met()), (&[2, 0][..], 2, 1));
/// assert_eq!((e.sight(), e.share()), (Sight::Exposed, Some(Rational::new(1, 2)?)));
/// assert!(verify_exposure(&calls, &differ, &e)?.is_empty());
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Exposure {
    calls: u64,
    calls_digest: String,
    differ_digest: String,
    counts: Vec<u64>,
    exposed: u64,
}

impl Exposure {
    /// An exposure. Refused with `OutsideDomain` for a digest that is not 64 lowercase hex digits,
    /// then more than [`MAX_DIFFER`] counts; with `Overflow` where the counts' sum passes `u64`;
    /// with `OutsideDomain` where it is above `calls`.
    pub fn new(
        calls: u64,
        calls_digest: &str,
        differ_digest: &str,
        counts: Vec<u64>,
    ) -> Result<Self, Error> {
        if !is_digest(calls_digest) || !is_digest(differ_digest) {
            return Err(refuse_in(EXPOSURE, "a digest is 64 lowercase hex digits"));
        }
        if counts.len() > MAX_DIFFER {
            return Err(refuse_in(
                EXPOSURE,
                format!("{} counts; at most {MAX_DIFFER}", counts.len()),
            ));
        }
        let exposed = counts
            .iter()
            .try_fold(0u64, |s, &c| s.checked_add(c))
            .ok_or(Error::Overflow {
                operation: EXPOSURE,
            })?;
        if exposed > calls {
            return Err(refuse_in(
                EXPOSURE,
                format!(
                    "the counts sum to {exposed}, above {}",
                    amount(calls, "call")
                ),
            ));
        }
        Ok(Self {
            calls,
            calls_digest: calls_digest.into(),
            differ_digest: differ_digest.into(),
            counts,
            exposed,
        })
    }

    /// The number of calls.
    pub const fn calls(&self) -> u64 {
        self.calls
    }

    /// The digest of the calls as given.
    pub fn calls_digest(&self) -> &str {
        &self.calls_digest
    }

    /// The digest of the differing arguments as given.
    pub fn differ_digest(&self) -> &str {
        &self.differ_digest
    }

    /// One count a differing argument, in the order given.
    pub fn counts(&self) -> &[u64] {
        &self.counts
    }

    /// The sum of the counts: the calls that fell where the routes differ.
    pub const fn exposed(&self) -> u64 {
        self.exposed
    }

    /// The differing arguments met at least once.
    pub fn met(&self) -> usize {
        self.counts.iter().filter(|&&c| c > 0).count()
    }

    /// `Nothing` with no differing argument, else `Blind` when no call met one, else `Exposed`.
    pub fn sight(&self) -> Sight {
        if self.counts.is_empty() {
            Sight::Nothing
        } else if self.exposed == 0 {
            Sight::Blind
        } else {
            Sight::Exposed
        }
    }

    /// The share of calls that fell where the routes differ, exactly; none with no calls.
    pub fn share(&self) -> Option<Rational> {
        (self.calls > 0).then(|| {
            Rational::new(i128::from(self.exposed), i128::from(self.calls))
                .expect("two counts of u64 and a positive denominator always form a fraction")
        })
    }

    /// The record of kind `exposure`, its streams `-`: `in.calls`, `in.calls.digest`,
    /// `in.differ`, `in.differ.digest`, `out.sight`, `out.exposed`, `out.share` (`p/q`, or `-`
    /// with no calls), `out.met` and `out.counts` (joined by commas, or `-`).
    pub fn record(&self) -> Record {
        let counts = if self.counts.is_empty() {
            "-".to_string()
        } else {
            self.counts
                .iter()
                .map(u64::to_string)
                .collect::<Vec<_>>()
                .join(",")
        };
        Record::new(
            "exposure",
            "-",
            &[
                ("in.calls", self.calls.to_string()),
                ("in.calls.digest", self.calls_digest.clone()),
                ("in.differ", self.counts.len().to_string()),
                ("in.differ.digest", self.differ_digest.clone()),
                ("out.sight", self.sight().as_str().into()),
                ("out.exposed", self.exposed.to_string()),
                (
                    "out.share",
                    self.share().map_or_else(|| "-".into(), |s| s.to_string()),
                ),
                ("out.met", self.met().to_string()),
                ("out.counts", counts),
            ],
        )
    }

    /// The record's bytes after [`ZERO`].
    pub fn bytes(&self) -> Vec<u8> {
        self.record().bytes(ZERO)
    }

    /// The SHA-256 of [`Exposure::bytes`] in lowercase hex.
    pub fn digest(&self) -> String {
        hex(&sha256(&self.bytes()))
    }
}

/// Refusal 8 of [`exposure`] and [`verify_exposure`], but the repeat: the sizes.
fn exposure_admit(calls: &[Vec<u8>], differ: &[Vec<u8>]) -> Result<(), Error> {
    if differ.len() > MAX_DIFFER {
        return Err(refuse_in(
            EXPOSURE,
            format!("{} differing arguments; at most {MAX_DIFFER}", differ.len()),
        ));
    }
    let work = calls.len() as u128 * differ.len() as u128;
    if work > u128::from(MAX_RECOUNT) {
        return Err(refuse_in(
            EXPOSURE,
            format!(
                "{} times {}; at most {MAX_RECOUNT}",
                amount(calls.len(), "call"),
                amount(differ.len(), "differing argument")
            ),
        ));
    }
    Ok(())
}

const REPEAT: &str = "a differing argument is given twice";

/// The digest of a list of byte strings: SHA-256 of each item's `<length> LF <bytes> LF`.
fn list_digest(items: &[Vec<u8>]) -> String {
    let mut h = text::Sha256::new();
    for item in items {
        h.update(format!("{}\n", item.len()).as_bytes());
        h.update(item);
        h.update(b"\n");
    }
    hex(&h.finish())
}

/// How often `calls` fell on each of `differ`, the arguments where two routes to one result can
/// differ (LEDGER-EXPOSURE). An argument is its canonical bytes; `calls` holds one a call,
/// repeats included. Refused with `OutsideDomain`, in this order: more than [`MAX_DIFFER`]
/// differing arguments; calls times differing arguments past [`MAX_RECOUNT`]; a differing
/// argument given twice.
///
/// # Example
///
/// ```
/// use fastwsp::measure::ledger::{exposure, verify_exposure, Sight};
///
/// let calls = [b"a".to_vec(), b"b".to_vec(), b"a".to_vec(), b"c".to_vec()];
/// let differ = [b"a".to_vec(), b"z".to_vec()];
/// let e = exposure(&calls, &differ)?;
/// assert_eq!((e.counts(), e.exposed(), e.met(), e.sight()), (&[2, 0][..], 2, 1, Sight::Exposed));
/// assert_eq!(e.share().map(|s| s.to_string()).as_deref(), Some("1/2"));
/// assert!(verify_exposure(&calls, &differ, &e)?.is_empty());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn exposure(calls: &[Vec<u8>], differ: &[Vec<u8>]) -> Result<Exposure, Error> {
    exposure_admit(calls, differ)?;
    let mut order: Vec<u32> = (0..differ.len() as u32).collect();
    order.sort_unstable_by(|&a, &b| differ[a as usize].cmp(&differ[b as usize]));
    if order
        .windows(2)
        .any(|w| differ[w[0] as usize] == differ[w[1] as usize])
    {
        return Err(refuse_in(EXPOSURE, REPEAT));
    }
    let mut counts = vec![0u64; differ.len()];
    for call in calls {
        if let Ok(at) = order.binary_search_by(|&i| differ[i as usize].as_slice().cmp(call)) {
            counts[order[at] as usize] += 1;
        }
    }
    drop(order);
    Exposure::new(
        calls.len() as u64,
        &list_digest(calls),
        &list_digest(differ),
        counts,
    )
}

/// The reasons `exposure` is not what [`exposure`] gives for `calls` and `differ`, empty when it
/// is, counted by the plain method: for each differing argument, a pass over the calls. Refused as
/// [`exposure`] refuses.
pub fn verify_exposure(
    calls: &[Vec<u8>],
    differ: &[Vec<u8>],
    exposure: &Exposure,
) -> Result<Vec<String>, Error> {
    let (n, d) = (calls.len(), differ.len());
    let refused = if d > MAX_DIFFER {
        format!("{d} differing arguments; at most {MAX_DIFFER}")
    } else if n as u128 * d as u128 > u128::from(MAX_RECOUNT) {
        format!(
            "{} times {}; at most {MAX_RECOUNT}",
            amount(n, "call"),
            amount(d, "differing argument")
        )
    } else if (1..d).any(|i| differ[..i].contains(&differ[i])) {
        "a differing argument is given twice".to_string()
    } else {
        String::new()
    };
    if !refused.is_empty() {
        return Err(refuse_in(EXPOSURE, refused));
    }
    let digest = |items: &[Vec<u8>]| {
        let mut h = text::Sha256::new();
        for item in items {
            h.update(item.len().to_string().as_bytes());
            h.update(b"\n");
            h.update(item);
            h.update(b"\n");
        }
        hex(&h.finish())
    };
    let mut out = Vec::new();
    if exposure.calls() != n as u64 || exposure.calls_digest() != digest(calls) {
        out.push("the calls' number or digest is not theirs".into());
    }
    let k = exposure.counts().len();
    if k != d {
        out.push(format!(
            "{} for {}",
            amount(k, "count"),
            amount(d, "differing argument")
        ));
    }
    if exposure.differ_digest() != digest(differ) {
        out.push("the differing arguments' digest is not theirs".into());
    }
    for (i, (arg, &c)) in differ.iter().zip(exposure.counts()).enumerate() {
        let met = calls.iter().filter(|call| *call == arg).count() as u64;
        if met != c {
            out.push(format!(
                "argument {i} is met {}, not {c}",
                amount(met, "time")
            ));
        }
    }
    Ok(out)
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

#[cfg(test)]
mod claim_supersede_exposure_tests {
    use super::*;

    const A: &str = "270787297be224f1d06403db1c5bd33c79995fdb7ed414ba58f3660b3acd82f1";
    const B: &str = "51d32302b8c93e30ce48bfa3e3ca734bd47c2fe081153bc26debf9692cdc4630";
    const C: &str = "4e0d6785d4a49d16204dd5409c9ffe72605e554bc5c560a1733503d7abd326c4";
    const D: &str = "0292bb7115ad7bb7a56443556794d307393706784c2683235535cb98547d0c0f";
    const E: &str = "8b2a519d2ccc33c81644401f0d62cd7616b674987da29d8e966c0ac41f7c26d1";
    const F: &str = "61a167dc6b939351dce0f0597528675c5a2dca8a29e86c302621caa70c9ed110";
    const G: &str = "5704dc3735d02808e6ccd259632320ded3c5b85428800d194af59a25ac7e2a9b";
    const EMPTY: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";

    fn strings(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| (*s).to_string()).collect()
    }

    fn name(e: Error) -> &'static str {
        e.name()
    }

    fn rulings() -> [Ruling; 7] {
        let r = |k: &str, p: &str, b: &str| Ruling::new(k, p, b).expect("a ruling");
        [
            r("rate", ZERO, "1/4"),
            r("rate", A, "1/5"),
            r("rate", A, "1/6"),
            r("rate", B, "1/8"),
            r("other", ZERO, "x"),
            r("rate", E, "1/7"),
            r("rate", ZERO, "1/3"),
        ]
    }

    fn c2() -> Claim {
        Claim::new(
            b"every row is met",
            b"x 1/2\ngap 1/3\n",
            "lp::verify_feasible",
            Verdict::Refused,
            strings(&["row 2 is not met", "the gap is not\nabove zero"]),
        )
        .expect("a claim")
    }

    #[test]
    fn the_claim_examples_c1_to_c5_to_the_byte_and_the_digest() -> Result<(), Error> {
        let c1 = Claim::new(b"2 + 2 = 4", b"", "sum", Verdict::Holds, vec![])?;
        assert_eq!(
            c1.claim(),
            "e93dff0d1076b537cd1bd659d14bb77d5fd47db13204a227cb3cd66e81dd454c"
        );
        assert_eq!(
            (c1.claim_bytes(), c1.certificate(), c1.certificate_bytes()),
            (9, EMPTY, 0)
        );
        assert_eq!((c1.checker(), c1.verdict()), ("sum", Verdict::Holds));
        let want = format!(
            "kind 5\nclaim\nprev 64\n{ZERO}\nstreams 1\n-\nin.claim 64\n{}\nin.claim.bytes 1\n9\n\
             in.certificate 64\n{EMPTY}\nin.certificate.bytes 1\n0\nin.checker 3\nsum\n\
             out.verdict 5\nholds\nout.reasons 1\n0\n",
            c1.claim()
        );
        assert_eq!(c1.bytes(), want.as_bytes());
        assert_eq!(c1.bytes().len(), 355);
        assert_eq!(
            c1.digest(),
            "712b834b28c3c1f3eadfc220fef14df9c74a878524874b5d98723793364beec9"
        );
        let c2 = c2();
        assert_eq!(
            (c2.claim(), c2.claim_bytes()),
            (
                "bc1c0ccbcfb13a016556f41f853ee58975e1e7a5a536d592b3cba484e3d9f7de",
                16
            )
        );
        assert_eq!(
            (c2.certificate(), c2.certificate_bytes()),
            (
                "05966f46254664acb132e90b32e244c507181002bcda39a1eb06b0d332305f0e",
                14
            )
        );
        assert!(c2.bytes().ends_with(
            b"out.verdict 7\nrefused\nout.reasons 1\n2\nout.reason.0 16\nrow 2 is not met\n\
              out.reason.1 25\nthe gap is not\nabove zero\n"
        ));
        assert_eq!(c2.bytes().len(), 451);
        assert_eq!(
            c2.digest(),
            "b42f9b529e1ab1d82973943fef82c29c27aba708e37f477185c1c6df7add48ac"
        );
        let c3 = Claim::new(b"", b"", "c", Verdict::Unevaluated, strings(&["Overflow"]))?;
        assert_eq!(
            (c3.claim(), c3.certificate(), c3.claim_bytes()),
            (EMPTY, EMPTY, 0)
        );
        assert_eq!(c3.bytes().len(), 384);
        assert_eq!(
            c3.digest(),
            "ddd9203641058faa14c86558bd22bc3058a5df3669f32b5b81f3a32172a61da7"
        );
        let c4 = Claim::new(b"a shape", b"no node", "shape", Verdict::Nothing, vec![])?;
        assert_eq!(c4.bytes().len(), 359);
        assert_eq!(
            c4.digest(),
            "986019719ad9ea6800aa567ece0174565d7abd60a72b14a2d67e27486ccdf86b"
        );
        // C5: chained in a ledger, the heads; nothing new is chained (K2).
        let mut chain = Chain::new();
        let first = chain.append(&c1.record())?;
        assert_eq!(first, c1.bytes());
        assert_eq!(chain.head(), c1.digest());
        let second = chain.append(&c2.record())?;
        assert_eq!(second.len(), 451);
        assert_eq!(
            chain.head(),
            "7f075f1d4a69732a30a76c9f647d8e5d11f1cf2bbcb3281df305d047faa7fa73"
        );
        let end = chain.end()?;
        assert_eq!(
            chain.head(),
            "028ac708354e3a368a3df109e00db20d0420ffb0c3b5cf39bf0d25fd5a9ed491"
        );
        assert_eq!(first_break(&[first.clone(), second.clone(), end]), None);
        assert!(verify_claim(&first, b"2 + 2 = 4", b"", "sum", Verdict::Holds, &[])?.is_empty());
        assert!(verify_claim(
            &second,
            b"every row is met",
            b"x 1/2\ngap 1/3\n",
            "lp::verify_feasible",
            Verdict::Refused,
            c2.reasons()
        )?
        .is_empty());
        Ok(())
    }

    #[test]
    fn the_rulings_and_their_ids_and_reading_back() -> Result<(), Error> {
        let r = rulings();
        assert_eq!(
            r[0].bytes(),
            format!(
                "kind 6\nruling\nprev 64\n{ZERO}\nstreams 1\n-\nin.key 4\nrate\nin.body 3\n1/4\n"
            )
            .as_bytes()
        );
        assert_eq!(r[0].bytes().len(), 127);
        let ids: Vec<String> = r.iter().map(Ruling::id).collect();
        assert_eq!(ids, strings(&[A, B, C, D, E, F, G]));
        let back = Ruling::read(&r[1].bytes())?;
        assert_eq!(
            (back.key(), back.replaces(), back.body(), back.id()),
            ("rate", A, "1/5", B.into())
        );
        for x in &r {
            assert_eq!(&Ruling::read(&x.bytes())?, x);
        }
        let padded = String::from_utf8(r[0].bytes())
            .expect("text")
            .replace("in.body 3", "in.body 03");
        assert_eq!(
            Ruling::read(padded.as_bytes()).map_err(name),
            Err("OutsideDomain")
        );
        let c1 = Claim::new(b"2 + 2 = 4", b"", "sum", Verdict::Holds, vec![])?;
        assert_eq!(
            Ruling::read(&c1.bytes()).map_err(name),
            Err("OutsideDomain")
        );
        let cut = &r[0].bytes()[..126];
        assert_eq!(Ruling::read(cut).map_err(name), Err("OutsideDomain"));
        assert_eq!(Ruling::read(b"").map_err(name), Err("OutsideDomain"));
        Ok(())
    }

    fn standing(list: &[&Ruling], key: &str) -> Succession {
        let owned: Vec<Ruling> = list.iter().map(|r| (*r).clone()).collect();
        let s = in_force(&owned, key).expect("an answer");
        assert!(verify_in_force(&owned, key, &s)
            .expect("a check")
            .is_empty());
        s
    }

    #[test]
    fn the_succession_examples_s1_to_s8() -> Result<(), Error> {
        let r = rulings();
        let [r1, r2, r3, r4, r5, r6, r7] = &r;
        let s1 = in_force(&[], "rate")?;
        assert_eq!(
            (s1.standing(), s1.replaces(), s1.ids()),
            (Standing::Absent, None, &[][..])
        );
        assert_eq!(s1.bytes().len(), 169);
        assert_eq!(
            s1.digest(),
            "324afda2b59eeeee99b1e3264a3597da98a4796fa287cb4becfeeb3375a8bae2"
        );
        let s2 = standing(&[r1], "rate");
        assert_eq!((s2.standing(), s2.in_force()), (Standing::Chain, Some(A)));
        assert_eq!(s2.bytes().len(), 232);
        assert_eq!(
            s2.digest(),
            "b65bda66c4738fcabf9666b76b58cd0abaa4274a909962415281b27dfd0a4cbd"
        );
        for list in [&[r1, r2][..], &[r2, r1], &[r1, r2, r1]] {
            let s3 = standing(list, "rate");
            assert_eq!((s3.ids(), s3.in_force()), (&strings(&[A, B])[..], Some(B)));
            assert_eq!(
                s3.bytes(),
                format!(
                    "kind 10\nsuccession\nprev 64\n{ZERO}\nstreams 1\n-\nin.key 4\nrate\n\
                     out.standing 5\nchain\nout.replaces 1\n-\nout.ids 129\n{A},{B}\n"
                )
                .as_bytes()
            );
            assert_eq!(s3.bytes().len(), 298);
            assert_eq!(
                s3.digest(),
                "1467da4582620a8bed5c562c6a898e3a80f8d29e38e824b8452001c144427149"
            );
        }
        let s4 = standing(&[r4, r1, r2], "rate");
        assert_eq!(
            (s4.ids(), s4.in_force()),
            (&strings(&[A, B, D])[..], Some(D))
        );
        assert_eq!(s4.bytes().len(), 363);
        assert_eq!(
            s4.digest(),
            "1db28569a90556dd2f2effc0ce135f6c8f1ef142516725bdad876d9c8b80a8f3"
        );
        assert_eq!(first_break(&[r1.bytes(), r2.bytes(), r4.bytes()]), None);
        assert_eq!(first_break(&[r1.bytes(), r3.bytes(), r4.bytes()]), Some(2));
        for list in [&[r1, r2, r3][..], &[r2, r3]] {
            let s5 = standing(list, "rate");
            assert_eq!(
                (s5.standing(), s5.replaces(), s5.ids()),
                (Standing::Fork, Some(A), &strings(&[C, B])[..])
            );
            assert_eq!(s5.bytes().len(), 361);
            assert_eq!(
                s5.digest(),
                "893ff7714930bd2f2b9d6d1fa16158fcab994ce3b7cba8869446a37d7ebb6bc0"
            );
        }
        let s6 = standing(&[r2], "rate");
        assert_eq!(
            (s6.standing(), s6.replaces(), s6.ids()),
            (Standing::Missing, Some(A), &strings(&[B])[..])
        );
        assert_eq!(s6.bytes().len(), 298);
        assert_eq!(
            s6.digest(),
            "6ab5d96b7d6d2d641054a34702a819d6416c9f8fe57f2c6d400c4eb19d1979f8"
        );
        for list in [&[r1, r7][..], &[r1, r2, r3, r4, r7]] {
            let s7 = standing(list, "rate");
            assert_eq!(
                (s7.standing(), s7.replaces(), s7.ids()),
                (Standing::Fork, Some(ZERO), &strings(&[A, G])[..])
            );
            assert_eq!(s7.bytes().len(), 361);
            assert_eq!(
                s7.digest(),
                "9f74bf16e2e9660d678f992345acece2a0be71bee287f571d42fd01aceef598e"
            );
        }
        for list in [&[r1, r6, r5][..], &[r1, r2, r4, r6, r5]] {
            let s8 = standing(list, "rate");
            assert_eq!(
                (s8.standing(), s8.replaces(), s8.ids()),
                (Standing::Missing, Some(E), &strings(&[F])[..])
            );
            assert_eq!(
                s8.digest(),
                "55b59441dd55439bb7198957a5150fec6ba1b53591df4d0d116c4fe6c7e0d4f6"
            );
        }
        let other = standing(&[r1, r6, r5], "other");
        assert_eq!(
            (other.standing(), other.ids()),
            (Standing::Chain, &strings(&[E])[..])
        );
        assert_eq!(other.bytes().len(), 233);
        assert_eq!(
            other.digest(),
            "2e3b4186fffceb297e99dd2b449a4efc8d3cb0c2ec3de402d6dc83be9516be65"
        );
        Ok(())
    }

    fn bytes_of(v: &[&[u8]]) -> Vec<Vec<u8>> {
        v.iter().map(|b| b.to_vec()).collect()
    }

    #[test]
    fn the_exposure_examples_e1_to_e9() -> Result<(), Error> {
        let check = |calls: &[&[u8]], differ: &[&[u8]]| {
            let (calls, differ) = (bytes_of(calls), bytes_of(differ));
            let e = exposure(&calls, &differ).expect("an exposure");
            assert!(verify_exposure(&calls, &differ, &e)
                .expect("a check")
                .is_empty());
            e
        };
        let share = |e: &Exposure| e.share().map(|s| s.to_string());
        let e1 = check(&[b"a", b"b", b"a", b"c"], &[b"a", b"z"]);
        assert_eq!(
            (e1.counts(), e1.exposed(), e1.met(), e1.sight()),
            (&[2, 0][..], 2, 1, Sight::Exposed)
        );
        assert_eq!(share(&e1).as_deref(), Some("1/2"));
        assert_eq!(
            e1.calls_digest(),
            "62d1fccf10c694fbbd3b72efb137ab309bf1c7e9c55937a0320c590acc3a2034"
        );
        assert_eq!(
            e1.differ_digest(),
            "92fcd18aa3f6d8ae6b87b3b99ea4ca7e2ae3e8e2cdd2a2d511861a88120ad6f8"
        );
        let want = format!(
            "kind 8\nexposure\nprev 64\n{ZERO}\nstreams 1\n-\nin.calls 1\n4\nin.calls.digest 64\n{}\n\
             in.differ 1\n2\nin.differ.digest 64\n{}\nout.sight 7\nexposed\nout.exposed 1\n2\n\
             out.share 3\n1/2\nout.met 1\n1\nout.counts 3\n2,0\n",
            e1.calls_digest(),
            e1.differ_digest()
        );
        assert_eq!(e1.bytes(), want.as_bytes());
        assert_eq!(e1.bytes().len(), 378);
        assert_eq!(
            e1.digest(),
            "69b13d2705eb7ee42ebe10affa95738d14f22edc12225f07cbcdd2876f6afd30"
        );
        let e2 = check(&[b"b", b"c"], &[b"a"]);
        assert_eq!(
            (e2.counts(), share(&e2).as_deref(), e2.sight()),
            (&[0][..], Some("0"), Sight::Blind)
        );
        assert_eq!(e2.bytes().len(), 372);
        assert_eq!(
            e2.digest(),
            "085257dd59b6c2ff03a4d6e4c6c9ad128490f75626cdebc2f6b60ad9b13b58ef"
        );
        let e3 = check(&[], &[b"a"]);
        assert_eq!(
            (e3.counts(), share(&e3), e3.sight()),
            (&[0][..], None, Sight::Blind)
        );
        assert_eq!(
            e3.digest(),
            "f113157da3d7e5b510c7f4261d3566eb189f5d441b1a8684742b7ea7318bf02e"
        );
        let e4 = check(&[b"a"], &[]);
        assert_eq!(
            (e4.counts(), share(&e4).as_deref(), e4.sight()),
            (&[][..], Some("0"), Sight::Nothing)
        );
        assert_eq!(
            e4.digest(),
            "bd6e1e544f4874167b21431f4934dee8d3f8a595e76bdfb408821b21f9bdc1cd"
        );
        let e5 = check(&[], &[]);
        assert_eq!(
            (
                share(&e5),
                e5.sight(),
                e5.calls_digest(),
                e5.differ_digest()
            ),
            (None, Sight::Nothing, EMPTY, EMPTY)
        );
        assert_eq!(e5.bytes().len(), 374);
        assert_eq!(
            e5.digest(),
            "28c72421da885bbb8612b518e96499a842a211030c4f78cde7e882bf096975c8"
        );
        let e6 = check(&[b""], &[b""]);
        assert_eq!(
            (e6.counts(), share(&e6).as_deref(), e6.sight()),
            (&[1][..], Some("1"), Sight::Exposed)
        );
        assert_eq!(
            e6.digest(),
            "26ad0792851d1f8d41511498949bcce77b1eaaa1dfac613d63c02d36f1973c6a"
        );
        let e7 = exposure(&bytes_of(&[b"a"]), &bytes_of(&[b"a", b"a"]));
        assert_eq!(e7.map_err(name), Err("OutsideDomain"));
        let e8 = check(&[b"a", b"b", b"c", b"a", b"b", b"a"], &[b"c", b"a", b"b"]);
        assert_eq!(
            (e8.counts(), e8.exposed(), share(&e8).as_deref(), e8.met()),
            (&[1, 3, 2][..], 6, Some("1"), 3)
        );
        assert_eq!(
            e8.digest(),
            "3462c8673cdc226afa176d926baeecc784d9de1e17dcd2c60de7c13e5f632390"
        );
        let e9 = check(&[b"\xff\x00", b"a\n"], &[b"a\n", b"\xff\x00", b"a"]);
        assert_eq!(
            (e9.counts(), share(&e9).as_deref(), e9.met()),
            (&[1, 1, 0][..], Some("1"), 2)
        );
        assert_eq!(
            e9.digest(),
            "fbf38914ba23ff60568a4d495574495d48e62ddaa1f3b110894ab50830eed278"
        );
        Ok(())
    }

    #[test]
    fn every_refusal_by_its_variant_in_its_order() -> Result<(), Error> {
        // 1: words.
        for w in ["true", "Holds", ""] {
            assert_eq!(Verdict::read(w).map_err(name), Err("OutsideDomain"));
            assert_eq!(Standing::read(w).map_err(name), Err("OutsideDomain"));
            assert_eq!(Sight::read(w).map_err(name), Err("OutsideDomain"));
        }
        for v in Verdict::ALL {
            assert_eq!(Verdict::read(v.as_str())?, v);
        }
        for v in Standing::ALL {
            assert_eq!(Standing::read(v.as_str())?, v);
        }
        for v in Sight::ALL {
            assert_eq!(Sight::read(v.as_str())?, v);
        }
        // 2, then 3: the checker's name, the reasons, their bytes, then the verdict's shape.
        let claim = |checker: &str, verdict, reasons: Vec<String>| {
            Claim::new(b"x", b"", checker, verdict, reasons).map_err(|e| e.to_string())
        };
        let r = |n: usize, len: usize| vec!["r".repeat(len); n];
        assert!(claim("", Verdict::Holds, vec!["x".into()])
            .unwrap_err()
            .contains("empty"));
        assert!(claim("c", Verdict::Refused, r(MAX_REASONS + 1, 1))
            .unwrap_err()
            .contains("4097 reasons"));
        assert!(claim("c", Verdict::Refused, r(1, MAX_REASON_BYTES))
            .unwrap_err()
            .contains("1048577 bytes"));
        for (v, n) in [
            (Verdict::Holds, 1),
            (Verdict::Nothing, 2),
            (Verdict::Refused, 0),
            (Verdict::Unevaluated, 0),
        ] {
            assert!(claim("c", v, r(n, 1))
                .unwrap_err()
                .contains("holds and nothing carry none"));
        }
        assert!(verify_claim(b"", b"", b"", "", Verdict::Holds, &[]).is_err());
        assert!(
            verify_claim(b"", b"", b"", "c", Verdict::Refused, &r(MAX_REASONS + 1, 1)).is_err()
        );
        // The shape is a reason for the checker, not a refusal.
        assert!(!verify_claim(b"", b"", b"", "c", Verdict::Holds, &r(1, 1))?.is_empty());
        // 4: the key, then replaces.
        assert!(Ruling::new("", "-", "b")
            .unwrap_err()
            .to_string()
            .contains("key"));
        for bad in ["", "-", &ZERO[1..], &ZERO.replace('0', "A")] {
            assert_eq!(
                Ruling::new("k", bad, "b").map_err(name),
                Err("OutsideDomain")
            );
        }
        // 4a: a ruling's bytes and nothing else.
        let first = Ruling::new("rate", ZERO, "1/4")?;
        let text = String::from_utf8(first.bytes()).expect("text");
        for forged in [
            text.replace("kind 6\nruling", "kind 6\nrulinx"),
            text.replace("prev 64", "prex 64"),
            text.replace("streams 1\n-", "streams 1\n+"),
            text.replace("in.key", "in.kex"),
            text.replace("in.body", "in.bodx"),
            text.clone() + "in.more 0\n\n",
            text.replace("in.key 4\nrate\n", ""),
            text.replace("in.key 4\nrate", "in.key 0\n"),
            text.replace(
                "in.key 4\nrate\nin.body",
                "in.body 0\n\nin.key 4\nrate\nin.body",
            ),
        ] {
            assert_eq!(
                Ruling::read(forged.as_bytes()).map_err(name),
                Err("OutsideDomain"),
                "{forged:?}"
            );
        }
        let bad_prev = text.replace(ZERO, &"0".repeat(63).replace('0', "g")[..63]);
        assert_eq!(
            Ruling::read(bad_prev.as_bytes()).map_err(name),
            Err("OutsideDomain")
        );
        // 5: a succession's shape.
        let ids = |v: &[&str]| strings(v);
        let bad = [
            Succession::new("", Standing::Absent, None, vec![]),
            Succession::new("k", Standing::Chain, None, ids(&["x"])),
            Succession::new("k", Standing::Fork, Some("x"), ids(&[A, B])),
            Succession::new("k", Standing::Absent, None, ids(&[A])),
            Succession::new("k", Standing::Absent, Some(A), vec![]),
            Succession::new("k", Standing::Chain, None, vec![]),
            Succession::new("k", Standing::Chain, None, ids(&[A, A])),
            Succession::new("k", Standing::Chain, Some(ZERO), ids(&[A])),
            Succession::new("k", Standing::Fork, None, ids(&[D, A])),
            Succession::new("k", Standing::Fork, Some(A), ids(&[B])),
            Succession::new("k", Standing::Fork, Some(A), ids(&[B, A])),
            Succession::new("k", Standing::Fork, Some(A), ids(&[B, B])),
            Succession::new("k", Standing::Missing, Some(A), ids(&[B, C])),
            Succession::new("k", Standing::Missing, None, ids(&[B])),
            Succession::new("k", Standing::Missing, Some(ZERO), ids(&[B])),
            Succession::new(
                "k",
                Standing::Chain,
                None,
                vec![A.to_string(); MAX_RULINGS + 1],
            ),
        ];
        for (i, b) in bad.into_iter().enumerate() {
            assert_eq!(b.map_err(name), Err("OutsideDomain"), "case {i}");
        }
        // 6: the key, then the rulings of the key, counted with repeats.
        assert!(in_force(&[], "")
            .unwrap_err()
            .to_string()
            .contains("key is empty"));
        let many = vec![first.clone(); MAX_RULINGS + 1];
        assert!(in_force(&many, "rate")
            .unwrap_err()
            .to_string()
            .contains("65537 rulings"));
        let s = in_force(&many[..MAX_RULINGS], "rate")?;
        assert_eq!(s.ids(), &[A.to_string()][..]);
        assert!(verify_in_force(&many, "rate", &s).is_err());
        assert!(verify_in_force(&many, "", &s).is_err());
        // Rulings of another key are not counted.
        assert_eq!(in_force(&many, "other")?.standing(), Standing::Absent);
        // 7: a loop of rulings, reachable only through hand-made pairs.
        let mut pairs = vec![([1u8; 32], [2u8; 32]), ([2u8; 32], [1u8; 32])];
        pairs.sort_unstable();
        assert!(standing_of(&pairs)
            .unwrap_err()
            .to_string()
            .contains("loop"));
        let mut pairs = vec![
            ([5u8; 32], [0u8; 32]),
            ([1u8; 32], [2u8; 32]),
            ([2u8; 32], [1u8; 32]),
        ];
        pairs.sort_unstable();
        assert!(standing_of(&pairs)
            .unwrap_err()
            .to_string()
            .contains("loop"));
        // 8: the differing arguments, the product, then a repeat.
        let one = |n: usize| vec![b"a".to_vec(); n];
        let distinct = |n: usize| {
            (0..n)
                .map(|i| i.to_string().into_bytes())
                .collect::<Vec<_>>()
        };
        assert!(exposure(&[], &distinct(MAX_DIFFER + 1))
            .unwrap_err()
            .to_string()
            .contains("32769 differing"));
        assert!(exposure(&one(32_769), &distinct(MAX_DIFFER))
            .unwrap_err()
            .to_string()
            .contains("32769 calls"));
        assert!(exposure(&one(1), &one(2))
            .unwrap_err()
            .to_string()
            .contains("twice"));
        assert!(
            verify_exposure(&one(1), &one(2), &exposure(&one(1), &one(1))?)
                .unwrap_err()
                .to_string()
                .contains("twice")
        );
        let blind = exposure(&[], &distinct(MAX_DIFFER))?;
        assert_eq!(
            (blind.sight(), blind.counts().len()),
            (Sight::Blind, MAX_DIFFER)
        );
        // 9 to 11: a value's digests, its counts, their sum.
        assert!(Exposure::new(0, "", EMPTY, vec![])
            .unwrap_err()
            .to_string()
            .contains("digest"));
        assert!(Exposure::new(0, EMPTY, &EMPTY.to_uppercase(), vec![]).is_err());
        assert!(Exposure::new(0, EMPTY, EMPTY, vec![0; MAX_DIFFER + 1])
            .unwrap_err()
            .to_string()
            .contains("32769 counts"));
        assert_eq!(
            Exposure::new(u64::MAX, EMPTY, EMPTY, vec![u64::MAX, 1]).map_err(name),
            Err("Overflow")
        );
        assert!(Exposure::new(1, EMPTY, EMPTY, vec![2])
            .unwrap_err()
            .to_string()
            .contains("above"));
        Ok(())
    }

    #[test]
    fn the_extremes_at_each_cap_and_at_u64_max() -> Result<(), Error> {
        let one = vec!["r".to_string(); MAX_REASONS];
        let c = Claim::new(b"x", b"", "c", Verdict::Refused, one.clone())?;
        assert_eq!(c.reasons().len(), MAX_REASONS);
        assert!(verify_claim(&c.bytes(), b"x", b"", "c", Verdict::Refused, &one)?.is_empty());
        let long = vec!["r".repeat(MAX_REASON_BYTES - 1)];
        let c = Claim::new(b"x", b"", "c", Verdict::Unevaluated, long.clone())?;
        assert!(verify_claim(&c.bytes(), b"x", b"", "c", Verdict::Unevaluated, &long)?.is_empty());
        // A chain of 65,536 rulings of one key, and 40,000 of it joined with itself.
        let mut chain = Vec::with_capacity(MAX_RULINGS);
        let mut before = ZERO.to_string();
        for i in 0..MAX_RULINGS {
            let r = Ruling::new("rate", &before, &i.to_string())?;
            before = r.id();
            chain.push(r);
        }
        chain.reverse();
        let s = in_force(&chain, "rate")?;
        assert_eq!(
            (s.standing(), s.ids().len(), s.in_force()),
            (Standing::Chain, MAX_RULINGS, Some(before.as_str()))
        );
        assert!(verify_in_force(&chain, "rate", &s)?.is_empty());
        let mut joined = chain[..40_000].to_vec();
        joined.extend_from_slice(&chain[..40_000]);
        assert_eq!(
            in_force(&joined, "rate").map_err(name),
            Err("OutsideDomain")
        );
        // u64::MAX calls.
        let share = |calls, counts| {
            Exposure::new(calls, EMPTY, EMPTY, counts).map(|e| e.share().map(|s| s.to_string()))
        };
        assert_eq!(share(u64::MAX, vec![u64::MAX])?.as_deref(), Some("1"));
        assert_eq!(
            share(u64::MAX, vec![1])?.as_deref(),
            Some("1/18446744073709551615")
        );
        assert_eq!(
            share(u64::MAX, vec![u64::MAX - 1])?.as_deref(),
            Some("18446744073709551614/18446744073709551615")
        );
        // 1,024 calls on 1,024 differing arguments, each met once.
        let differ: Vec<Vec<u8>> = (0..1024_u32).map(|i| i.to_be_bytes().to_vec()).collect();
        let calls: Vec<Vec<u8>> = differ.iter().rev().cloned().collect();
        let e = exposure(&calls, &differ)?;
        assert_eq!(
            (
                e.exposed(),
                e.met(),
                e.share().map(|s| s.to_string()).as_deref()
            ),
            (1024, 1024, Some("1"))
        );
        assert!(verify_exposure(&calls, &differ, &e)?.is_empty());
        Ok(())
    }

    #[test]
    fn any_order_and_any_repeat_answer_alike_and_a_fork_stays_in_every_join() -> Result<(), Error> {
        let r = rulings();
        // Every set of up to three of the seven, in every order, and given twice.
        let mut sets = vec![vec![]];
        for i in 0..7 {
            sets.push(vec![i]);
            for j in 0..7 {
                if j != i {
                    sets.push(vec![i, j]);
                    for k in 0..7 {
                        if k != i && k != j {
                            sets.push(vec![i, j, k]);
                        }
                    }
                }
            }
        }
        for key in ["rate", "other"] {
            for set in &sets {
                let list: Vec<Ruling> = set.iter().map(|&i| r[i].clone()).collect();
                let mut sorted = set.clone();
                sorted.sort_unstable();
                let base: Vec<Ruling> = sorted.iter().map(|&i| r[i].clone()).collect();
                let twice: Vec<Ruling> = list.iter().chain(&list).cloned().collect();
                let answer = in_force(&base, key)?;
                assert_eq!(in_force(&list, key)?.bytes(), answer.bytes());
                assert_eq!(in_force(&twice, key)?.bytes(), answer.bytes());
                assert!(verify_in_force(&list, key, &answer)?.is_empty());
                // S3: a fork, or a key present, stays so in every join.
                for extra in &r {
                    let mut join = list.clone();
                    join.push(extra.clone());
                    let after = in_force(&join, key)?;
                    if answer.standing() == Standing::Fork {
                        assert_eq!(after.standing(), Standing::Fork);
                    }
                    if answer.standing() != Standing::Absent {
                        assert_ne!(after.standing(), Standing::Absent);
                    }
                }
            }
        }
        // X5 and X6: the calls in any order and cut anywhere.
        let calls = bytes_of(&[b"a", b"b", b"c", b"a", b"b", b"a", b"", b"q"]);
        let differ = bytes_of(&[b"c", b"a", b"", b"z"]);
        let whole = exposure(&calls, &differ)?;
        let mut turned = calls.clone();
        turned.reverse();
        let back = exposure(&turned, &differ)?;
        assert_eq!(
            (back.counts(), back.exposed()),
            (whole.counts(), whole.exposed())
        );
        assert_ne!(back.calls_digest(), whole.calls_digest());
        let mut swapped = differ.clone();
        swapped.swap(0, 3);
        let mut counts = whole.counts().to_vec();
        counts.swap(0, 3);
        assert_eq!(exposure(&calls, &swapped)?.counts(), &counts[..]);
        for cut in 0..=calls.len() {
            let (a, b) = (
                exposure(&calls[..cut], &differ)?,
                exposure(&calls[cut..], &differ)?,
            );
            let sum: Vec<u64> = a
                .counts()
                .iter()
                .zip(b.counts())
                .map(|(x, y)| x + y)
                .collect();
            assert_eq!(sum, whole.counts());
        }
        Ok(())
    }

    #[test]
    fn every_forged_value_is_found_by_its_checker() -> Result<(), Error> {
        let claims = [
            (
                b"2 + 2 = 4".to_vec(),
                b"".to_vec(),
                "sum",
                Verdict::Holds,
                vec![],
            ),
            (
                b"every row is met".to_vec(),
                b"x 1/2\ngap 1/3\n".to_vec(),
                "lp::verify_feasible",
                Verdict::Refused,
                strings(&["row 2 is not met", "the gap is not\nabove zero"]),
            ),
            (
                b"".to_vec(),
                b"".to_vec(),
                "c",
                Verdict::Unevaluated,
                strings(&["Overflow"]),
            ),
            (
                b"a shape".to_vec(),
                b"no node".to_vec(),
                "shape",
                Verdict::Nothing,
                vec![],
            ),
        ];
        let (mut refused, mut accepted) = (0, 0);
        for (claim, cert, checker, verdict, reasons) in &claims {
            let c = Claim::new(claim, cert, checker, *verdict, reasons.clone())?;
            let holds = |record: &[u8]| {
                verify_claim(record, claim, cert, checker, *verdict, reasons)
                    .expect("a check")
                    .is_empty()
            };
            let fields_of = c.record().all(ZERO);
            let write = |f: &[(String, String)]| {
                f.iter().flat_map(|(n, v)| field(n, v)).collect::<Vec<u8>>()
            };
            let mut forged: Vec<Vec<u8>> = Vec::new();
            let mut change = |i: usize, value: String| {
                let mut f = fields_of.clone();
                f[i].1 = value;
                forged.push(write(&f));
            };
            let flip = |s: &str| {
                let mut b = s.as_bytes().to_vec();
                b[0] = if b[0] == b'0' { b'1' } else { b'0' };
                String::from_utf8(b).expect("hex")
            };
            change(3, flip(&fields_of[3].1));
            change(5, flip(&fields_of[5].1));
            for at in [4, 6, 9] {
                let n: u64 = fields_of[at].1.parse().expect("a count");
                change(at, (n + 1).to_string());
                if n > 0 {
                    change(at, (n - 1).to_string());
                }
            }
            change(7, format!("{checker}x"));
            for other in Verdict::ALL.into_iter().filter(|v| v != verdict) {
                change(8, other.as_str().into());
            }
            change(0, "claims".into());
            change(2, "x@0..1".into());
            let mut f = fields_of.clone();
            f.push(("out.reason.9".into(), "more".into()));
            forged.push(write(&f));
            let mut f = fields_of.clone();
            f.swap(3, 5);
            forged.push(write(&f));
            if !reasons.is_empty() {
                let mut f = fields_of.clone();
                f.last_mut().expect("a reason").1.push('!');
                forged.push(write(&f));
                let mut f = fields_of.clone();
                f.pop();
                forged.push(write(&f));
            }
            let text = c.bytes();
            let mut padded = b"kind 05\nclaim\n".to_vec();
            padded.extend_from_slice(&text[13..]);
            forged.push(padded);
            forged.push(text[..text.len() - 1].to_vec());
            for f in &forged {
                assert!(!holds(f), "{}", String::from_utf8_lossy(f));
                refused += 1;
            }
            // Control: the same record chained elsewhere holds.
            assert!(holds(&c.record().bytes(A)));
            assert!(holds(&text));
            accepted += 2;
            // K4: a byte of the claim or the certificate changed, or one more.
            let mut more = claim.clone();
            more.push(b'.');
            assert!(!verify_claim(&text, &more, cert, checker, *verdict, reasons)?.is_empty());
            let mut more = cert.clone();
            more.push(b'.');
            assert!(!verify_claim(&text, claim, &more, checker, *verdict, reasons)?.is_empty());
        }
        assert!(refused >= 60 && accepted == 8);
        // Supersede, on a chain of three.
        let r = rulings();
        let list = vec![r[0].clone(), r[1].clone(), r[3].clone()];
        let true_answer = in_force(&list, "rate")?;
        let chain = |ids: &[&str]| {
            Succession::new("rate", Standing::Chain, None, strings(ids)).expect("a chain")
        };
        let forgeries = [
            chain(&[A, B]),
            chain(&[B, D]),
            chain(&[A, D, B]),
            chain(&[A, B, C, D]),
            chain(&[A, C, D]),
            Succession::new("rate", Standing::Absent, None, vec![])?,
            Succession::new("rate", Standing::Fork, Some(A), strings(&[C, B]))?,
            Succession::new("rate", Standing::Missing, Some(A), strings(&[B]))?,
            Succession::new("rate", Standing::Missing, Some(C), strings(&[D]))?,
            Succession::new("other", Standing::Chain, None, strings(&[A, B, D]))?,
        ];
        for f in &forgeries {
            assert!(!verify_in_force(&list, "rate", f)?.is_empty(), "{f:?}");
        }
        let mut reversed = list.clone();
        reversed.reverse();
        assert!(verify_in_force(&reversed, "rate", &true_answer)?.is_empty());
        let twice: Vec<Ruling> = list.iter().chain(&list).cloned().collect();
        assert!(verify_in_force(&twice, "rate", &true_answer)?.is_empty());
        // A fork: any two or more that replace one id are a true witness.
        let forked = vec![r[0].clone(), r[1].clone(), r[2].clone(), r[6].clone()];
        let fork = Succession::new("rate", Standing::Fork, Some(A), strings(&[C, B]))?;
        assert!(verify_in_force(&forked, "rate", &fork)?.is_empty());
        assert_ne!(in_force(&forked, "rate")?, fork);
        // Exposure.
        let calls = bytes_of(&[b"a", b"b", b"c", b"a", b"b", b"a"]);
        let differ = bytes_of(&[b"c", b"a", b"b"]);
        let e = exposure(&calls, &differ)?;
        let made = |n: u64, cd: &str, dd: &str, counts: Vec<u64>| Exposure::new(n, cd, dd, counts);
        let forged = [
            made(7, e.calls_digest(), e.differ_digest(), vec![1, 3, 2])?,
            made(5, e.calls_digest(), e.differ_digest(), vec![1, 2, 2])?,
            made(
                6,
                &flip_digest(e.calls_digest()),
                e.differ_digest(),
                vec![1, 3, 2],
            )?,
            made(
                6,
                e.calls_digest(),
                &flip_digest(e.differ_digest()),
                vec![1, 3, 2],
            )?,
            made(6, e.calls_digest(), e.differ_digest(), vec![1, 3, 1])?,
            made(6, e.calls_digest(), e.differ_digest(), vec![1, 2, 3])?,
            made(6, e.calls_digest(), e.differ_digest(), vec![1, 3])?,
        ];
        for f in &forged {
            assert!(!verify_exposure(&calls, &differ, f)?.is_empty(), "{f:?}");
        }
        let mut turned = calls.clone();
        turned.reverse();
        assert!(verify_exposure(&turned, &differ, &exposure(&turned, &differ)?)?.is_empty());
        Ok(())
    }

    fn flip_digest(d: &str) -> String {
        let mut b = d.as_bytes().to_vec();
        b[63] = if b[63] == b'0' { b'1' } else { b'0' };
        String::from_utf8(b).expect("hex")
    }

    /// The refusal of a call, as its text, or none.
    fn refusal<T>(r: Result<T, Error>) -> Option<String> {
        r.err().map(|e| e.to_string())
    }

    #[test]
    fn each_checker_refuses_as_its_method_refuses() -> Result<(), Error> {
        // Each checker writes its refusals for itself; they are the method's, word for word.
        let many = vec!["r".to_string(); MAX_REASONS + 1];
        let wide = vec!["r".repeat(MAX_REASON_BYTES)];
        for (checker, reasons) in [("", vec![]), ("c", many), ("c", wide)] {
            let made = refusal(Claim::new(
                b"x",
                b"",
                checker,
                Verdict::Refused,
                reasons.clone(),
            ));
            assert!(made.is_some());
            let checked = verify_claim(b"", b"x", b"", checker, Verdict::Refused, &reasons);
            assert_eq!(made, refusal(checked));
        }
        let first = Ruling::new("rate", ZERO, "1/4")?;
        let answer = in_force(std::slice::from_ref(&first), "rate")?;
        let crowd = vec![first.clone(); MAX_RULINGS + 1];
        for (list, key) in [(std::slice::from_ref(&first), ""), (&crowd[..], "rate")] {
            let answered = refusal(in_force(list, key));
            assert!(answered.is_some());
            assert_eq!(answered, refusal(verify_in_force(list, key, &answer)));
        }
        let arg = |i: u32| i.to_be_bytes().to_vec();
        let past: Vec<Vec<u8>> = (0..=MAX_DIFFER as u32).map(arg).collect();
        let most: Vec<Vec<u8>> = (0..MAX_DIFFER as u32).map(arg).collect();
        let (calls, twice) = (vec![arg(0); MAX_DIFFER + 1], [arg(1), arg(1)]);
        let none = exposure(&[], &[])?;
        for (calls, differ) in [
            (&[][..], &past[..]),
            (&calls[..], &most[..]),
            (&[][..], &twice[..]),
        ] {
            let answered = refusal(exposure(calls, differ));
            assert!(answered.is_some());
            assert_eq!(answered, refusal(verify_exposure(calls, differ, &none)));
        }
        Ok(())
    }

    #[test]
    fn every_reason_and_refusal_counts_in_the_singular_and_the_plural() -> Result<(), Error> {
        let [r1, r2, _, r4, ..] = rulings();
        let said = |r: Result<Vec<String>, Error>| r.map(|v| v.join("; "));
        // A ruling of the key, and an answer that names one id of no ruling of the key.
        let absent = Succession::new("rate", Standing::Absent, None, vec![])?;
        assert_eq!(
            said(verify_in_force(std::slice::from_ref(&r1), "rate", &absent))?,
            "the key is carried by 1 ruling"
        );
        let chain = Succession::new("rate", Standing::Chain, None, strings(&[A, B]))?;
        assert_eq!(
            said(verify_in_force(std::slice::from_ref(&r1), "rate", &chain))?,
            "1 id of the answer is no ruling of the key; the chain lists 2 ids for 1 ruling of the key"
        );
        let short = Succession::new("rate", Standing::Chain, None, strings(&[A]))?;
        assert_eq!(
            said(verify_in_force(&[r1, r2, r4], "rate", &short))?,
            "the chain lists 1 id for 3 rulings of the key"
        );
        let lost = Succession::new("rate", Standing::Chain, None, strings(&[C, D]))?;
        assert!(said(verify_in_force(&[], "rate", &lost))?
            .starts_with("2 ids of the answer are no ruling of the key"));
        // An argument met once, one count for two arguments, and one call below the counts.
        let (a, b) = (b"a".to_vec(), b"b".to_vec());
        let once = exposure(std::slice::from_ref(&a), std::slice::from_ref(&a))?;
        let twice = exposure(&[a.clone(), a.clone()], std::slice::from_ref(&a))?;
        assert_eq!(
            said(verify_exposure(
                &[a.clone(), a.clone()],
                std::slice::from_ref(&a),
                &once
            ))?,
            "the calls' number or digest is not theirs; argument 0 is met 2 times, not 1"
        );
        assert_eq!(
            said(verify_exposure(
                std::slice::from_ref(&a),
                std::slice::from_ref(&a),
                &twice
            ))?,
            "the calls' number or digest is not theirs; argument 0 is met 1 time, not 2"
        );
        assert!(said(verify_exposure(
            std::slice::from_ref(&a),
            &[a.clone(), b.clone()],
            &once
        ))?
        .contains("1 count for 2 differing arguments"));
        let two = exposure(std::slice::from_ref(&a), &[a.clone(), b])?;
        assert!(said(verify_exposure(
            std::slice::from_ref(&a),
            std::slice::from_ref(&a),
            &two
        ))?
        .contains("2 counts for 1 differing argument;"));
        assert_eq!(
            Exposure::new(1, EMPTY, EMPTY, vec![2])
                .unwrap_err()
                .to_string()
                .split(": ")
                .last(),
            Some("the counts sum to 2, above 1 call")
        );
        assert!(Exposure::new(3, EMPTY, EMPTY, vec![4])
            .unwrap_err()
            .to_string()
            .ends_with("above 3 calls"));
        Ok(())
    }
}
