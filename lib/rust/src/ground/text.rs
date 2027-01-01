//! `text`: one strict grammar: parse and render; text-length law.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - TEXT-GRAMMAR one strict grammar: parse and render: [`parse`], [`render`], [`Arch`], [`Statement`], [`Target`], [`Index`], [`Op`], [`Value`], [`Layout`], [`Digits`], implemented
//! - TEXT-LENGTH text-length law: [`length`], implemented
//!
//! The grammar is the notebook's (NB §10.2):
//!
//! ```text
//! arch <n0>-<n1>-…-<nL> <act1> … <actL> [layers <name1> … <nameL>]
//! <name>.W[<rows>, <columns>] <op> <value>
//! <name>.b[<rows>] <op> <value>
//! ```
//!
//! - a layer's name is `L`, a whole number from 1, then lowercase letters: `L1`, `L2a`. Without
//!   a `layers` clause the layers are `L1 … Lk`. A grown network keeps its names, and a layer
//!   that growth inserts takes a suffix after the layer it follows, so its `arch` line names its
//!   layers, in order: `arch 3-4-4-4-2 relu relu tanh linear layers L1 L2 L2a L3`. The clause is
//!   written only when the names are not `L1 … Lk`;
//! - an index is one number, or a half-open range `a:b` with either end optional;
//! - `<op>` is one of `=`, `+=`, `-=`, `*=`;
//! - `<value>` is one number for every place, or a list `[v, …]` with one number for each place,
//!   row by row;
//! - a number is an integer, a decimal or a fraction `p/q` (see [`Rational`]'s grammar).
//!
//! A network is its `arch` line followed by statements that build it from all zeros, so reading a
//! network and applying an edit are one operation. **One unreadable line refuses the whole text**,
//! and every unreadable line is reported with its number and its reason (NB §10.3). The text is
//! read as data, never run as code.

use crate::error::amount;
use crate::ground::net::{default_names, is_layer_name, Act, Address, Network, Place};
use crate::ground::num::Rational;
use crate::Error;
use std::fmt;

/// The `arch` line: the widths, input first, one activation for each layer, and the layers'
/// names.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Arch {
    /// `[n_0, n_1, …, n_L]`.
    pub widths: Vec<usize>,
    /// One activation for each of the L layers.
    pub acts: Vec<Act>,
    /// One name for each of the L layers: `L1 … Lk` unless the line names them.
    pub names: Vec<String>,
}

impl Arch {
    /// The `arch` line of a network.
    pub fn of<S: Clone>(net: &Network<S>) -> Self {
        Self {
            widths: net.widths(),
            acts: net.acts(),
            names: net.names(),
        }
    }
}

impl fmt::Display for Arch {
    /// `arch 1-2-1-2 relu relu linear`, then `layers …` when the names are not `L1 … Lk`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let widths: Vec<String> = self.widths.iter().map(usize::to_string).collect();
        write!(f, "arch {}", widths.join("-"))?;
        for a in &self.acts {
            write!(f, " {}", a.name())?;
        }
        if self.names != default_names(self.acts.len()) {
            write!(f, " layers {}", self.names.join(" "))?;
        }
        Ok(())
    }
}

/// One index: a single row or column, or a half-open range with either end optional.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Index {
    /// One row or column.
    At(usize),
    /// `a:b`, `a:`, `:b` or `:`.
    Span(Option<usize>, Option<usize>),
}

impl Index {
    /// The places it names in a dimension of size `n`, or why it names none.
    fn resolve(self, n: usize) -> Result<std::ops::Range<usize>, String> {
        let last = n.saturating_sub(1);
        match self {
            Self::At(i) if i < n => Ok(i..i + 1),
            Self::At(i) => Err(format!("index {i} is outside 0..{last}")),
            Self::Span(a, b) => {
                let (a, b) = (a.unwrap_or(0), b.unwrap_or(n));
                if a >= b {
                    Err(format!("range {a}:{b} is empty"))
                } else if b > n {
                    Err(format!("range {a}:{b} is outside 0..{last}"))
                } else {
                    Ok(a..b)
                }
            }
        }
    }
}

impl fmt::Display for Index {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::At(i) => write!(f, "{i}"),
            Self::Span(a, b) => {
                if let Some(a) = a {
                    write!(f, "{a}")?;
                }
                f.write_str(":")?;
                if let Some(b) = b {
                    write!(f, "{b}")?;
                }
                Ok(())
            }
        }
    }
}

/// What a statement writes to: a block of `W`, or a block of `b`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Target {
    /// `W[rows, columns]`.
    W(Index, Index),
    /// `b[rows]`.
    B(Index),
}

/// The operation of a statement.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Op {
    /// `=`.
    Set,
    /// `+=`.
    Add,
    /// `-=`.
    Sub,
    /// `*=`.
    Mul,
}

impl Op {
    /// Its symbol in the grammar.
    pub const fn symbol(self) -> &'static str {
        match self {
            Self::Set => "=",
            Self::Add => "+=",
            Self::Sub => "-=",
            Self::Mul => "*=",
        }
    }

    fn on(self, old: &Rational, v: &Rational) -> Result<Rational, Error> {
        match self {
            Self::Set => Ok(*v),
            Self::Add => old.checked_add(v),
            Self::Sub => old.checked_sub(v),
            Self::Mul => old.checked_mul(v),
        }
    }
}

/// The value of a statement: one number for every place, or one for each place, row by row.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Value {
    /// One number, used for every place.
    One(Rational),
    /// One number for each place.
    List(Vec<Rational>),
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::One(v) => write!(f, "{v}"),
            Self::List(vs) => {
                let vs: Vec<String> = vs.iter().map(Rational::to_string).collect();
                write!(f, "[{}]", vs.join(", "))
            }
        }
    }
}

/// One statement: `L<k>.W[rows, columns] op value` or `L<k>.b[rows] op value`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Statement {
    /// The layer's name, such as `L2`.
    pub layer: String,
    /// The block it writes to.
    pub target: Target,
    /// The operation.
    pub op: Op,
    /// The value.
    pub value: Value,
}

