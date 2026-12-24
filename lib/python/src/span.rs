//! The binding of `fastwsp::ground::span`.

use super::{refused, Count};
use fastwsp::ground::span;
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyTuple};
use std::sync::Arc;

/// A unit by its name: `"byte"`, `"scalar"` or `"utf16"`.
fn unit_of(name: &str) -> PyResult<span::Unit> {
    span::Unit::named(name).map_err(refused)
}

/// A list of `Span` as the crate's intervals.
fn spans_of(spans: &[PyRef<'_, PySpan>]) -> Vec<span::Span> {
    spans.iter().map(|s| s.0).collect()
}

/// A text's three lengths and a sparse set of marks (SPAN-UNITS): `UnitIndex(text, stride)`. An
/// offset counted in bytes of UTF-8 (`"byte"`), in scalar values (`"scalar"`, as a `str` is
/// indexed) or in UTF-16 units (`"utf16"`) is converted to another unit, exactly, by
/// `convert(text, offset, source, target)`, the text being the one the index was built from.
/// An offset inside a character is refused with `OutsideDomain`, and `neighbours(text, offset,
/// unit)` gives the two boundaries beside it. Mark `k` is the first boundary at or after byte
/// `k * stride`; the stride changes the speed and the bytes, never an answer. Refused with
/// `OutsideDomain`: a stride of 0, and more than 2^20 marks. `bytes()`, `digest()` and
/// `UnitIndex.read(data)` write it, name it and read it back.
#[pyclass(frozen, eq, module = "fastwsp.ground.span", name = "UnitIndex")]
#[derive(PartialEq, Eq)]
pub(crate) struct PyUnitIndex(pub(crate) span::UnitIndex);

#[pymethods]
impl PyUnitIndex {
    #[new]
    fn new(text: &str, stride: Count<usize>) -> PyResult<Self> {
        span::UnitIndex::new(text, stride.0)
            .map(Self)
            .map_err(refused)
    }

    /// The stride it was built with.
    #[getter]
    fn stride(&self) -> usize {
        self.0.stride()
    }

    /// How many marks it holds, the text's bytes over the stride, rounded down.
    #[getter]
    fn marks(&self) -> usize {
        self.0.marks()
    }

    /// The text's length in `unit`; `length("scalar")` is `len(text)`. A text with a lone surrogate
    /// has no UTF-8, and Python refuses it with its own `UnicodeEncodeError` before the crate reads
    /// a byte, in every call that takes a text.
    fn length(&self, unit: &str) -> PyResult<usize> {
        Ok(self.0.len(unit_of(unit)?))
    }

    /// The offset counted in `source`, as counted in `target`. Refused with `OutsideDomain`: an
    /// offset past the end, an offset inside a character (the reason gives the two boundaries
    /// beside it), a unit that is not one of the three, a text of another length in bytes, and a
    /// text the marks are found not to fit while it is read. Any other text is the caller's to
    /// vouch for, with `check_index`.
    fn convert(
        &self,
        text: &str,
        offset: Count<usize>,
        source: &str,
        target: &str,
    ) -> PyResult<usize> {
        self.0
            .convert(text, offset.0, unit_of(source)?, unit_of(target)?)
            .map_err(refused)
    }

    /// The boundaries beside an offset, in `unit`: the last at or before it and the first at or
    /// after it, the offset twice when it is a boundary. Refused as `convert` is, except that an
    /// offset inside a character is answered.
    fn neighbours(&self, text: &str, offset: Count<usize>, unit: &str) -> PyResult<(usize, usize)> {
        self.0
            .neighbours(text, offset.0, unit_of(unit)?)
            .map_err(refused)
    }

    /// The bytes: the line `span-units 1`, then the stride, the three lengths and the number of
    /// marks, then each mark's three offsets, every number 8 bytes, little-endian.
    fn bytes<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &self.0.bytes())
    }

    /// The SHA-256 of `bytes()`, in hex.
    fn digest(&self) -> String {
        self.0.digest()
    }

    /// The index whose bytes these are. Refused with `OutsideDomain`: bytes `bytes()` would not
    /// write. It reads structure: whether it is the index of a text is `check_index`'s question.
    #[staticmethod]
    fn read(data: &[u8]) -> PyResult<Self> {
        span::UnitIndex::read(data).map(Self).map_err(refused)
    }

    fn __repr__(&self) -> String {
        format!(
            "UnitIndex(stride={}, marks={})",
            self.0.stride(),
            self.0.marks()
        )
    }
}

