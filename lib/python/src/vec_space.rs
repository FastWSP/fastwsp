//! The binding of the spaces of `fastwsp::ground::vec`: a space as a value, and what two rows of
//! one space share.

use super::vec_int16::PyInt16Vectors;
use super::{refused, Count, PyInt8Vectors, Signed};
use fastwsp::ground::vec;
use pyo3::prelude::*;
use pyo3::types::PyBytes;

const MEETING: &str = "a meeting of two vectors";

/// A space as a value (VEC-SPACE): `Space(width, coding, family, splitter=None, rules=None)`,
/// the declaration of how texts became vectors. `coding` is one of the words `counts`, `int8`
/// and `int16`, `family` one of `none`, `fnv1a64` and `fnv1a64-signed`, and `splitter` and
/// `rules` digests of 64 lowercase hex digits, or `None`. Refused with `OutsideDomain`: a word
/// that is none of these, a digest that is not one, and a `width` of 0.
#[pyclass(frozen, eq, hash, module = "fastwsp.ground.vec", name = "Space")]
#[derive(PartialEq, Eq, Hash)]
pub(crate) struct PySpace(pub(crate) vec::Space);

/// The class of a space, for a binding that returns one.
pub(crate) fn space_of(s: vec::Space) -> PySpace {
    PySpace(s)
}

/// What two rows of one space share (VEC-SPACE): `Meeting(space, shared, first=None, dot=None)`,
/// the digest of the space, the number of slots where neither row is 0, the least of them and
/// the exact dot product over them, `first` and `dot` `None` exactly when `shared` is 0. Refused
/// with `OutsideDomain`: a `space` that is not 64 lowercase hex digits, a `shared` of 0 with a
/// `first` or a `dot`, and a `shared` above 0 with either missing.
#[pyclass(frozen, eq, hash, module = "fastwsp.ground.vec", name = "Meeting")]
#[derive(PartialEq, Eq, Hash)]
pub(crate) struct PyMeeting(pub(crate) vec::Meeting);

/// The class of a meeting, for a binding that returns one.
pub(crate) fn meeting_of(m: vec::Meeting) -> PyMeeting {
    PyMeeting(m)
}

#[pymethods]
impl PySpace {
    #[new]
    #[pyo3(signature = (width, coding, family, splitter=None, rules=None))]
    fn new(
        width: Count<u64>,
        coding: &str,
        family: &str,
        splitter: Option<&str>,
        rules: Option<&str>,
    ) -> PyResult<Self> {
        let coding = vec::Coding::read(coding).map_err(refused)?;
        let family = vec::Family::read(family).map_err(refused)?;
        vec::Space::new(splitter, rules, family, width.0, coding)
            .map(space_of)
            .map_err(refused)
    }

    /// The digest of the splitter, or `None`.
    #[getter]
    fn splitter(&self) -> Option<&str> {
        self.0.splitter()
    }

    /// The digest of the rules, or `None`.
    #[getter]
    fn rules(&self) -> Option<&str> {
        self.0.rules()
    }

    /// How a token found its slot, as its word.
    #[getter]
    fn family(&self) -> &'static str {
        self.0.family().as_str()
    }

    /// The number of slots, which is the dimension.
    #[getter]
    fn width(&self) -> u64 {
        self.0.width()
    }

    /// What a coordinate is, as its word.
    #[getter]
    fn coding(&self) -> &'static str {
        self.0.coding().as_str()
    }

    /// The text, six lines.
    fn text(&self) -> String {
        self.0.text()
    }

    /// The bytes: the text in UTF-8.
    fn bytes<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &self.0.bytes())
    }

    /// The SHA-256 of `bytes()`, in hex.
    fn digest(&self) -> String {
        self.0.digest()
    }

    /// `None` when the two spaces have one digest. Refused with `OutsideDomain`, naming both
    /// digests, otherwise.
    fn same(&self, other: &Self) -> PyResult<()> {
        self.0.same(&other.0).map_err(refused)
    }

    /// The row the space declares for `tokens`, made by `hashed_counts` over the width, as
    /// `(slot, count)` pairs. Refused with `OutsideDomain` under the family `none`.
    fn counts(&self, tokens: Vec<String>) -> PyResult<Vec<(u64, i64)>> {
        self.0.counts(&tokens).map_err(refused)
    }

    /// `None` when the coding is `int8` and the vectors' dimension is the width. Refused with
    /// `OutsideDomain` otherwise.
    fn holds_int8(&self, vectors: &PyInt8Vectors) -> PyResult<()> {
        self.0.holds_int8(&vectors.0).map_err(refused)
    }

    /// `None` when the coding is `int16` and the vectors' dimension is the width. Refused with
    /// `OutsideDomain` otherwise.
    fn holds_int16(&self, vectors: &PyInt16Vectors) -> PyResult<()> {
        self.0.holds_int16(&vectors.0).map_err(refused)
    }

    fn __repr__(&self) -> String {
        format!(
            "Space(width={}, coding={}, family={})",
            self.0.width(),
            self.0.coding().as_str(),
            self.0.family().as_str()
        )
    }
}