impl Statement {
    /// The statement that sets one weight.
    pub fn set(at: &Address, v: Rational) -> Self {
        let target = match at.place {
            Place::W { row, col } => Target::W(Index::At(row), Index::At(col)),
            Place::B { row } => Target::B(Index::At(row)),
        };
        Self {
            layer: at.layer.clone(),
            target,
            op: Op::Set,
            value: Value::One(v),
        }
    }

    /// The addresses it writes, row by row, or why it cannot be applied to this network.
    fn places(&self, net: &Network<Rational>) -> Result<Vec<Address>, String> {
        let layer = net
            .layer_index(&self.layer)
            .map(|i| &net.layers()[i])
            .ok_or_else(|| format!("there is no layer {}", self.layer))?;
        let at = |place| Address {
            layer: self.layer.clone(),
            place,
        };
        let places: Vec<Address> = match self.target {
            Target::W(r, c) => {
                let rows = r.resolve(layer.rows())?;
                let cols = c.resolve(layer.cols())?;
                rows.flat_map(|row| cols.clone().map(move |col| Place::W { row, col }))
                    .map(at)
                    .collect()
            }
            Target::B(r) => r
                .resolve(layer.rows())?
                .map(|row| at(Place::B { row }))
                .collect(),
        };
        if let Value::List(vs) = &self.value {
            if vs.len() != places.len() {
                let (v, p) = (vs.len(), places.len());
                return Err(format!("{} for {}", amount(v, "value"), amount(p, "place")));
            }
        }
        Ok(places)
    }
}

impl fmt::Display for Statement {
    /// The statement as the grammar writes it, such as `L1.W[0, :] *= -7/3`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.target {
            Target::W(r, c) => write!(f, "{}.W[{r}, {c}]", self.layer)?,
            Target::B(r) => write!(f, "{}.b[{r}]", self.layer)?,
        }
        write!(f, " {} {}", self.op.symbol(), self.value)
    }
}

/// One line read under the grammar.
enum Line {
    Blank,
    Arch(Arch),
    Statement(Statement),
}

const NOT_A_STATEMENT: &str = "not a statement";

fn read_number(token: &str) -> Result<Rational, String> {
    token.parse::<Rational>().map_err(|e| match e {
        Error::OutsideDomain { .. } => "a fraction with denominator 0".into(),
        Error::Overflow { .. } => "a number too large for 128 bits".into(),
        _ => "not a number".into(),
    })
}

fn read_count(token: &str) -> Option<usize> {
    if token.is_empty() || !token.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    token.parse().ok()
}

fn read_index(token: &str) -> Result<Index, String> {
    let token = token.trim();
    let bad = || format!("{token:?} is not an index");
    match token.split_once(':') {
        None => read_count(token).map(Index::At).ok_or_else(bad),
        Some((a, b)) => {
            let end = |s: &str| -> Result<Option<usize>, String> {
                let s = s.trim();
                if s.is_empty() {
                    Ok(None)
                } else {
                    read_count(s).map(Some).ok_or_else(bad)
                }
            };
            Ok(Index::Span(end(a)?, end(b)?))
        }
    }
}

fn read_arch(rest: &str) -> Result<Arch, String> {
    let mut words = rest.split_whitespace();
    let widths = words.next().ok_or("arch names no widths")?;
    let widths = widths
        .split('-')
        .map(|w| match read_count(w) {
            Some(0) => Err("a width of 0 has no units".to_string()),
            Some(n) => Ok(n),
            None => Err(format!("{w:?} is not a width")),
        })
        .collect::<Result<Vec<usize>, String>>()?;
    if widths.len() < 2 {
        return Err("arch needs at least two widths".into());
    }
    let acts = words
        .by_ref()
        .take_while(|w| *w != "layers")
        .map(|a| Act::from_name(a).ok_or_else(|| format!("there is no activation {a}")))
        .collect::<Result<Vec<Act>, String>>()?;
    let layers = widths.len() - 1;
    if acts.len() != layers {
        return Err(format!(
            "{} for {}",
            amount(acts.len(), "activation"),
            amount(layers, "layer")
        ));
    }
    let named: Vec<String> = words.map(str::to_string).collect();
    let names = if named.is_empty() {
        default_names(layers)
    } else {
        if named.len() != layers {
            return Err(format!(
                "{} for {}",
                amount(named.len(), "name"),
                amount(layers, "layer")
            ));
        }
        if let Some(n) = named.iter().find(|n| !is_layer_name(n)) {
            return Err(format!(
                "{n} is not a layer name: a name is L, a whole number from 1, then lowercase \
                 letters"
            ));
        }
        for (i, n) in named.iter().enumerate() {
            if named[..i].contains(n) {
                return Err(format!("two layers are named {n}"));
            }
        }
        named
    };
    widths
        .windows(2)
        .try_fold(0usize, |n, w| {
            w[0].checked_add(1)
                .and_then(|i| i.checked_mul(w[1]))
                .and_then(|p| n.checked_add(p))
        })
        .ok_or("the architecture has more weights than this machine can count")?;
    Ok(Arch {
        widths,
        acts,
        names,
    })
}