/// Whether an index is the index of a text (SPAN-UNITS): its three lengths, its number of marks,
/// and each mark the first boundary at or after its byte. It reads the text's bytes once and
/// calls nothing that built the index.
#[pyfunction]
fn span_check_index(text: &str, index: &PyUnitIndex) -> bool {
    span::check_index(text, &index.0)
}

/// A labelled interval (SPAN-COVER): `Span(start, end, label)` is the half-open `[start, end)`,
/// which contains position `p` when `start <= p < end`, with a label, a whole number below 2^32
/// whose meaning is the caller's. Refused with `OutsideDomain`: a start past the end. Two spans
/// are equal when all three numbers are.
#[pyclass(frozen, eq, hash, module = "fastwsp.ground.span", name = "Span")]
#[derive(PartialEq, Eq, Hash)]
pub(crate) struct PySpan(pub(crate) span::Span);

#[pymethods]
impl PySpan {
    #[new]
    fn new(start: Count<usize>, end: Count<usize>, label: Count<u32>) -> PyResult<Self> {
        span::Span::new(start.0, end.0, label.0)
            .map(Self)
            .map_err(refused)
    }

    /// Where it starts.
    #[getter]
    fn start(&self) -> usize {
        self.0.start()
    }

    /// Where it ends: the first position past it.
    #[getter]
    fn end(&self) -> usize {
        self.0.end()
    }

    /// Its label.
    #[getter]
    fn label(&self) -> u32 {
        self.0.label()
    }

    fn __repr__(&self) -> String {
        format!(
            "Span({}, {}, {})",
            self.0.start(),
            self.0.end(),
            self.0.label()
        )
    }
}

/// One run of a `Cover` (SPAN-COVER): the positions `[start, end)`, never empty, and `labels`,
/// the labels every one of them carries, a tuple in increasing order, empty for a gap.
#[pyclass(frozen, eq, hash, module = "fastwsp.ground.span", name = "Run")]
#[derive(PartialEq, Eq, Hash)]
struct PySpanRun {
    start: usize,
    end: usize,
    labels: Vec<u32>,
}

impl PySpanRun {
    fn of(run: span::Run<'_>) -> Self {
        Self {
            start: run.start(),
            end: run.end(),
            labels: run.labels().to_vec(),
        }
    }
}

#[pymethods]
impl PySpanRun {
    /// The first position of the run.
    #[getter]
    fn start(&self) -> usize {
        self.start
    }

    /// The first position past the run.
    #[getter]
    fn end(&self) -> usize {
        self.end
    }

    /// The labels at every position of the run, increasing; empty for a gap.
    #[getter]
    fn labels<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        PyTuple::new(py, &self.labels)
    }

    fn __repr__(&self) -> String {
        format!(
            "Run(start={}, end={}, labels={:?})",
            self.start, self.end, self.labels
        )
    }
}

/// A sequence cut into maximal runs of a constant set of labels (SPAN-COVER), as `cover` gives
/// it: the runs are not empty, the first starts at 0, each starts where the one before ends, the
/// last ends at `length`, and two runs in a row never carry the same labels. `count` is the
/// number of runs, `run(i)` one of them (`None` past the last) and `runs()` all of them.
/// `bytes()`, `digest()` and `Cover.read(data)` write it, name it and read it back.
#[pyclass(frozen, eq, module = "fastwsp.ground.span", name = "Cover")]
#[derive(PartialEq, Eq)]
struct PyCover(span::Cover);

#[pymethods]
impl PyCover {
    /// The length of the sequence covered.
    #[getter]
    fn length(&self) -> usize {
        self.0.len()
    }

    /// How many runs it has.
    #[getter]
    fn count(&self) -> usize {
        self.0.count()
    }

    /// Run `i`, in order from 0, or `None` past the last.
    fn run(&self, i: Count<usize>) -> Option<PySpanRun> {
        self.0.run(i.0).map(PySpanRun::of)
    }

