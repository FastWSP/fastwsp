//! The binding of `fastwsp::ground::pattern`.

use super::{refused, Count};
use fastwsp::ground::pattern;
use pyo3::prelude::*;
use pyo3::types::{PyByteArray, PyBytes, PyString, PyTuple};

/// A text of symbols: `bytes` or a `bytearray`, each byte its own symbol, or a sequence of whole
/// numbers from 0 to 2^32 − 1, each read as a count is. `bytes` crosses with no copy. A `str` is
/// not a text: its characters are handed in as their numbers.
pub(crate) enum PatternText<'py> {
    Bytes(Bound<'py, PyBytes>),
    Array(Vec<u8>),
    Numbers(Vec<u32>),
}

impl<'py> FromPyObject<'_, 'py> for PatternText<'py> {
    type Error = PyErr;

    fn extract(ob: pyo3::Borrowed<'_, 'py, PyAny>) -> PyResult<Self> {
        if let Ok(bytes) = ob.cast::<PyBytes>() {
            return Ok(Self::Bytes(bytes.to_owned()));
        }
        if let Ok(array) = ob.cast::<PyByteArray>() {
            return Ok(Self::Array(array.to_vec()));
        }
        if ob.is_instance_of::<PyString>() {
            return Err(refused(fastwsp::Error::OutsideDomain {
                operation: "a text",
                reason: "a str is not a text of symbols: give bytes, a bytearray or a sequence of \
                         whole numbers"
                    .into(),
            }));
        }
        let numbers: Vec<Count<u32>> = ob.extract()?;
        Ok(Self::Numbers(numbers.into_iter().map(|n| n.0).collect()))
    }
}

impl PatternText<'_> {
    /// The answer of `bytes` or of `numbers` for the symbols of the text, as they arrived.
    fn on_symbols<R>(
        &self,
        bytes: impl FnOnce(&[u8]) -> R,
        numbers: impl FnOnce(&[u32]) -> R,
    ) -> R {
        match self {
            Self::Bytes(text) => bytes(text.as_bytes()),
            Self::Array(text) => bytes(text),
            Self::Numbers(text) => numbers(text),
        }
    }
}