fn read_statement(line: &str) -> Result<Statement, String> {
    let (layer, rest) = line.split_once('.').ok_or(NOT_A_STATEMENT)?;
    if !is_layer_name(layer) {
        return Err(NOT_A_STATEMENT.into());
    }
    let layer = layer.to_string();
    let (is_w, rest) = match rest.as_bytes().first() {
        Some(b'W') => (true, &rest[1..]),
        Some(b'b') => (false, &rest[1..]),
        _ => return Err(NOT_A_STATEMENT.into()),
    };
    let rest = rest.strip_prefix('[').ok_or(NOT_A_STATEMENT)?;
    let (inside, rest) = rest.split_once(']').ok_or(NOT_A_STATEMENT)?;
    let parts: Vec<&str> = inside.split(',').collect();
    let rest = rest.trim_start();
    let (op, value) = [Op::Add, Op::Sub, Op::Mul, Op::Set]
        .into_iter()
        .find_map(|op| rest.strip_prefix(op.symbol()).map(|v| (op, v.trim())))
        .ok_or(NOT_A_STATEMENT)?;
    let target = match (is_w, parts.as_slice()) {
        (true, [r, c]) => Target::W(read_index(r)?, read_index(c)?),
        (true, _) => return Err("W takes a row and a column".into()),
        (false, [r]) => Target::B(read_index(r)?),
        (false, _) => return Err("b takes a row".into()),
    };
    let value = if let Some(list) = value.strip_prefix('[') {
        let list = list.strip_suffix(']').ok_or("a list is closed by ]")?;
        if list.trim().is_empty() {
            Value::List(Vec::new())
        } else {
            Value::List(
                list.split(',')
                    .map(|v| read_number(v.trim()))
                    .collect::<Result<_, _>>()?,
            )
        }
    } else {
        Value::One(read_number(value)?)
    };
    Ok(Statement {
        layer,
        target,
        op,
        value,
    })
}

fn read_line(line: &str) -> Result<Line, String> {
    let line = line.trim();
    if line.is_empty() {
        return Ok(Line::Blank);
    }
    if let Some(rest) = line.strip_prefix("arch") {
        if rest.is_empty() || rest.starts_with(char::is_whitespace) {
            return read_arch(rest).map(Line::Arch);
        }
    }
    read_statement(line).map(Line::Statement)
}

/// What a program is applied to: the zeros of its own `arch` line, a given network, or nothing
/// yet.
pub(crate) enum Base<'a> {
    /// A network text: its first line is its architecture.
    Arch,
    /// An edit: no `arch` line, applied to this network.
    Given(&'a Network<Rational>),
    /// An edit read on its own: no `arch` line, and its places are checked when it is applied.
    Free,
}

/// The statements of a text with their line numbers, and the network they start from.
type Read = (Vec<(usize, Statement)>, Option<Network<Rational>>);

/// Reads every line of a text, then checks each statement against the network it applies to.
/// Returns the statements with their line numbers and the network they start from, or every
/// unreadable line.
fn read(text: &str, base: Base<'_>) -> Result<Read, Error> {
    let mut errors = Vec::new();
    let mut statements = Vec::new();
    let mut start: Option<Network<Rational>> = match base {
        Base::Arch | Base::Free => None,
        Base::Given(net) => Some(net.clone()),
    };
    let mut first = true;
    for (i, raw) in text.lines().enumerate() {
        let n = i + 1;
        match read_line(raw) {
            Ok(Line::Blank) => continue,
            Ok(Line::Arch(arch)) => match (&base, first) {
                (Base::Arch, true) => match Network::zeros(&arch.widths, &arch.acts)
                    .and_then(|z| z.renamed(&arch.names))
                {
                    Ok(net) => start = Some(net),
                    Err(e) => errors.push((n, e.to_string())),
                },
                (Base::Arch, false) => {
                    errors.push((n, "a network has one arch line, first".into()))
                }
                (Base::Given(_) | Base::Free, _) => {
                    errors.push((n, "an edit has no arch line".into()))
                }
            },
            Ok(Line::Statement(s)) => {
                if first && matches!(base, Base::Arch) {
                    errors.push((n, "a network text begins with its arch line".into()));
                }
                statements.push((n, s));
            }
            Err(reason) => errors.push((n, reason)),
        }
        first = false;
    }
    if first && matches!(base, Base::Arch) {
        errors.push((1, "a network text begins with its arch line".into()));
    }
    if let Some(net) = &start {
        for (n, s) in &statements {
            if let Err(reason) = s.places(net) {
                errors.push((*n, reason));
            }
        }
    }
    errors.sort_by_key(|(n, _)| *n);
    if errors.is_empty() {
        Ok((statements, start))
    } else {
        Err(Error::GrammarError { errors })
    }
}

/// Applies statements that have been read and checked against `net`, in order. The whole program
/// applies, or none of it.
fn run(
    statements: &[(usize, Statement)],
    mut net: Network<Rational>,
) -> Result<Network<Rational>, Error> {
    for (n, s) in statements {
        let places = s.places(&net).map_err(|reason| Error::GrammarError {
            errors: vec![(*n, reason)],
        })?;
        for (i, at) in places.iter().enumerate() {
            let v = match &s.value {
                Value::One(v) => v,
                Value::List(vs) => &vs[i],
            };
            let new = s.op.on(net.get(at)?, v)?;
            net.set(at, new)?;
        }
    }
    Ok(net)
}

/// Reads the statements of an edit, with their line numbers. Their places are checked when the
/// edit is applied.
pub(crate) fn statements(text: &str) -> Result<Vec<(usize, Statement)>, Error> {
    read(text, Base::Free).map(|(s, _)| s)
}

/// Applies a text to `base`, or builds the network its `arch` line declares.
pub(crate) fn apply_text(text: &str, base: Base<'_>) -> Result<Network<Rational>, Error> {
    match read(text, base)? {
        (statements, Some(start)) => run(&statements, start),
        (_, None) => Err(Error::OutsideDomain {
            operation: "reading a text",
            reason: "it has no network to apply to".into(),
        }),
    }
}

/// Applies statements already read, with their line numbers, to a network.
pub(crate) fn apply_statements(
    net: &Network<Rational>,
    statements: &[(usize, Statement)],
) -> Result<Network<Rational>, Error> {
    let mut errors: Vec<(usize, String)> = statements
        .iter()
        .filter_map(|(n, s)| s.places(net).err().map(|r| (*n, r)))
        .collect();
    if !errors.is_empty() {
        errors.sort_by_key(|(n, _)| *n);
        return Err(Error::GrammarError { errors });
    }
    run(statements, net.clone())
}