    /// The runs, in order.
    fn runs(&self) -> Vec<PySpanRun> {
        self.0.runs().map(PySpanRun::of).collect()
    }

    /// The bytes: the line `span-cover 1`, the length and the number of runs, then each run's
    /// start, end and number of labels, 8 bytes each, and its labels, 4 bytes each.
    fn bytes<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &self.0.bytes())
    }

    /// The SHA-256 of `bytes()`, in hex.
    fn digest(&self) -> String {
        self.0.digest()
    }

    /// The cover whose bytes these are. Refused with `OutsideDomain`: bytes `bytes()` would not
    /// write. It reads structure: whether it is the cover of some spans is `check_cover`'s
    /// question.
    #[staticmethod]
    fn read(data: &[u8]) -> PyResult<Self> {
        span::Cover::read(data).map(Self).map_err(refused)
    }

    fn __repr__(&self) -> String {
        format!("Cover(length={}, count={})", self.0.len(), self.0.count())
    }
}

/// The cover of a sequence of `length` positions by labelled spans (SPAN-COVER): its one
/// partition into maximal runs, each with the set of labels of the spans that contain its
/// positions, the gaps as runs with no label. The spans may overlap, repeat and come in any
/// order. Refused with `OutsideDomain`: a span that ends past `length`, more than 2^22 spans,
/// and more than 2^22 labels summed over the runs.
#[pyfunction]
fn span_cover(length: Count<usize>, spans: Vec<PyRef<'_, PySpan>>) -> PyResult<PyCover> {
    span::cover(length.0, &spans_of(&spans))
        .map(PyCover)
        .map_err(refused)
}

/// Whether a cover is the cover of a sequence of `length` positions by these spans (SPAN-COVER).
/// It builds each label's union by sorting and merging, apart from the method that made the
/// cover, and tests that the runs lie inside those unions, tile the sequence, fill each union
/// exactly, and differ from run to run.
#[pyfunction]
fn span_check_cover(length: Count<usize>, spans: Vec<PyRef<'_, PySpan>>, cover: &PyCover) -> bool {
    span::check_cover(length.0, &spans_of(&spans), &cover.0)
}

/// What `nest` finds (SPAN-NEST). `kind` is `"laminar"` when the spans nest, and then `forest`
/// is their `Forest`; it is `"crossing"` when two of them cross, and then `crossing` is the pair
/// of their indices `(first, second)`, the first starting before the second, the second starting
/// inside the first and ending past it. The other of `forest` and `crossing` is `None`.
/// `bytes()`, `digest()` and `Nesting.read(data)` write it, name it and read it back.
#[pyclass(frozen, eq, module = "fastwsp.ground.span", name = "Nesting")]
#[derive(PartialEq, Eq)]
struct PyNesting(Arc<span::Nesting>);

#[pymethods]
impl PyNesting {
    /// `"laminar"` or `"crossing"`.
    #[getter]
    fn kind(&self) -> &'static str {
        match self.0.forest() {
            Some(_) => "laminar",
            None => "crossing",
        }
    }

    /// The forest, when the spans nest.
    #[getter]
    fn forest(&self) -> Option<PyForest> {
        self.0.forest().map(|_| PyForest(Arc::clone(&self.0)))
    }

    /// The crossing pair `(first, second)`, when two spans cross.
    #[getter]
    fn crossing(&self) -> Option<(usize, usize)> {
        self.0.crossing()
    }

    /// The bytes. A forest: the line `span-forest 1`, the number of spans, then each span's
    /// start, end, label and parent. A crossing: the line `span-crossing 1`, then the two
    /// indices.
    fn bytes<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &self.0.bytes())
    }

    /// The SHA-256 of `bytes()`, in hex.
    fn digest(&self) -> String {
        self.0.digest()
    }

    /// The nesting whose bytes these are. Refused with `OutsideDomain`: bytes `bytes()` would
    /// not write. It reads structure: whether it is true of some spans is `check_nesting`'s
    /// question.
    #[staticmethod]
    fn read(data: &[u8]) -> PyResult<Self> {
        span::Nesting::read(data)
            .map(|nesting| Self(Arc::new(nesting)))
            .map_err(refused)
    }

    fn __repr__(&self) -> String {
        match self.0.crossing() {
            Some((first, second)) => format!("Nesting(crossing=({first}, {second}))"),
            None => format!(
                "Nesting(laminar, {} spans)",
                self.0.forest().map_or(0, span::Forest::len)
            ),
        }
    }
}