/// The inner patterns of a list of parts.
fn pattern_parts(parts: &[PyRef<'_, PyPattern>]) -> Vec<pattern::Pattern> {
    parts.iter().map(|p| p.0.clone()).collect()
}

/// A regular pattern over symbols, with intersection and complement (PATTERN-DERIVATIVE), always
/// in one normal form, so that equal patterns have equal bytes. Made by `Pattern.nothing()`,
/// `Pattern.empty()`, `Pattern.symbols(ranges)` (one symbol in one of the inclusive ranges, pairs
/// of whole numbers), `Pattern.seq(parts)`, `Pattern.alt(parts)`, `Pattern.both(parts)`,
/// `complement()` and `star()`, or `Pattern.read(text)`; at most 256 nodes. `kind`, `parts`,
/// `ranges`, `nodes` and `nullable` read it; `derivative(symbol)` is the pattern of what may
/// follow the symbol; `text()`, `bytes()` and `digest()` write it.
#[pyclass(frozen, eq, hash, module = "fastwsp.ground.pattern", name = "Pattern")]
#[derive(PartialEq, Eq, Hash)]
pub(crate) struct PyPattern(pub(crate) pattern::Pattern);

/// The class of a Rust pattern, so another binding takes a pattern without a class of its own.
pub(crate) fn pattern_class(value: pattern::Pattern) -> PyPattern {
    PyPattern(value)
}

#[pymethods]
impl PyPattern {
    /// The pattern that matches no sequence: `none`.
    #[staticmethod]
    fn nothing() -> Self {
        pattern_class(pattern::Pattern::nothing())
    }

    /// The pattern that matches the empty sequence and no other: `empty`.
    #[staticmethod]
    fn empty() -> Self {
        pattern_class(pattern::Pattern::empty())
    }

    /// One symbol that lies in one of the inclusive `ranges`, pairs `(lo, hi)` in any order: sorted
    /// and merged; none gives `none`. Refused with `OutsideDomain`: more than 512 ranges, then a
    /// range with `lo > hi`.
    #[staticmethod]
    fn symbols(ranges: Vec<(Count<u32>, Count<u32>)>) -> PyResult<Self> {
        let ranges: Vec<(u32, u32)> = ranges.into_iter().map(|(lo, hi)| (lo.0, hi.0)).collect();
        pattern::Pattern::symbols(&ranges)
            .map(pattern_class)
            .map_err(refused)
    }

    /// Each part in turn; no part gives `empty`. Refused with `OutsideDomain` past 256 nodes.
    #[staticmethod]
    fn seq(parts: Vec<PyRef<'_, PyPattern>>) -> PyResult<Self> {
        pattern::Pattern::seq(&pattern_parts(&parts))
            .map(pattern_class)
            .map_err(refused)
    }

    /// At least one part ("or"); no part gives `none`. Refused with `OutsideDomain` past 256 nodes.
    #[staticmethod]
    fn alt(parts: Vec<PyRef<'_, PyPattern>>) -> PyResult<Self> {
        pattern::Pattern::alt(&pattern_parts(&parts))
            .map(pattern_class)
            .map_err(refused)
    }

    /// Every part ("and"); no part gives every sequence. Refused with `OutsideDomain` past 256
    /// nodes.
    #[staticmethod]
    fn both(parts: Vec<PyRef<'_, PyPattern>>) -> PyResult<Self> {
        pattern::Pattern::both(&pattern_parts(&parts))
            .map(pattern_class)
            .map_err(refused)
    }

    /// Every sequence it does not match ("not"). Refused with `OutsideDomain` past 256 nodes.
    fn complement(&self) -> PyResult<Self> {
        self.0.complement().map(pattern_class).map_err(refused)
    }

    /// Zero or more times. Refused with `OutsideDomain` past 256 nodes.
    fn star(&self) -> PyResult<Self> {
        self.0.star().map(pattern_class).map_err(refused)
    }

    /// The word of its top node: `none`, `empty`, `class`, `seq`, `alt`, `both`, `not` or `star`.
    #[getter]
    fn kind(&self) -> &'static str {
        self.0.kind().as_str()
    }

    /// The members of a `seq`, an `alt` or a `both`, the operand of a `not` or a `star`, as a
    /// tuple; empty for the others.
    #[getter]
    fn parts<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        PyTuple::new(py, self.0.parts().iter().map(|p| pattern_class(p.clone())))
    }

    /// The ranges of a class, increasing and merged, as a tuple of pairs; empty for the others.
    #[getter]
    fn ranges<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        PyTuple::new(py, self.0.ranges().iter().copied())
    }

    /// How many nodes it has.
    #[getter]
    fn nodes(&self) -> usize {
        self.0.nodes()
    }

    /// Whether it matches the empty sequence.
    #[getter]
    fn nullable(&self) -> bool {
        self.0.nullable()
    }

    /// The pattern that matches `w` exactly when this one matches `symbol` followed by `w`.
    /// Refused with `OutsideDomain` past 256 nodes.
    fn derivative(&self, symbol: Count<u32>) -> PyResult<Self> {
        self.0
            .derivative(symbol.0)
            .map(pattern_class)
            .map_err(refused)
    }

    /// Its text: the line `pattern`, then one line a node, the parts before the node that joins
    /// them.
    fn text(&self) -> String {
        self.0.text()
    }

    /// Its bytes: its text, UTF-8.
    fn bytes<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &self.0.bytes())
    }

    /// The SHA-256 of `bytes()`, in hex.
    fn digest(&self) -> String {
        self.0.digest()
    }

    /// The pattern whose canonical text this is. Refused with `OutsideDomain` past 256 node lines
    /// or a class line of more than 512 ranges, and with `GrammarError`, its lines named, for any
    /// other text.
    #[staticmethod]
    fn read(text: &str) -> PyResult<Self> {
        pattern::Pattern::read(text)
            .map(pattern_class)
            .map_err(refused)
    }

    fn __repr__(&self) -> String {
        format!(
            "Pattern(kind={}, nodes={})",
            self.0.kind().as_str(),
            self.0.nodes()
        )
    }
}

/// The derivatives of one pattern as a table (PATTERN-DERIVATIVE): `Automaton.compile(pattern,
/// budget)` makes it. `pattern`, `states` and `cuts` (the least symbol of each letter) read it; `letter`,
/// `next`, `accepts` and `alive` read its table; `matches(text)`, `dead_at(text)`,
/// `longest(text, start)` and `spans(text, budget)` run it on a text; `text()`, `bytes()` and
/// `digest()` write it.
#[pyclass(frozen, eq, module = "fastwsp.ground.pattern", name = "Automaton")]
#[derive(PartialEq, Eq)]
pub(crate) struct PyAutomaton(pub(crate) pattern::Automaton);

/// The class of a Rust automaton, so another binding takes an automaton without a class of its
/// own.
pub(crate) fn automaton_class(value: pattern::Automaton) -> PyAutomaton {
    PyAutomaton(value)
}

#[pymethods]
impl PyAutomaton {
    /// The automaton of `pattern`, under a budget of `budget` states. Refused with
    /// `OutsideDomain`: a budget above 4,096, then more than 1,024 letters; with `BudgetSpent`: a
    /// budget of 0, or more states than the budget; with `OutsideDomain` where a state's pattern
    /// passes 256 nodes.
    #[staticmethod]
    fn compile(pattern: &PyPattern, budget: Count<u32>) -> PyResult<Self> {
        pattern::Automaton::compile(&pattern.0, budget.0)
            .map(automaton_class)
            .map_err(refused)
    }