/// Reads a network: its `arch` line, then statements that build it from all zeros.
///
/// One unreadable line refuses the whole text; [`Error::GrammarError`] lists every unreadable line
/// with its number and its reason. A matrix with a value too many is a count error found while
/// reading (`19 values for 18 places`), never a shape found later.
///
/// # Example
///
/// ```
/// use fastwsp::ground::text::parse;
/// let net = parse("arch 1-2-1-2 relu relu linear\nL1.W[:, :] = [1, 1]\nL1.b[:] = [-10, -11]\n\
///                  L2.W[:, :] = [1, -1]\nL2.b[:] = [0]\nL3.W[:, :] = [0, 2]\nL3.b[:] = [1, 0]")?;
/// assert_eq!(net.widths(), [1, 2, 1, 2]);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn parse(text: &str) -> Result<Network<Rational>, Error> {
    apply_text(text, Base::Arch)
}

/// How a network is written.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Layout {
    /// Two statements a layer, `W` and `b`, each with the whole list of values.
    #[default]
    Dense,
    /// One statement for each non-zero weight: layer by layer, `W` row by row, then `b`.
    Sparse,
}

impl crate::Choice for Layout {
    const OPERATION: &'static str = "rendering a network";
    const ALL: &'static [Self] = &[Self::Dense, Self::Sparse];
    const WORDS: &'static [&'static str] = &["dense", "sparse"];

    fn read(word: &str) -> Result<Self, crate::Error> {
        word.parse()
    }
}

impl std::str::FromStr for Layout {
    type Err = Error;

    /// `dense` or `sparse`.
    fn from_str(name: &str) -> Result<Self, Error> {
        match name {
            "dense" => Ok(Self::Dense),
            "sparse" => Ok(Self::Sparse),
            _ => Err(Error::OutsideDomain {
                operation: "rendering a network",
                reason: format!(
                    "there is no layout {name:?}; the layouts are \"dense\" and \"sparse\""
                ),
            }),
        }
    }
}

/// How a number is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Digits {
    /// Exactly: `p` or `p/q`.
    Exact,
    /// A decimal with at most this many digits after the point, rounded to the nearest, a half
    /// away from zero, with trailing zeros dropped.
    Fixed(u32),
}

/// `r` as a decimal with at most `d` digits after the point.
fn decimal(r: &Rational, d: u32) -> String {
    let den = r.denominator().unsigned_abs();
    let num = r.numerator().unsigned_abs();
    let mut whole = num / den;
    let mut rem = num % den;
    let mut digits = Vec::with_capacity(d as usize);
    for _ in 0..d {
        // 10·rem / den without overflow: rem < den ≤ 2^127, so acc + rem < 2^128.
        let (mut acc, mut q) = (0u128, 0u8);
        for _ in 0..10 {
            acc += rem;
            if acc >= den {
                acc -= den;
                q += 1;
            }
        }
        digits.push(q);
        rem = acc;
    }
    if rem >= den - rem {
        let mut carry = true;
        for q in digits.iter_mut().rev() {
            if *q == 9 {
                *q = 0;
            } else {
                *q += 1;
                carry = false;
                break;
            }
        }
        if carry {
            whole += 1;
        }
    }
    while digits.last() == Some(&0) {
        digits.pop();
    }
    let negative = r.numerator() < 0 && (whole != 0 || !digits.is_empty());
    let mut s = String::new();
    if negative {
        s.push('-');
    }
    s.push_str(&whole.to_string());
    if !digits.is_empty() {
        s.push('.');
        s.extend(digits.iter().map(|q| char::from(b'0' + q)));
    }
    s
}

impl From<Option<u32>> for Digits {
    /// `None` is [`Digits::Exact`]; `Some(d)` is [`Digits::Fixed`] with `d` digits.
    fn from(decimals: Option<u32>) -> Self {
        decimals.map_or(Self::Exact, Self::Fixed)
    }
}

fn number(r: &Rational, digits: Digits) -> String {
    match digits {
        Digits::Exact => r.to_string(),
        Digits::Fixed(d) => decimal(r, d),
    }
}

/// Writes a network as text: its `arch` line, then its weights.
///
/// - **Round-trip law.** `parse(render(θ, _, Digits::Exact)) == θ` for every θ whose layers are
///   named `L1 … Lk`.
/// - `Dense` writes two statements a layer, including a list of zeros; `Sparse` writes one
///   statement for each non-zero weight. Lines are joined by `\n`, with none after the last.
pub fn render(net: &Network<Rational>, layout: Layout, digits: Digits) -> String {
    let mut lines = vec![Arch::of(net).to_string()];
    match layout {
        Layout::Dense => {
            for l in net.layers() {
                let w: Vec<String> = l.w_iter().map(|v| number(v, digits)).collect();
                let b: Vec<String> = l.b_all().iter().map(|v| number(v, digits)).collect();
                lines.push(format!("{}.W[:, :] = [{}]", l.name(), w.join(", ")));
                lines.push(format!("{}.b[:] = [{}]", l.name(), b.join(", ")));
            }
        }
        Layout::Sparse => {
            for (at, v) in net.entries() {
                if *v != Rational::ZERO {
                    lines.push(format!("{at} = {}", number(v, digits)));
                }
            }
        }
    }
    lines.join("\n")
}

/// The length of a network's text, in characters: the cost of showing it (NB §9.1, §10).
///
/// # Example
///
/// ```
/// use fastwsp::ground::text::{length, parse, render, Digits, Layout};
///
/// let net = parse("arch 2-1 linear\nL1.W[:, :] = [1/2, -3]\nL1.b[:] = [0]")?;
/// let text = render(&net, Layout::Dense, Digits::Exact);
/// assert_eq!(length(&net, Layout::Dense, Digits::Exact), text.chars().count());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn length(net: &Network<Rational>, layout: Layout, digits: Digits) -> usize {
    render(net, layout, digits).chars().count()
}

// ---- Ledger fields: the crate's byte form -------------------------------------------------
//
// Every value written as bytes is ledger fields, `<name> SP <byte length> LF <value> LF`: the
// ledger's records, a task's view, a run's record, a table, a run. They live here, below every
// stratum that writes them; `measure::ledger` gives them their public names.

