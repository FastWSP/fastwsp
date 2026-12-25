//! The binding of `fastwsp::ground::assign`.

use super::{items, outside, refused, Count, Signed};
use fastwsp::ground::assign;
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyTuple};

/// A relation's pairs as the crate's: each `(left node, right node)`, a whole number below 2^32.
fn pairs_in(pairs: Vec<(Count<u32>, Count<u32>)>) -> Vec<(u32, u32)> {
    pairs.into_iter().map(|(a, b)| (a.0, b.0)).collect()
}

/// A table's cells as the crate's: an `int` each, or `None` for a forbidden cell.
fn costs_in(costs: Vec<Option<Signed>>) -> Vec<Option<i128>> {
    costs.into_iter().map(|c| c.map(|c| c.0)).collect()
}

/// Whole numbers as a tuple.
fn tuple_of<'py, T: IntoPyObject<'py> + Copy>(
    py: Python<'py>,
    values: &[T],
) -> PyResult<Bound<'py, PyTuple>> {
    PyTuple::new(py, values.iter().copied())
}

/// A pairing of a two-sided relation and a cover (ASSIGN-MATCHING): `Matching(left, right,
/// pairs, cover_left, cover_right)`, the pairs by left node, increasing, and each list of the
/// cover increasing. `matching` gives one whose cover is as large as its pairing, which proves
/// it largest; one built here is judged by `verify_matching`. Refused with `OutsideDomain`: a
/// side above 2^20, pairs not strictly increasing by left node, a node outside its side, a list
/// of the cover not strictly increasing. `bytes()`, `digest()` and `Matching.read(data)` write
/// it, name it and read it back.
#[pyclass(frozen, eq, module = "fastwsp.ground.assign", name = "Matching")]
#[derive(PartialEq, Eq)]
pub(crate) struct PyAssignMatching(pub(crate) assign::Matching);

impl PyAssignMatching {
    /// The class of a pairing the crate gave, for any binding file of this crate.
    pub(crate) fn of(m: assign::Matching) -> Self {
        Self(m)
    }
}

#[pymethods]
impl PyAssignMatching {
    #[new]
    fn new(
        left: Count<usize>,
        right: Count<usize>,
        pairs: Vec<(Count<u32>, Count<u32>)>,
        cover_left: Vec<Count<u32>>,
        cover_right: Vec<Count<u32>>,
    ) -> PyResult<Self> {
        let nodes = |v: Vec<Count<u32>>| v.into_iter().map(|n| n.0).collect();
        assign::Matching::new(
            left.0,
            right.0,
            pairs_in(pairs),
            nodes(cover_left),
            nodes(cover_right),
        )
        .map(Self)
        .map_err(refused)
    }

    /// The number of left nodes.
    #[getter]
    fn left(&self) -> usize {
        self.0.left()
    }

    /// The number of right nodes.
    #[getter]
    fn right(&self) -> usize {
        self.0.right()
    }

    /// The pairs, a tuple of `(left, right)`, by left node, increasing.
    #[getter]
    fn pairs<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        tuple_of(py, self.0.pairs())
    }

    /// The number of pairs.
    #[getter]
    fn size(&self) -> usize {
        self.0.size()
    }

    /// The left nodes of the cover, a tuple, increasing.
    #[getter]
    fn cover_left<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        tuple_of(py, self.0.cover_left())
    }

    /// The right nodes of the cover, a tuple, increasing.
    #[getter]
    fn cover_right<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        tuple_of(py, self.0.cover_right())
    }

    /// The bytes: the line `assign-matching 1`, the two sides, the number of pairs and each
    /// pair, then each list of the cover with its length; every number 8 bytes, little-endian.
    fn bytes<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &self.0.bytes())
    }

    /// The SHA-256 of `bytes()`, in hex.
    fn digest(&self) -> String {
        self.0.digest()
    }

    /// The pairing whose bytes these are. Refused with `OutsideDomain`: bytes `bytes()` would not
    /// write. It reads structure: whether the pairing is largest is `verify_matching`'s question.
    #[staticmethod]
    fn read(data: &[u8]) -> PyResult<Self> {
        assign::Matching::read(data).map(Self).map_err(refused)
    }

    fn __repr__(&self) -> String {
        format!(
            "Matching(left={}, right={}, size={})",
            self.0.left(),
            self.0.right(),
            self.0.size()
        )
    }
}

