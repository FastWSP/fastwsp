//! The binding of `fastwsp::ground::scan`.

use super::{locked, refused, Count};
use fastwsp::ground::scan;
use pyo3::prelude::*;
use pyo3::types::PyBytes;

/// Hits as tuples `(start, end, pattern)`.
fn triples(hits: &[scan::Hit]) -> Vec<(u64, u64, u32)> {
    hits.iter()
        .map(|h| (h.start(), h.end(), h.pattern()))
        .collect()
}

/// Tuples `(start, end, pattern)` as hits.
fn hits_of(hits: Vec<(Count<u64>, Count<u64>, Count<u32>)>) -> Vec<scan::Hit> {
    hits.into_iter()
        .map(|(start, end, pattern)| scan::Hit::new(start.0, end.0, pattern.0))
        .collect()
}

/// A static table of names (SCAN-TRIE): `Names(names, limit)` from byte strings, each of at least
/// one byte and no two equal, holding at most `limit` nodes (at most 2^24). The names are numbered
/// from 0 in increasing byte order, whatever order they were given in. `len(t)`, `nodes()`,
/// `number(name)` and `name(number)` (`None` for none), `longest_prefix(text)`, and `bytes()`,
/// `digest()` and `Names.read(data, limit)`, which write it, name it and read it back.
#[pyclass(frozen, eq, module = "fastwsp.ground.scan", name = "Names")]
#[derive(PartialEq, Eq)]
pub struct PyNames(pub scan::Names);

#[pymethods]
impl PyNames {
    /// The table of `names`. Refused with `OutsideDomain`: a name of no bytes, a name given twice,
    /// a `limit` above 2^24, and names that need more than `limit` nodes.
    #[new]
    fn new(names: Vec<Vec<u8>>, limit: Count<u32>) -> PyResult<Self> {
        scan::Names::new(&names, limit.0).map(Self).map_err(refused)
    }

    /// How many names the table holds.
    fn __len__(&self) -> usize {
        self.0.len()
    }

    /// How many nodes the table holds: 1, and 1 for every distinct prefix of a name.
    fn nodes(&self) -> usize {
        self.0.nodes()
    }

    /// The number of `name`, or `None` where it is not a name of the table.
    fn number(&self, name: &[u8]) -> Option<u32> {
        self.0.number(name)
    }

    /// The name numbered `number`, or `None` where the table holds no such number.
    fn name<'py>(&self, py: Python<'py>, number: Count<u32>) -> Option<Bound<'py, PyBytes>> {
        self.0.name(number.0).map(|name| PyBytes::new(py, &name))
    }

    /// The number of the longest name that begins `text`, or `None` where no name does.
    fn longest_prefix(&self, text: &[u8]) -> Option<u32> {
        self.0.longest_prefix(text)
    }

    /// The bytes: a line `names <count> <tail>`, padded with spaces to a multiple of 8 bytes; for
    /// each name two `u64`, how many leading bytes it shares with the name before and how many
    /// more it has; then those remaining bytes, in order.
    fn bytes<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &self.0.bytes())
    }

    /// The SHA-256 of `bytes()`, in hex.
    fn digest(&self) -> String {
        self.0.digest()
    }

    /// The table whose bytes these are. Refused with `OutsideDomain`: bytes `bytes()` would not
    /// write, a `limit` above 2^24, and more nodes than `limit`.
    #[staticmethod]
    fn read(data: &[u8], limit: Count<u32>) -> PyResult<Self> {
        scan::Names::read(data, limit.0).map(Self).map_err(refused)
    }

    fn __repr__(&self) -> String {
        format!("Names(len={}, nodes={})", self.0.len(), self.0.nodes())
    }
}

/// A scan in progress (SCAN-AHO-CORASICK): which matcher it belongs to, how many symbols were
/// read and where the matcher stands. `Matcher.start()` makes one and `Matcher.push` advances
/// it; `position()` is how many symbols were read.
#[pyclass(frozen, module = "fastwsp.ground.scan", name = "ScanState")]
struct PyScanState(std::sync::Mutex<scan::ScanState>);

#[pymethods]
impl PyScanState {
    /// How many symbols were read so far.
    fn position(&self) -> u64 {
        locked(&self.0).position()
    }

    fn __repr__(&self) -> String {
        format!("ScanState(position={})", locked(&self.0).position())
    }
}

/// Every occurrence of every name of a table in a text of bytes (SCAN-AHO-CORASICK):
/// `Matcher(names, boundary)`, the boundary a class of byte values, empty for none. An occurrence
/// stands when the byte before it and the byte after it are outside the class, or the text ends
/// there. A hit is a tuple `(start, end, pattern)`: byte offsets and the name's number, in
/// increasing order of end, then of start. `find(text, budget)` gives the hits of a whole text;
/// `start()`, `push(state, chunk, budget)` and `close(state)` read a text in chunks;
/// `state_bytes`, `state_digest` and `read_state` hand a scan over.
#[pyclass(frozen, eq, module = "fastwsp.ground.scan", name = "Matcher")]
#[derive(PartialEq, Eq)]
struct PyMatcher(scan::Matcher);

#[pymethods]
impl PyMatcher {
    /// The matcher of `names` under the class `boundary`, whose bytes may come in any order and
    /// more than once.
    #[new]
    fn new(names: &PyNames, boundary: &[u8]) -> Self {
        Self(scan::Matcher::new(names.0.clone(), boundary))
    }

    /// The table of names.
    fn names(&self) -> PyNames {
        PyNames(self.0.names().clone())
    }