const K: [u32; 64] = [
    0x428a_2f98,
    0x7137_4491,
    0xb5c0_fbcf,
    0xe9b5_dba5,
    0x3956_c25b,
    0x59f1_11f1,
    0x923f_82a4,
    0xab1c_5ed5,
    0xd807_aa98,
    0x1283_5b01,
    0x2431_85be,
    0x550c_7dc3,
    0x72be_5d74,
    0x80de_b1fe,
    0x9bdc_06a7,
    0xc19b_f174,
    0xe49b_69c1,
    0xefbe_4786,
    0x0fc1_9dc6,
    0x240c_a1cc,
    0x2de9_2c6f,
    0x4a74_84aa,
    0x5cb0_a9dc,
    0x76f9_88da,
    0x983e_5152,
    0xa831_c66d,
    0xb003_27c8,
    0xbf59_7fc7,
    0xc6e0_0bf3,
    0xd5a7_9147,
    0x06ca_6351,
    0x1429_2967,
    0x27b7_0a85,
    0x2e1b_2138,
    0x4d2c_6dfc,
    0x5338_0d13,
    0x650a_7354,
    0x766a_0abb,
    0x81c2_c92e,
    0x9272_2c85,
    0xa2bf_e8a1,
    0xa81a_664b,
    0xc24b_8b70,
    0xc76c_51a3,
    0xd192_e819,
    0xd699_0624,
    0xf40e_3585,
    0x106a_a070,
    0x19a4_c116,
    0x1e37_6c08,
    0x2748_774c,
    0x34b0_bcb5,
    0x391c_0cb3,
    0x4ed8_aa4a,
    0x5b9c_ca4f,
    0x682e_6ff3,
    0x748f_82ee,
    0x78a5_636f,
    0x84c8_7814,
    0x8cc7_0208,
    0x90be_fffa,
    0xa450_6ceb,
    0xbef9_a3f7,
    0xc671_78f2,
];

/// SHA-256 (FIPS 180-4), implemented in the crate. The message's whole 64-byte blocks are read
/// where they lie, and only its tail and the padding, at most two blocks, are written out, so a
/// digest holds nothing beside the bytes it is given.
pub(crate) fn sha256(bytes: &[u8]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hasher.finish()
}

/// SHA-256 fed in pieces: the digest of the pieces one after another, as [`sha256`] gives it,
/// with nothing held but one block. A value can hash its bytes as it writes them, never holding
/// them whole.
pub(crate) struct Sha256 {
    h: [u32; 8],
    block: [u8; 64],
    filled: usize,
    len: u64,
}

impl Sha256 {
    pub(crate) const fn new() -> Self {
        Self {
            h: [
                0x6a09_e667,
                0xbb67_ae85,
                0x3c6e_f372,
                0xa54f_f53a,
                0x510e_527f,
                0x9b05_688c,
                0x1f83_d9ab,
                0x5be0_cd19,
            ],
            block: [0; 64],
            filled: 0,
            len: 0,
        }
    }

    /// The next bytes of the message.
    pub(crate) fn update(&mut self, mut bytes: &[u8]) {
        self.len = self.len.wrapping_add(bytes.len() as u64);
        if self.filled > 0 {
            let take = (64 - self.filled).min(bytes.len());
            self.block[self.filled..self.filled + take].copy_from_slice(&bytes[..take]);
            self.filled += take;
            bytes = &bytes[take..];
            if self.filled < 64 {
                return;
            }
            sha256_block(&mut self.h, &self.block);
            self.filled = 0;
        }
        let whole = bytes.len() - bytes.len() % 64;
        for block in bytes[..whole].as_chunks::<64>().0 {
            sha256_block(&mut self.h, block);
        }
        let rest = &bytes[whole..];
        self.block[..rest.len()].copy_from_slice(rest);
        self.filled = rest.len();
    }

    /// The digest: the tail, then 0x80, zeros to 56 bytes past a block's start, and the
    /// length in bits.
    pub(crate) fn finish(mut self) -> [u8; 32] {
        let mut last = [0u8; 128];
        last[..self.filled].copy_from_slice(&self.block[..self.filled]);
        last[self.filled] = 0x80;
        let end = if self.filled < 56 { 64 } else { 128 };
        last[end - 8..end].copy_from_slice(&self.len.wrapping_mul(8).to_be_bytes());
        for block in last[..end].as_chunks::<64>().0 {
            sha256_block(&mut self.h, block);
        }
        let mut out = [0u8; 32];
        for (i, word) in self.h.iter().enumerate() {
            out[4 * i..4 * i + 4].copy_from_slice(&word.to_be_bytes());
        }
        out
    }
}

/// One 64-byte block of SHA-256 into the state `h`.
pub(crate) fn sha256_block(h: &mut [u32; 8], block: &[u8]) {
    let mut w = [0u32; 64];
    for (i, word) in block.as_chunks::<4>().0.iter().enumerate() {
        w[i] = u32::from_be_bytes(*word);
    }
    for i in 16..64 {
        let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
        let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
        w[i] = w[i - 16]
            .wrapping_add(s0)
            .wrapping_add(w[i - 7])
            .wrapping_add(s1);
    }
    let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = *h;
    for (k, wi) in K.iter().zip(w) {
        let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
        let ch = (e & f) ^ (!e & g);
        let t1 = hh
            .wrapping_add(s1)
            .wrapping_add(ch)
            .wrapping_add(*k)
            .wrapping_add(wi);
        let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
        let t2 = s0.wrapping_add((a & b) ^ (a & c) ^ (b & c));
        (hh, g, f, e, d, c, b, a) = (g, f, e, d.wrapping_add(t1), c, b, a, t1.wrapping_add(t2));
    }
    for (x, y) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
        *x = x.wrapping_add(y);
    }
}