/// A cheapest assignment with its prices (ASSIGN-COST): `Assignment(columns, total, row_prices,
/// column_prices, order=None, second=None)`, the column of each row, the total, a price for each
/// row and each column, and exactly one of `order`, the rows in an order that shows it the only
/// cheapest, and `second`, another assignment as cheap. `cheapest` gives one that its prices
/// prove; one built here is judged by `verify_cheapest`. Refused with `OutsideDomain`: both or
/// neither of `order` and `second`, more than 1,024 rows, a list not as long as `columns`, a
/// column or a row not below the side, a price past 2^112 in size. `bytes()`, `digest()` and
/// `Assignment.read(data)` write it, name it and read it back.
#[pyclass(frozen, eq, module = "fastwsp.ground.assign", name = "Assignment")]
#[derive(PartialEq, Eq)]
pub(crate) struct PyAssignAssignment(pub(crate) assign::Assignment);

impl PyAssignAssignment {
    /// The class of an assignment the crate gave, for any binding file of this crate.
    pub(crate) fn of(a: assign::Assignment) -> Self {
        Self(a)
    }
}

#[pymethods]
impl PyAssignAssignment {
    #[new]
    #[pyo3(signature = (columns, total, row_prices, column_prices, order=None, second=None))]
    fn new(
        columns: Vec<Count<u32>>,
        total: Signed,
        row_prices: Vec<Signed>,
        column_prices: Vec<Signed>,
        order: Option<Vec<Count<u32>>>,
        second: Option<Vec<Count<u32>>>,
    ) -> PyResult<Self> {
        let whole = |v: Vec<Count<u32>>| v.into_iter().map(|n| n.0).collect();
        let only = match (order, second) {
            (Some(order), None) => assign::Only::Yes {
                order: whole(order),
            },
            (None, Some(second)) => assign::Only::No {
                second: whole(second),
            },
            _ => {
                return Err(outside(
                    "a cheapest assignment",
                    "exactly one of order and second is given",
                ))
            }
        };
        let prices = |v: Vec<Signed>| v.into_iter().map(|p| p.0).collect();
        assign::Assignment::new(
            whole(columns),
            total.0,
            prices(row_prices),
            prices(column_prices),
            only,
        )
        .map(Self)
        .map_err(refused)
    }

    /// The number of rows, and of columns.
    #[getter]
    fn side(&self) -> usize {
        self.0.side()
    }

    /// The column of each row, a tuple.
    #[getter]
    fn columns<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        tuple_of(py, self.0.columns())
    }

    /// The total, as given.
    #[getter]
    fn total(&self) -> i128 {
        self.0.total()
    }

    /// The price of each row, a tuple.
    #[getter]
    fn row_prices<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        tuple_of(py, self.0.row_prices())
    }

    /// The price of each column, a tuple.
    #[getter]
    fn column_prices<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        tuple_of(py, self.0.column_prices())
    }

    /// Whether it is the only cheapest assignment.
    #[getter]
    fn only(&self) -> bool {
        self.0.only()
    }

    /// The order of the rows that shows it the only one, a tuple; `None` when it is not.
    #[getter]
    fn order<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyTuple>>> {
        self.0.order().map(|o| tuple_of(py, o)).transpose()
    }

    /// The second assignment, its column for each row, a tuple; `None` when it is the only one.
    #[getter]
    fn second<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyTuple>>> {
        self.0.second().map(|s| tuple_of(py, s)).transpose()
    }

    /// The bytes: the line `assign-cheapest 1`, the side, each row's column, the total, the
    /// prices of the rows and then of the columns, one byte `01` for the only one or `00`, and
    /// the order or the second assignment; a count 8 bytes and a price or a total 16, two's
    /// complement, every number little-endian.
    fn bytes<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &self.0.bytes())
    }

    /// The SHA-256 of `bytes()`, in hex.
    fn digest(&self) -> String {
        self.0.digest()
    }

    /// The assignment whose bytes these are. Refused with `OutsideDomain`: bytes `bytes()` would
    /// not write. It reads structure: whether it is cheapest is `verify_cheapest`'s question.
    #[staticmethod]
    fn read(data: &[u8]) -> PyResult<Self> {
        assign::Assignment::read(data).map(Self).map_err(refused)
    }

    fn __repr__(&self) -> String {
        format!(
            "Assignment(side={}, total={}, only={})",
            self.0.side(),
            self.0.total(),
            if self.0.only() { "True" } else { "False" }
        )
    }
}