    /// The class of the boundary rule: its bytes in increasing order, each once.
    fn boundary<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &self.0.boundary())
    }

    /// The most hits one symbol can settle. A budget of at least this always reads a byte.
    fn most_at_once(&self) -> u32 {
        self.0.most_at_once()
    }

    /// The bytes: the line `matcher`, the class as 32 bytes of bits, then the table's bytes.
    fn bytes<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &self.0.bytes())
    }

    /// The SHA-256 of `bytes()`, in hex.
    fn digest(&self) -> String {
        self.0.digest()
    }

    /// The state before any byte is read.
    fn start(&self) -> PyScanState {
        PyScanState(std::sync::Mutex::new(self.0.start()))
    }

    /// Reads `chunk` as the next bytes of the text and advances `state`: `(hits, read)`, the hits
    /// it settles and how many bytes of the chunk were read. It stops before a byte whose hits
    /// would make the list longer than `budget`; push the rest of the chunk again. Refused, the
    /// state unchanged: `OutsideDomain` for a state of another matcher, `Overflow` where the
    /// position would pass 2^64 − 1, `BudgetSpent` where the first byte settles more than `budget`.
    #[allow(clippy::type_complexity)]
    fn push(
        &self,
        state: &PyScanState,
        chunk: &[u8],
        budget: Count<u32>,
    ) -> PyResult<(Vec<(u64, u64, u32)>, usize)> {
        let mut state = locked(&state.0);
        let (hits, read) = self.0.push(&mut state, chunk, budget.0).map_err(refused)?;
        Ok((triples(&hits), read))
    }

    /// The hits that stand if the text ends where the state is. The state is not changed.
    /// Refused with `OutsideDomain` for a state of another matcher.
    fn close(&self, state: &PyScanState) -> PyResult<Vec<(u64, u64, u32)>> {
        let state = locked(&state.0);
        self.0
            .close(&state)
            .map(|hits| triples(&hits))
            .map_err(refused)
    }

    /// Every hit of the whole `text`, in order. Refused with `BudgetSpent` where the text holds
    /// more hits than `budget`.
    fn find(&self, text: &[u8], budget: Count<u32>) -> PyResult<Vec<(u64, u64, u32)>> {
        self.0
            .find(text, budget.0)
            .map(|hits| triples(&hits))
            .map_err(refused)
    }

    /// The bytes of a state: the line `scan`, the matcher's digest, the position, then the end
    /// of the text read that begins a name and the last symbols' membership of the class. Refused
    /// with `OutsideDomain` for a state of another matcher.
    fn state_bytes<'py>(
        &self,
        py: Python<'py>,
        state: &PyScanState,
    ) -> PyResult<Bound<'py, PyBytes>> {
        let state = locked(&state.0);
        let bytes = self.0.state_bytes(&state).map_err(refused)?;
        Ok(PyBytes::new(py, &bytes))
    }

    /// The SHA-256 of `state_bytes(state)`, in hex. Refused as it is.
    fn state_digest(&self, state: &PyScanState) -> PyResult<String> {
        let state = locked(&state.0);
        self.0.state_digest(&state).map_err(refused)
    }

    /// The state whose bytes these are. Refused with `OutsideDomain`: another head, another
    /// matcher's digest, another window, a wrong length, a suffix that begins no name, or window
    /// bytes that cannot stand with it. Whether a scan could have reached the state is not asked.
    fn read_state(&self, data: &[u8]) -> PyResult<PyScanState> {
        self.0
            .read_state(data)
            .map(|state| PyScanState(std::sync::Mutex::new(state)))
            .map_err(refused)
    }

    fn __repr__(&self) -> String {
        format!(
            "Matcher(names={}, boundary={})",
            self.0.names().len(),
            self.0.boundary().len()
        )
    }
}

/// The bytes of a list of hits: a line `hits <count>`, padded with spaces to a multiple of 8
/// bytes, then each hit's start, end and name's number, each a `u64`, little-endian.
#[pyfunction]
fn scan_hits_bytes<'py>(
    py: Python<'py>,
    hits: Vec<(Count<u64>, Count<u64>, Count<u32>)>,
) -> Bound<'py, PyBytes> {
    PyBytes::new(py, &scan::hits_bytes(&hits_of(hits)))
}

/// The SHA-256 of `hits_bytes(hits)`, in hex.
#[pyfunction]
fn scan_hits_digest(hits: Vec<(Count<u64>, Count<u64>, Count<u32>)>) -> String {
    scan::hits_digest(&hits_of(hits))
}

/// The reasons `hits` is not exactly the standing occurrences of the names in `text` under the
/// class `boundary`, at most the first 8; empty when it is. It trusts no matcher: each hit is
/// held against the text and the names, and the hits are counted against a plain search.
#[pyfunction]
fn scan_verify(
    names: &PyNames,
    boundary: &[u8],
    text: &[u8],
    hits: Vec<(Count<u64>, Count<u64>, Count<u32>)>,
) -> Vec<String> {
    scan::verify(&names.0, boundary, text, &hits_of(hits))
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let py = m.py();
    m.add("scan_Names", py.get_type::<PyNames>())?;
    m.add("scan_Matcher", py.get_type::<PyMatcher>())?;
    m.add("scan_ScanState", py.get_type::<PyScanState>())?;
    m.add_function(wrap_pyfunction!(scan_hits_bytes, m)?)?;
    m.add_function(wrap_pyfunction!(scan_hits_digest, m)?)?;
    m.add_function(wrap_pyfunction!(scan_verify, m)?)?;
    Ok(())
}