/// A digest in lowercase hex.
pub(crate) fn hex(digest: &[u8; 32]) -> String {
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

/// One field's bytes: `<name> SP <byte length> LF <value> LF`.
pub(crate) fn field(name: &str, value: &str) -> Vec<u8> {
    let mut out = format!("{name} {}\n", value.len()).into_bytes();
    out.extend_from_slice(value.as_bytes());
    out.push(b'\n');
    out
}

/// The fields of bytes written field by field, or `None` when they do not read.
pub(crate) fn fields(bytes: &[u8]) -> Option<Vec<(String, String)>> {
    let mut out = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        let space = at + bytes[at..].iter().position(|&b| b == b' ')?;
        let lf = space + bytes[space..].iter().position(|&b| b == b'\n')?;
        let name = std::str::from_utf8(&bytes[at..space]).ok()?;
        let digits = std::str::from_utf8(&bytes[space + 1..lf]).ok()?;
        if name.is_empty() || digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let n: usize = digits.parse().ok()?;
        let end = lf.checked_add(1)?.checked_add(n)?;
        if bytes.get(end) != Some(&b'\n') {
            return None;
        }
        let value = std::str::from_utf8(&bytes[lf + 1..end]).ok()?;
        out.push((name.to_string(), value.to_string()));
        at = end + 1;
    }
    Some(out)
}

/// The fields of a value's bytes, read in order: what each `read` of a value written as ledger
/// fields uses, so that every one refuses in the same words, naming the first field that does
/// not read.
pub(crate) struct Fields {
    list: Vec<(String, String)>,
    at: usize,
    operation: &'static str,
}

impl Fields {
    /// The fields of `bytes`, read for `operation`. Refused when they are not ledger fields.
    pub(crate) fn of(bytes: &[u8], operation: &'static str) -> Result<Self, Error> {
        let list = fields(bytes).ok_or(Error::OutsideDomain {
            operation,
            reason: "its bytes are not ledger fields".into(),
        })?;
        Ok(Self {
            list,
            at: 0,
            operation,
        })
    }

    /// A refusal of the bytes being read.
    pub(crate) fn unread(&self, reason: impl Into<String>) -> Error {
        Error::OutsideDomain {
            operation: self.operation,
            reason: reason.into(),
        }
    }

    /// The first field, which must be `record` with this value.
    pub(crate) fn header(&mut self, record: &str) -> Result<(), Error> {
        if self.take("record")? == record {
            Ok(())
        } else {
            Err(self.unread(format!("its first field is not `record {record}`")))
        }
    }

    /// The next field's value when it has this name.
    pub(crate) fn maybe(&mut self, name: &str) -> Option<String> {
        match self.list.get(self.at) {
            Some((n, v)) if n == name => {
                self.at += 1;
                Some(v.clone())
            }
            _ => None,
        }
    }

    /// The next field's value, which must have this name.
    pub(crate) fn take(&mut self, name: &str) -> Result<String, Error> {
        self.maybe(name)
            .ok_or_else(|| match self.list.get(self.at) {
                Some((n, _)) => {
                    self.unread(format!("field {} is `{n}` where `{name}` belongs", self.at))
                }
                None => self.unread(format!("it ends where `{name}` belongs")),
            })
    }

    /// The next field's value as a whole number.
    pub(crate) fn number<T: std::str::FromStr>(&mut self, name: &str) -> Result<T, Error> {
        let v = self.take(name)?;
        v.parse()
            .map_err(|_| self.unread(format!("`{name}` is not a whole number: {v:?}")))
    }

    /// Exact numbers joined by spaces, as `value` names them; none is the empty text.
    pub(crate) fn rationals(&self, name: &str, value: &str) -> Result<Vec<Rational>, Error> {
        if value.is_empty() {
            return Ok(Vec::new());
        }
        value
            .split(' ')
            .map(str::parse::<Rational>)
            .collect::<Result<_, _>>()
            .map_err(|_| self.unread(format!("`{name}` is not exact numbers: {value:?}")))
    }

    /// The next field's value as one exact number.
    pub(crate) fn rational(&mut self, name: &str) -> Result<Rational, Error> {
        let v = self.take(name)?;
        v.parse()
            .map_err(|_| self.unread(format!("`{name}` is not an exact number: {v:?}")))
    }

    /// The next field's value as `yes` or `no`.
    pub(crate) fn truth(&mut self, name: &str) -> Result<bool, Error> {
        match self.take(name)?.as_str() {
            "yes" => Ok(true),
            "no" => Ok(false),
            v => Err(self.unread(format!("`{name}` is not yes or no: {v:?}"))),
        }
    }

    /// The next field's value as a network in its grammar.
    pub(crate) fn network(&mut self, name: &str) -> Result<Network<Rational>, Error> {
        let v = self.take(name)?;
        parse(&v).map_err(|_| self.unread(format!("`{name}` is not a network")))
    }

    /// The place of the next field, for a refusal that names it.
    pub(crate) const fn at(&self) -> usize {
        self.at
    }

    /// The name of the next field, if any is left.
    pub(crate) fn next(&self) -> Option<&str> {
        self.list.get(self.at).map(|(n, _)| n.as_str())
    }

    /// Refused when a field is left after the last one the value holds.
    pub(crate) fn end(&self) -> Result<(), Error> {
        match self.next() {
            Some(n) => {
                Err(self.unread(format!("field {} is `{n}` where the end belongs", self.at)))
            }
            None => Ok(()),
        }
    }

    /// Refused when the value read does not write back to the bytes it was read from.
    pub(crate) fn written_back(&self, read: &[u8], bytes: &[u8]) -> Result<(), Error> {
        if read == bytes {
            Ok(())
        } else {
            Err(self.unread("it does not write back to the same bytes"))
        }
    }
}

/// A truth value as a field writes it: `yes` or `no`.
pub(crate) const fn truth(value: bool) -> &'static str {
    if value {
        "yes"
    } else {
        "no"
    }
}