/// An answer of `cheapest` as its pair: `("found", Assignment)` or `("short", Matching)`.
fn cheapest_out<'py>(py: Python<'py>, answer: assign::Cheapest) -> PyResult<Bound<'py, PyAny>> {
    Ok(match answer {
        assign::Cheapest::Found(a) => ("found", PyAssignAssignment::of(a))
            .into_pyobject(py)?
            .into_any(),
        assign::Cheapest::Short(m) => ("short", PyAssignMatching::of(m))
            .into_pyobject(py)?
            .into_any(),
        other => {
            return Err(outside(
                "a cheapest assignment",
                format!("this release does not know the answer {other:?}"),
            ))
        }
    })
}

/// An answer of `cheapest` read back from its pair; what does not read is a reason.
fn cheapest_in(ob: &Bound<'_, PyAny>) -> Result<assign::Cheapest, String> {
    let parts = items(ob).ok_or("the answer is not a pair")?;
    let [word, value] = parts.as_slice() else {
        let held = match parts.len() {
            1 => "1 value".to_string(),
            n => format!("{n} values"),
        };
        return Err(format!("the answer holds {held}, not 2"));
    };
    let word: String = word
        .extract()
        .map_err(|_| "the answer's word is not text")?;
    match word.as_str() {
        "found" => value
            .extract::<PyRef<'_, PyAssignAssignment>>()
            .map(|a| assign::Cheapest::Found(a.0.clone()))
            .map_err(|_| "a found answer does not hold an Assignment".into()),
        "short" => value
            .extract::<PyRef<'_, PyAssignMatching>>()
            .map(|m| assign::Cheapest::Short(m.0.clone()))
            .map_err(|_| "a short answer does not hold a Matching".into()),
        other => Err(format!("an answer named {other:?}")),
    }
}

/// An answer handed in to be written: one that does not read is refused with `OutsideDomain`.
fn cheapest_given(ob: &Bound<'_, PyAny>) -> PyResult<assign::Cheapest> {
    cheapest_in(ob).map_err(|reason| {
        outside(
            "a cheapest assignment",
            format!("the answer does not read: {reason}"),
        )
    })
}

/// A largest pairing of the relation `pairs` between `left` and `right` nodes, with a cover of
/// its size (ASSIGN-MATCHING), a `Matching`. The cover holds every left node some smallest cover
/// holds and every right node all of them hold, so it is fixed by the relation; which largest
/// pairing is given is the method's, the same on every platform. A repeated pair and the order
/// of the pairs change nothing. Refused with `OutsideDomain`, in this order: a side above 2^20,
/// more than 2^20 pairs, a pair with a node outside its side.
#[pyfunction]
fn assign_matching(
    left: Count<usize>,
    right: Count<usize>,
    pairs: Vec<(Count<u32>, Count<u32>)>,
) -> PyResult<PyAssignMatching> {
    assign::matching(left.0, right.0, &pairs_in(pairs))
        .map(PyAssignMatching::of)
        .map_err(refused)
}

/// The reasons `answer` is not a largest pairing of the relation `pairs` proved by its cover,
/// checked against the relation alone, a list of str, empty when it holds. Refused as `matching`
/// refuses a relation.
#[pyfunction]
fn assign_verify_matching(
    left: Count<usize>,
    right: Count<usize>,
    pairs: Vec<(Count<u32>, Count<u32>)>,
    answer: &PyAssignMatching,
) -> PyResult<Vec<String>> {
    assign::verify_matching(left.0, right.0, &pairs_in(pairs), &answer.0).map_err(refused)
}