    /// The pattern it was made from, its state 0.
    #[getter]
    fn pattern(&self) -> PyPattern {
        pattern_class(self.0.pattern().clone())
    }

    /// How many states it has.
    #[getter]
    fn states(&self) -> u32 {
        self.0.states()
    }

    /// The least symbol of each letter, increasing, the first 0, as a tuple.
    #[getter]
    fn cuts<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        PyTuple::new(py, self.0.cuts())
    }

    /// The letter of `symbol`: the index of the largest cut at or below it.
    fn letter(&self, symbol: Count<u32>) -> u32 {
        self.0.letter(symbol.0)
    }

    /// The state `state` goes to by `letter`. Refused with `OutsideDomain`: a state it does not
    /// have, then a letter it does not have.
    fn next(&self, state: Count<u32>, letter: Count<u32>) -> PyResult<u32> {
        self.0.next(state.0, letter.0).map_err(refused)
    }

    /// Whether `state`'s pattern matches the empty sequence. Refused with `OutsideDomain` for a
    /// state it does not have.
    fn accepts(&self, state: Count<u32>) -> PyResult<bool> {
        self.0.accepts(state.0).map_err(refused)
    }

    /// Whether an accepting state is reached from `state`. Refused with `OutsideDomain` for a
    /// state it does not have.
    fn alive(&self, state: Count<u32>) -> PyResult<bool> {
        self.0.alive(state.0).map_err(refused)
    }

    /// Whether the pattern matches the whole `text`.
    fn matches(&self, text: PatternText<'_>) -> bool {
        text.on_symbols(|t| self.0.matches(t), |t| self.0.matches(t))
    }

    /// The fewest symbols of `text` after which no match can be completed, or `None` where every
    /// beginning of it, the whole text included, can still be completed.
    fn dead_at(&self, text: PatternText<'_>) -> Option<usize> {
        text.on_symbols(|t| self.0.dead_at(t), |t| self.0.dead_at(t))
    }

    /// The end of the longest match that begins at `start`, the empty piece counted, or `None`.
    /// Refused with `OutsideDomain` where `start` is past the end of the text.
    fn longest(&self, text: PatternText<'_>, start: Count<usize>) -> PyResult<Option<usize>> {
        text.on_symbols(
            |t| self.0.longest(t, start.0),
            |t| self.0.longest(t, start.0),
        )
        .map_err(refused)
    }

    /// The leftmost-longest non-empty matches of `text`, as `(start, end)`, in order. Refused with
    /// `BudgetSpent` where its walks would read more than `budget` symbols.
    fn spans(&self, text: PatternText<'_>, budget: Count<u32>) -> PyResult<Vec<(usize, usize)>> {
        text.on_symbols(|t| self.0.spans(t, budget.0), |t| self.0.spans(t, budget.0))
            .map_err(refused)
    }

    /// Its text: `pattern-automaton`, the pattern's digest, the states, the cuts, then a line for
    /// each state.
    fn text(&self) -> String {
        self.0.text()
    }

    /// Its bytes: its text, UTF-8.
    fn bytes<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &self.0.bytes())
    }

    /// The SHA-256 of `bytes()`, in hex.
    fn digest(&self) -> String {
        self.0.digest()
    }

    fn __repr__(&self) -> String {
        format!(
            "Automaton(states={}, letters={})",
            self.0.states(),
            self.0.cuts().len()
        )
    }
}

/// Whether `pattern` matches the whole `text`, by the second matcher, which takes no derivative.
/// Refused with `OutsideDomain` where `nodes · (n + 1)²` passes 4,194,304.
#[pyfunction]
fn pattern_simulate(pattern: &PyPattern, text: PatternText<'_>) -> PyResult<bool> {
    text.on_symbols(
        |t| pattern::simulate(&pattern.0, t),
        |t| pattern::simulate(&pattern.0, t),
    )
    .map_err(refused)
}

/// The reasons `spans`, pairs `(start, end)`, is not the list of leftmost-longest non-empty
/// matches of `pattern` in `text`; empty when it is. Refused as `simulate` is.
#[pyfunction]
fn pattern_check_spans(
    pattern: &PyPattern,
    text: PatternText<'_>,
    spans: Vec<(Count<usize>, Count<usize>)>,
) -> PyResult<Vec<String>> {
    let spans: Vec<(usize, usize)> = spans.into_iter().map(|(s, e)| (s.0, e.0)).collect();
    text.on_symbols(
        |t| pattern::check_spans(&pattern.0, t, &spans),
        |t| pattern::check_spans(&pattern.0, t, &spans),
    )
    .map_err(refused)
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let py = m.py();
    m.add("pattern_Pattern", py.get_type::<PyPattern>())?;
    m.add("pattern_Automaton", py.get_type::<PyAutomaton>())?;
    m.add_function(wrap_pyfunction!(pattern_simulate, m)?)?;
    m.add_function(wrap_pyfunction!(pattern_check_spans, m)?)?;
    Ok(())
}