#[pymethods]
impl PyMeeting {
    #[new]
    #[pyo3(signature = (space, shared, first=None, dot=None))]
    fn new(
        space: &str,
        shared: Count<u64>,
        first: Option<Count<u64>>,
        dot: Option<Signed>,
    ) -> PyResult<Self> {
        vec::Meeting::new(space, shared.0, first.map(|f| f.0), dot.map(|d| d.0))
            .map(meeting_of)
            .map_err(refused)
    }

    /// The one digest both spaces have.
    #[getter]
    fn space(&self) -> &str {
        self.0.space()
    }

    /// The number of slots where neither row is 0.
    #[getter]
    fn shared(&self) -> u64 {
        self.0.shared()
    }

    /// The least shared slot, or `None`.
    #[getter]
    fn first(&self) -> Option<u64> {
        self.0.first()
    }

    /// The dot product over the shared slots, or `None` when nothing was scored.
    #[getter]
    fn dot(&self) -> Option<i128> {
        self.0.dot()
    }

    /// Whether no slot is shared.
    #[getter]
    fn is_disjoint(&self) -> bool {
        self.0.is_disjoint()
    }

    /// The text, six lines.
    fn text(&self) -> String {
        self.0.text()
    }

    /// The bytes: the text in UTF-8.
    fn bytes<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &self.0.bytes())
    }

    /// The SHA-256 of `bytes()`, in hex.
    fn digest(&self) -> String {
        self.0.digest()
    }

    fn __repr__(&self) -> String {
        let shown = |v: Option<String>| v.unwrap_or_else(|| "None".to_string());
        format!(
            "Meeting(shared={}, first={}, dot={})",
            self.0.shared(),
            shown(self.0.first().map(|f| f.to_string())),
            shown(self.0.dot().map(|d| d.to_string()))
        )
    }
}

/// A row as `(slot, value)` pairs: a slot that is negative is no slot, and one past 64 bits is past
/// every width, each refused with `OutsideDomain`, and a value outside `int64` with `Overflow`.
fn meeting_row(row: Vec<(Signed, Signed)>, name: &str) -> PyResult<Vec<(u64, i64)>> {
    row.into_iter()
        .enumerate()
        .map(|(k, (slot, value))| {
            let slot = u64::try_from(slot.0).map_err(|_| {
                let why = if slot.0 < 0 {
                    "is no slot: a slot is a whole number from 0"
                } else {
                    "is past every width"
                };
                refused(fastwsp::Error::OutsideDomain {
                    operation: MEETING,
                    reason: format!("row {name}, entry {k}: slot {} {why}", slot.0),
                })
            })?;
            let value = i64::try_from(value.0)
                .map_err(|_| refused(fastwsp::Error::Overflow { operation: MEETING }))?;
            Ok((slot, value))
        })
        .collect()
}

/// What row `a` of `space_a` and row `b` of `space_b` share: the slots where neither is 0, the
/// least of them and the exact dot product over them. Refused with `OutsideDomain` for two
/// spaces whose digests differ, then for an entry out of its place in row `a` and then in row
/// `b`; with `Overflow` when the dot product leaves 128 bits.
#[pyfunction]
fn vec_meet(
    space_a: &PySpace,
    a: Vec<(Signed, Signed)>,
    space_b: &PySpace,
    b: Vec<(Signed, Signed)>,
) -> PyResult<PyMeeting> {
    let (a, b) = (meeting_row(a, "a")?, meeting_row(b, "b")?);
    vec::meet(&space_a.0, &a, &space_b.0, &b)
        .map(meeting_of)
        .map_err(refused)
}

/// The reasons `meeting` is not what the two rows share, an empty list when it holds, checked
/// without `meet`. Refused as `meet` refuses.
#[pyfunction]
fn vec_verify_meeting(
    space_a: &PySpace,
    a: Vec<(Signed, Signed)>,
    space_b: &PySpace,
    b: Vec<(Signed, Signed)>,
    meeting: &PyMeeting,
) -> PyResult<Vec<String>> {
    let (a, b) = (meeting_row(a, "a")?, meeting_row(b, "b")?);
    vec::verify_meeting(&space_a.0, &a, &space_b.0, &b, &meeting.0).map_err(refused)
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let py = m.py();
    m.add("vec_Space", py.get_type::<PySpace>())?;
    m.add("vec_Meeting", py.get_type::<PyMeeting>())?;
    m.add_function(wrap_pyfunction!(vec_meet, m)?)?;
    m.add_function(wrap_pyfunction!(vec_verify_meeting, m)?)?;
    Ok(())
}