/// Spans that nest, as a forest (SPAN-NEST): `parent(i)` is the index of the innermost span that
/// contains span `i` (`None` for a root), `depth(i)` how many contain it, `span(i)` the span as
/// given, each `None` for an index that is no span. Of two equal spans the one given later is
/// the inner. `innermost(position)` is the innermost span that contains a position, and
/// `chain(position)` every span that contains it, outermost first. `len(forest)` is the number
/// of spans.
#[pyclass(frozen, eq, module = "fastwsp.ground.span", name = "Forest")]
#[derive(PartialEq, Eq)]
struct PyForest(Arc<span::Nesting>);

impl PyForest {
    fn of(&self) -> Option<&span::Forest> {
        self.0.forest()
    }
}

#[pymethods]
impl PyForest {
    fn __len__(&self) -> usize {
        self.of().map_or(0, span::Forest::len)
    }

    /// Span `i`, as it was given, or `None` for an index that is no span.
    fn span(&self, i: Count<usize>) -> Option<PySpan> {
        self.of()?.span(i.0).map(PySpan)
    }

    /// The index of the innermost span that contains span `i`; `None` for a root.
    fn parent(&self, i: Count<usize>) -> Option<usize> {
        self.of()?.parent(i.0)
    }

    /// How many spans contain span `i`, 0 for a root.
    fn depth(&self, i: Count<usize>) -> Option<usize> {
        self.of()?.depth(i.0)
    }

    /// The index of the innermost span that contains `position`, or `None`.
    fn innermost(&self, position: Count<usize>) -> Option<usize> {
        self.of()?.innermost(position.0)
    }

    /// Every span that contains `position`, outermost first.
    fn chain(&self, position: Count<usize>) -> Vec<usize> {
        self.of()
            .map_or_else(Vec::new, |forest| forest.chain(position.0))
    }

    fn __repr__(&self) -> String {
        format!("Forest({} spans)", self.__len__())
    }
}

/// Whether spans nest (SPAN-NEST): a `Nesting` holding the forest, when any two of them are
/// disjoint or one lies inside the other, and otherwise two that cross. Two spans that only
/// touch do not cross; two with one end in common nest. Refused with `OutsideDomain`: an empty
/// span, which contains no position, and more than 2^22 spans.
#[pyfunction]
fn span_nest(spans: Vec<PyRef<'_, PySpan>>) -> PyResult<PyNesting> {
    span::nest(&spans_of(&spans))
        .map(|nesting| PyNesting(Arc::new(nesting)))
        .map_err(refused)
}

/// Whether a nesting is true of these spans (SPAN-NEST). A crossing: the two indices are spans
/// of the input and truly cross. A forest: it holds exactly these spans, each parent contains
/// its child, and the children of each parent, and the roots, do not overlap.
#[pyfunction]
fn span_check_nesting(spans: Vec<PyRef<'_, PySpan>>, nesting: &PyNesting) -> bool {
    span::check_nesting(&spans_of(&spans), &nesting.0)
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let py = m.py();
    m.add("span_UnitIndex", py.get_type::<PyUnitIndex>())?;
    m.add("span_Span", py.get_type::<PySpan>())?;
    m.add("span_Run", py.get_type::<PySpanRun>())?;
    m.add("span_Cover", py.get_type::<PyCover>())?;
    m.add("span_Nesting", py.get_type::<PyNesting>())?;
    m.add("span_Forest", py.get_type::<PyForest>())?;
    m.add_function(wrap_pyfunction!(span_check_index, m)?)?;
    m.add_function(wrap_pyfunction!(span_cover, m)?)?;
    m.add_function(wrap_pyfunction!(span_check_cover, m)?)?;
    m.add_function(wrap_pyfunction!(span_nest, m)?)?;
    m.add_function(wrap_pyfunction!(span_check_nesting, m)?)?;
    Ok(())
}