/// Exact numbers as a field writes them: joined by spaces, none being the empty text.
pub(crate) fn joined(values: &[Rational]) -> String {
    values
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_operation_reads_and_writes_as_its_symbol() {
        let ops = [Op::Set, Op::Add, Op::Sub, Op::Mul];
        assert_eq!(ops.map(Op::symbol), ["=", "+=", "-=", "*="]);
        for op in ops {
            let line = format!("L1.b[0] {} 3/4", op.symbol());
            let read = statements(&line).unwrap();
            assert_eq!(read.len(), 1, "{line}");
            assert_eq!((read[0].1.op, read[0].1.to_string()), (op, line));
        }
    }

    /// The round-trip law at i128's ends: a network holding −2^127, 2^127 − 1 and their
    /// quotients reads back from its text, dense and sparse.
    #[test]
    fn a_network_at_the_ends_of_i128_reads_back_from_its_text() {
        use crate::ground::seed::Seed;
        let ends = [i128::MIN, i128::MAX, i128::MIN + 1, -1, 1];
        for s in 0..8 {
            let net = Network::random(
                &[2, 3, 2],
                Seed(s),
                Some(&ends),
                Some(&[1, 3, i128::MAX]),
                None,
            )
            .unwrap();
            for layout in [Layout::Dense, Layout::Sparse] {
                assert_eq!(parse(&render(&net, layout, Digits::Exact)).unwrap(), net);
            }
        }
    }

    #[test]
    fn the_arch_line_may_name_the_layers() {
        let named = "arch 1-1-2-1 linear relu linear layers L1 L1a L1b\n\
                     L1.W[:, :] = [1]\nL1a.W[:, :] = [1, -1]\nL1b.W[:, :] = [1, -1]";
        let net = parse(named).unwrap();
        assert_eq!(net.names(), ["L1", "L1a", "L1b"]);
        assert!(render(&net, Layout::Dense, Digits::Exact)
            .starts_with("arch 1-1-2-1 linear relu linear layers L1 L1a L1b\n"));
        assert_eq!(
            parse(&render(&net, Layout::Sparse, Digits::Exact)).unwrap(),
            net
        );
        // A clause equal to L1 … Lk is read, and never written.
        let plain = parse("arch 1-1-1 relu linear layers L1 L2\nL1.W[:, :] = [1]").unwrap();
        assert_eq!(
            plain,
            parse("arch 1-1-1 relu linear\nL1.W[:, :] = [1]").unwrap()
        );
        assert!(
            render(&plain, Layout::Dense, Digits::Exact).starts_with("arch 1-1-1 relu linear\n")
        );
        // An address names the layer, so L2 after an inserted layer is still L2.
        let gap = parse("arch 1-1-1 relu linear layers L1 L3\nL3.W[0, 0] = 2").unwrap();
        assert_eq!(gap.weights_of(Some("L3")).unwrap()[0], Rational::integer(2));
        let reasons = |t: &str| match parse(t) {
            Err(Error::GrammarError { errors }) => errors,
            other => panic!("{other:?}"),
        };
        assert_eq!(
            reasons("arch 1-1-1 relu linear layers L1"),
            [(1, "1 name for 2 layers".to_string())]
        );
        assert_eq!(
            reasons("arch 1-1-1 relu linear layers L1 L1"),
            [(1, "two layers are named L1".to_string())]
        );
        assert!(reasons("arch 1-1-1 relu linear layers L1 L2A")[0]
            .1
            .contains("L2A is not a layer name"));
        assert!(reasons("arch 1-1-1 relu linear layers L1 L02")[0]
            .1
            .contains("L02 is not a layer name"));
        assert!(reasons("arch 1-1-1 relu linear layers L1 X")[0]
            .1
            .contains("X is not a layer name"));
        assert_eq!(reasons("arch 1-1 linear\nL1a.W[0, 0] = 1")[0].0, 2);
    }

    const D1: &str = "arch 1-2-1-2 relu relu linear\nL1.W[:, :] = [1, 1]\nL1.b[:] = [-10, -11]\n\
                      L2.W[:, :] = [1, -1]\nL2.b[:] = [0]\nL3.W[:, :] = [0, 2]\nL3.b[:] = [1, 0]";

    fn q(n: i128, d: i128) -> Rational {
        Rational::new(n, d).unwrap()
    }

    fn errors(e: Error) -> Vec<(usize, String)> {
        match e {
            Error::GrammarError { errors } => errors,
            other => panic!("not a grammar error: {other}"),
        }
    }

    #[test]
    fn the_d1_text_reads_and_writes_back_character_for_character() {
        let net = parse(D1).unwrap();
        assert_eq!(render(&net, Layout::Dense, Digits::Exact), D1);
        assert_eq!(length(&net, Layout::Dense, Digits::Exact), 142);
        assert_eq!(length(&net, Layout::Sparse, Digits::Exact), 145);
        let sparse = render(&net, Layout::Sparse, Digits::Exact);
        assert_eq!(parse(&sparse).unwrap(), net);
        assert!(sparse.contains("\nL3.W[1, 0] = 2\nL3.b[0] = 1"));
    }

    #[test]
    fn the_ten_refused_lines_of_the_notebook() {
        let base =
            parse("arch 3-4-4-3 relu relu linear\nL1.W[:, :] = 1\nL2.W[:, :] = 1\nL3.W[:, :] = 1")
                .unwrap();
        let lines = [
            ("L9.b[0] = 1", "there is no layer L9"),
            ("L3.b[7] = 1", "index 7 is outside 0..2"),
            ("L1.W[0, 0:2] = [1, 2, 3]", "3 values for 2 places"),
            ("L1.W[0] = 1", "W takes a row and a column"),
            ("L1.b[0] = nan", "not a number"),
            ("L1.b[0] = 1e9", "not a number"),
            ("L1.b[0] = 1/0", "a fraction with denominator 0"),
            ("L1.b[0] := 1", "not a statement"),
            ("L1.W[2:2, 0] = 1", "range 2:2 is empty"),
            ("import os", "not a statement"),
        ];
        let text: Vec<&str> = lines.iter().map(|(l, _)| *l).collect();
        let got = errors(apply_text(&text.join("\n"), Base::Given(&base)).unwrap_err());
        let want: Vec<(usize, String)> = lines
            .iter()
            .enumerate()
            .map(|(i, (_, r))| (i + 1, r.to_string()))
            .collect();
        assert_eq!(got, want);
    }

    #[test]
    fn one_bad_line_refuses_the_whole_program() {
        let net = parse(D1).unwrap();
        let e = apply_text("L3.b[0] = 5\nthis is not a statement", Base::Given(&net)).unwrap_err();
        assert_eq!(errors(e), [(2, "not a statement".to_string())]);
    }

    #[test]
    fn a_value_too_many_is_a_count_error() {
        let text = D1.replace("L2.W[:, :] = [", "L2.W[:, :] = [0, ");
        let e = parse(&text).unwrap_err();
        assert_eq!(errors(e), [(4, "3 values for 2 places".to_string())]);
    }

    #[test]
    fn a_network_text_begins_with_its_arch_line_and_an_edit_has_none() {
        assert_eq!(
            errors(parse("L1.b[0] = 1").unwrap_err()),
            [(1, "a network text begins with its arch line".to_string())]
        );
        assert_eq!(
            errors(parse("").unwrap_err()),
            [(1, "a network text begins with its arch line".to_string())]
        );
        let net = parse(D1).unwrap();
        assert_eq!(
            errors(apply_text("arch 1-1 linear", Base::Given(&net)).unwrap_err()),
            [(1, "an edit has no arch line".to_string())]
        );
        for (arch, reason) in [
            ("arch 1-0-1 relu linear", "a width of 0 has no units"),
            ("arch 2 linear", "arch needs at least two widths"),
            ("arch 1-2 relu linear", "2 activations for 1 layer"),
            ("arch 1-2 sigmoid", "there is no activation sigmoid"),
        ] {
            assert_eq!(errors(parse(arch).unwrap_err()), [(1, reason.to_string())]);
        }
    }

    #[test]
    fn operations_ranges_and_broadcast() {
        let net = parse(
            "arch 2-3-1 relu linear\nL1.W[:, :] = 1\nL1.W[1:, 1] += [1/2, 2]\nL1.b[:2] -= 3\n\
             L2.W[0, :] = [1, 2, 3]\nL2.W[:, 1:] *= -1",
        )
        .unwrap();
        let l1 = &net.layers()[0];
        let one = q(1, 1);
        assert_eq!(l1.w_all(), [one, one, one, q(3, 2), one, q(3, 1)]);
        assert_eq!(l1.b_all(), [q(-3, 1), q(-3, 1), q(0, 1)]);
        assert_eq!(net.layers()[1].w_all(), [q(1, 1), q(-2, 1), q(-3, 1)]);
    }

    #[test]
    fn decimals_round_to_the_nearest_with_trailing_zeros_dropped() {
        for (n, d, places, want) in [
            (1, 7, 3, "0.143"),
            (-1, 7, 3, "-0.143"),
            (5, 2, 3, "2.5"),
            (1, 2000, 3, "0.001"),
            (-1, 2001, 3, "0"),
            (999, 1000, 2, "1"),
            (-3, 1, 0, "-3"),
            (2, 3, 0, "1"),
        ] {
            assert_eq!(decimal(&q(n, d), places), want, "{n}/{d} at {places}");
        }
        let net = parse("arch 1-1 linear\nL1.W[0, 0] = 1/7\nL1.b[0] = -6/7").unwrap();
        let back = parse(&render(&net, Layout::Dense, Digits::Fixed(3))).unwrap();
        assert_eq!(back.weights(), [q(143, 1000), q(-857, 1000)]);
    }

    #[test]
    fn whitespace_between_tokens_and_blank_lines_are_read() {
        let a = parse("arch 1-1 linear\n\n  L1.W[ 0 , 0 ]=[ 3/2 ]  \nL1.b[0]+= 1\n").unwrap();
        assert_eq!(a.weights(), [q(3, 2), q(1, 1)]);
    }

    #[test]
    fn a_statement_writes_back_as_it_was_written() {
        for line in [
            "L1.W[0:2, :] += [1, -1/2]",
            "L2.b[1:] *= -7/3",
            "L1.W[:1, 0] = []",
        ] {
            let read = statements(line).unwrap();
            assert_eq!(read.len(), 1);
            assert_eq!(read[0].1.to_string(), line);
        }
    }

    #[test]
    fn a_statement_that_does_not_read_is_refused_with_its_reason() {
        let net = parse(D1).unwrap();
        for (text, reason) in [
            ("L1.W[0:9, 0] = 1", "range 0:9 is outside 0..1"),
            (
                "L1.W[0, 0] = 1701411834604692317316873037158841057280",
                "a number too large for 128 bits",
            ),
            ("x1.W[0, 0] = 1", "not a statement"),
            ("L1.c[0] = 1", "not a statement"),
            ("archer", "not a statement"),
            ("L1.b[0, 0] = 1", "b takes a row"),
            ("L1.W[:, 0] = []", "0 values for 2 places"),
        ] {
            let refused = apply_text(text, Base::Given(&net)).unwrap_err();
            assert_eq!(errors(refused), [(1, reason.to_string())], "{text}");
        }
    }

    #[test]
    fn an_arch_line_that_does_not_read_is_refused_with_its_reason() {
        for (text, line, reason) in [
            ("arch 1-x-1 relu linear", 1, "\"x\" is not a width"),
            ("arch 1--1 relu linear", 1, "\"\" is not a width"),
            (
                "arch 1-1 linear\narch 1-1 linear",
                2,
                "a network has one arch line, first",
            ),
        ] {
            let refused = parse(text).unwrap_err();
            assert_eq!(errors(refused), [(line, reason.to_string())], "{text}");
        }
    }

    #[test]
    fn a_layout_is_dense_or_sparse_and_digits_are_exact_or_fixed() {
        assert_eq!("dense".parse::<Layout>(), Ok(Layout::Dense));
        assert_eq!("sparse".parse::<Layout>(), Ok(Layout::Sparse));
        let reason = "there is no layout \"tight\"; the layouts are \"dense\" and \"sparse\"";
        assert_eq!(
            "tight".parse::<Layout>(),
            Err(Error::OutsideDomain {
                operation: "rendering a network",
                reason: reason.into(),
            })
        );
        assert_eq!(Digits::from(None), Digits::Exact);
        assert_eq!(Digits::from(Some(3)), Digits::Fixed(3));
    }
}