/// A cheapest one-to-one assignment of the rows of a square table to its columns (ASSIGN-COST):
/// `costs` the cells row by row, an `int` each or `None` where the row may not take the column.
/// The answer is `("found", Assignment)`, of the cheapest the least in order of the rows'
/// columns, with the prices that prove it, every row's as high as it can be while none is above
/// zero, and whether it is the only one; or, where the allowed cells cannot seat every row,
/// `("short", Matching)`, a largest pairing of them with its cover. Refused, in this order:
/// with `OutsideDomain`, a side above 1,024 and a table that is not `side * side` cells; with
/// `Overflow`, an allowed cost past 2^100 in size.
#[pyfunction]
fn assign_cheapest<'py>(
    py: Python<'py>,
    side: Count<usize>,
    costs: Vec<Option<Signed>>,
) -> PyResult<Bound<'py, PyAny>> {
    cheapest_out(
        py,
        assign::cheapest(side.0, &costs_in(costs)).map_err(refused)?,
    )
}

/// The reasons `answer`, a pair as `cheapest` gives it, is not a cheapest assignment of the table
/// proved by its prices, or not a largest pairing of its allowed cells short of the side,
/// checked against the table alone; a list of str, empty when it holds. An answer that does not
/// read is the one reason. Refused as `cheapest` refuses a table.
#[pyfunction]
fn assign_verify_cheapest(
    side: Count<usize>,
    costs: Vec<Option<Signed>>,
    answer: &Bound<'_, PyAny>,
) -> PyResult<Vec<String>> {
    let answer = match cheapest_in(answer) {
        Ok(a) => a,
        Err(reason) => return Ok(vec![format!("the answer does not read: {reason}")]),
    };
    assign::verify_cheapest(side.0, &costs_in(costs), &answer).map_err(refused)
}

/// The bytes of an answer of `cheapest`: an assignment's own, or the line `assign-short 1` and
/// the pairing's. An answer that does not read is refused with `OutsideDomain`.
#[pyfunction]
fn assign_cheapest_bytes<'py>(
    py: Python<'py>,
    answer: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyBytes>> {
    Ok(PyBytes::new(
        py,
        &assign::cheapest_bytes(&cheapest_given(answer)?),
    ))
}

/// The answer whose bytes these are, as `cheapest` gives one. Refused with `OutsideDomain` unless
/// they are exactly the bytes `cheapest_bytes` writes for it.
#[pyfunction]
fn assign_cheapest_read<'py>(py: Python<'py>, data: &[u8]) -> PyResult<Bound<'py, PyAny>> {
    cheapest_out(py, assign::cheapest_read(data).map_err(refused)?)
}

/// The SHA-256 of an answer's bytes, in hex. An answer that does not read is refused with
/// `OutsideDomain`.
#[pyfunction]
fn assign_cheapest_digest(answer: &Bound<'_, PyAny>) -> PyResult<String> {
    Ok(assign::cheapest_digest(&cheapest_given(answer)?))
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let py = m.py();
    m.add("assign_Matching", py.get_type::<PyAssignMatching>())?;
    m.add("assign_Assignment", py.get_type::<PyAssignAssignment>())?;
    m.add_function(wrap_pyfunction!(assign_matching, m)?)?;
    m.add_function(wrap_pyfunction!(assign_verify_matching, m)?)?;
    m.add_function(wrap_pyfunction!(assign_cheapest, m)?)?;
    m.add_function(wrap_pyfunction!(assign_verify_cheapest, m)?)?;
    m.add_function(wrap_pyfunction!(assign_cheapest_bytes, m)?)?;
    m.add_function(wrap_pyfunction!(assign_cheapest_read, m)?)?;
    m.add_function(wrap_pyfunction!(assign_cheapest_digest, m)?)?;
    Ok(())
}
