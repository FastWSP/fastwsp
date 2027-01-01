//! The binary module `fastwsp._fastwsp`: it carries calls into the `fastwsp` crate and does no
//! work of its own.
//!
//! The carrier contract:
//! - a `#[pyfunction]` body is one call to one `fastwsp::` path, plus conversions;
//! - a flat name is `<module>_<name>`, and a Python file re-exports it as `<name>`;
//! - every `fastwsp::Error` variant is an exception of the same name, a subclass of `Refused`.

mod align;
mod assign;
mod bayes_prefix;
mod bytes;
mod concept;
mod fact;
mod graph_parts;
mod infer;
mod ledger_claim;
mod ledger_exposure;
mod ledger_supersede;
mod logic;
mod lp_strict;
mod num_exp;
mod num_shown;
mod pattern;
mod pick;
mod sample;
mod scan;
mod score;
mod seed_draw;
mod span;
mod stat_block;
mod stat_coders;
mod tally;
mod token;
mod vec_int16;
mod vec_space;
mod wide;

mod rank_match;

use fastwsp::ground::{bits, block, edit, gate, graph, lex, lp, net, num, seed, text, vec};
use fastwsp::host::{protocol, socket, task};
use fastwsp::know::{bound, read, shrink};
use fastwsp::law::{count, sym, table};
use fastwsp::make::{build, data, fault, grow};
use fastwsp::measure::{ledger, oracle, rank, stat};
use fastwsp::registry;
use fastwsp::search::{arm, choose, repair};
use fastwsp::Choice;
use pyo3::basic::CompareOp;
use pyo3::create_exception;
use pyo3::exceptions::PyException;
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyBytes, PyDict, PyFloat, PyInt, PyList, PyString, PyTuple};

create_exception!(
    fastwsp,
    Refused,
    PyException,
    "fastwsp refused an input or a request. Each subclass names what was refused."
);
create_exception!(
    fastwsp,
    GrammarError,
    Refused,
    "A text did not read under the one grammar."
);
create_exception!(
    fastwsp,
    BudgetSpent,
    Refused,
    "The oracle's budget is spent."
);
create_exception!(
    fastwsp,
    ReportRead,
    Refused,
    "The report part was asked for a second time."
);
create_exception!(
    fastwsp,
    InexactRefused,
    Refused,
    "Exact mode was asked for something it cannot compute exactly."
);
create_exception!(
    fastwsp,
    Overflow,
    Refused,
    "An exact integer operation would overflow."
);
create_exception!(
    fastwsp,
    OutsideDomain,
    Refused,
    "An input lies outside the domain of the operation."
);

/// A `fastwsp::Error` as the Python exception of the same name, its fields as attributes:
/// `GrammarError.errors` lists `(line, reason)` pairs; `OutsideDomain` has `operation` and
/// `reason`; `Overflow` and `InexactRefused` have `operation`; `BudgetSpent` has `budget`;
/// `ReportRead` has none.
fn refused(e: fastwsp::Error) -> PyErr {
    let message = e.to_string();
    let err = match e.name() {
        "GrammarError" => GrammarError::new_err(message),
        "BudgetSpent" => BudgetSpent::new_err(message),
        "ReportRead" => ReportRead::new_err(message),
        "InexactRefused" => InexactRefused::new_err(message),
        "Overflow" => Overflow::new_err(message),
        "OutsideDomain" => OutsideDomain::new_err(message),
        _ => Refused::new_err(message),
    };
    Python::attach(|py| {
        let value = err.value(py);
        let set = match e {
            fastwsp::Error::GrammarError { errors } => value.setattr("errors", errors),
            fastwsp::Error::OutsideDomain { operation, reason } => value
                .setattr("operation", operation)
                .and_then(|()| value.setattr("reason", reason)),
            fastwsp::Error::Overflow { operation }
            | fastwsp::Error::InexactRefused { operation } => value.setattr("operation", operation),
            fastwsp::Error::BudgetSpent { budget } => value.setattr("budget", budget),
            _ => Ok(()),
        };
        set.map(|()| err).unwrap_or_else(|e| e)
    })
}

/// A choice from its word, or its default where the word is `None`; a word that is not one of
/// the choice's is refused as the core's `Choice::read` refuses it.
fn choice<T: Choice + Default>(word: Option<&str>) -> PyResult<T> {
    word.map_or(Ok(T::default()), |w| T::read(w).map_err(refused))
}

/// A choice from its word, which must be given.
fn chosen<T: Choice>(word: &str) -> PyResult<T> {
    T::read(word).map_err(refused)
}

/// An exact rational as `fractions.Fraction`: exact numbers cross as `Fraction`, never as `float`.
fn fraction<'py>(py: Python<'py>, r: &num::Rational) -> PyResult<Bound<'py, PyAny>> {
    py.import("fractions")?
        .getattr("Fraction")?
        .call1((r.numerator(), r.denominator()))
}

/// Exact rationals as a list of `fractions.Fraction`.
fn fractions<'py>(py: Python<'py>, rs: &[num::Rational]) -> PyResult<Vec<Bound<'py, PyAny>>> {
    rs.iter().map(|r| fraction(py, r)).collect()
}

/// A Python `int` of at least `least`, read as `T`, for the quantity `what`. A `bool`, a `float`
/// or a smaller number is refused as `OutsideDomain`, and one too large for `T` as `Overflow`,
/// never as a builtin error.
fn whole<'py, T>(ob: pyo3::Borrowed<'_, 'py, PyAny>, least: u8, what: &'static str) -> PyResult<T>
where
    T: for<'a> FromPyObject<'a, 'py>,
{
    let outside = |reason: String| {
        refused(fastwsp::Error::OutsideDomain {
            operation: what,
            reason,
        })
    };
    if ob.is_instance_of::<PyBool>() || !ob.is_instance_of::<PyInt>() {
        return Err(outside(format!("{} is not a whole number", ob.repr()?)));
    }
    if ob.lt(least)? {
        return Err(outside(format!("{} is below {least}", ob.repr()?)));
    }
    ob.extract::<T>()
        .map_err(|_| refused(fastwsp::Error::Overflow { operation: what }))
}

/// A layer width: an `int` of at least 1.
struct Width(u64);

impl<'py> FromPyObject<'_, 'py> for Width {
    type Error = PyErr;

    fn extract(ob: pyo3::Borrowed<'_, 'py, PyAny>) -> PyResult<Self> {
        whole(ob, 1, "a width").map(Width)
    }
}

/// A count or an index: an `int` of at least 0.
struct Count<T>(T);

impl<'py, T> FromPyObject<'_, 'py> for Count<T>
where
    T: for<'a> FromPyObject<'a, 'py>,
{
    type Error = PyErr;

    fn extract(ob: pyo3::Borrowed<'_, 'py, PyAny>) -> PyResult<Self> {
        whole(ob, 0, "a count").map(Count)
    }
}

/// A signed integer: an `int` (not a `bool`) that fits in 128 bits.
struct Signed(i128);

impl<'py> FromPyObject<'_, 'py> for Signed {
    type Error = PyErr;

    fn extract(ob: pyo3::Borrowed<'_, 'py, PyAny>) -> PyResult<Self> {
        if ob.is_instance_of::<PyBool>() || !ob.is_instance_of::<PyInt>() {
            return Err(refused(fastwsp::Error::OutsideDomain {
                operation: "an integer",
                reason: format!("{} is not a whole number", ob.repr()?),
            }));
        }
        ob.extract::<i128>().map(Signed).map_err(|_| {
            refused(fastwsp::Error::Overflow {
                operation: "an integer",
            })
        })
    }
}

/// The widths of an architecture: a list of widths, or a network, whose widths are read.
struct Widths(Vec<u64>);

impl<'py> FromPyObject<'_, 'py> for Widths {
    type Error = PyErr;

    fn extract(ob: pyo3::Borrowed<'_, 'py, PyAny>) -> PyResult<Self> {
        if let Ok(n) = ob.cast::<PyNetwork>() {
            return Ok(Widths(
                n.get().0.widths().into_iter().map(|w| w as u64).collect(),
            ));
        }
        let ws: Vec<Width> = ob.extract()?;
        Ok(Widths(ws.into_iter().map(|w| w.0).collect()))
    }
}

/// A domain: for each input, a list of exact values.
fn domain(d: Vec<Vec<Exact>>) -> Vec<Vec<num::Rational>> {
    d.into_iter()
        .map(|v| v.into_iter().map(|e| e.0).collect())
        .collect()
}

/// A point of a table as Python numbers: an integer as `int`, anything else as `Fraction`, so a
/// point reads as the domain gave it.
fn point<'py>(py: Python<'py>, x: &[num::Rational]) -> PyResult<Vec<Bound<'py, PyAny>>> {
    x.iter()
        .map(|r| {
            if r.is_integer() {
                Ok(r.numerator().into_pyobject(py)?.into_any())
            } else {
                fraction(py, r)
            }
        })
        .collect()
}

/// A Python number read as an exact rational: a `Rational`, an `int`, or any object with integer
/// `numerator` and `denominator`, such as `fractions.Fraction`. A `float` is `InexactRefused`.
struct Exact(num::Rational);

impl<'py> FromPyObject<'_, 'py> for Exact {
    type Error = PyErr;

    fn extract(ob: pyo3::Borrowed<'_, 'py, PyAny>) -> PyResult<Self> {
        const OP: &str = "an exact number";
        if let Ok(r) = ob.cast::<PyRational>() {
            return Ok(Exact(r.get().0));
        }
        if ob.is_instance_of::<PyFloat>() {
            return Err(refused(fastwsp::Error::InexactRefused {
                operation: "a float where an exact number is expected (give an int or a Fraction)",
            }));
        }
        let (Ok(n), Ok(d)) = (ob.getattr("numerator"), ob.getattr("denominator")) else {
            return Err(refused(fastwsp::Error::OutsideDomain {
                operation: OP,
                reason: "it has no integer numerator and denominator".into(),
            }));
        };
        let whole = |v: Bound<'py, PyAny>| -> PyResult<i128> {
            if !v.is_instance_of::<PyInt>() {
                return Err(refused(fastwsp::Error::OutsideDomain {
                    operation: OP,
                    reason: "its numerator and denominator are not integers".into(),
                }));
            }
            v.extract()
                .map_err(|_| refused(fastwsp::Error::Overflow { operation: OP }))
        };
        num::Rational::new(whole(n)?, whole(d)?)
            .map(Exact)
            .map_err(refused)
    }
}

/// An exact rational: a numerator and a positive denominator, always reduced. Arithmetic is exact;
/// overflow and division by zero are refused, never approximated.
#[pyclass(frozen, module = "fastwsp.ground.num", name = "Rational")]
struct PyRational(num::Rational);

#[pymethods]
impl PyRational {
    #[new]
    #[pyo3(signature = (numerator, denominator = None))]
    fn new(numerator: Signed, denominator: Option<Signed>) -> PyResult<Self> {
        num::Rational::new(numerator.0, denominator.map_or(1, |d| d.0))
            .map(Self)
            .map_err(refused)
    }

    /// Reads `p`, `p/q` or a decimal such as `-2.5`, exactly.
    #[staticmethod]
    fn parse(text: &str) -> PyResult<Self> {
        text.parse::<num::Rational>().map(Self).map_err(refused)
    }

    #[getter]
    fn numerator(&self) -> i128 {
        self.0.numerator()
    }

    #[getter]
    fn denominator(&self) -> i128 {
        self.0.denominator()
    }

    fn __add__(&self, o: Exact) -> PyResult<Self> {
        self.0.checked_add(&o.0).map(Self).map_err(refused)
    }

    fn __radd__(&self, o: Exact) -> PyResult<Self> {
        o.0.checked_add(&self.0).map(Self).map_err(refused)
    }

    fn __sub__(&self, o: Exact) -> PyResult<Self> {
        self.0.checked_sub(&o.0).map(Self).map_err(refused)
    }

    fn __rsub__(&self, o: Exact) -> PyResult<Self> {
        o.0.checked_sub(&self.0).map(Self).map_err(refused)
    }

    fn __mul__(&self, o: Exact) -> PyResult<Self> {
        self.0.checked_mul(&o.0).map(Self).map_err(refused)
    }

    fn __rmul__(&self, o: Exact) -> PyResult<Self> {
        o.0.checked_mul(&self.0).map(Self).map_err(refused)
    }

    fn __truediv__(&self, o: Exact) -> PyResult<Self> {
        self.0.checked_div(&o.0).map(Self).map_err(refused)
    }

    fn __rtruediv__(&self, o: Exact) -> PyResult<Self> {
        o.0.checked_div(&self.0).map(Self).map_err(refused)
    }

    fn __neg__(&self) -> PyResult<Self> {
        self.0.checked_neg().map(Self).map_err(refused)
    }

    /// `round(r)` is the nearest `int`, a tie going to the even one. `round(r, n)` is a
    /// `Rational` with `n` decimal places; a negative `n` rounds to tens, hundreds and so on.
    #[pyo3(signature = (ndigits = None))]
    fn __round__<'py>(
        &self,
        py: Python<'py>,
        ndigits: Option<Signed>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let Some(n) = ndigits else {
            let r = self.0.round(0).map_err(refused)?;
            return Ok(r.numerator().into_pyobject(py)?.into_any());
        };
        let digits = i32::try_from(n.0).map_err(|_| {
            refused(fastwsp::Error::Overflow {
                operation: "rational rounding",
            })
        })?;
        let r = self.0.round(digits).map_err(refused)?;
        Ok(Bound::new(py, Self(r))?.into_any())
    }

    fn __abs__(&self) -> PyResult<Self> {
        self.0.checked_abs().map(Self).map_err(refused)
    }

    fn __richcmp__(&self, o: &Bound<'_, PyAny>, op: CompareOp) -> PyResult<Py<PyAny>> {
        let py = o.py();
        match o.extract::<Exact>() {
            Ok(o) => Ok(op
                .matches(self.0.cmp(&o.0))
                .into_pyobject(py)?
                .to_owned()
                .into_any()
                .unbind()),
            Err(_) => Ok(py.NotImplemented()),
        }
    }

    /// The hash of the equal `fractions.Fraction`, so equal numbers hash alike.
    fn __hash__(&self, py: Python<'_>) -> PyResult<isize> {
        py.import("fractions")?
            .getattr("Fraction")?
            .call1((self.0.numerator(), self.0.denominator()))?
            .hash()
    }

    fn __float__(&self) -> f64 {
        self.0.to_f64()
    }

    /// `math.floor(r)`: the largest `int` at or below the value, exactly.
    fn __floor__(&self) -> i128 {
        fastwsp::ground::wide::whole_of(&self.0, fastwsp::ground::wide::Rounding::Floor)
    }

    /// `math.ceil(r)`: the smallest `int` at or above the value, exactly.
    fn __ceil__(&self) -> i128 {
        fastwsp::ground::wide::whole_of(&self.0, fastwsp::ground::wide::Rounding::Ceiling)
    }

    /// `math.trunc(r)`: the `int` towards zero, exactly.
    fn __trunc__(&self) -> i128 {
        fastwsp::ground::wide::whole_of(&self.0, fastwsp::ground::wide::Rounding::TowardsZero)
    }

    /// `int(r)`: the `int` towards zero, as `int` of a `Fraction` gives it.
    fn __int__(&self) -> i128 {
        fastwsp::ground::wide::whole_of(&self.0, fastwsp::ground::wide::Rounding::TowardsZero)
    }

    fn __str__(&self) -> String {
        self.0.to_string()
    }

    fn __repr__(&self) -> String {
        format!("Rational({}, {})", self.0.numerator(), self.0.denominator())
    }
}

/// The number of weights and biases of a fully connected network with these widths, input first.
#[pyfunction]
fn count_params(widths: Widths) -> PyResult<u128> {
    count::params(&widths.0).map_err(refused)
}

/// The number of weights that differ between two networks of one architecture.
#[pyfunction]
fn count_edit_size(a: &PyNetwork, b: &PyNetwork) -> PyResult<usize> {
    count::edit_size(&a.0, &b.0).map_err(refused)
}

/// The share `changed / total` as an exact `Fraction`.
#[pyfunction]
fn count_edit_share<'py>(
    py: Python<'py>,
    changed: Count<u128>,
    total: Count<u128>,
) -> PyResult<Bound<'py, PyAny>> {
    fraction(py, &count::edit_share(changed.0, total.0).map_err(refused)?)
}

/// The edit that removes the direction `d` from the columns of a layer's `W`, exactly.
#[pyfunction]
fn edit_project_out(
    net: &PyNetwork,
    layer: &str,
    d: Vec<Exact>,
    columns: Vec<Count<usize>>,
) -> PyResult<PyEdit> {
    let d: Vec<num::Rational> = d.into_iter().map(|v| v.0).collect();
    let columns: Vec<usize> = columns.into_iter().map(|c| c.0).collect();
    edit::project_out(&net.0, layer, &d, &columns)
        .map(PyEdit)
        .map_err(refused)
}

/// One row of a table in Python: a point and its outputs.
type Row<'py> = (Vec<Bound<'py, PyAny>>, Vec<Bound<'py, PyAny>>);

/// Every point of the domain, first input slowest, with the network's exact outputs there: a
/// list of `(point, outputs)`.
#[pyfunction]
fn table_tabulate<'py>(
    py: Python<'py>,
    net: &PyNetwork,
    domain: Vec<Vec<Exact>>,
) -> PyResult<Vec<Row<'py>>> {
    table::tabulate(&net.0, &self::domain(domain))
        .map_err(refused)?
        .iter()
        .map(|(x, y)| Ok((point(py, x)?, fractions(py, y)?)))
        .collect()
}

/// The label of a point: an `int` is a class; any other exact number is a value, as on the table
/// of a curve.
enum Label {
    Class(usize),
    Value(num::Rational),
}

impl<'py> FromPyObject<'_, 'py> for Label {
    type Error = PyErr;

    fn extract(ob: pyo3::Borrowed<'_, 'py, PyAny>) -> PyResult<Self> {
        if ob.is_instance_of::<PyInt>() || ob.is_instance_of::<PyBool>() {
            return whole(ob, 0, "a label").map(Label::Class);
        }
        ob.extract::<Exact>().map(|e| Label::Value(e.0))
    }
}

/// The share of the points `(x, label)` the network gets right, as an exact `Fraction`. With
/// `int` labels it is the share decided right; with values, as on the table of a curve, the
/// share where the one output equals the value exactly, in exact mode only.
/// `mode` is `"exact"` when none is given.
#[pyfunction]
#[pyo3(signature = (net, points, mode = None))]
fn table_agreement<'py>(
    py: Python<'py>,
    net: &PyNetwork,
    points: Vec<(Vec<Exact>, Label)>,
    mode: Option<&str>,
) -> PyResult<Bound<'py, PyAny>> {
    let mode: net::Mode = mode.unwrap_or("exact").parse().map_err(refused)?;
    let mut classes = Vec::new();
    let mut values = Vec::new();
    for (x, y) in points {
        let x: Vec<num::Rational> = x.into_iter().map(|v| v.0).collect();
        match y {
            Label::Class(c) => classes.push((x, c)),
            Label::Value(v) => values.push((x, vec![v])),
        }
    }
    let outside = |reason: &str| {
        refused(fastwsp::Error::OutsideDomain {
            operation: "agreement",
            reason: reason.into(),
        })
    };
    let a = match (classes.is_empty(), values.is_empty()) {
        (false, false) => return Err(outside("the points mix classes and values")),
        (true, false) if !matches!(mode, net::Mode::Exact) => {
            return Err(outside("values are scored in exact mode only"))
        }
        (true, false) => table::score(&net.0, &values),
        _ => table::agreement(&net.0, &classes, mode),
    };
    fraction(py, &a.map_err(refused)?)
}

/// The share of the commonest label among the points `(x, label)`, as an exact `Fraction`.
#[pyfunction]
fn table_majority_floor<'py>(
    py: Python<'py>,
    points: Vec<(Vec<Exact>, Count<usize>)>,
) -> PyResult<Bound<'py, PyAny>> {
    fraction(
        py,
        &table::majority_floor(&labelled(points)).map_err(refused)?,
    )
}

/// One place of a support in Python: a point of the domain, the network's outputs there, and one
/// count per part.
type Place<'py> = (Vec<Bound<'py, PyAny>>, Vec<Bound<'py, PyAny>>, Vec<usize>);

/// Where the points of each part lie on the domain: `(places, reached)`. Each part is a list of
/// `(point, label)`, as a split's `aim`, `select` and `report` give them, the part aimed at first;
/// the labels are not read. `places` holds every point of the domain, first input slowest, as
/// `(point, outputs, counts)` with one count per part, and `reached` is the share of the domain
/// the first part reaches, as an exact `Fraction`.
#[pyfunction]
fn table_support<'py>(
    py: Python<'py>,
    net: &PyNetwork,
    domain: Vec<Vec<Exact>>,
    parts: Vec<Vec<(Vec<Exact>, Bound<'py, PyAny>)>>,
) -> PyResult<(Vec<Place<'py>>, Bound<'py, PyAny>)> {
    let parts: Vec<Vec<Vec<num::Rational>>> = parts
        .into_iter()
        .map(|part| {
            part.into_iter()
                .map(|(x, _)| x.into_iter().map(|v| v.0).collect())
                .collect()
        })
        .collect();
    let s = table::support(&net.0, &self::domain(domain), &parts).map_err(refused)?;
    support_out(py, &s)
}

fn labelled(points: Vec<(Vec<Exact>, Count<usize>)>) -> Vec<table::Point> {
    points
        .into_iter()
        .map(|(x, y)| (x.into_iter().map(|v| v.0).collect(), y.0))
        .collect()
}

/// A fold's policy read from its text: `all`, `commonest k`, `last w`, or `only` and a filter.
fn keep_of(text: Option<&str>) -> PyResult<table::Keep> {
    text.unwrap_or("all").parse().map_err(refused)
}

/// A fold held behind a lock, so a frozen class can change it.
fn locked<T>(m: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn values(x: Vec<Exact>) -> Vec<num::Rational> {
    x.into_iter().map(|v| v.0).collect()
}

/// A support as `support` gives it: `(places, reached)`.
fn support_out<'py>(
    py: Python<'py>,
    s: &table::Support,
) -> PyResult<(Vec<Place<'py>>, Bound<'py, PyAny>)> {
    let places = s
        .places
        .iter()
        .map(|p| {
            Ok((
                point(py, &p.point)?,
                fractions(py, &p.outputs)?,
                p.counts.clone(),
            ))
        })
        .collect::<PyResult<Vec<_>>>()?;
    Ok((places, fraction(py, &s.reached)?))
}

/// `agreement` as a fold the caller holds: `add(x, y)` and `add_all(points)` add labelled points,
/// `merge(other)` adds another fold's, and `result()` is the share decided right of the points
/// kept, an exact `Fraction`, at any point. `keep` is `all`, or `only` with a filter on
/// `outcome` (right or wrong) or `class`; `seen` and `kept` count the points. `bytes()`,
/// `digest()` and `AgreementFold.read(data)` write it, name it and read it back.
/// `mode` is `"exact"` when none is given.
#[pyclass(frozen, module = "fastwsp.law.table", name = "AgreementFold")]
struct PyAgreementFold(std::sync::Mutex<table::AgreementFold>);

#[pymethods]
impl PyAgreementFold {
    #[new]
    #[pyo3(signature = (net, mode = None, keep = None))]
    fn new(net: &PyNetwork, mode: Option<&str>, keep: Option<&str>) -> PyResult<Self> {
        let mode: net::Mode = mode.unwrap_or("exact").parse().map_err(refused)?;
        table::AgreementFold::new(net.0.clone(), mode, keep_of(keep)?)
            .map(|f| Self(std::sync::Mutex::new(f)))
            .map_err(refused)
    }

    /// Adds one point: its input and its class.
    fn add(&self, x: Vec<Exact>, y: Count<usize>) -> PyResult<()> {
        let added = locked(&self.0).add(&values(x), y.0);
        added.map_err(refused)
    }

    /// Adds every `(point, class)` of the list, in order; a point refused adds none.
    fn add_all(&self, points: Vec<(Vec<Exact>, Count<usize>)>) -> PyResult<()> {
        let added = locked(&self.0).add_all(&labelled(points));
        added.map_err(refused)
    }

    /// Adds the rows of `x`, a `Block` of shape `[n, inputs]`, each with its class from `y`, a
    /// `Block` of shape `[n]`, in order; a point refused adds none.
    fn add_block(&self, x: &PyBlock, y: &PyBlock) -> PyResult<()> {
        let added = locked(&self.0).add_block(&x.0, &y.0);
        added.map_err(refused)
    }

    /// Adds every point of `other`, a fold of the same network, mode and policy.
    fn merge(&self, other: &PyAgreementFold) -> PyResult<()> {
        let theirs = locked(&other.0).clone();
        let merged = locked(&self.0).merge(&theirs);
        merged.map_err(refused)
    }

    /// The share of the points kept that the network decides right, a `Fraction`.
    fn result<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let got = locked(&self.0).result();
        fraction(py, &got.map_err(refused)?)
    }

    #[getter]
    fn seen(&self) -> u64 {
        locked(&self.0).seen()
    }

    #[getter]
    fn kept(&self) -> u64 {
        locked(&self.0).kept()
    }

    #[getter]
    fn keep(&self) -> String {
        locked(&self.0).keep().to_string()
    }

    /// The fold as ledger fields: `record agreement-fold`, `keep`, `mode`, `network`, `right`,
    /// `kept` and `seen`. `AgreementFold.read` reads them back.
    fn bytes<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &locked(&self.0).bytes())
    }

    /// The SHA-256 of `bytes()`, in hex.
    fn digest(&self) -> String {
        locked(&self.0).digest()
    }

    /// A fold read back from `bytes()`, to go on as it would have. Refused with `OutsideDomain`,
    /// naming the first field that does not read.
    #[staticmethod]
    fn read(data: &[u8]) -> PyResult<Self> {
        table::AgreementFold::read(data)
            .map(|f| Self(std::sync::Mutex::new(f)))
            .map_err(refused)
    }

    fn __repr__(&self) -> String {
        let f = locked(&self.0);
        format!(
            "AgreementFold(seen={}, kept={}, keep={:?})",
            f.seen(),
            f.kept(),
            f.keep().to_string()
        )
    }
}

/// `support` as a fold the caller holds: `add(x, part)` adds a point to a part, the part aimed at
/// being 0, and `add_all(points, part)` adds a list of `(point, label)` pairs, as a split's parts
/// give them, whose labels are not read. `result()` is `(places, reached)`, as `support` gives
/// it, over the points kept. `keep` is `all` or `last w`; `seen` and `kept` count the points.
/// `bytes()`, `digest()` and `SupportFold.read(data)` write it, name it and read it back.
#[pyclass(frozen, module = "fastwsp.law.table", name = "SupportFold")]
struct PySupportFold(std::sync::Mutex<table::SupportFold>);

#[pymethods]
impl PySupportFold {
    #[new]
    #[pyo3(signature = (net, domain, parts, keep = None))]
    fn new(
        net: &PyNetwork,
        domain: Vec<Vec<Exact>>,
        parts: Count<usize>,
        keep: Option<&str>,
    ) -> PyResult<Self> {
        table::SupportFold::new(net.0.clone(), self::domain(domain), parts.0, keep_of(keep)?)
            .map(|f| Self(std::sync::Mutex::new(f)))
            .map_err(refused)
    }

    /// Adds one point to part `part`.
    fn add(&self, x: Vec<Exact>, part: Count<usize>) -> PyResult<()> {
        let added = locked(&self.0).add(&values(x), part.0);
        added.map_err(refused)
    }

    /// Adds every `(point, label)` of the list to part `part`, in order; a point refused adds
    /// none.
    fn add_all(
        &self,
        points: Vec<(Vec<Exact>, Bound<'_, PyAny>)>,
        part: Count<usize>,
    ) -> PyResult<()> {
        let xs: Vec<Vec<num::Rational>> = points.into_iter().map(|(x, _)| values(x)).collect();
        let added = locked(&self.0).add_all(&xs, part.0);
        added.map_err(refused)
    }

    /// Adds every point of `other`, a fold of the same network, domain, parts and policy.
    fn merge(&self, other: &PySupportFold) -> PyResult<()> {
        let theirs = locked(&other.0).clone();
        let merged = locked(&self.0).merge(&theirs);
        merged.map_err(refused)
    }

    /// Where the points kept lie: `(places, reached)`, as `support` gives it.
    fn result<'py>(&self, py: Python<'py>) -> PyResult<(Vec<Place<'py>>, Bound<'py, PyAny>)> {
        let got = locked(&self.0).result();
        support_out(py, &got.map_err(refused)?)
    }

    #[getter]
    fn seen(&self) -> u64 {
        locked(&self.0).seen()
    }

    #[getter]
    fn kept(&self) -> u64 {
        locked(&self.0).kept()
    }

    #[getter]
    fn keep(&self) -> String {
        locked(&self.0).keep().to_string()
    }

    /// The fold as ledger fields: `record support-fold`, `keep`, `network`, each input's
    /// `values`, `parts`, each `place` with points or each `item` kept, and `seen`.
    /// `SupportFold.read` reads them back.
    fn bytes<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &locked(&self.0).bytes())
    }

    /// The SHA-256 of `bytes()`, in hex.
    fn digest(&self) -> String {
        locked(&self.0).digest()
    }

    /// A fold read back from `bytes()`, to go on as it would have.
    #[staticmethod]
    fn read(data: &[u8]) -> PyResult<Self> {
        table::SupportFold::read(data)
            .map(|f| Self(std::sync::Mutex::new(f)))
            .map_err(refused)
    }

    fn __repr__(&self) -> String {
        let f = locked(&self.0);
        format!(
            "SupportFold(seen={}, kept={}, keep={:?})",
            f.seen(),
            f.kept(),
            f.keep().to_string()
        )
    }
}

/// A copy drawn from the network's symmetries, from the stream `sym.copy` of `seed`: each hidden
/// layer's units permuted, then each moved by a scale or a sign its activation admits. Other
/// weights, the same function.
#[pyfunction]
fn sym_symmetric_copy(net: &PyNetwork, seed: Count<u64>) -> PyResult<PyNetwork> {
    sym::symmetric_copy(&net.0, seed::Seed(seed.0))
        .map(PyNetwork)
        .map_err(refused)
}

/// Reorders the units of a hidden layer: new unit r is old unit `order[r]`.
#[pyfunction]
fn sym_permute(net: &PyNetwork, layer: &str, order: Vec<Count<usize>>) -> PyResult<PyNetwork> {
    let order: Vec<usize> = order.into_iter().map(|o| o.0).collect();
    sym::permute(&net.0, layer, &order)
        .map(PyNetwork)
        .map_err(refused)
}

/// Scales one unit in by `c` and out by `1/c`; refused where it is no symmetry.
#[pyfunction]
fn sym_rescale(net: &PyNetwork, layer: &str, unit: Count<usize>, c: Exact) -> PyResult<PyNetwork> {
    sym::rescale(&net.0, layer, unit.0, &c.0)
        .map(PyNetwork)
        .map_err(refused)
}

/// Negates one unit in and out; refused on relu.
#[pyfunction]
fn sym_flip(net: &PyNetwork, layer: &str, unit: Count<usize>) -> PyResult<PyNetwork> {
    sym::flip(&net.0, layer, unit.0)
        .map(PyNetwork)
        .map_err(refused)
}

/// The canonical form under the symmetries each layer's activation admits.
/// A hidden unit whose incoming row is zero, or two units of a layer with one row once normalized,
/// is refused: neither has a canonical place.
#[pyfunction]
fn sym_canonical(net: &PyNetwork) -> PyResult<PyNetwork> {
    sym::canonical(&net.0).map(PyNetwork).map_err(refused)
}

/// The size of a compiled rule list, before compiling: `layout="weighted"` or `"layered"`.
#[pyfunction]
#[pyo3(signature = (d, steps, rules, actions, layout = None))]
fn count_compiled_size(
    d: Width,
    steps: Width,
    rules: Width,
    actions: Width,
    layout: Option<&str>,
) -> PyResult<u128> {
    count::compiled_size(
        d.0,
        steps.0,
        rules.0,
        actions.0,
        choice::<count::Layout>(layout)?,
    )
    .map_err(refused)
}

/// The signature of a network: its exact share of zero weights, and its number of distinct values.
#[pyfunction]
fn count_signature<'py>(py: Python<'py>, net: &PyNetwork) -> PyResult<(Bound<'py, PyAny>, usize)> {
    let (zeros, distinct) = count::signature(&net.0).map_err(refused)?;
    Ok((fraction(py, &zeros)?, distinct))
}

/// How far rounding a unit's weights to `decimals` places can move it, at input `x`:
/// δ(‖x‖₁ + 1) with δ = 1/(2·10^decimals), as an exact `Fraction`.
#[pyfunction]
fn count_rounding_shift<'py>(
    py: Python<'py>,
    x: Vec<Exact>,
    decimals: Count<u32>,
) -> PyResult<Bound<'py, PyAny>> {
    let x: Vec<num::Rational> = x.into_iter().map(|v| v.0).collect();
    fraction(py, &count::rounding_shift(&x, decimals.0).map_err(refused)?)
}

/// The step `[a · x >= threshold]` on whole-number inputs: `relu(a·x − c + 1) − relu(a·x − c)`.
#[pyfunction]
fn build_step(coefficients: Vec<Exact>, threshold: Exact) -> PyResult<PyNetwork> {
    let a: Vec<num::Rational> = coefficients.into_iter().map(|v| v.0).collect();
    build::step(&a, &threshold.0)
        .map(PyNetwork)
        .map_err(refused)
}

/// AND of `m` bits: `relu(sum − (m − 1))`, widths `[m, 1, 1]`.
#[pyfunction]
fn build_conj(m: Count<usize>) -> PyResult<PyNetwork> {
    build::conj(m.0).map(PyNetwork).map_err(refused)
}

/// OR of `m` bits: `1 − relu(1 − sum)`, widths `[m, 1, 1]`.
#[pyfunction]
fn build_disj(m: Count<usize>) -> PyResult<PyNetwork> {
    build::disj(m.0).map(PyNetwork).map_err(refused)
}

/// NOT of one bit: `relu(1 − z)`, widths `[1, 1, 1]`.
#[pyfunction]
fn build_neg() -> PyResult<PyNetwork> {
    build::neg().map(PyNetwork).map_err(refused)
}

/// XOR of two bits: `relu(a + b) − 2 relu(a + b − 1)`, widths `[2, 2, 1]`.
#[pyfunction]
fn build_xor() -> PyResult<PyNetwork> {
    build::xor().map(PyNetwork).map_err(refused)
}

/// Parity of `n` bits with `n` hidden units, widths `[n, n, 1]`.
#[pyfunction]
fn build_parity(n: Count<usize>) -> PyResult<PyNetwork> {
    build::parity(n.0).map(PyNetwork).map_err(refused)
}

/// The priority weights of `r` rules, `[2^r, …, 4, 2]`, as `int`s.
#[pyfunction]
fn build_priority(r: Count<usize>) -> PyResult<Vec<u128>> {
    build::priority(r.0).map_err(refused)
}

/// The priority layer of `r` units: the one-hot of the first 1 among its inputs.
#[pyfunction]
fn build_priority_layer(r: Count<usize>) -> PyResult<PyNetwork> {
    build::priority_layer(r.0).map(PyNetwork).map_err(refused)
}

/// The piecewise-linear curve through `knots`, a list of `(x, y)` with `x` increasing: one
/// hidden unit for each segment, exact at every knot.
#[pyfunction]
fn build_curve(knots: Vec<(Exact, Exact)>) -> PyResult<PyNetwork> {
    let knots: Vec<(num::Rational, num::Rational)> =
        knots.into_iter().map(|(x, y)| (x.0, y.0)).collect();
    build::curve(&knots).map(PyNetwork).map_err(refused)
}

/// The soft step `tanh(gain · (x − threshold))`, one tanh unit. Evaluate it in float mode.
#[pyfunction]
fn build_soft_step(threshold: Exact, gain: Exact) -> PyResult<PyNetwork> {
    build::soft_step(&threshold.0, &gain.0)
        .map(PyNetwork)
        .map_err(refused)
}

/// The network of a symmetric function of `n` bits: `values[s]` is its whole-number value when
/// `s` bits are 1, for `s = 0 … n`. Widths `[n, n, 1]`.
#[pyfunction]
fn build_compile_symmetric(values: Vec<Exact>) -> PyResult<PyNetwork> {
    let values: Vec<num::Rational> = values.into_iter().map(|v| v.0).collect();
    build::compile_symmetric(&values)
        .map(PyNetwork)
        .map_err(refused)
}

/// The network of a truth table: `table` has an action for each of the `2^n` inputs in product
/// order, `x0` the most significant bit. One rule per entry that is not `default`.
/// `layout` is `"weighted"` when none is given.
#[pyfunction]
#[pyo3(signature = (table, default, actions, layout = None, cap = Count(16)))]
fn build_compile_truth_table(
    table: Vec<Count<usize>>,
    default: Count<usize>,
    actions: Count<usize>,
    layout: Option<&str>,
    cap: Count<u32>,
) -> PyResult<PyNetwork> {
    let table: Vec<usize> = table.into_iter().map(|t| t.0).collect();
    let layout = choice::<count::Layout>(layout)?;
    build::compile_truth_table(&table, default.0, actions.0, layout, cap.0)
        .map(PyNetwork)
        .map_err(refused)
}

/// `layer` gains one unit, last, with these `incoming` weights and `bias`; the next layer gives it
/// weight 0, so the outputs do not change.
#[pyfunction]
fn grow_add_silent_unit(
    net: &PyNetwork,
    layer: &str,
    incoming: Vec<Exact>,
    bias: Exact,
) -> PyResult<PyNetwork> {
    let incoming: Vec<num::Rational> = incoming.into_iter().map(|v| v.0).collect();
    grow::add_silent_unit(&net.0, layer, &incoming, &bias.0)
        .map(PyNetwork)
        .map_err(refused)
}

/// The network reads one more input, last, and every unit of the first layer gives it weight 0, so
/// on the old inputs the outputs do not change, whatever the new input holds.
#[pyfunction]
fn grow_add_silent_input(net: &PyNetwork) -> PyResult<PyNetwork> {
    grow::add_silent_input(&net.0)
        .map(PyNetwork)
        .map_err(refused)
}

/// `unit` of `layer` is copied, the copy last, and each copy sends half of its outgoing weights.
#[pyfunction]
fn grow_split_unit(net: &PyNetwork, layer: &str, unit: Count<usize>) -> PyResult<PyNetwork> {
    grow::split_unit(&net.0, layer, unit.0)
        .map(PyNetwork)
        .map_err(refused)
}

/// A list or a tuple, as its items; anything else, including text, is not one.
fn items<'py>(ob: &Bound<'py, PyAny>) -> Option<Vec<Bound<'py, PyAny>>> {
    if ob.is_instance_of::<PyList>() || ob.is_instance_of::<PyTuple>() {
        ob.try_iter().ok()?.collect::<PyResult<Vec<_>>>().ok()
    } else {
        None
    }
}

/// One value as the gates read it: an exact number, a double, or something that is not a number.
/// A whole number past 128 bits reads as its double, or as the largest double of its sign.
fn gate_value(ob: &Bound<'_, PyAny>) -> gate::Value {
    if ob.is_instance_of::<PyBool>() || ob.is_instance_of::<PyString>() {
        return gate::Value::Other;
    }
    if let Ok(r) = ob.cast::<PyRational>() {
        return gate::Value::Exact(r.get().0);
    }
    if ob.is_instance_of::<PyFloat>() {
        return ob.extract().map_or(gate::Value::Other, gate::Value::Float);
    }
    let part = |name: &str| {
        ob.getattr(name)
            .ok()
            .filter(|v| v.is_instance_of::<PyInt>())
    };
    let (Some(n), Some(d)) = (part("numerator"), part("denominator")) else {
        return gate::Value::Other;
    };
    if let (Ok(n), Ok(d)) = (n.extract::<i128>(), d.extract::<i128>()) {
        if let Ok(r) = num::Rational::new(n, d) {
            return gate::Value::Exact(r);
        }
    }
    let negative = ob.lt(0).unwrap_or(false);
    gate::Value::Float(
        ob.extract::<f64>()
            .unwrap_or(if negative { -f64::MAX } else { f64::MAX }),
    )
}

fn written(layer: &Bound<'_, PyAny>) -> Option<gate::Written> {
    let parts = items(layer)?;
    let [w, b, act] = parts.as_slice() else {
        return None;
    };
    let w = items(w)?
        .iter()
        .map(|row| Some(items(row)?.iter().map(gate_value).collect()))
        .collect::<Option<Vec<_>>>()?;
    let b = items(b)?.iter().map(gate_value).collect();
    if !act.is_instance_of::<PyString>() {
        return None;
    }
    Some(gate::Written {
        w,
        b,
        act: act.extract().ok()?,
    })
}

/// Whatever the gates are handed: a `Network`, a text in the one grammar, or layers as plain
/// lists. Reading it never fails; what does not read is unreadable, and fails the shape gate.
struct Candidate(gate::Candidate);

impl<'py> FromPyObject<'_, 'py> for Candidate {
    type Error = PyErr;

    fn extract(ob: pyo3::Borrowed<'_, 'py, PyAny>) -> PyResult<Self> {
        if let Ok(n) = ob.cast::<PyNetwork>() {
            return Ok(Self(gate::Candidate::from(&n.get().0)));
        }
        if ob.is_instance_of::<PyString>() {
            let text: String = ob.extract()?;
            return Ok(Self(gate::Candidate::read(&text)));
        }
        let layers = items(&ob).and_then(|l| l.iter().map(written).collect::<Option<Vec<_>>>());
        Ok(Self(layers.map_or(
            gate::Candidate::Unreadable,
            gate::Candidate::Layers,
        )))
    }
}

/// The validity gates a candidate fails, in the order `"shape"`, `"finite"`, `"bound"`, `"size"`;
/// an empty list when it passes them all. The candidate is a `Network`, a text, or plain lists
/// `[(W, b, activation), ...]`, and whatever it is, the answer is a list, never an error.
#[pyfunction]
fn gate_check(
    candidate: Candidate,
    inputs: Count<usize>,
    outputs: Count<usize>,
    max_params: Count<u128>,
) -> Vec<&'static str> {
    gate::check(&candidate.0, inputs.0, outputs.0, max_params.0)
        .into_iter()
        .map(gate::Gate::name)
        .collect()
}

/// What a case of the spot check states: an `int` is the decision, a list the exact outputs.
struct Stated(gate::Stated);

impl<'py> FromPyObject<'_, 'py> for Stated {
    type Error = PyErr;

    fn extract(ob: pyo3::Borrowed<'_, 'py, PyAny>) -> PyResult<Self> {
        if ob.is_instance_of::<PyInt>() && !ob.is_instance_of::<PyBool>() {
            let d: Count<usize> = ob.extract()?;
            return Ok(Self(gate::Stated::Decision(d.0)));
        }
        let outs: Vec<Exact> = ob.extract()?;
        Ok(Self(gate::Stated::Outputs(
            outs.into_iter().map(|v| v.0).collect(),
        )))
    }
}

/// The spot check: `cases` is a list of `(x, stated)`, where `stated` is the intended decision
/// (an `int`) or the intended outputs (a list). The answer is the indices of the cases the network
/// gets wrong, empty when it gets them all right.
#[pyfunction]
fn gate_spot_check(net: &PyNetwork, cases: Vec<(Vec<Exact>, Stated)>) -> PyResult<Vec<usize>> {
    let cases: Vec<(Vec<num::Rational>, gate::Stated)> = cases
        .into_iter()
        .map(|(x, s)| (x.into_iter().map(|v| v.0).collect(), s.0))
        .collect();
    gate::spot_check(&net.0, &cases).map_err(refused)
}

/// An identity layer after `after`: plain, a relu `W = I` refused unless `after` is relu; or
/// `paired`, `relu(x) − relu(−x)` at twice the width, exact after any layer. Inserted layers take
/// fresh names after `after`, and no layer is renamed.
#[pyfunction]
#[pyo3(signature = (net, after, paired = false))]
fn grow_add_identity_layer(net: &PyNetwork, after: &str, paired: bool) -> PyResult<PyNetwork> {
    grow::add_identity_layer(&net.0, after, paired)
        .map(PyNetwork)
        .map_err(refused)
}

/// A near-identity tanh layer `tanh(eps · h)` after `after`, with `1/eps` folded into the next
/// layer. Its miss is at most `eps² |h|³ / 3`; evaluate it in float mode.
#[pyfunction]
fn grow_add_near_identity_layer(net: &PyNetwork, after: &str, eps: Exact) -> PyResult<PyNetwork> {
    grow::add_near_identity_layer(&net.0, after, &eps.0)
        .map(PyNetwork)
        .map_err(refused)
}

/// A box: one `(lo, hi)` per input, exact.
fn ranges(r#box: Vec<(Exact, Exact)>) -> Vec<bound::Range> {
    r#box.into_iter().map(|(lo, hi)| (lo.0, hi.0)).collect()
}

/// Exact `(lo, hi)` pairs as `(Fraction, Fraction)` tuples.
fn range_pairs<'py>(
    py: Python<'py>,
    rs: &[bound::Range],
) -> PyResult<Vec<(Bound<'py, PyAny>, Bound<'py, PyAny>)>> {
    rs.iter()
        .map(|(lo, hi)| Ok((fraction(py, lo)?, fraction(py, hi)?)))
        .collect()
}

/// The exact interval of each output over the box, one `(lo, hi)` per input; with `layers`, the
/// pre-activation interval of every layer instead. Refused for a tanh network, a box of the wrong
/// length, or `lo > hi`.
#[pyfunction]
#[pyo3(signature = (net, r#box, layers = false))]
fn bound_interval<'py>(
    py: Python<'py>,
    net: &PyNetwork,
    r#box: Vec<(Exact, Exact)>,
    layers: bool,
) -> PyResult<Bound<'py, PyAny>> {
    let domain = ranges(r#box);
    if layers {
        let all = bound::interval_layers(&net.0, &domain).map_err(refused)?;
        let out: Vec<_> = all
            .iter()
            .map(|l| range_pairs(py, l))
            .collect::<PyResult<_>>()?;
        return Ok(out.into_pyobject(py)?.into_any());
    }
    let out = bound::interval(&net.0, &domain).map_err(refused)?;
    Ok(range_pairs(py, &out)?.into_pyobject(py)?.into_any())
}

/// The bounds of each output over the box by linear relaxation, back-substituted to the input and
/// intersected with the interval step; with `layers`, every layer's pre-activation bounds. Never
/// looser than `interval`.
#[pyfunction]
#[pyo3(signature = (net, r#box, layers = false))]
fn bound_linear<'py>(
    py: Python<'py>,
    net: &PyNetwork,
    r#box: Vec<(Exact, Exact)>,
    layers: bool,
) -> PyResult<Bound<'py, PyAny>> {
    let domain = ranges(r#box);
    if layers {
        let all = bound::linear_layers(&net.0, &domain).map_err(refused)?;
        let out: Vec<_> = all
            .iter()
            .map(|l| range_pairs(py, l))
            .collect::<PyResult<_>>()?;
        return Ok(out.into_pyobject(py)?.into_any());
    }
    let out = bound::linear(&net.0, &domain).map_err(refused)?;
    Ok(range_pairs(py, &out)?.into_pyobject(py)?.into_any())
}

/// Whether the decision at `x` survives rounding every weight and bias by at most `delta`: its
/// output's lower bound strictly above every other's upper bound, so a tie is never safe.
#[pyfunction]
fn bound_decision_safe(net: &PyNetwork, x: Vec<Exact>, delta: Exact) -> PyResult<bool> {
    let x: Vec<num::Rational> = x.into_iter().map(|v| v.0).collect();
    bound::decision_safe(&net.0, &x, &delta.0).map_err(refused)
}

/// An objective `(g, g0)`: one exact coefficient per output, and a constant.
type PyObjective = (Vec<Exact>, Exact);

fn objective(o: PyObjective) -> bound::Objective {
    (o.0.into_iter().map(|v| v.0).collect(), o.1 .0)
}

/// A tree node as nested tuples: `("leaf", u)`, `("inactive", u, child)`, `("active", u, child)`
/// or `("branch", active, inactive)`.
fn node_out<'py>(py: Python<'py>, node: &bound::Node) -> PyResult<Bound<'py, PyAny>> {
    let t = match node {
        bound::Node::Leaf(u) => ("leaf", fractions(py, u)?).into_pyobject(py)?.into_any(),
        bound::Node::Inactive(u, c) => ("inactive", fractions(py, u)?, node_out(py, c)?)
            .into_pyobject(py)?
            .into_any(),
        bound::Node::Active(u, c) => ("active", fractions(py, u)?, node_out(py, c)?)
            .into_pyobject(py)?
            .into_any(),
        bound::Node::Branch(a, i) => ("branch", node_out(py, a)?, node_out(py, i)?)
            .into_pyobject(py)?
            .into_any(),
    };
    Ok(t)
}

/// A tree node read back from nested tuples; what does not read is a reason, not an exception.
fn node_in(ob: &Bound<'_, PyAny>) -> Result<bound::Node, String> {
    let parts = items(ob).ok_or("a node is not a tuple")?;
    let tag: String = parts
        .first()
        .ok_or("an empty node")?
        .extract()
        .map_err(|_| "a node's tag is not text")?;
    let mults = |i: usize| -> Result<Vec<num::Rational>, String> {
        let u: Vec<Exact> = parts
            .get(i)
            .ok_or(format!("a {tag} node has no multipliers"))?
            .extract()
            .map_err(|_| format!("a {tag} node's multipliers are not exact numbers"))?;
        Ok(u.into_iter().map(|v| v.0).collect())
    };
    let child = |i: usize| -> Result<Box<bound::Node>, String> {
        Ok(Box::new(node_in(
            parts
                .get(i)
                .ok_or(format!("a {tag} node is missing a child"))?,
        )?))
    };
    let want = |n: usize| {
        if parts.len() == n {
            Ok(())
        } else {
            Err(format!("a {tag} node has {} parts, not {n}", parts.len()))
        }
    };
    match tag.as_str() {
        "leaf" => {
            let n = bound::Node::Leaf(mults(1)?);
            want(2).map(|()| n)
        }
        "inactive" => {
            let n = bound::Node::Inactive(mults(1)?, child(2)?);
            want(3).map(|()| n)
        }
        "active" => {
            let n = bound::Node::Active(mults(1)?, child(2)?);
            want(3).map(|()| n)
        }
        "branch" => {
            let n = bound::Node::Branch(child(1)?, child(2)?);
            want(3).map(|()| n)
        }
        other => Err(format!("a node tagged {other:?}")),
    }
}

/// The exact maximum of `g · y + g0` over the box, by branch and bound, as a certificate:
/// `{"bound", "x", "tree", "leaves", "branches", "fixed"}`. Refused past `cap` leaves, 4096
/// unless given.
#[pyfunction]
#[pyo3(signature = (net, r#box, objective, cap = Count(4096)))]
fn bound_complete<'py>(
    py: Python<'py>,
    net: &PyNetwork,
    r#box: Vec<(Exact, Exact)>,
    objective: PyObjective,
    cap: Count<usize>,
) -> PyResult<Bound<'py, PyDict>> {
    let cert = bound::complete(&net.0, &ranges(r#box), &self::objective(objective), cap.0)
        .map_err(refused)?;
    let (leaves, branches, fixed) = cert.size();
    let d = PyDict::new(py);
    d.set_item("bound", fraction(py, &cert.bound)?)?;
    d.set_item("x", fractions(py, &cert.x)?)?;
    d.set_item("tree", node_out(py, &cert.tree)?)?;
    d.set_item("leaves", leaves)?;
    d.set_item("branches", branches)?;
    d.set_item("fixed", fixed)?;
    Ok(d)
}

/// `("proven", bound)` when `g · y + g0 ≤ c` everywhere on the box, the boundary included, with
/// the exact maximum; otherwise `("counterexample", x)`. `cap` is 4096 unless given.
#[pyfunction]
#[pyo3(signature = (net, r#box, objective, c, cap = Count(4096)))]
fn bound_query<'py>(
    py: Python<'py>,
    net: &PyNetwork,
    r#box: Vec<(Exact, Exact)>,
    objective: PyObjective,
    c: Exact,
    cap: Count<usize>,
) -> PyResult<Bound<'py, PyAny>> {
    let answer = bound::query(
        &net.0,
        &ranges(r#box),
        &self::objective(objective),
        &c.0,
        cap.0,
    )
    .map_err(refused)?;
    Ok(match answer {
        bound::Answer::Proven(b) => ("proven", fraction(py, &b)?).into_pyobject(py)?.into_any(),
        bound::Answer::Counterexample(x) => ("counterexample", fractions(py, &x)?)
            .into_pyobject(py)?
            .into_any(),
    })
}

/// The reasons a certificate fails, checked against the network alone; empty when it holds.
#[pyfunction]
fn bound_verify(
    net: &PyNetwork,
    r#box: Vec<(Exact, Exact)>,
    objective: PyObjective,
    certificate: &Bound<'_, PyDict>,
) -> PyResult<Vec<String>> {
    let get = |k: &str| certificate.get_item(k).ok().flatten();
    let Some(bound) = get("bound").and_then(|b| b.extract::<Exact>().ok()) else {
        return Ok(vec!["the certificate has no exact bound".into()]);
    };
    let Some(x) = get("x").and_then(|x| x.extract::<Vec<Exact>>().ok()) else {
        return Ok(vec!["the certificate has no exact point x".into()]);
    };
    let tree = match get("tree")
        .ok_or_else(|| "the certificate has no tree".to_string())
        .and_then(|t| node_in(&t))
    {
        Ok(t) => t,
        Err(reason) => return Ok(vec![format!("the tree does not read: {reason}")]),
    };
    let cert = bound::Certificate {
        bound: bound.0,
        x: x.into_iter().map(|v| v.0).collect(),
        tree,
    };
    bound::verify(&net.0, &ranges(r#box), &self::objective(objective), &cert).map_err(refused)
}

/// Each relu layer's units as `"dead"`, `"active"` or `"unstable"` over the box; `None` for a
/// layer that is not relu.
#[pyfunction]
fn bound_unit_status(
    net: &PyNetwork,
    r#box: Vec<(Exact, Exact)>,
) -> PyResult<Vec<Option<Vec<&'static str>>>> {
    let status = bound::unit_status(&net.0, &ranges(r#box)).map_err(refused)?;
    Ok(status
        .into_iter()
        .map(|l| l.map(|units| units.iter().map(|s| s.name()).collect()))
        .collect())
}

/// The network without the hidden units nothing hears; the function is unchanged everywhere.
#[pyfunction]
fn shrink_drop_unheard(net: &PyNetwork) -> PyResult<PyNetwork> {
    shrink::drop_unheard(&net.0).map(PyNetwork).map_err(refused)
}

/// The network without `input`, which no unit of the first layer hears; the later inputs move down
/// one, and on the remaining inputs the function is unchanged.
#[pyfunction]
fn shrink_drop_unheard_input(net: &PyNetwork, input: Count<usize>) -> PyResult<PyNetwork> {
    shrink::drop_unheard_input(&net.0, input.0)
        .map(PyNetwork)
        .map_err(refused)
}

/// The network with proportional duplicate units merged into the earlier one.
#[pyfunction]
fn shrink_merge_duplicates(net: &PyNetwork) -> PyResult<PyNetwork> {
    shrink::merge_duplicates(&net.0)
        .map(PyNetwork)
        .map_err(refused)
}

/// The network without its exact identity layers, plain or paired.
#[pyfunction]
fn shrink_drop_identity_layers(net: &PyNetwork) -> PyResult<PyNetwork> {
    shrink::drop_identity_layers(&net.0)
        .map(PyNetwork)
        .map_err(refused)
}

/// The network without the relu units dead on the box; unchanged on the box, no claim off it.
#[pyfunction]
fn shrink_drop_dead(net: &PyNetwork, r#box: Vec<(Exact, Exact)>) -> PyResult<PyNetwork> {
    shrink::drop_dead(&net.0, &ranges(r#box))
        .map(PyNetwork)
        .map_err(refused)
}

/// A rule: its comparisons `(coefficients, op, rhs)` and its action.
type PyRule = (Vec<(Vec<Exact>, String, Exact)>, Count<usize>);

fn rule(r: PyRule) -> PyResult<build::Rule> {
    let comparisons =
        r.0.into_iter()
            .map(|(a, op, rhs)| {
                Ok(build::Comparison {
                    coefficients: a.into_iter().map(|v| v.0).collect(),
                    relation: op.parse().map_err(refused)?,
                    rhs: rhs.0,
                })
            })
            .collect::<PyResult<Vec<_>>>()?;
    Ok(build::Rule {
        comparisons,
        action: r.1 .0,
    })
}

/// Compiles a rule list: `rules` is a list of `(comparisons, action)`, a comparison is
/// `(coefficients, op, rhs)` with `op` one of `">="`, `"<"`, `"<="`, `">"`, `"=="`. The first rule
/// that holds answers; `default` answers when none does. `actions` is the number of outputs.
/// `domain` lists every whole value of each input: `[0, 7]` is the two values 0 and 7, and
/// `range(8)` is 0 to 7. A recipe's `compile_rules` takes `[low, high]` ranges instead.
/// `layout` is `"weighted"` or `"layered"`.
#[pyfunction]
#[pyo3(signature = (rules, default, actions, domain, layout = None))]
fn build_compile_rules(
    rules: Vec<PyRule>,
    default: Count<usize>,
    actions: Count<usize>,
    domain: Vec<Vec<Exact>>,
    layout: Option<&str>,
) -> PyResult<PyNetwork> {
    let rules = rules.into_iter().map(rule).collect::<PyResult<Vec<_>>>()?;
    let layout = choice::<count::Layout>(layout)?;
    build::compile_rules(&rules, default.0, actions.0, &self::domain(domain), layout)
        .map(PyNetwork)
        .map_err(refused)
}

/// True when the two networks give exactly the same outputs at every point of the domain.
#[pyfunction]
fn table_same_function(a: &PyNetwork, b: &PyNetwork, domain: Vec<Vec<Exact>>) -> PyResult<bool> {
    table::same_function(&a.0, &b.0, &self::domain(domain)).map_err(refused)
}

/// A layer as plain lists: `W` row by row, `b`, and the activation's name.
type Plain<'py> = (
    Vec<Vec<Bound<'py, PyAny>>>,
    Vec<Bound<'py, PyAny>>,
    &'static str,
);

/// A feed-forward network with exact weights. Built by `text.parse`, changed by `edit.apply`;
/// equal networks have equal hashes. `str(net)` is its dense, exact text.
#[pyclass(frozen, eq, hash, module = "fastwsp.ground.net", name = "Network")]
#[derive(PartialEq, Eq, Hash)]
struct PyNetwork(net::Network<num::Rational>);

#[pymethods]
impl PyNetwork {
    /// The all-zero network with the architecture and layer names of `net`.
    #[staticmethod]
    fn zeros_like(net: &Self) -> Self {
        Self(net.0.zeros_like())
    }

    /// A random rational network drawn from the stream `net.random` of `seed`. Each weight is
    /// `n/d` with `n` from `numerators` and `d` from `denominators` (defaults ±1..±4 and 1, 2, 4);
    /// the units of each layer are pairwise distinct. `acts` defaults to relu, then linear last.
    #[staticmethod]
    #[pyo3(signature = (widths, seed, numerators = None, denominators = None, acts = None))]
    fn random(
        widths: Vec<Count<usize>>,
        seed: Count<u64>,
        numerators: Option<Vec<Signed>>,
        denominators: Option<Vec<Signed>>,
        acts: Option<Vec<String>>,
    ) -> PyResult<Self> {
        let widths: Vec<usize> = widths.into_iter().map(|w| w.0).collect();
        let ints = |v: Vec<Signed>| v.into_iter().map(|s| s.0).collect::<Vec<i128>>();
        let (nums, dens) = (numerators.map(ints), denominators.map(ints));
        let acts = acts
            .map(|a| {
                a.iter()
                    .map(|s| s.parse::<net::Act>())
                    .collect::<Result<Vec<_>, _>>()
            })
            .transpose()
            .map_err(refused)?;
        net::Network::random(
            &widths,
            seed::Seed(seed.0),
            nums.as_deref(),
            dens.as_deref(),
            acts.as_deref(),
        )
        .map(Self)
        .map_err(refused)
    }

    /// The widths, input first: `[n_0, n_1, …, n_L]`.
    #[getter]
    fn widths(&self) -> Vec<usize> {
        self.0.widths()
    }

    /// The layers' names, in order: `L1 … Lk`, unless growth inserted a layer.
    #[getter]
    fn names(&self) -> Vec<String> {
        self.0.names()
    }

    /// The activations, layer by layer: `relu`, `tanh` or `linear`.
    #[getter]
    fn acts(&self) -> Vec<&'static str> {
        self.0.acts().into_iter().map(net::Act::name).collect()
    }

    /// The weights as `Fraction`s, in the one order: layer by layer, `W` row by row, then `b`.
    /// With a layer name, that layer's only.
    #[pyo3(signature = (layer = None))]
    fn weights<'py>(
        &self,
        py: Python<'py>,
        layer: Option<&str>,
    ) -> PyResult<Vec<Bound<'py, PyAny>>> {
        fractions(py, &self.0.weights_of(layer).map_err(refused)?)
    }

    /// The layers as plain lists: `(W, b, activation)` for each, `W` a list of rows, every weight a
    /// `Fraction`.
    fn layers<'py>(&self, py: Python<'py>) -> PyResult<Vec<Plain<'py>>> {
        self.0
            .layers()
            .iter()
            .map(|l| {
                let w = (0..l.rows())
                    .map(|r| (0..l.cols()).map(|c| fraction(py, l.w(r, c))).collect())
                    .collect::<PyResult<Vec<_>>>()?;
                Ok((w, fractions(py, l.b_all())?, l.act().name()))
            })
            .collect()
    }

    /// The weight at an address, as a `Fraction`.
    fn get<'py>(&self, py: Python<'py>, address: &PyAddress) -> PyResult<Bound<'py, PyAny>> {
        fraction(py, self.0.get(&address.0).map_err(refused)?)
    }

    fn __str__(&self) -> String {
        text::render(&self.0, text::Layout::Dense, text::Digits::Exact)
    }

    fn __repr__(&self) -> String {
        format!("Network({})", text::Arch::of(&self.0))
    }
}

/// Where one weight lives: `Address("L1", row, col)` is `L1.W[row, col]`, and
/// `Address("L1", row)` is `L1.b[row]`.
#[pyclass(frozen, eq, hash, module = "fastwsp.ground.net", name = "Address")]
#[derive(PartialEq, Eq, Hash)]
struct PyAddress(net::Address);

#[pymethods]
impl PyAddress {
    #[new]
    #[pyo3(signature = (layer, row, col = None))]
    fn new(layer: String, row: Count<usize>, col: Option<Count<usize>>) -> Self {
        let row = row.0;
        let place = col.map_or(net::Place::B { row }, |col| net::Place::W {
            row,
            col: col.0,
        });
        Self(net::Address { layer, place })
    }

    #[getter]
    fn layer(&self) -> &str {
        &self.0.layer
    }

    #[getter]
    fn row(&self) -> usize {
        match self.0.place {
            net::Place::W { row, .. } | net::Place::B { row } => row,
        }
    }

    /// The column, or `None` for a bias.
    #[getter]
    fn col(&self) -> Option<usize> {
        match self.0.place {
            net::Place::W { col, .. } => Some(col),
            net::Place::B { .. } => None,
        }
    }

    fn __str__(&self) -> String {
        self.0.to_string()
    }

    fn __repr__(&self) -> String {
        format!("Address({})", self.0)
    }
}

/// The one seed of a run. `Seed(s).draw(name, k)` is draw k of the stream `name`: a 64-bit
/// integer fixed by the seed, the name and k alone.
#[pyclass(frozen, eq, hash, module = "fastwsp.ground.seed", name = "Seed")]
#[derive(PartialEq, Eq, Hash)]
struct PySeed(seed::Seed);

#[pymethods]
impl PySeed {
    #[new]
    fn new(value: Count<u64>) -> Self {
        Self(seed::Seed(value.0))
    }

    #[getter]
    fn value(&self) -> u64 {
        self.0 .0
    }

    fn draw(&self, name: &str, k: Count<u64>) -> u64 {
        self.0.draw(name, k.0)
    }

    fn __repr__(&self) -> String {
        format!("Seed({})", self.0 .0)
    }
}

/// Numerators of the integer type `T`: any buffer of `T`, as `array.array` or numpy gives one,
/// copied once in row-major order; or a list of ints, each in `T`'s range.
fn numerators<T>(ob: &Bound<'_, PyAny>) -> PyResult<Vec<T>>
where
    T: pyo3::buffer::Element + TryFrom<i128>,
{
    if let Ok(buffer) = pyo3::buffer::PyBuffer::<T>::get(ob) {
        return buffer.to_vec(ob.py());
    }
    let items: Vec<Signed> = ob.extract()?;
    items
        .into_iter()
        .map(|n| {
            T::try_from(n.0).map_err(|_| {
                refused(fastwsp::Error::Overflow {
                    operation: "a block",
                })
            })
        })
        .collect()
}

/// A block's denominator, refused with `Overflow` past `i64`.
fn block_denominator(d: Signed) -> PyResult<i64> {
    i64::try_from(d.0).map_err(|_| {
        refused(fastwsp::Error::Overflow {
            operation: "a block",
        })
    })
}

/// Exact numbers stacked in one array (BLOCK-VALUE): a shape, row-major, and a whole numerator
/// for each place over one positive denominator, always in its canonical form, the least
/// denominator and the narrowest `kind`, `i32` or `i64`, so equal values give equal bytes.
/// `Block.from_i32(shape, numerators, denominator=1)` and `Block.from_i64` take the numerators as
/// a buffer of that integer type, as `array.array` or numpy gives one, copied once, or as a list
/// of ints; `Block.from_rationals(shape, values)` takes exact numbers. numpy reads the numerators
/// in place, read-only, through `__array_interface__`: `numpy.asarray(block)` copies nothing.
/// `bytes()`, `digest()` and `Block.read(data)` write it, name it and read it back.
#[pyclass(frozen, eq, hash, module = "fastwsp.ground.block", name = "Block")]
#[derive(PartialEq, Eq, Hash)]
struct PyBlock(block::Block);

#[pymethods]
impl PyBlock {
    /// `i32` numerators over `denominator`, row-major in `shape`, reduced to the canonical form.
    /// Refused with `OutsideDomain`: a shape with no dimension or whose places are not the
    /// numerators, and a denominator that is not positive.
    #[staticmethod]
    #[pyo3(signature = (shape, numerators, denominator = Signed(1)))]
    fn from_i32(
        shape: Vec<Count<usize>>,
        numerators: &Bound<'_, PyAny>,
        denominator: Signed,
    ) -> PyResult<Self> {
        let shape: Vec<usize> = shape.into_iter().map(|d| d.0).collect();
        block::Block::from_i32(
            &shape,
            self::numerators(numerators)?,
            block_denominator(denominator)?,
        )
        .map(Self)
        .map_err(refused)
    }

    /// `i64` numerators over `denominator`, row-major in `shape`; held as `i32` when every reduced
    /// numerator fits. Refused as `from_i32` refuses.
    #[staticmethod]
    #[pyo3(signature = (shape, numerators, denominator = Signed(1)))]
    fn from_i64(
        shape: Vec<Count<usize>>,
        numerators: &Bound<'_, PyAny>,
        denominator: Signed,
    ) -> PyResult<Self> {
        let shape: Vec<usize> = shape.into_iter().map(|d| d.0).collect();
        block::Block::from_i64(
            &shape,
            self::numerators(numerators)?,
            block_denominator(denominator)?,
        )
        .map(Self)
        .map_err(refused)
    }

    /// The exact numbers `values`, row-major in `shape`, over their least common denominator.
    /// Refused with `Overflow` when that denominator or a numerator over it leaves `i64`.
    #[staticmethod]
    fn from_rationals(shape: Vec<Count<usize>>, values: Vec<Exact>) -> PyResult<Self> {
        let shape: Vec<usize> = shape.into_iter().map(|d| d.0).collect();
        block::Block::from_rationals(&shape, &self::values(values))
            .map(Self)
            .map_err(refused)
    }

    /// The shape, row-major: the first dimension varies slowest.
    #[getter]
    fn shape(&self) -> Vec<usize> {
        self.0.shape().to_vec()
    }

    /// The numerators' kind: `i32` or `i64`.
    #[getter]
    fn kind(&self) -> &'static str {
        self.0.kind().name()
    }

    /// The one denominator, at least 1.
    #[getter]
    fn denominator(&self) -> i64 {
        self.0.denominator()
    }

    fn __len__(&self) -> usize {
        self.0.len()
    }

    /// The number at place `i`, counted row-major, a `Fraction`.
    fn value<'py>(&self, py: Python<'py>, i: Count<usize>) -> PyResult<Bound<'py, PyAny>> {
        if i.0 >= self.0.len() {
            return Err(refused(fastwsp::Error::OutsideDomain {
                operation: "a block",
                reason: format!("place {} of a block of {}", i.0, self.0.len()),
            }));
        }
        fraction(py, &self.0.value(i.0))
    }

    /// Every number, row-major, as `Fraction`s.
    fn values<'py>(&self, py: Python<'py>) -> PyResult<Vec<Bound<'py, PyAny>>> {
        fractions(py, &self.0.values())
    }

    /// The rows: the first dimension's entries, each the `Fraction`s of the other dimensions.
    fn rows<'py>(&self, py: Python<'py>) -> PyResult<Vec<Vec<Bound<'py, PyAny>>>> {
        self.0.rows().map(|r| fractions(py, &r)).collect()
    }

    /// numpy's array interface: the numerators in place, read-only, native byte order. The block
    /// is immutable and numpy holds it while the array lives.
    #[getter]
    fn __array_interface__<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let order = if cfg!(target_endian = "little") {
            '<'
        } else {
            '>'
        };
        let (typestr, address) = match (self.0.as_i32(), self.0.as_i64()) {
            (Some(v), _) => (format!("{order}i4"), v.as_ptr().addr()),
            (_, Some(v)) => (format!("{order}i8"), v.as_ptr().addr()),
            _ => {
                return Err(refused(fastwsp::Error::OutsideDomain {
                    operation: "a block",
                    reason: format!("numpy has no kind {}", self.0.kind().name()),
                }))
            }
        };
        let d = PyDict::new(py);
        d.set_item("version", 3)?;
        d.set_item("shape", PyTuple::new(py, self.0.shape())?)?;
        d.set_item("typestr", typestr)?;
        d.set_item("data", (address, true))?;
        Ok(d)
    }

    /// The bytes: a line `block <kind> <shape> <denominator>`, padded with spaces to a multiple of
    /// 8 bytes, then the numerators, little-endian.
    fn bytes<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &self.0.bytes())
    }

    /// The SHA-256 of `bytes()`, in hex.
    fn digest(&self) -> String {
        self.0.digest()
    }

    /// The block whose bytes these are. Refused with `OutsideDomain`: bytes `bytes()` would not
    /// write, a block out of its canonical form among them.
    #[staticmethod]
    fn read(data: &[u8]) -> PyResult<Self> {
        block::Block::read(data).map(Self).map_err(refused)
    }

    fn __repr__(&self) -> String {
        format!(
            "Block(kind={:?}, shape={:?}, denominator={})",
            self.0.kind().name(),
            self.0.shape(),
            self.0.denominator()
        )
    }
}

/// How a text is cut into paragraphs, sentences and words (LEX-SPLIT): fixed rules over the lists
/// this value holds, terminators, closers, openers, abbreviations, initials, list markers,
/// apostrophes and joiners, read with `Splitter.read(text)` from the closed form LLD §6.22 gives.
/// Nothing about a language is built in: the lists are the caller's.
#[pyclass(frozen, eq, hash, module = "fastwsp.ground.lex", name = "Splitter")]
#[derive(PartialEq, Eq, Hash)]
struct PySplitter(lex::Splitter);

#[pymethods]
impl PySplitter {
    /// The splitter this text writes. Refused with `GrammarError`, every wrong line named.
    #[staticmethod]
    fn read(text: &str) -> PyResult<Self> {
        lex::Splitter::read(text).map(Self).map_err(refused)
    }

    /// Its text, in the one canonical form.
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

    /// A text cut into paragraphs of sentences.
    fn split(&self, text: &str) -> PyPieces {
        PyPieces(self.0.split(text))
    }

    /// The words of a text, in order, lower-cased.
    fn words(&self, text: &str) -> Vec<String> {
        self.0.words(text)
    }

    /// This splitter with more abbreviations: its own list, then each of `more` it does not hold
    /// yet, in the order given, as `PunktTypes.abbreviations()` gives a learnt list. Each is
    /// lower-cased and without its final full stop, or refused with `GrammarError`; one that is
    /// empty or holds a space is refused with `OutsideDomain`.
    fn with_abbreviations(&self, more: Vec<String>) -> PyResult<Self> {
        self.0.with_abbreviations(&more).map(Self).map_err(refused)
    }

    fn __repr__(&self) -> String {
        format!("Splitter(digest={:?})", self.0.digest())
    }
}

/// One candidate of Punkt's type stage (LEX-PUNKT): a type that occurs with a final full stop.
/// `word` is the type, lower-cased and without that full stop; `with_period` and `without_period`
/// count its tokens; `length` is its characters less its `internal` full stops; `log_lambda` and
/// `score` are intervals of doubles that hold the revised log-likelihood ratio and the ratio
/// times its three factors; `verdict` is `"abbreviation"`, `"ordinary"` or `"undecided"`.
#[pyclass(frozen, module = "fastwsp.ground.lex", name = "PunktType")]
struct PyPunktType(lex::PunktType);

#[pymethods]
impl PyPunktType {
    /// The type: lower-cased, without its final full stop.
    #[getter]
    fn word(&self) -> &str {
        self.0.word()
    }

    /// How many of its tokens end in one full stop.
    #[getter]
    fn with_period(&self) -> u64 {
        self.0.with_period()
    }

    /// How many of its tokens end in none.
    #[getter]
    fn without_period(&self) -> u64 {
        self.0.without_period()
    }

    /// Its characters, less its internal full stops.
    #[getter]
    fn length(&self) -> u64 {
        self.0.length()
    }

    /// Its internal full stops.
    #[getter]
    fn internal(&self) -> u64 {
        self.0.internal()
    }

    /// An interval of doubles holding the revised log-likelihood ratio.
    #[getter]
    fn log_lambda(&self) -> PyInterval {
        PyInterval(self.0.log_lambda())
    }

    /// An interval of doubles holding the ratio times its three factors.
    #[getter]
    fn score(&self) -> PyInterval {
        PyInterval(self.0.score())
    }

    /// `"abbreviation"`, `"ordinary"`, or `"undecided"` where the score's interval holds the
    /// threshold.
    #[getter]
    fn verdict(&self) -> &'static str {
        self.0.verdict().name()
    }

    fn __eq__(&self, other: &PyPunktType) -> bool {
        self.0 == other.0
    }

    fn __repr__(&self) -> String {
        let s = self.0.score();
        format!(
            "PunktType(word={:?}, with_period={}, without_period={}, score=[{:?}, {:?}], verdict={:?})",
            self.0.word(),
            self.0.with_period(),
            self.0.without_period(),
            s.lo(),
            s.hi(),
            self.0.verdict().name()
        )
    }
}

/// What Punkt's type stage found (LEX-PUNKT): `tokens` and `periods` are the tokens counted and
/// those ending in one full stop; `alternative` and `threshold` the two values the fold was made
/// with, as `Fraction`s; `types` every candidate, in the order of the types' code points;
/// `abbreviations()` the learnt list, as a `Splitter` lists abbreviations; `undecided` how many
/// candidates neither verdict is proved for.
#[pyclass(frozen, module = "fastwsp.ground.lex", name = "PunktTypes")]
struct PyPunktTypes(lex::PunktTypes);

#[pymethods]
impl PyPunktTypes {
    /// The tokens counted.
    #[getter]
    fn tokens(&self) -> u64 {
        self.0.tokens()
    }

    /// The tokens that end in one full stop.
    #[getter]
    fn periods(&self) -> u64 {
        self.0.periods()
    }

    /// The alternative hypothesis's probability, a `Fraction`.
    #[getter]
    fn alternative<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        fraction(py, &self.0.alternative())
    }

    /// The threshold a score must reach, a `Fraction`.
    #[getter]
    fn threshold<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        fraction(py, &self.0.threshold())
    }

    /// Every candidate, in the order of the types' code points.
    #[getter]
    fn types(&self) -> Vec<PyPunktType> {
        self.0.types().iter().cloned().map(PyPunktType).collect()
    }

    /// The learnt list: the types whose verdict is `"abbreviation"`.
    fn abbreviations(&self) -> Vec<String> {
        self.0.abbreviations()
    }

    /// How many candidates are `"undecided"`.
    #[getter]
    fn undecided(&self) -> usize {
        self.0.undecided()
    }

    fn __eq__(&self, other: &PyPunktTypes) -> bool {
        self.0 == other.0
    }

    fn __repr__(&self) -> String {
        format!(
            "PunktTypes(tokens={}, periods={}, types={}, abbreviations={}, undecided={})",
            self.0.tokens(),
            self.0.periods(),
            self.0.types().len(),
            self.0.abbreviations().len(),
            self.0.undecided()
        )
    }
}

/// Punkt's type stage (LEX-PUNKT; Kiss & Strunk 2006, §2.1 and §3), a fold: which word types of
/// the texts counted are abbreviations, from the texts' own counts. `PunktFold(splitter)` takes
/// the splitter's first terminator as the full stop and the paper's values; `alternative` and
/// `threshold` (ints or Fractions) give others. `add(text)` counts a text: a token's core runs
/// from its first alphanumeric character to its last, with the full stops directly after; one
/// full stop makes it a candidate of its lower-cased type, none a token of that type without
/// one, and two or more an ellipsis. `add_counts(word, with_period, without_period)` and `add_tokens(tokens)`
/// take the counts of a caller's own tokens. `merge(other)` adds another fold's counts.
/// `result()` gives the `PunktTypes`.
#[pyclass(frozen, module = "fastwsp.ground.lex", name = "PunktFold")]
struct PyPunktFold(std::sync::Mutex<lex::PunktFold>);

#[pymethods]
impl PyPunktFold {
    #[new]
    #[pyo3(signature = (splitter, alternative=None, threshold=None))]
    fn new(
        splitter: &PySplitter,
        alternative: Option<Exact>,
        threshold: Option<Exact>,
    ) -> PyResult<Self> {
        let paper = lex::PunktFold::new(&splitter.0);
        let fold = match (alternative, threshold) {
            (None, None) => paper,
            (a, t) => lex::PunktFold::with(
                &splitter.0,
                a.map_or(paper.alternative(), |a| a.0),
                t.map_or(paper.threshold(), |t| t.0),
            )
            .map_err(refused)?,
        };
        Ok(Self(std::sync::Mutex::new(fold)))
    }

    /// Counts a text's tokens.
    fn add(&self, text: &str) -> PyResult<()> {
        let added = locked(&self.0).add(text);
        added.map_err(refused)
    }

    /// Counts a type by the numbers a caller's own tokens gave.
    fn add_counts(
        &self,
        word: &str,
        with_period: Count<u64>,
        without_period: Count<u64>,
    ) -> PyResult<()> {
        let added = locked(&self.0).add_counts(word, with_period.0, without_period.0);
        added.map_err(refused)
    }

    /// Counts tokens that are no type's, such as ellipses.
    fn add_tokens(&self, tokens: Count<u64>) -> PyResult<()> {
        let added = locked(&self.0).add_tokens(tokens.0);
        added.map_err(refused)
    }

    /// Adds every count of `other`, a fold of the same full stop, alternative and threshold.
    fn merge(&self, other: &PyPunktFold) -> PyResult<()> {
        let theirs = locked(&other.0).clone();
        let merged = locked(&self.0).merge(&theirs);
        merged.map_err(refused)
    }

    /// The tokens counted so far.
    #[getter]
    fn tokens(&self) -> u64 {
        locked(&self.0).tokens()
    }

    /// The distinct types held so far: what the fold's memory grows with.
    #[getter]
    fn distinct(&self) -> usize {
        locked(&self.0).distinct()
    }

    /// Every candidate with its score and verdict.
    fn result(&self) -> PyResult<PyPunktTypes> {
        let result = locked(&self.0).result();
        result.map(PyPunktTypes).map_err(refused)
    }

    fn __repr__(&self) -> String {
        let fold = locked(&self.0);
        format!(
            "PunktFold(tokens={}, distinct={})",
            fold.tokens(),
            fold.distinct()
        )
    }
}

/// Punkt's type stage over one text (LEX-PUNKT): `PunktFold(splitter)`, `add(text)` and
/// `result()` in one call.
#[pyfunction]
fn lex_punkt_types(splitter: &PySplitter, text: &str) -> PyResult<PyPunktTypes> {
    lex::punkt_types(&splitter.0, text)
        .map(PyPunktTypes)
        .map_err(refused)
}

/// Dunning's log-likelihood ratio of two binomials (LEX-DUNNING), as `log_likelihood` and
/// `pair_likelihood` give it. `counts` is the two binomials, `(k1, n1, k2, n2)`. `ratio` is an
/// interval of doubles that holds `−2 log λ`, its low end never below 0, and `[0, 0]` exactly
/// where the two proportions are equal. `ordering` is -1, 0 or 1 as the first proportion is
/// below, equal to or above the second, exactly. `reaches(threshold)` is `True` or `False` where
/// the interval's ends prove it, and `None` where the interval holds the threshold.
#[pyclass(frozen, module = "fastwsp.ground.lex", name = "LogLikelihood")]
struct PyLogLikelihood(lex::LogLikelihood);

#[pymethods]
impl PyLogLikelihood {
    /// The two binomials compared: `(k1, n1, k2, n2)`.
    #[getter]
    fn counts(&self) -> (u64, u64, u64, u64) {
        self.0.counts()
    }

    /// An interval of doubles holding `−2 log λ`.
    #[getter]
    fn ratio(&self) -> PyInterval {
        PyInterval(self.0.ratio())
    }

    /// -1, 0 or 1 as `k1/n1` is below, equal to or above `k2/n2`, exactly.
    #[getter]
    fn ordering(&self) -> i8 {
        match self.0.ordering() {
            std::cmp::Ordering::Less => -1,
            std::cmp::Ordering::Equal => 0,
            std::cmp::Ordering::Greater => 1,
        }
    }

    /// Whether `−2 log λ` is at least `threshold`, an int or a Fraction: `True` or `False` where
    /// it is proved, `None` where the interval holds the threshold.
    fn reaches(&self, threshold: Exact) -> Option<bool> {
        self.0.reaches(&threshold.0)
    }

    fn __eq__(&self, other: &PyLogLikelihood) -> bool {
        self.0 == other.0
    }

    fn __repr__(&self) -> String {
        let ((k1, n1, k2, n2), r) = (self.0.counts(), self.0.ratio());
        format!(
            "LogLikelihood(counts=({k1}, {n1}, {k2}, {n2}), ratio=[{:?}, {:?}], ordering={})",
            r.lo(),
            r.hi(),
            self.ordering()
        )
    }
}

/// Dunning's log-likelihood ratio of two binomials (LEX-DUNNING; Dunning 1993, §5.3): `k1` of
/// `n1` against `k2` of `n2`, as a `LogLikelihood`. The proportions are exact, each logarithm is
/// the crate's fixed-point one, and the ratio is the same interval on every platform, about
/// `(n1 + n2)·10^-14` wide. `OutsideDomain` where a total is 0 or a count passes its total;
/// `Overflow` where a quotient of two proportions leaves `i128`, never below `2^63`.
#[pyfunction]
fn lex_log_likelihood(
    k1: Count<u64>,
    n1: Count<u64>,
    k2: Count<u64>,
    n2: Count<u64>,
) -> PyResult<PyLogLikelihood> {
    lex::log_likelihood(k1.0, n1.0, k2.0, n2.0)
        .map(PyLogLikelihood)
        .map_err(refused)
}

/// The log-likelihood ratio of a pair of words from its four counts (LEX-DUNNING): `pair`, how
/// often the second follows the first; `first` and `second`, how often each occurs; `tokens`,
/// the tokens counted. It compares the second word after the first, `pair` of `first`, with the
/// second word after any other token, `second − pair` of `tokens − first`. `ordering` is 1
/// exactly where `pair/first > second/tokens`.
#[pyfunction]
fn lex_pair_likelihood(
    pair: Count<u64>,
    first: Count<u64>,
    second: Count<u64>,
    tokens: Count<u64>,
) -> PyResult<PyLogLikelihood> {
    lex::pair_likelihood(pair.0, first.0, second.0, tokens.0)
        .map(PyLogLikelihood)
        .map_err(refused)
}

/// One token-final full stop as Punkt's two stages tag it (LEX-PUNKT-TOKEN). `stop` is the index
/// of the full stop in the text, the first of them where it is an ellipsis, and `end` the index
/// just past its token, both counted in characters as a `str` is indexed: `text[m.stop]` is the
/// full stop and `text[:m.end]` ends with the token. `first` is the type stage's tag and `tag`
/// the final one, each `"A"`, `"E"`, `"S"`, `"AS"` or `"ES"` as the paper writes them. `reason`
/// says which evidence gave the final tag: `"type"`, `"orthographic"`, `"starter"`,
/// `"collocation"` or `"initial"`. `ends_sentence` is whether a sentence ends here.
#[pyclass(frozen, module = "fastwsp.ground.lex", name = "PunktMark")]
struct PyPunktMark {
    stop: usize,
    end: usize,
    mark: lex::PunktMark,
}

#[pymethods]
impl PyPunktMark {
    /// The index of the full stop, in characters.
    #[getter]
    fn stop(&self) -> usize {
        self.stop
    }

    /// The index just past the full stop's token, in characters.
    #[getter]
    fn end(&self) -> usize {
        self.end
    }

    /// The type stage's tag: `"A"`, `"E"` or `"S"`.
    #[getter]
    fn first(&self) -> &'static str {
        self.mark.first().as_str()
    }

    /// The final tag: `"A"`, `"E"`, `"S"`, `"AS"` or `"ES"`.
    #[getter]
    fn tag(&self) -> &'static str {
        self.mark.tag().as_str()
    }

    /// Which evidence gave the final tag.
    #[getter]
    fn reason(&self) -> &'static str {
        self.mark.reason().as_str()
    }

    /// Whether a sentence ends here: the tags `"S"`, `"AS"` and `"ES"`.
    #[getter]
    fn ends_sentence(&self) -> bool {
        self.mark.ends_sentence()
    }

    fn __eq__(&self, other: &PyPunktMark) -> bool {
        (
            self.stop,
            self.end,
            self.mark.first(),
            self.mark.tag(),
            self.mark.reason(),
        ) == (
            other.stop,
            other.end,
            other.mark.first(),
            other.mark.tag(),
            other.mark.reason(),
        )
    }

    fn __repr__(&self) -> String {
        format!(
            "PunktMark(stop={}, end={}, first='{}', tag='{}', reason='{}')",
            self.stop,
            self.end,
            self.mark.first().as_str(),
            self.mark.tag().as_str(),
            self.mark.reason().as_str()
        )
    }
}

/// A text's marks with their offsets counted in characters, as Python indexes a `str`. The marks
/// come in order, each one's stop before its end and its end no later than the next one's stop,
/// so one pass over the text counts them all.
fn punkt_marks_of(text: &str, marks: Vec<lex::PunktMark>) -> Vec<PyPunktMark> {
    let (mut byte, mut chars) = (0, 0);
    let mut at = |to: usize| {
        chars += text[byte..to].chars().count();
        byte = to;
        chars
    };
    marks
        .into_iter()
        .map(|mark| PyPunktMark {
            stop: at(mark.stop()),
            end: at(mark.end()),
            mark,
        })
        .collect()
}

/// What a text's own counts say of its full stops (LEX-PUNKT-TOKEN): the result of a
/// `PunktContextFold`. `marks(text)` gives one `PunktMark` for every token-final full stop of a
/// text, in order. `starters` is the frequent sentence starters, each a type and its
/// `LogLikelihood`; `collocations` each a single letter or `"##number##"`, the type after it,
/// and their `LogLikelihood`; `undecided` how many ratios held their threshold inside their
/// interval and were not taken. `written(word)` gives the four facts the orthographic heuristic
/// reads of a type, or `None` for a type never counted; `is_starter(word)` whether it is a
/// starter. `tokens` and `sure` are the tokens counted and those directly after a sure sentence
/// boundary; `thresholds` the two values the fold was made with, as `Fraction`s; `ordinals`
/// whether a number with a full stop is treated as a possible ordinal; `abbreviations()` the
/// list it was given.
#[pyclass(frozen, module = "fastwsp.ground.lex", name = "PunktContext")]
struct PyPunktContext(lex::PunktContext);

#[pymethods]
impl PyPunktContext {
    /// The tokens counted.
    #[getter]
    fn tokens(&self) -> u64 {
        self.0.tokens()
    }

    /// The tokens counted directly after a sure sentence boundary.
    #[getter]
    fn sure(&self) -> u64 {
        self.0.sure()
    }

    /// Whether a number with a full stop is treated as a possible ordinal.
    #[getter]
    fn ordinals(&self) -> bool {
        self.0.ordinals()
    }

    /// The thresholds of a collocation and of a frequent sentence starter, two `Fraction`s.
    #[getter]
    fn thresholds<'py>(&self, py: Python<'py>) -> PyResult<(Bound<'py, PyAny>, Bound<'py, PyAny>)> {
        let (collocation, starter) = self.0.thresholds();
        Ok((fraction(py, &collocation)?, fraction(py, &starter)?))
    }

    /// The frequent sentence starters, in order, each with its ratio.
    #[getter]
    fn starters(&self) -> Vec<(String, PyLogLikelihood)> {
        let starters = self.0.starters().iter();
        starters
            .map(|(word, ratio)| (word.clone(), PyLogLikelihood(*ratio)))
            .collect()
    }

    /// The collocations, in order, each with its ratio.
    #[getter]
    fn collocations(&self) -> Vec<(String, String, PyLogLikelihood)> {
        let collocations = self.0.collocations().iter();
        collocations
            .map(|(first, second, ratio)| (first.clone(), second.clone(), PyLogLikelihood(*ratio)))
            .collect()
    }

    /// How many ratios held their threshold inside their interval and were not taken.
    #[getter]
    fn undecided(&self) -> usize {
        self.0.undecided()
    }

    /// The abbreviations it was given, in order.
    fn abbreviations(&self) -> Vec<String> {
        self.0.abbreviations()
    }

    /// Four facts of a type, or `None` for one never counted: written with an upper-case first
    /// letter somewhere; with a lower-case one somewhere; upper-case clearly inside a sentence;
    /// lower-case after a sure sentence boundary.
    fn written(&self, word: &str) -> Option<(bool, bool, bool, bool)> {
        self.0.written(word).map(|[a, b, c, d]| (a, b, c, d))
    }

    /// Whether a type is a frequent sentence starter.
    fn is_starter(&self, word: &str) -> bool {
        self.0.is_starter(word)
    }

    /// One `PunktMark` for every token-final full stop of a text, in order.
    fn marks(&self, text: &str) -> Vec<PyPunktMark> {
        punkt_marks_of(text, self.0.marks(text))
    }

    fn __eq__(&self, other: &PyPunktContext) -> bool {
        self.0 == other.0
    }

    fn __repr__(&self) -> String {
        format!(
            "PunktContext(tokens={}, sure={}, starters={}, collocations={}, undecided={})",
            self.0.tokens(),
            self.0.sure(),
            self.0.starters().len(),
            self.0.collocations().len(),
            self.0.undecided()
        )
    }
}

/// The counts of Punkt's token stage (LEX-PUNKT-TOKEN; Kiss & Strunk 2006, §2.2 and §4), a fold:
/// what the texts counted say of how their types are written, which of them start sentences, and
/// which follow a single letter or a number. `PunktContextFold(splitter, abbreviations)` takes
/// the splitter's first terminator as the full stop, the list the type stage learnt
/// (`PunktTypes.abbreviations()`), one delivered, or both, and the paper's values; an
/// abbreviation is written as the type stage writes a type, and every type it learns is taken.
/// `collocation` and `starter` (ints or Fractions) give other thresholds, and `ordinals=False`
/// treats a number with a full stop as a word like any other in the marks; the counts are the
/// same either way. `add(text)` counts a text, whose
/// first token is in doubt: a caller who knows where a heading or a paragraph ends adds each as
/// a text of its own. `merge(other)` adds another fold's counts. `counts(word)` gives how often
/// a type was counted, and how often directly after a sure sentence boundary. `result()` gives
/// the `PunktContext`.
#[pyclass(frozen, module = "fastwsp.ground.lex", name = "PunktContextFold")]
struct PyPunktContextFold(std::sync::Mutex<lex::PunktContextFold>);

#[pymethods]
impl PyPunktContextFold {
    #[new]
    #[pyo3(signature = (splitter, abbreviations, collocation=None, starter=None, ordinals=true))]
    fn new(
        splitter: &PySplitter,
        abbreviations: Vec<String>,
        collocation: Option<Exact>,
        starter: Option<Exact>,
        ordinals: bool,
    ) -> PyResult<Self> {
        let paper = lex::PunktContextFold::new(&splitter.0, &abbreviations)
            .map_err(refused)?
            .result()
            .map_err(refused)?
            .thresholds();
        let fold = lex::PunktContextFold::with(
            &splitter.0,
            &abbreviations,
            collocation.map_or(paper.0, |c| c.0),
            starter.map_or(paper.1, |s| s.0),
            ordinals,
        );
        Ok(Self(std::sync::Mutex::new(fold.map_err(refused)?)))
    }

    /// Counts a text.
    fn add(&self, text: &str) -> PyResult<()> {
        let added = locked(&self.0).add(text);
        added.map_err(refused)
    }

    /// Adds every count of `other`, a fold made with the same splitter, abbreviations,
    /// thresholds and treatment of numbers.
    fn merge(&self, other: &PyPunktContextFold) -> PyResult<()> {
        let theirs = locked(&other.0).clone();
        let merged = locked(&self.0).merge(&theirs);
        merged.map_err(refused)
    }

    /// The tokens counted so far.
    #[getter]
    fn tokens(&self) -> u64 {
        locked(&self.0).tokens()
    }

    /// The tokens counted directly after a sure sentence boundary.
    #[getter]
    fn sure(&self) -> u64 {
        locked(&self.0).sure()
    }

    /// The distinct types held so far that are not numbers.
    #[getter]
    fn distinct(&self) -> usize {
        locked(&self.0).distinct()
    }

    /// The distinct pairs held so far, each a single letter or a number and a type after it.
    #[getter]
    fn pairs(&self) -> usize {
        locked(&self.0).pairs()
    }

    /// How often a type was counted, and how often directly after a sure sentence boundary.
    fn counts(&self, word: &str) -> (u64, u64) {
        locked(&self.0).counts(word)
    }

    /// The evidence decided: the `PunktContext`.
    fn result(&self) -> PyResult<PyPunktContext> {
        let result = locked(&self.0).result();
        result.map(PyPunktContext).map_err(refused)
    }

    fn __repr__(&self) -> String {
        let fold = locked(&self.0);
        format!(
            "PunktContextFold(tokens={}, sure={}, distinct={}, pairs={})",
            fold.tokens(),
            fold.sure(),
            fold.distinct(),
            fold.pairs()
        )
    }
}

/// Punkt's two stages over one text (LEX-PUNKT-TOKEN): the abbreviations by `punkt_types`, the
/// evidence by a `PunktContextFold` with the paper's values, and one `PunktMark` for every
/// token-final full stop of the text. It gives the marks alone: how many ties were left
/// undecided is a `PunktContext`'s `undecided`, read from the fold built by hand.
#[pyfunction]
fn lex_punkt_marks(splitter: &PySplitter, text: &str) -> PyResult<Vec<PyPunktMark>> {
    lex::punkt_marks(&splitter.0, text)
        .map(|marks| punkt_marks_of(text, marks))
        .map_err(refused)
}

/// A text already cut into paragraphs of sentences (LEX-SPLIT): what `Splitter.split` gives, or
/// what a splitter outside fastwsp gave. `Pieces(paragraphs)` takes a list of paragraphs, each a
/// list of sentences, and refuses with `OutsideDomain` an empty paragraph, or a sentence that is
/// empty, has a line break or a space at either end.
#[pyclass(frozen, eq, hash, module = "fastwsp.ground.lex", name = "Pieces")]
#[derive(PartialEq, Eq, Hash)]
struct PyPieces(lex::Pieces);

#[pymethods]
impl PyPieces {
    #[new]
    fn new(paragraphs: Vec<Vec<String>>) -> PyResult<Self> {
        lex::Pieces::new(paragraphs).map(Self).map_err(refused)
    }

    /// The pieces this text writes. Refused with `GrammarError`, every wrong line named.
    #[staticmethod]
    fn read(text: &str) -> PyResult<Self> {
        lex::Pieces::read(text).map(Self).map_err(refused)
    }

    /// The paragraphs, each a list of its sentences.
    fn paragraphs(&self) -> Vec<Vec<String>> {
        self.0.paragraphs().to_vec()
    }

    /// Every sentence, in order.
    fn sentences(&self) -> Vec<String> {
        self.0.sentences().into_iter().map(str::to_string).collect()
    }

    /// Its text, in the one canonical form.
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
            "Pieces(paragraphs={}, sentences={})",
            self.0.paragraphs().len(),
            self.0.sentences().len()
        )
    }
}

/// Suffix rules in Porter's notation, and the alphabet they read (LEX-PORTER), read with
/// `SuffixRules.read(text)`. The crate interprets the rules; the rules, Porter's English table of
/// 1980 among them, are the caller's.
#[pyclass(frozen, eq, hash, module = "fastwsp.ground.lex", name = "SuffixRules")]
#[derive(PartialEq, Eq, Hash)]
struct PySuffixRules(lex::SuffixRules);

#[pymethods]
impl PySuffixRules {
    /// The rules this text writes. Refused with `GrammarError`, every wrong line named.
    #[staticmethod]
    fn read(text: &str) -> PyResult<Self> {
        lex::SuffixRules::read(text).map(Self).map_err(refused)
    }

    /// The stem of a word: lower-cased, then every step that is not a follow-up, in order. A word
    /// shorter than `shortest` or with a character outside the letters comes back lower-cased.
    fn stem(&self, word: &str) -> String {
        self.0.stem(word)
    }

    /// The measure m of a word, lower-cased: the number of changes from a vowel to a consonant.
    fn measure(&self, word: &str) -> usize {
        self.0.measure(word)
    }

    /// Its text, in the one canonical form.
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
        format!("SuffixRules(digest={:?})", self.0.digest())
    }
}

/// A finite map from term to term (LEX-PORTER): a stemmer's, a lemmatiser's or any normaliser's
/// output over a vocabulary, run once outside fastwsp and handed in. `TermMap.read(text)` reads
/// it.
#[pyclass(frozen, eq, hash, module = "fastwsp.ground.lex", name = "TermMap")]
#[derive(PartialEq, Eq, Hash)]
struct PyTermMap(lex::TermMap);

#[pymethods]
impl PyTermMap {
    /// The map this text writes. Refused with `GrammarError`, every wrong line named.
    #[staticmethod]
    fn read(text: &str) -> PyResult<Self> {
        lex::TermMap::read(text).map(Self).map_err(refused)
    }

    /// The pairs, in the order the text lists them.
    fn pairs(&self) -> Vec<(String, String)> {
        self.0.pairs().to_vec()
    }

    /// What a term maps to, or None.
    fn get(&self, term: &str) -> Option<String> {
        self.0.get(term).map(str::to_string)
    }

    /// The terms mapped, in order, and how many were not in the map: those pass unchanged and are
    /// counted, never dropped.
    fn map(&self, terms: Vec<String>) -> (Vec<String>, usize) {
        self.0.map(&terms)
    }

    /// Its text, in the one canonical form.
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

    fn __len__(&self) -> usize {
        self.0.pairs().len()
    }

    fn __repr__(&self) -> String {
        format!("TermMap(terms={})", self.0.pairs().len())
    }
}

/// An ordered list of distinct terms (LEX-HASHING's other path): a term's index is its place.
/// `Vocabulary(terms)` takes the list, `Vocabulary.read(text)` its text; an empty list, an empty
/// term, a tab or a space at either end, and a term listed twice are refused.
#[pyclass(frozen, eq, hash, module = "fastwsp.ground.lex", name = "Vocabulary")]
#[derive(PartialEq, Eq, Hash)]
struct PyVocabulary(lex::Vocabulary);

#[pymethods]
impl PyVocabulary {
    #[new]
    fn new(terms: Vec<String>) -> PyResult<Self> {
        lex::Vocabulary::new(terms).map(Self).map_err(refused)
    }

    /// The vocabulary this text writes. Refused with `GrammarError`, every wrong line named.
    #[staticmethod]
    fn read(text: &str) -> PyResult<Self> {
        lex::Vocabulary::read(text).map(Self).map_err(refused)
    }

    /// The terms, in order.
    fn terms(&self) -> Vec<String> {
        self.0.terms().to_vec()
    }

    /// A term's place, or None.
    fn index(&self, term: &str) -> Option<usize> {
        self.0.index(term)
    }

    /// How many times each term occurs among the tokens, in the vocabulary's order, and how many
    /// tokens are not in it: those are counted, never dropped.
    fn counts(&self, tokens: Vec<String>) -> (Vec<u64>, u64) {
        self.0.counts(&tokens)
    }

    /// Its text, in the one canonical form.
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

    fn __len__(&self) -> usize {
        self.0.len()
    }

    fn __repr__(&self) -> String {
        format!("Vocabulary(terms={})", self.0.len())
    }
}

/// The hashing trick (LEX-HASHING): each token adds its sign to slot `h mod slots`, `h` the 64-bit
/// FNV-1a hash of its UTF-8 bytes, the sign −1 when `h`'s top bit is set (always +1 when `signed`
/// is false). The slots that are not 0, in increasing order, as `(slot, count)` pairs. Refused
/// with `OutsideDomain` when `slots` is 0.
#[pyfunction]
#[pyo3(signature = (tokens, slots, signed = true))]
fn lex_hashed_counts(
    tokens: Vec<String>,
    slots: Count<u64>,
    signed: bool,
) -> PyResult<Vec<(u64, i64)>> {
    lex::hashed_counts(&tokens, slots.0, signed).map_err(refused)
}

/// The 64-bit FNV-1a hash of some bytes (Fowler, Noll and Vo).
#[pyfunction]
fn lex_fnv1a64(data: &[u8]) -> u64 {
    lex::fnv1a64(data)
}

/// TextTiling's block comparison (LEX-TEXTTILING, Hearst 1997 §5.2.1): one score a gap between
/// token-sequences of `w` tokens, the cosine of the term counts of the `k` sequences before it and
/// the `k` after, as `⌊cos · 2^frac_bits⌋`, an int. Each token is its term's index, or None for a
/// token that counts towards its sequence's size and nothing else (a stop word). Gap `i` lies
/// after token `(i + 1) · w`.
#[pyfunction]
fn lex_block_scores(
    tokens: Vec<Option<Count<usize>>>,
    w: Count<usize>,
    k: Count<usize>,
    frac_bits: Count<u32>,
) -> PyResult<Vec<i128>> {
    let tokens: Vec<Option<usize>> = tokens.into_iter().map(|t| t.map(|c| c.0)).collect();
    lex::block_scores(&tokens, w.0, k.0, frac_bits.0).map_err(refused)
}

fn cutoff_of(cutoff: &Bound<'_, PyAny>) -> PyResult<lex::Cutoff> {
    let Ok(name) = cutoff.cast::<PyString>() else {
        return Ok(lex::Cutoff::Above(cutoff.extract::<Exact>()?.0));
    };
    match name.to_str()? {
        "liberal" => Ok(lex::Cutoff::Liberal),
        "conservative" => Ok(lex::Cutoff::Conservative),
        other => Err(refused(fastwsp::Error::OutsideDomain {
            operation: "text tiling",
            reason: format!("the cutoff `{other}` is `liberal`, `conservative` or an exact depth"),
        })),
    }
}

/// TextTiling's depth stage (LEX-TEXTTILING-DEPTH, Hearst 1997 §5.3–5.5) on any exact gap scores
/// (ints or Fractions): the scores smoothed `rounds` times over `width` (even) gaps, each gap's
/// depth, and the gaps at a valley's floor (no neighbour below them) whose positive depth exceeds
/// the mean less the standard deviation (`cutoff="liberal"`), less half of it (`"conservative"`)
/// or a fixed exact depth (an int or a Fraction, for scores still arriving), taken deepest first,
/// each at least `min_apart` gaps from those taken. Every step is exact.
#[pyfunction]
fn lex_tile(
    scores: Vec<Exact>,
    width: Count<usize>,
    rounds: Count<usize>,
    cutoff: &Bound<'_, PyAny>,
    min_apart: Count<usize>,
) -> PyResult<PyTiling> {
    let scores: Vec<num::Rational> = scores.into_iter().map(|e| e.0).collect();
    lex::tile(&scores, width.0, rounds.0, cutoff_of(cutoff)?, min_apart.0)
        .map(PyTiling)
        .map_err(refused)
}

/// What BM25 reads of a collection (RANK-BM25), a fold: `add(document)` counts a document given as
/// its term indices (ints), `merge(other)` adds another collection's documents; `documents`,
/// `length` and `containing(term)` are `N`, the summed length `L` and `n`. `bm25(query, document,
/// k1, b, frac_bits)` is the score of a document for a query, both term indices, at
/// `2^frac_bits`, an int: equation 3.15 of Robertson & Zaragoza (2009) with the weight's
/// logarithm in base 2, each term's weight floored, so it lies within 3 units a query term below
/// the real score. `k1` and `b` are ints or Fractions.
#[pyclass(frozen, module = "fastwsp.measure.rank", name = "Collection")]
struct PyCollection(std::sync::Mutex<rank::Collection>);

#[pymethods]
impl PyCollection {
    #[new]
    fn new() -> Self {
        Self(std::sync::Mutex::new(rank::Collection::new()))
    }

    /// Adds a document, given as its term indices.
    fn add(&self, document: Vec<Count<usize>>) -> PyResult<()> {
        let document: Vec<usize> = document.into_iter().map(|t| t.0).collect();
        let added = locked(&self.0).add(&document);
        added.map_err(refused)
    }

    /// Adds every document of `other`.
    fn merge(&self, other: &PyCollection) -> PyResult<()> {
        let theirs = locked(&other.0).clone();
        let merged = locked(&self.0).merge(&theirs);
        merged.map_err(refused)
    }

    /// The number of documents, `N`.
    #[getter]
    fn documents(&self) -> u64 {
        locked(&self.0).documents()
    }

    /// The documents' summed length, `L`.
    #[getter]
    fn length(&self) -> u64 {
        locked(&self.0).length()
    }

    /// The number of distinct terms.
    #[getter]
    fn terms(&self) -> usize {
        locked(&self.0).terms()
    }

    /// The number of documents that contain `term`, `n`.
    fn containing(&self, term: Count<usize>) -> u64 {
        locked(&self.0).containing(term.0)
    }

    /// The BM25 score of `document` for `query`, at `2^frac_bits`.
    fn bm25(
        &self,
        query: Vec<Count<usize>>,
        document: Vec<Count<usize>>,
        k1: Exact,
        b: Exact,
        frac_bits: Count<u32>,
    ) -> PyResult<i128> {
        let query: Vec<usize> = query.into_iter().map(|t| t.0).collect();
        let document: Vec<usize> = document.into_iter().map(|t| t.0).collect();
        let scored = locked(&self.0).bm25(&query, &document, k1.0, b.0, frac_bits.0);
        scored.map_err(refused)
    }

    /// The `documents` ranked for `query` by their BM25 scores at `2^frac_bits`: the `top` of
    /// highest score (all where `top` is None), each `(index, score)`, the highest first and,
    /// among equal scores, the lowest index first.
    #[pyo3(signature = (query, documents, k1, b, frac_bits, top = None))]
    fn rank(
        &self,
        query: Vec<Count<usize>>,
        documents: Vec<Vec<Count<usize>>>,
        k1: Exact,
        b: Exact,
        frac_bits: Count<u32>,
        top: Option<Count<usize>>,
    ) -> PyResult<Vec<(usize, i128)>> {
        let query: Vec<usize> = query.into_iter().map(|t| t.0).collect();
        let documents: Vec<Vec<usize>> = documents
            .into_iter()
            .map(|d| d.into_iter().map(|t| t.0).collect())
            .collect();
        let top = top.map_or(usize::MAX, |t| t.0);
        let ranked = locked(&self.0).rank(&query, &documents, k1.0, b.0, frac_bits.0, top);
        ranked.map_err(refused)
    }

    fn __eq__(&self, other: &PyCollection) -> bool {
        let theirs = locked(&other.0).clone();
        *locked(&self.0) == theirs
    }

    fn __repr__(&self) -> String {
        let c = locked(&self.0);
        format!(
            "Collection(documents={}, length={}, terms={})",
            c.documents(),
            c.length(),
            c.terms()
        )
    }
}

/// Personalised PageRank's top `k` (RANK-PAGERANK): `groups`, the top `k` in order as groups, every
/// member of a group proved above every member of the groups after it; `decided`, true when every
/// group is one node; `radius`, proved around every estimate; `estimate(v)` and `estimates`, the
/// iteration's doubles; `steps`, the steps it took.
#[pyclass(frozen, module = "fastwsp.measure.rank", name = "PageRank")]
struct PyPageRank(rank::PageRank);

#[pymethods]
impl PyPageRank {
    /// The top `k` in order, as groups.
    #[getter]
    fn groups(&self) -> Vec<Vec<usize>> {
        self.0.groups().to_vec()
    }

    /// True when every group is one node.
    #[getter]
    fn decided(&self) -> bool {
        self.0.decided()
    }

    /// The radius proved around every estimate.
    #[getter]
    fn radius(&self) -> f64 {
        self.0.radius()
    }

    /// Node `v`'s estimate.
    fn estimate(&self, v: Count<usize>) -> f64 {
        self.0.estimate(v.0)
    }

    /// Every node's estimate.
    #[getter]
    fn estimates(&self) -> Vec<f64> {
        self.0.estimates().to_vec()
    }

    /// The steps the iteration took.
    #[getter]
    fn steps(&self) -> u32 {
        self.0.steps()
    }

    fn __eq__(&self, other: &PyPageRank) -> bool {
        self.0 == other.0
    }

    fn __repr__(&self) -> String {
        format!(
            "PageRank(groups={:?}, decided={}, radius={:e}, steps={})",
            self.0.groups(),
            self.0.decided(),
            self.0.radius(),
            self.0.steps()
        )
    }
}

/// The personalised PageRank of `restart` over `rows`, `x = d·x·P + (1 − d)·v`, its top `k`
/// proved in order or given as groups (RANK-PAGERANK): `restart` is `v`, pairs `(node, weight)` of
/// exact non-negative weights summing to 1; `d` exact, in `(0, 1)`; at most `max_steps` steps.
#[pyfunction]
fn rank_pagerank(
    rows: &PyRows,
    restart: Vec<(Count<usize>, Exact)>,
    d: Exact,
    k: Count<usize>,
    max_steps: Count<u32>,
) -> PyResult<PyPageRank> {
    let restart: Vec<(usize, num::Rational)> =
        restart.into_iter().map(|(u, w)| (u.0, w.0)).collect();
    rank::pagerank(&rows.0, &restart, &d.0, k.0, max_steps.0)
        .map(PyPageRank)
        .map_err(refused)
}

/// Gains as whole numbers, one a ranked document, in rank order.
fn gains_of(gains: Vec<Count<u64>>) -> Vec<u64> {
    gains.into_iter().map(|g| g.0).collect()
}

/// The share of the first `k` places of a ranking that hold a relevant document, a gain above 0
/// (RANK-PRECISION-AT-K), as an exact `Fraction`; places past the ranking hold none.
#[pyfunction]
fn rank_precision_at_k<'py>(
    py: Python<'py>,
    gains: Vec<Count<u64>>,
    k: Count<usize>,
) -> PyResult<Bound<'py, PyAny>> {
    let p = rank::precision_at_k(&gains_of(gains), k.0).map_err(refused)?;
    fraction(py, &p)
}

/// A ranking's average precision (RANK-AVERAGE-PRECISION): `exact`, the `Fraction`, or `None`
/// where its sum passes 128 bits; `bounds`, an `Interval` that always holds it; `relevant_retrieved`,
/// the documents of a gain above 0; `over`, the denominator, the recall base or else the relevant
/// retrieved.
#[pyclass(frozen, module = "fastwsp.measure.rank", name = "AveragePrecision")]
struct PyAveragePrecision(rank::AveragePrecision);

#[pymethods]
impl PyAveragePrecision {
    /// The exact value, or `None` where it does not fit.
    #[getter]
    fn exact<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        self.0.exact().map(|r| fraction(py, &r)).transpose()
    }

    /// An interval of doubles holding the value.
    #[getter]
    fn bounds(&self) -> PyInterval {
        PyInterval(self.0.bounds())
    }

    /// The relevant documents the ranking holds.
    #[getter]
    fn relevant_retrieved(&self) -> u64 {
        self.0.relevant_retrieved()
    }

    /// The denominator: the recall base, or else the relevant retrieved.
    #[getter]
    fn over(&self) -> u64 {
        self.0.over()
    }

    fn __eq__(&self, other: &PyAveragePrecision) -> bool {
        self.0 == other.0
    }

    fn __repr__(&self) -> String {
        let b = self.0.bounds();
        format!(
            "AveragePrecision(bounds=[{:?}, {:?}], relevant_retrieved={}, over={})",
            b.lo(),
            b.hi(),
            self.0.relevant_retrieved(),
            self.0.over()
        )
    }
}

/// The precision after each relevant document of a ranking, summed and divided by `recall_base`,
/// the topic's relevant documents, or when it is `None` by the relevant retrieved.
#[pyfunction]
#[pyo3(signature = (gains, recall_base = None))]
fn rank_average_precision(
    gains: Vec<Count<u64>>,
    recall_base: Option<Count<u64>>,
) -> PyResult<PyAveragePrecision> {
    rank::average_precision(&gains_of(gains), recall_base.map(|r| r.0))
        .map(PyAveragePrecision)
        .map_err(refused)
}

/// The cumulated gain at every rank (RANK-DCG), whole numbers.
#[pyfunction]
fn rank_cumulated_gain(gains: Vec<Count<u64>>) -> PyResult<Vec<u64>> {
    rank::cumulated_gain(&gains_of(gains)).map_err(refused)
}

/// The discounted cumulated gain at every rank (RANK-DCG), each an `Interval` holding it: ranks
/// below `base` undiscounted, a gain at rank `i ≥ base` divided by `log_base(i)`.
#[pyfunction]
fn rank_discounted_cumulated_gain(
    gains: Vec<Count<u64>>,
    base: Count<u64>,
) -> PyResult<Vec<PyInterval>> {
    rank::discounted_cumulated_gain(&gains_of(gains), base.0)
        .map(|v| v.into_iter().map(PyInterval).collect())
        .map_err(refused)
}

/// The cumulated gain over the ideal's at every rank (RANK-NDCG), exact `Fraction`s: the ideal is
/// `recall_base`'s gains, highest first, then zeros.
#[pyfunction]
fn rank_normalized_cumulated_gain<'py>(
    py: Python<'py>,
    gains: Vec<Count<u64>>,
    recall_base: Vec<Count<u64>>,
) -> PyResult<Vec<Bound<'py, PyAny>>> {
    let n = rank::normalized_cumulated_gain(&gains_of(gains), &gains_of(recall_base))
        .map_err(refused)?;
    fractions(py, &n)
}

/// The discounted cumulated gain over the ideal's at every rank (RANK-NDCG), each an `Interval`
/// holding it.
#[pyfunction]
fn rank_normalized_discounted_cumulated_gain(
    gains: Vec<Count<u64>>,
    recall_base: Vec<Count<u64>>,
    base: Count<u64>,
) -> PyResult<Vec<PyInterval>> {
    rank::normalized_discounted_cumulated_gain(&gains_of(gains), &gains_of(recall_base), base.0)
        .map(|v| v.into_iter().map(PyInterval).collect())
        .map_err(refused)
}

/// Multinomial naive Bayes, counted as a fold (DATA-NAIVE-BAYES), after McCallum & Nigam (1998):
/// `NaiveBayesFold(terms, classes)` over a vocabulary of `terms` term indices; `add(document,
/// cls)` adds a labelled document of term indices, a token outside the vocabulary counted aside in
/// `outside`; `merge(other)` adds another fold's documents. `scores(document, frac_bits)` is each
/// class's `log₂ θ_c + Σ N_t log₂ θ_{t|c}` at `2^frac_bits` as an int, the word estimates with the
/// Laplacean prior, each logarithm within 2 units below, so a lead of `2(1 + n)` for a document of
/// `n` tokens in the vocabulary decides the exact posterior; `network(frac_bits)` is the same
/// scores as a one-layer `Network` read by `decide`.
#[pyclass(frozen, module = "fastwsp.make.data", name = "NaiveBayesFold")]
struct PyNaiveBayesFold(std::sync::Mutex<data::NaiveBayesFold>);

#[pymethods]
impl PyNaiveBayesFold {
    #[new]
    fn new(terms: Count<usize>, classes: Count<usize>) -> PyResult<Self> {
        data::NaiveBayesFold::new(terms.0, classes.0)
            .map(|f| Self(std::sync::Mutex::new(f)))
            .map_err(refused)
    }

    /// Adds a document of class `cls`, given as its term indices.
    fn add(&self, document: Vec<Count<usize>>, cls: Count<usize>) -> PyResult<()> {
        let document: Vec<usize> = document.into_iter().map(|t| t.0).collect();
        let added = locked(&self.0).add(&document, cls.0);
        added.map_err(refused)
    }

    /// Adds every document of `other`, a fold of the same vocabulary and classes.
    fn merge(&self, other: &PyNaiveBayesFold) -> PyResult<()> {
        let theirs = locked(&other.0).clone();
        let merged = locked(&self.0).merge(&theirs);
        merged.map_err(refused)
    }

    /// The vocabulary's size, `|V|`.
    #[getter]
    fn terms(&self) -> usize {
        locked(&self.0).terms()
    }

    /// The number of classes.
    #[getter]
    fn classes(&self) -> usize {
        locked(&self.0).classes()
    }

    /// The number of documents of each class, `D_c`.
    #[getter]
    fn documents(&self) -> Vec<u64> {
        locked(&self.0).documents().to_vec()
    }

    /// The tokens in the vocabulary of each class's documents, `N_c`.
    #[getter]
    fn tokens(&self) -> Vec<u64> {
        locked(&self.0).tokens().to_vec()
    }

    /// The tokens added whose index lay outside the vocabulary.
    #[getter]
    fn outside(&self) -> u64 {
        locked(&self.0).outside()
    }

    /// The distinct pairs of a class and a term seen in it.
    #[getter]
    fn distinct(&self) -> usize {
        locked(&self.0).distinct()
    }

    /// The occurrences of `term` in the documents of class `cls`, `N_ct`.
    fn count(&self, cls: Count<usize>, term: Count<usize>) -> u64 {
        locked(&self.0).count(cls.0, term.0)
    }

    /// Each class's score of `document`, at `2^frac_bits`.
    fn scores(&self, document: Vec<Count<usize>>, frac_bits: Count<u32>) -> PyResult<Vec<i128>> {
        let document: Vec<usize> = document.into_iter().map(|t| t.0).collect();
        let scored = locked(&self.0).scores(&document, frac_bits.0);
        scored.map_err(refused)
    }

    /// The fold compiled into a one-layer network whose outputs are the scores.
    fn network(&self, frac_bits: Count<u32>) -> PyResult<PyNetwork> {
        let compiled = locked(&self.0).network(frac_bits.0);
        compiled.map(PyNetwork).map_err(refused)
    }

    fn __eq__(&self, other: &PyNaiveBayesFold) -> bool {
        let theirs = locked(&other.0).clone();
        *locked(&self.0) == theirs
    }

    fn __repr__(&self) -> String {
        let f = locked(&self.0);
        format!(
            "NaiveBayesFold(terms={}, classes={}, documents={:?})",
            f.terms(),
            f.classes(),
            f.documents()
        )
    }
}

/// TextTiling's boundaries from gap scores: `smoothed` and `depths` (lists of Fraction, one a
/// gap) and `boundaries` (the gaps that are boundaries, in increasing order).
#[pyclass(frozen, eq, module = "fastwsp.ground.lex", name = "Tiling")]
#[derive(PartialEq)]
struct PyTiling(lex::Tiling);

#[pymethods]
impl PyTiling {
    /// The scores after smoothing.
    #[getter]
    fn smoothed<'py>(&self, py: Python<'py>) -> PyResult<Vec<Bound<'py, PyAny>>> {
        fractions(py, &self.0.smoothed)
    }

    /// Each gap's depth.
    #[getter]
    fn depths<'py>(&self, py: Python<'py>) -> PyResult<Vec<Bound<'py, PyAny>>> {
        fractions(py, &self.0.depths)
    }

    /// The gaps that are boundaries, in increasing order.
    #[getter]
    fn boundaries(&self) -> Vec<usize> {
        self.0.boundaries.clone()
    }

    fn __repr__(&self) -> String {
        format!(
            "Tiling(gaps={}, boundaries={:?})",
            self.0.depths.len(),
            self.0.boundaries
        )
    }
}

/// Vectors of one dimension as int8 codes, each with one dyadic scale (VEC-INT8): the scale of a
/// vector is `m·2^e`, `m` a 24-bit whole number, the least with `127·m·2^e` at least the vector's
/// largest magnitude, and each value is coded as itself over the scale, rounded to nearest, ties
/// to even. `Int8Vectors.from_f64(dim, values)` reads floats exactly, as a buffer of doubles (an
/// `array.array('d')` or a numpy float64 array, copied once) or a list; `from_i64(dim, values)`
/// reads whole numbers exactly, as a buffer of `int64` or a list of ints. numpy reads the codes in
/// place, read-only, through `__array_interface__`: `numpy.asarray(vectors)` copies nothing and
/// has the shape `(len, dim)`. `bytes()`, `digest()` and `Int8Vectors.read(data)` write it, name
/// it and read it back.
#[pyclass(frozen, eq, hash, module = "fastwsp.ground.vec", name = "Int8Vectors")]
#[derive(PartialEq, Eq, Hash)]
struct PyInt8Vectors(vec::Int8Vectors);

#[pymethods]
impl PyInt8Vectors {
    /// The vectors `values` holds, `dim` floats each, row-major, each read exactly. Refused with
    /// `OutsideDomain`: `dim` 0, a number of values that is not a multiple of `dim`, and a value
    /// that is not finite.
    #[staticmethod]
    fn from_f64(dim: Count<usize>, values: &Bound<'_, PyAny>) -> PyResult<Self> {
        let values: Vec<f64> = match pyo3::buffer::PyBuffer::<f64>::get(values) {
            Ok(buffer) => buffer.to_vec(values.py())?,
            Err(_) => values.extract()?,
        };
        vec::Int8Vectors::from_f64(dim.0, &values)
            .map(Self)
            .map_err(refused)
    }

    /// The vectors `values` holds, `dim` whole numbers each, row-major, read exactly: counts, as
    /// the hashing trick and a vocabulary give them. Refused with `OutsideDomain` as `from_f64`
    /// is, and with `Overflow` for a number outside `int64`.
    #[staticmethod]
    fn from_i64(dim: Count<usize>, values: &Bound<'_, PyAny>) -> PyResult<Self> {
        let values: Vec<i64> = match pyo3::buffer::PyBuffer::<i64>::get(values) {
            Ok(buffer) => buffer.to_vec(values.py())?,
            Err(_) => {
                let items: Vec<Signed> = values.extract()?;
                items
                    .into_iter()
                    .map(|n| {
                        i64::try_from(n.0).map_err(|_| {
                            refused(fastwsp::Error::Overflow {
                                operation: "int8 vectors",
                            })
                        })
                    })
                    .collect::<PyResult<_>>()?
            }
        };
        vec::Int8Vectors::from_i64(dim.0, &values)
            .map(Self)
            .map_err(refused)
    }

    /// The vectors `rows` holds sparsely, one list a vector of `(index, value)` pairs, the
    /// indices increasing and below `dim` and every value not listed 0: the hashing trick's
    /// counts as `hashed_counts` gives them. They are the vectors `from_i64` gives for the same
    /// values written out, and only the pairs cross. Refused with `OutsideDomain`: `dim` 0, an
    /// index that is negative, at or past `dim`, or not past the one before it in its row; and
    /// with `Overflow` for a value outside `int64` or codes past what memory can hold.
    #[staticmethod]
    fn from_sparse(dim: Count<usize>, rows: Vec<Vec<(Signed, Signed)>>) -> PyResult<Self> {
        let rows = rows
            .into_iter()
            .enumerate()
            .map(|(r, row)| {
                row.into_iter()
                    .map(|(i, v)| {
                        let index = u64::try_from(i.0).map_err(|_| {
                            refused(fastwsp::Error::OutsideDomain {
                                operation: "int8 vectors",
                                reason: format!(
                                    "row {r}: index {} is not below the dimension {}",
                                    i.0, dim.0
                                ),
                            })
                        })?;
                        let value = i64::try_from(v.0).map_err(|_| {
                            refused(fastwsp::Error::Overflow {
                                operation: "int8 vectors",
                            })
                        })?;
                        Ok((index, value))
                    })
                    .collect::<PyResult<Vec<_>>>()
            })
            .collect::<PyResult<Vec<_>>>()?;
        vec::Int8Vectors::from_sparse(dim.0, &rows)
            .map(Self)
            .map_err(refused)
    }

    /// The cosine of vector `i`'s codes with each of `other`'s vectors, in order, each as
    /// `cosine` gives it, and `None` for a vector of zeros in `other`. Refused with
    /// `OutsideDomain`: dimensions that differ, no vector `i`, a vector `i` of zeros, and
    /// `frac_bits` past 62.
    fn cosines(
        &self,
        i: Count<usize>,
        other: &Self,
        frac_bits: Count<u32>,
    ) -> PyResult<Vec<Option<i128>>> {
        self.0.cosines(i.0, &other.0, frac_bits.0).map_err(refused)
    }

    /// The dimension of every vector.
    #[getter]
    fn dim(&self) -> usize {
        self.0.dim()
    }

    fn __len__(&self) -> usize {
        self.0.len()
    }

    /// Every code, `len · dim` of them, row-major.
    fn codes(&self) -> Vec<i8> {
        self.0.codes().to_vec()
    }

    /// The codes of vector `i`. Refused with `OutsideDomain` when there is no vector `i`.
    fn row(&self, i: Count<usize>) -> PyResult<Vec<i8>> {
        self.0.row(i.0).map(<[i8]>::to_vec).map_err(refused)
    }

    /// The scale of vector `i` as `(m, e)`, for `m·2^e`; `(0, 0)` for a vector of zeros.
    fn scale(&self, i: Count<usize>) -> PyResult<(u32, i32)> {
        self.0.scale(i.0).map_err(refused)
    }

    /// The dot product of the codes of vector `i` and of `other`'s vector `j`, exact. Refused
    /// with `OutsideDomain`: dimensions that differ, and a vector that is not there.
    fn code_dot(&self, i: Count<usize>, other: &Self, j: Count<usize>) -> PyResult<i64> {
        self.0.code_dot(i.0, &other.0, j.0).map_err(refused)
    }

    /// The cosine of the codes of vector `i` and of `other`'s vector `j` in fixed point with
    /// `frac_bits` binary places, exactly `cos_fixed` of their dot product and squared norms (the
    /// scales cancel). Refused as `code_dot` is, and for a vector of zeros.
    fn cosine(
        &self,
        i: Count<usize>,
        other: &Self,
        j: Count<usize>,
        frac_bits: Count<u32>,
    ) -> PyResult<i128> {
        self.0
            .cosine(i.0, &other.0, j.0, frac_bits.0)
            .map_err(refused)
    }

    /// The dot product of the values the codes stand for, `s_i·s_j·(q_i · q_j)`, a `Fraction`.
    /// Refused as `code_dot` is, and with `Overflow` when it is not a ratio of two 128-bit
    /// integers.
    fn similarity<'py>(
        &self,
        py: Python<'py>,
        i: Count<usize>,
        other: &Self,
        j: Count<usize>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let r = self.0.similarity(i.0, &other.0, j.0).map_err(refused)?;
        fraction(py, &r)
    }

    /// How far the similarity may lie from the dot product of the vectors that were read,
    /// `s_i·s_j·(2‖q_i‖₁ + 2‖q_j‖₁ + dim)/4`, a `Fraction`. Refused as `similarity` is.
    fn bound<'py>(
        &self,
        py: Python<'py>,
        i: Count<usize>,
        other: &Self,
        j: Count<usize>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let r = self.0.bound(i.0, &other.0, j.0).map_err(refused)?;
        fraction(py, &r)
    }

    /// numpy's array interface: the codes in place, read-only, shape `(len, dim)`. The vectors
    /// are immutable and numpy holds them while the array lives.
    #[getter]
    fn __array_interface__<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let d = PyDict::new(py);
        d.set_item("version", 3)?;
        d.set_item("shape", (self.0.len(), self.0.dim()))?;
        d.set_item("typestr", "|i1")?;
        d.set_item("data", (self.0.codes().as_ptr().addr(), true))?;
        Ok(d)
    }

    /// The bytes: a line `int8 <len> <dim>`, padded with spaces to a multiple of 8 bytes, then
    /// each scale (`m` a `u32`, `e` an `i32`, little-endian), then the codes, a byte each.
    fn bytes<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &self.0.bytes())
    }

    /// The SHA-256 of `bytes()`, in hex.
    fn digest(&self) -> String {
        self.0.digest()
    }

    /// The vectors whose bytes these are. Refused with `OutsideDomain`: bytes `bytes()` would not
    /// write, a vector out of its canonical form among them.
    #[staticmethod]
    fn read(data: &[u8]) -> PyResult<Self> {
        vec::Int8Vectors::read(data).map(Self).map_err(refused)
    }

    fn __repr__(&self) -> String {
        format!("Int8Vectors(len={}, dim={})", self.0.len(), self.0.dim())
    }
}

/// A linear program's row `(a, beta)`, for `a · x ≤ beta`: one exact coefficient a variable, and
/// an exact right side.
type PyRow = (Vec<Exact>, Exact);

fn lp_rows(rows: Vec<PyRow>) -> Vec<lp::Row> {
    rows.into_iter()
        .map(|(a, b)| (a.into_iter().map(|v| v.0).collect(), b.0))
        .collect()
}

/// The exact answer to `max g · x` subject to rows `a_r · x ≤ beta_r`, `x` free (LP-SIMPLEX:
/// the simplex method on the dual, Bland's rule, every step exact), with its certificate:
/// `("optimal", value, x, u)`, `x` meeting every row and `u ≥ 0` with `Σ u_r a_r = g` and
/// `g · x = Σ u_r beta_r = value`; `("unbounded", x, ray)`, `x` meeting every row, `a_r · ray ≤ 0`
/// for each row and `g · ray > 0`; or `("infeasible", y)`, `y ≥ 0` with `Σ y_r a_r = 0` and
/// `Σ y_r beta_r < 0`. Every number is a `Fraction`. A row whose width is not `len(g)` is refused
/// with `OutsideDomain`, and a number past 128 bits with `Overflow`.
#[pyfunction]
fn lp_maximize<'py>(
    py: Python<'py>,
    rows: Vec<PyRow>,
    g: Vec<Exact>,
) -> PyResult<Bound<'py, PyAny>> {
    let g: Vec<num::Rational> = g.into_iter().map(|v| v.0).collect();
    Ok(match lp::maximize(&lp_rows(rows), &g).map_err(refused)? {
        lp::Solution::Optimal { value, x, u } => (
            "optimal",
            fraction(py, &value)?,
            fractions(py, &x)?,
            fractions(py, &u)?,
        )
            .into_pyobject(py)?
            .into_any(),
        lp::Solution::Unbounded { x, ray } => {
            ("unbounded", fractions(py, &x)?, fractions(py, &ray)?)
                .into_pyobject(py)?
                .into_any()
        }
        lp::Solution::Infeasible { y } => ("infeasible", fractions(py, &y)?)
            .into_pyobject(py)?
            .into_any(),
        other => {
            return Err(outside(
                "a linear program",
                format!("this release does not know the answer {other:?}"),
            ))
        }
    })
}

/// An answer of `lp_maximize` read back from its tuple; what does not read is a reason, not an
/// exception.
fn lp_solution_in(ob: &Bound<'_, PyAny>) -> Result<lp::Solution, String> {
    let parts = items(ob).ok_or("the answer is not a tuple")?;
    let tag: String = parts
        .first()
        .ok_or("the answer is empty")?
        .extract()
        .map_err(|_| "the answer's tag is not text")?;
    let want = |n: usize| {
        if parts.len() == n {
            Ok(())
        } else {
            Err(format!(
                "an {tag} answer has {} parts, not {n}",
                parts.len()
            ))
        }
    };
    let exacts = |i: usize, what: &str| -> Result<Vec<num::Rational>, String> {
        let v: Vec<Exact> = parts[i]
            .extract()
            .map_err(|_| format!("the {what} of an {tag} answer is not a list of exact numbers"))?;
        Ok(v.into_iter().map(|v| v.0).collect())
    };
    match tag.as_str() {
        "optimal" => {
            want(4)?;
            let value: Exact = parts[1]
                .extract()
                .map_err(|_| "the value of an optimal answer is not an exact number")?;
            Ok(lp::Solution::Optimal {
                value: value.0,
                x: exacts(2, "point")?,
                u: exacts(3, "multipliers")?,
            })
        }
        "unbounded" => {
            want(3)?;
            Ok(lp::Solution::Unbounded {
                x: exacts(1, "point")?,
                ray: exacts(2, "ray")?,
            })
        }
        "infeasible" => {
            want(2)?;
            Ok(lp::Solution::Infeasible {
                y: exacts(1, "multipliers")?,
            })
        }
        other => Err(format!("an answer tagged {other:?}")),
    }
}

/// The reasons an answer of `maximize` does not hold for `max g · x` subject to `rows`, checked
/// exactly against the rows alone; empty when it holds. An answer that does not read, or a vector
/// of the wrong length, is a reason. Refused as `maximize` refuses the program.
#[pyfunction]
fn lp_verify(
    rows: Vec<PyRow>,
    g: Vec<Exact>,
    solution: &Bound<'_, PyAny>,
) -> PyResult<Vec<String>> {
    let g: Vec<num::Rational> = g.into_iter().map(|v| v.0).collect();
    let solution = match lp_solution_in(solution) {
        Ok(s) => s,
        Err(reason) => return Ok(vec![format!("the answer does not read: {reason}")]),
    };
    lp::verify(&lp_rows(rows), &g, &solution).map_err(refused)
}

/// Weighted rows (GRAPH-ROWS): `Rows(n, edges)` from edges `(from, to, count)` of whole counts, or
/// `Rows.from_weights(n, edges)` from exact non-negative weights, each row scaled by the least
/// common multiple of its denominators. Repeated edges add, a weight of 0 is dropped, an edge from
/// a node to itself is kept. `nodes`, `edges`, `row(u)` (targets, weights), `total(u)`, `share(u,
/// v)` as a `Fraction`, and `bytes`, what the rows hold.
#[pyclass(frozen, module = "fastwsp.ground.graph", name = "Rows")]
struct PyRows(graph::Rows);

#[pymethods]
impl PyRows {
    #[new]
    fn new(
        n: Count<usize>,
        edges: Vec<(Count<usize>, Count<usize>, Count<u64>)>,
    ) -> PyResult<Self> {
        let edges: Vec<(usize, usize, u64)> =
            edges.into_iter().map(|(a, b, w)| (a.0, b.0, w.0)).collect();
        graph::Rows::from_counts(n.0, &edges)
            .map(Self)
            .map_err(refused)
    }

    /// The rows of `n` nodes from edges `(from, to, weight)` of exact non-negative weights.
    #[staticmethod]
    fn from_weights(
        n: Count<usize>,
        edges: Vec<(Count<usize>, Count<usize>, Exact)>,
    ) -> PyResult<Self> {
        let edges: Vec<(usize, usize, num::Rational)> =
            edges.into_iter().map(|(a, b, w)| (a.0, b.0, w.0)).collect();
        graph::Rows::from_weights(n.0, &edges)
            .map(Self)
            .map_err(refused)
    }

    /// The number of nodes.
    #[getter]
    fn nodes(&self) -> usize {
        self.0.nodes()
    }

    /// The number of edges, repeated ones counted once.
    #[getter]
    fn edges(&self) -> usize {
        self.0.edges()
    }

    /// Row `u`: the nodes it points to, in increasing order, and their weights.
    fn row(&self, u: Count<usize>) -> (Vec<u32>, Vec<u64>) {
        let (targets, weights) = self.0.row(u.0);
        (targets.to_vec(), weights.to_vec())
    }

    /// Row `u`'s total weight.
    fn total(&self, u: Count<usize>) -> u128 {
        self.0.total(u.0)
    }

    /// The share of the edge from `u` to `v` in `u`'s row, exactly: 0 where there is none.
    fn share<'py>(
        &self,
        py: Python<'py>,
        u: Count<usize>,
        v: Count<usize>,
    ) -> PyResult<Bound<'py, PyAny>> {
        fraction(py, &self.0.share(u.0, v.0).map_err(refused)?)
    }

    /// The bytes the rows hold.
    #[getter]
    fn bytes(&self) -> usize {
        self.0.bytes()
    }

    fn __eq__(&self, other: &PyRows) -> bool {
        self.0 == other.0
    }

    fn __repr__(&self) -> String {
        format!("Rows(nodes={}, edges={})", self.0.nodes(), self.0.edges())
    }
}

/// The values of a fixed number of propagation steps (GRAPH-PROPAGATE): `lower(v)` and `upper(v)`
/// as `Fraction`s, the true value between them; `slack`, the one width of every interval; `scaled`
/// and `scaled_slack`, the same in whole units of `2^-62`; `top(k)`, the `k` highest as groups.
#[pyclass(frozen, module = "fastwsp.ground.graph", name = "Propagated")]
struct PyPropagated(graph::Propagated);

#[pymethods]
impl PyPropagated {
    /// Node `v`'s lower end.
    fn lower<'py>(&self, py: Python<'py>, v: Count<usize>) -> PyResult<Bound<'py, PyAny>> {
        fraction(py, &self.0.lower(v.0).map_err(refused)?)
    }

    /// Node `v`'s upper end.
    fn upper<'py>(&self, py: Python<'py>, v: Count<usize>) -> PyResult<Bound<'py, PyAny>> {
        fraction(py, &self.0.upper(v.0).map_err(refused)?)
    }

    /// The slack: every true value lies at most this above its lower end.
    #[getter]
    fn slack<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        fraction(py, &self.0.slack().map_err(refused)?)
    }

    /// Each node's lower end, in whole units of `2^-62`.
    #[getter]
    fn scaled(&self) -> Vec<u64> {
        self.0.scaled().to_vec()
    }

    /// The slack, in whole units of `2^-62`.
    #[getter]
    fn scaled_slack(&self) -> u128 {
        self.0.scaled_slack()
    }

    /// The `k` highest nodes, in order, as groups: every member of a group is above every member of
    /// the groups after it; the last group runs on while each next node is not separated from the
    /// one before it, so every node left out is below every node given.
    fn top(&self, k: Count<usize>) -> Vec<Vec<usize>> {
        self.0.top(k.0)
    }

    fn __eq__(&self, other: &PyPropagated) -> bool {
        self.0 == other.0
    }

    fn __repr__(&self) -> String {
        format!(
            "Propagated(nodes={}, scaled_slack={})",
            self.0.scaled().len(),
            self.0.scaled_slack()
        )
    }
}

/// `steps` steps of `x = d·x·P + (1 − d)·v` from `x = v` (GRAPH-PROPAGATE), in integers at scale
/// `2^62`, every floor counted: `start` is `v`, pairs `(node, weight)` of exact non-negative
/// weights summing to 1; `d` exact, in `[0, 1]`.
#[pyfunction]
fn graph_propagate(
    rows: &PyRows,
    start: Vec<(Count<usize>, Exact)>,
    d: Exact,
    steps: Count<u32>,
) -> PyResult<PyPropagated> {
    let start: Vec<(usize, num::Rational)> = start.into_iter().map(|(u, w)| (u.0, w.0)).collect();
    graph::propagate(&rows.0, &start, &d.0, steps.0)
        .map(PyPropagated)
        .map_err(refused)
}

/// A set of members below `n`, held as bitsets and counted exactly (BITS-SET): `Bits(n,
/// members=())`, `Bits.full(n)`, `Bits.from_words(n, words)`. `insert(m)`, `remove(m)`,
/// `contains(m)` (and `in`), `count` (and `len`), `is_empty`; `intersection`, `union` and
/// `difference` (and `&`, `|`, `-`) give new sets; `intersect_with`, `union_with` and
/// `difference_with` change this one in place, allocating nothing; `intersection_count(other)`
/// counts the members in both without building the set. Sets of different `n` are refused.
#[pyclass(module = "fastwsp.ground.bits", name = "Bits")]
struct PyBits(bits::Bits);

#[pymethods]
impl PyBits {
    #[new]
    #[pyo3(signature = (n, members = Vec::new()))]
    fn new(n: Count<usize>, members: Vec<Count<usize>>) -> PyResult<Self> {
        let members: Vec<usize> = members.into_iter().map(|m| m.0).collect();
        bits::Bits::from_members(n.0, &members)
            .map(Self)
            .map_err(refused)
    }

    /// Every member below `n`.
    #[staticmethod]
    fn full(n: Count<usize>) -> PyResult<Self> {
        bits::Bits::full(n.0).map(Self).map_err(refused)
    }

    /// The set read from `words`, member `m` the bit `m mod 64` of word `m // 64`.
    #[staticmethod]
    fn from_words(n: Count<usize>, words: Vec<Count<u64>>) -> PyResult<Self> {
        let words: Vec<u64> = words.into_iter().map(|w| w.0).collect();
        bits::Bits::from_words(n.0, &words)
            .map(Self)
            .map_err(refused)
    }

    /// `n`: every member is below it.
    #[getter]
    fn capacity(&self) -> usize {
        self.0.capacity()
    }

    /// Adds member `m`: True when it was not in the set.
    fn insert(&mut self, m: Count<usize>) -> PyResult<bool> {
        self.0.insert(m.0).map_err(refused)
    }

    /// Takes member `m` out: True when it was in the set.
    fn remove(&mut self, m: Count<usize>) -> bool {
        self.0.remove(m.0)
    }

    /// True when `m` is in the set.
    fn contains(&self, m: Count<usize>) -> bool {
        self.0.contains(m.0)
    }

    fn __contains__(&self, m: Count<usize>) -> bool {
        self.0.contains(m.0)
    }

    /// The number of members.
    #[getter]
    fn count(&self) -> usize {
        self.0.count()
    }

    fn __len__(&self) -> usize {
        self.0.count()
    }

    /// True when the set has no member.
    #[getter]
    fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The members in both, a new set.
    fn intersection(&self, other: &PyBits) -> PyResult<Self> {
        self.0.intersection(&other.0).map(Self).map_err(refused)
    }

    /// The members in either, a new set.
    fn union(&self, other: &PyBits) -> PyResult<Self> {
        self.0.union(&other.0).map(Self).map_err(refused)
    }

    /// The members in this set and not in `other`, a new set.
    fn difference(&self, other: &PyBits) -> PyResult<Self> {
        self.0.difference(&other.0).map(Self).map_err(refused)
    }

    fn __and__(&self, other: &PyBits) -> PyResult<Self> {
        self.intersection(other)
    }

    fn __or__(&self, other: &PyBits) -> PyResult<Self> {
        self.union(other)
    }

    fn __sub__(&self, other: &PyBits) -> PyResult<Self> {
        self.difference(other)
    }

    fn __rand__(&self, other: &PyBits) -> PyResult<Self> {
        other.intersection(self)
    }

    fn __ror__(&self, other: &PyBits) -> PyResult<Self> {
        other.union(self)
    }

    fn __rsub__(&self, other: &PyBits) -> PyResult<Self> {
        other.difference(self)
    }

    /// Keeps only the members also in `other`, in place.
    fn intersect_with(&mut self, other: &PyBits) -> PyResult<()> {
        self.0.intersect_with(&other.0).map_err(refused)
    }

    /// Adds the members of `other`, in place.
    fn union_with(&mut self, other: &PyBits) -> PyResult<()> {
        self.0.union_with(&other.0).map_err(refused)
    }

    /// Takes out the members of `other`, in place.
    fn difference_with(&mut self, other: &PyBits) -> PyResult<()> {
        self.0.difference_with(&other.0).map_err(refused)
    }

    /// The number of members in both, counted without building the set.
    fn intersection_count(&self, other: &PyBits) -> PyResult<usize> {
        self.0.intersection_count(&other.0).map_err(refused)
    }

    /// The members, in increasing order.
    #[getter]
    fn members(&self) -> Vec<usize> {
        self.0.members().collect()
    }

    /// The words, member `m` the bit `m mod 64` of word `m // 64`.
    #[getter]
    fn words(&self) -> Vec<u64> {
        self.0.words().to_vec()
    }

    /// The bytes the set holds.
    #[getter]
    fn bytes(&self) -> usize {
        self.0.bytes()
    }

    fn copy(&self) -> Self {
        Self(self.0.clone())
    }

    fn __eq__(&self, other: &PyBits) -> bool {
        self.0 == other.0
    }

    fn __repr__(&self) -> String {
        format!(
            "Bits(capacity={}, count={})",
            self.0.capacity(),
            self.0.count()
        )
    }
}

/// An interval `[lo, hi]` of doubles holding a true value. Interval mode rounds every `+` and `×`
/// outward by one unit in the last place, so the exact output stays inside.
#[pyclass(frozen, eq, module = "fastwsp.ground.num", name = "Interval")]
#[derive(PartialEq)]
struct PyInterval(num::Interval);

#[pymethods]
impl PyInterval {
    /// `[lo, hi]`, with finite ends and `lo <= hi`; anything else is refused with `OutsideDomain`.
    #[new]
    fn new(lo: f64, hi: f64) -> PyResult<Self> {
        num::Interval::new(lo, hi).map(Self).map_err(refused)
    }

    /// The tightest interval of doubles around an exact value.
    #[staticmethod]
    fn of(x: Exact) -> Self {
        Self(num::Interval::of(&x.0))
    }

    /// An interval holding every value within `radius` of `x`.
    #[staticmethod]
    fn around(x: Exact, radius: Exact) -> PyResult<Self> {
        num::Interval::around(&x.0, &radius.0)
            .map(Self)
            .map_err(refused)
    }

    #[getter]
    fn lo(&self) -> f64 {
        self.0.lo()
    }

    #[getter]
    fn hi(&self) -> f64 {
        self.0.hi()
    }

    /// True when the exact value `x` lies inside, ends included.
    fn contains(&self, x: Exact) -> bool {
        self.0.contains(&x.0)
    }

    fn __contains__(&self, x: Exact) -> bool {
        self.0.contains(&x.0)
    }

    fn __repr__(&self) -> String {
        format!("Interval({:?}, {:?})", self.0.lo(), self.0.hi())
    }

    fn __str__(&self) -> String {
        self.0.to_string()
    }
}

/// The outputs of `net` at input `x`: `Fraction`s in mode `"exact"`, `float`s in mode `"float"`,
/// `Interval`s in mode `"interval"`, where every weight is first widened by `radius` (0 when
/// none is given). Exact mode refuses a tanh layer with `InexactRefused`; interval mode refuses
/// tanh with `OutsideDomain`.
#[pyfunction]
#[pyo3(signature = (net, x, mode = None, radius = None))]
fn net_forward<'py>(
    py: Python<'py>,
    net: &PyNetwork,
    x: Vec<Exact>,
    mode: Option<&str>,
    radius: Option<Exact>,
) -> PyResult<Vec<Bound<'py, PyAny>>> {
    let x: Vec<num::Rational> = x.into_iter().map(|v| v.0).collect();
    let mode = net::Mode::named(mode.unwrap_or("exact"), radius.map(|r| r.0)).map_err(refused)?;
    match net::evaluate(&net.0, &x, mode).map_err(refused)? {
        net::Outputs::Exact(out) => fractions(py, &out),
        net::Outputs::Float(out) => out
            .into_iter()
            .map(|v| Ok(v.into_pyobject(py)?.into_any()))
            .collect(),
        net::Outputs::Interval(out) => out
            .into_iter()
            .map(|v| Ok(Bound::new(py, PyInterval(v))?.into_any()))
            .collect(),
    }
}

/// A bound on how far float mode's outputs can lie from the exact ones, over every point of
/// `domain` (one list of exact values per input). It is 0 where every value is exactly a double.
/// A tanh layer is refused with `OutsideDomain`.
#[pyfunction]
fn num_float_error(net: &PyNetwork, domain: Vec<Vec<Exact>>) -> PyResult<f64> {
    num::float_error(&net.0, &self::domain(domain)).map_err(refused)
}

/// The binary logarithm of a positive exact number in fixed point, by integers alone
/// (NUM-LOG2-FIXED): the int `r` with `r <= floor(log2(x) * 2**frac_bits) <= r + 1`, exact at a
/// power of two. `x <= 0`, or `frac_bits` above 48, is refused with `OutsideDomain`.
#[pyfunction]
fn num_log2_fixed(x: Exact, frac_bits: Count<u32>) -> PyResult<i128> {
    num::log2_fixed(&x.0, frac_bits.0).map_err(refused)
}

/// The cosine of two vectors in fixed point, from their dot product and squared norms, by
/// integers alone (NUM-COS-FIXED): exactly `sign(dot) * floor(|dot| * 2**frac_bits /
/// sqrt(norm2_a * norm2_b))`. A squared norm that is not positive, `dot**2 > norm2_a * norm2_b`
/// or `frac_bits` above 62 is refused with `OutsideDomain`, and a product past 128 bits with
/// `Overflow`.
#[pyfunction]
fn num_cos_fixed(
    dot: Signed,
    norm2_a: Signed,
    norm2_b: Signed,
    frac_bits: Count<u32>,
) -> PyResult<i128> {
    num::cos_fixed(dot.0, norm2_a.0, norm2_b.0, frac_bits.0).map_err(refused)
}

/// The decision at input `x`: the index of the largest exact output, a tie going to the lowest.
#[pyfunction]
fn net_decide(net: &PyNetwork, x: Vec<Exact>) -> PyResult<usize> {
    let x: Vec<num::Rational> = x.into_iter().map(|v| v.0).collect();
    net::decide(&net.0, &x).map_err(refused)
}

/// The decision at input `x`, or `None`: the index of the largest output when it leads every
/// other output by more than `margin`, so a tie always abstains. `mode` is `exact` or `float`.
/// A negative margin, a network with one output and interval mode are refused with
/// `OutsideDomain`.
#[pyfunction]
#[pyo3(signature = (net, x, margin, mode = None))]
fn net_decide_or_abstain(
    net: &PyNetwork,
    x: Vec<Exact>,
    margin: Exact,
    mode: Option<&str>,
) -> PyResult<Option<usize>> {
    let x: Vec<num::Rational> = x.into_iter().map(|v| v.0).collect();
    let mode = net::Mode::named(mode.unwrap_or("exact"), None).map_err(refused)?;
    net::decide_or_abstain(&net.0, &x, &margin.0, mode).map_err(refused)
}

/// The decision at input `x` among the outputs `legal`, the indices of the outputs allowed
/// there, or `None`. With none legal it abstains, with one it gives that one, and with more it
/// gives the largest legal output when it leads every other legal one by more than `margin`,
/// so a tie among them abstains. With every output legal it is `decide_or_abstain`. `mode` is
/// `exact` or `float`. A negative margin, an index past the outputs, an index given twice and
/// interval mode are refused with `OutsideDomain`.
#[pyfunction]
#[pyo3(signature = (net, x, legal, margin, mode = None))]
fn net_decide_or_abstain_among(
    net: &PyNetwork,
    x: Vec<Exact>,
    legal: Vec<Count<usize>>,
    margin: Exact,
    mode: Option<&str>,
) -> PyResult<Option<usize>> {
    let x: Vec<num::Rational> = x.into_iter().map(|v| v.0).collect();
    let legal: Vec<usize> = legal.into_iter().map(|i| i.0).collect();
    let mode = net::Mode::named(mode.unwrap_or("exact"), None).map_err(refused)?;
    net::decide_or_abstain_among(&net.0, &x, &legal, &margin.0, mode).map_err(refused)
}

/// `net` scaled to whole weights over `domain`, one list of exact values per input: exact
/// fractions at integer speed. A tanh layer and a domain that does not give each input a
/// non-empty list are refused with `OutsideDomain`, and a scale past 127 bits with `Overflow`.
#[pyfunction]
fn net_scaled(net: &PyNetwork, domain: Vec<Vec<Exact>>) -> PyResult<PyScaled> {
    net::scaled(&net.0, &self::domain(domain))
        .map(PyScaled)
        .map_err(refused)
}

/// A network scaled to whole weights: `network` has whole weights and gives `scale` times the
/// outputs at `x * input_scale`; `bound` is the largest magnitude any weight, input, product or
/// partial sum reaches over the domain's box, and `exact` says it is below 2**53, so that
/// `forward` computes the outputs exactly in floats.
#[pyclass(frozen, eq, module = "fastwsp.ground.net", name = "Scaled")]
#[derive(PartialEq)]
struct PyScaled(net::Scaled);

#[pymethods]
impl PyScaled {
    /// The network with whole weights.
    #[getter]
    fn network(&self) -> PyNetwork {
        PyNetwork(self.0.network().clone())
    }

    /// The outputs' scale, C.
    #[getter]
    fn scale<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        fraction(py, &self.0.scale())
    }

    /// The inputs' scale, D: the lcm of the domain's denominators.
    #[getter]
    fn input_scale<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        fraction(py, &self.0.input_scale())
    }

    /// The largest magnitude reached over the domain's box, in whole units.
    #[getter]
    fn bound(&self) -> u128 {
        self.0.bound()
    }

    /// Whether the bound is below 2**53.
    #[getter]
    fn exact(&self) -> bool {
        self.0.exact()
    }

    /// The given network's outputs at `x`, exactly, as `Fraction`s, computed in floats on the
    /// whole network. Refused with `InexactRefused` when the bound reaches 2**53, and with
    /// `OutsideDomain` for a point of another length or off the domain's box.
    fn forward<'py>(&self, py: Python<'py>, x: Vec<Exact>) -> PyResult<Vec<Bound<'py, PyAny>>> {
        let x: Vec<num::Rational> = x.into_iter().map(|v| v.0).collect();
        fractions(py, &self.0.forward(&x).map_err(refused)?)
    }

    fn __repr__(&self) -> String {
        format!(
            "Scaled(scale={}, input_scale={}, bound={}, exact={})",
            self.0.scale(),
            self.0.input_scale(),
            self.0.bound(),
            if self.0.exact() { "True" } else { "False" }
        )
    }
}

/// Reads a network from its text. `GrammarError.errors` lists every unreadable line.
#[pyfunction]
fn text_parse(text: &str) -> PyResult<PyNetwork> {
    text::parse(text).map(PyNetwork).map_err(refused)
}

/// Writes a network as text: `layout="dense"` or `"sparse"`; `decimals=d` rounds to d digits.
#[pyfunction]
#[pyo3(signature = (net, layout = None, decimals = None))]
fn text_render(
    net: &PyNetwork,
    layout: Option<&str>,
    decimals: Option<Count<u32>>,
) -> PyResult<String> {
    Ok(text::render(
        &net.0,
        choice::<text::Layout>(layout)?,
        decimals.map(|d| d.0).into(),
    ))
}

/// The length of a network's text, in characters. `layout` is `"dense"` when none is given.
#[pyfunction]
#[pyo3(signature = (net, layout = None, decimals = None))]
fn text_length(
    net: &PyNetwork,
    layout: Option<&str>,
    decimals: Option<Count<u32>>,
) -> PyResult<usize> {
    Ok(text::length(
        &net.0,
        choice::<text::Layout>(layout)?,
        decimals.map(|d| d.0).into(),
    ))
}

/// An edit: statements of the one grammar, without an `arch` line. `len(edit)` is its number of
/// statements; `str(edit)` its text.
#[pyclass(frozen, eq, hash, module = "fastwsp.ground.edit", name = "Edit")]
#[derive(PartialEq, Eq, Hash)]
struct PyEdit(edit::Edit);

#[pymethods]
impl PyEdit {
    #[new]
    fn new(text: &str) -> PyResult<Self> {
        edit::Edit::parse(text).map(Self).map_err(refused)
    }

    fn __len__(&self) -> usize {
        self.0.len()
    }

    fn __str__(&self) -> String {
        self.0.to_string()
    }

    fn __repr__(&self) -> String {
        let n = self.0.len();
        format!("Edit({n} statement{})", if n == 1 { "" } else { "s" })
    }
}

/// An edit given to `apply`: a text or an `Edit`.
enum EditArg {
    Text(String),
    Edit(edit::Edit),
}

impl<'py> FromPyObject<'_, 'py> for EditArg {
    type Error = PyErr;

    fn extract(ob: pyo3::Borrowed<'_, 'py, PyAny>) -> PyResult<Self> {
        if let Ok(e) = ob.cast::<PyEdit>() {
            return Ok(Self::Edit(e.get().0.clone()));
        }
        Ok(Self::Text(ob.extract()?))
    }
}

impl EditArg {
    fn source(&self) -> edit::Source<'_> {
        match self {
            Self::Text(t) => edit::Source::Text(t),
            Self::Edit(e) => edit::Source::Edit(e),
        }
    }
}

/// The network after an edit, given as a text or an `Edit`. It applies whole or not at all.
#[pyfunction]
fn edit_apply(net: &PyNetwork, edit: EditArg) -> PyResult<PyNetwork> {
    edit::apply(&net.0, edit.source())
        .map(PyNetwork)
        .map_err(refused)
}

/// The difference from `a` to `b`: one statement for each weight that differs.
#[pyfunction]
fn edit_diff(a: &PyNetwork, b: &PyNetwork) -> PyResult<PyEdit> {
    edit::diff(&a.0, &b.0).map(PyEdit).map_err(refused)
}

/// A list of texts from the registry, as a tuple: a capability's entry, or the codes it rests on,
/// carries or is checked by.
struct Paths(&'static [&'static str]);

impl<'py> IntoPyObject<'py> for &Paths {
    type Target = PyTuple;
    type Output = Bound<'py, PyTuple>;
    type Error = PyErr;

    fn into_pyobject(self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        PyTuple::new(py, self.0)
    }
}

/// One capability of fastwsp, as the crate's registry holds it.
#[pyclass(frozen, get_all, module = "fastwsp.registry", name = "Capability")]
struct PyCapability {
    code: &'static str,
    name: &'static str,
    stratum: &'static str,
    module: &'static str,
    /// The paths, relative to its stratum, of the items that implement it: `module::name` or
    /// `module::Type::method`.
    entry: Paths,
    anchor: &'static str,
    credit: &'static str,
    /// The published method it implements; empty when it is fastwsp's own.
    method: &'static str,
    /// How it relates to that method: `as published`, `extended` or `own`.
    relation: &'static str,
    /// What departs from the method when it is `extended`; empty otherwise.
    departure: &'static str,
    guarantee: &'static str,
    g: u8,
    k: u8,
    c: u8,
    s: u8,
    cds: u8,
    band: &'static str,
    status: &'static str,
    extension: bool,
    /// The codes of the capabilities whose laws its own law cites, in index order.
    rests_on: Paths,
    /// The codes of the capabilities whose types, values or calls it holds or passes on without
    /// relying on their laws, in index order.
    carries: Paths,
    /// The codes of the capabilities a second party runs to confirm one of its outputs.
    checked_by: Paths,
}

#[pymethods]
impl PyCapability {
    fn __repr__(&self) -> String {
        format!(
            "<Capability {} {} CDS {}>",
            self.code, self.status, self.cds
        )
    }
}

impl From<&'static registry::Capability> for PyCapability {
    fn from(c: &'static registry::Capability) -> Self {
        Self {
            code: c.code,
            name: c.name,
            stratum: c.stratum.name(),
            module: c.module(),
            entry: Paths(c.entry),
            anchor: c.anchor,
            credit: c.credit,
            method: c.method,
            relation: c.relation.word(),
            departure: c.relation.departure(),
            guarantee: c.guarantee.letter(),
            g: c.guarantee.points(),
            k: c.check.points(),
            c: c.cost.points(),
            s: c.scope.points(),
            cds: c.cds(),
            band: c.band().name(),
            status: c.status.word(),
            extension: c.is_extension(),
            rests_on: Paths(c.rests_on),
            carries: Paths(c.carries),
            checked_by: Paths(c.checked_by),
        }
    }
}

/// One stratum of fastwsp.
#[pyclass(frozen, get_all, module = "fastwsp.registry", name = "Stratum")]
struct PyStratum {
    name: &'static str,
    rank: u8,
    question: &'static str,
    modules: Vec<&'static str>,
}

#[pymethods]
impl PyStratum {
    fn __repr__(&self) -> String {
        format!("<Stratum {} {}>", self.rank, self.name)
    }
}

impl From<registry::Stratum> for PyStratum {
    fn from(s: registry::Stratum) -> Self {
        Self {
            name: s.name(),
            rank: s.rank(),
            question: s.question(),
            modules: s.modules().to_vec(),
        }
    }
}

/// One band of the Core Determinism Score.
#[pyclass(frozen, get_all, module = "fastwsp.registry", name = "Band")]
struct PyBand {
    name: &'static str,
    low: u8,
}

#[pymethods]
impl PyBand {
    fn __repr__(&self) -> String {
        format!("<Band {} from {}>", self.name, self.low)
    }
}

impl From<registry::Band> for PyBand {
    fn from(b: registry::Band) -> Self {
        Self {
            name: b.name(),
            low: b.low(),
        }
    }
}

/// One group of the notebook's checks, ported one for one as one Rust test file.
#[pyclass(frozen, get_all, module = "fastwsp.registry", name = "CheckGroup")]
struct PyCheckGroup {
    chapter: u8,
    name: &'static str,
    file: String,
    checks: Vec<u16>,
    total: u16,
}

#[pymethods]
impl PyCheckGroup {
    fn __repr__(&self) -> String {
        format!("<CheckGroup {} ({} checks)>", self.file, self.total)
    }
}

impl From<&'static registry::CheckGroup> for PyCheckGroup {
    fn from(g: &'static registry::CheckGroup) -> Self {
        Self {
            chapter: g.chapter,
            name: g.name,
            file: g.file(),
            checks: g.checks.to_vec(),
            total: g.total(),
        }
    }
}

/// Every capability, in index order.
#[pyfunction]
fn registry_capabilities() -> Vec<PyCapability> {
    registry::CAPABILITIES
        .iter()
        .map(PyCapability::from)
        .collect()
}

/// The seven strata, in dependency order.
#[pyfunction]
fn registry_strata() -> Vec<PyStratum> {
    registry::Stratum::ALL
        .into_iter()
        .map(PyStratum::from)
        .collect()
}

/// The five bands of the Core Determinism Score, from most determined to most open.
#[pyfunction]
fn registry_bands() -> Vec<PyBand> {
    registry::Band::ALL.into_iter().map(PyBand::from).collect()
}

/// The notebook's checks, one group per chapter.
#[pyfunction]
fn registry_conformance() -> Vec<PyCheckGroup> {
    registry::CONFORMANCE
        .iter()
        .map(PyCheckGroup::from)
        .collect()
}

/// Points as Python: `(point, class)` with an `int` class, or `(point, value)` with a `Fraction`.
fn py_points<'py>(py: Python<'py>, p: &data::Points) -> PyResult<Vec<Bound<'py, PyTuple>>> {
    match p {
        data::Points::Classes(p) => p
            .iter()
            .map(|(x, y)| (point(py, x)?, *y).into_pyobject(py))
            .collect(),
        data::Points::Values(p) => p
            .iter()
            .map(|(x, y)| (point(py, x)?, fraction(py, y)?).into_pyobject(py))
            .collect(),
    }
}

/// A rule as Python: `(comparisons, action)`, a comparison `(coefficients, op, rhs)`, as
/// `compile_rules` reads it.
type PlainRule<'py> = (
    Vec<(Vec<Bound<'py, PyAny>>, String, Bound<'py, PyAny>)>,
    usize,
);

fn py_rule<'py>(py: Python<'py>, r: &build::Rule) -> PyResult<PlainRule<'py>> {
    let comparisons = r
        .comparisons
        .iter()
        .map(|c| {
            let rhs = point(py, std::slice::from_ref(&c.rhs))?.remove(0);
            Ok((point(py, &c.coefficients)?, c.relation.to_string(), rhs))
        })
        .collect::<PyResult<Vec<_>>>()?;
    Ok((comparisons, r.action))
}

/// A rule table and its reference network: `name`, `features`, `classes` (empty for a curve),
/// `domain`, `rules` and `default` (`None` when the table is not a rule list), `points` and
/// `reference`.
#[pyclass(frozen, module = "fastwsp.make.data", name = "Table")]
struct PyTable(data::Table);

#[pymethods]
impl PyTable {
    #[getter]
    fn name(&self) -> &str {
        &self.0.name
    }

    #[getter]
    fn features(&self) -> Vec<String> {
        self.0.features.clone()
    }

    #[getter]
    fn classes(&self) -> Vec<String> {
        self.0.classes.clone()
    }

    #[getter]
    fn domain<'py>(&self, py: Python<'py>) -> PyResult<Vec<Vec<Bound<'py, PyAny>>>> {
        self.0.domain.iter().map(|v| point(py, v)).collect()
    }

    #[getter]
    fn rules<'py>(&self, py: Python<'py>) -> PyResult<Option<Vec<PlainRule<'py>>>> {
        if self.0.default.is_none() {
            return Ok(None);
        }
        self.0
            .rules
            .iter()
            .map(|r| py_rule(py, r))
            .collect::<PyResult<_>>()
            .map(Some)
    }

    #[getter]
    fn default(&self) -> Option<usize> {
        self.0.default
    }

    #[getter]
    fn points<'py>(&self, py: Python<'py>) -> PyResult<Vec<Bound<'py, PyTuple>>> {
        py_points(py, &self.0.points)
    }

    #[getter]
    fn reference(&self) -> PyNetwork {
        PyNetwork(self.0.reference.clone())
    }

    fn __len__(&self) -> usize {
        self.0.points.len()
    }

    /// The table as ledger fields, each `<name> SP <byte length> LF <value> LF`: `record table`,
    /// its name, each input with its values, its classes, `answers`, its rule list as written or
    /// `-`, each point and its reference in the network grammar. `Table.read` reads them back.
    fn bytes<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &self.0.bytes())
    }

    /// The SHA-256 of `bytes()`, in hex.
    fn digest(&self) -> String {
        self.0.digest()
    }

    /// A table read back from `bytes()`: the same table, which writes the same bytes. Refused
    /// with `OutsideDomain`, naming the first field that does not read.
    #[staticmethod]
    fn read(data: &[u8]) -> PyResult<Self> {
        data::Table::read(data).map(Self).map_err(refused)
    }

    fn __repr__(&self) -> String {
        format!(
            "Table({:?}, {} points, reference {})",
            self.0.name,
            self.0.points.len(),
            text::Arch::of(&self.0.reference)
        )
    }
}

/// The three roles of a table's points: `split` (false when the whole table plays every role),
/// `aim`, `select` and `report`.
#[pyclass(frozen, module = "fastwsp.make.data", name = "Split")]
struct PySplit(data::Split);

#[pymethods]
impl PySplit {
    #[getter]
    fn split(&self) -> bool {
        self.0.split
    }

    #[getter]
    fn aim<'py>(&self, py: Python<'py>) -> PyResult<Vec<Bound<'py, PyTuple>>> {
        py_points(py, &self.0.aim)
    }

    #[getter]
    fn select<'py>(&self, py: Python<'py>) -> PyResult<Vec<Bound<'py, PyTuple>>> {
        py_points(py, &self.0.select)
    }

    #[getter]
    fn report<'py>(&self, py: Python<'py>) -> PyResult<Vec<Bound<'py, PyTuple>>> {
        py_points(py, &self.0.report)
    }

    /// The split as ledger fields: `record split`, `split`, `answers`, then each part with its
    /// points. `Split.read` reads them back.
    fn bytes<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &self.0.bytes())
    }

    /// The SHA-256 of `bytes()`, in hex.
    fn digest(&self) -> String {
        self.0.digest()
    }

    /// A split read back from `bytes()`. Refused with `OutsideDomain`, naming the first field
    /// that does not read.
    #[staticmethod]
    fn read(data: &[u8]) -> PyResult<Self> {
        data::Split::read(data).map(Self).map_err(refused)
    }

    fn __repr__(&self) -> String {
        format!(
            "Split(split={}, aim={}, select={}, report={})",
            self.0.split,
            self.0.aim.len(),
            self.0.select.len(),
            self.0.report.len()
        )
    }
}

/// A table of observed points: `table`, named `observed`, with the majority lookup as its
/// reference; `ceiling`, the share of the points the best possible lookup gets right, a
/// `Fraction`; and `conflicts`, the inputs seen in more than one class, in increasing order.
#[pyclass(frozen, module = "fastwsp.make.data", name = "Observed")]
struct PyObserved(data::Observed);

#[pymethods]
impl PyObserved {
    #[getter]
    fn table(&self) -> PyTable {
        PyTable(self.0.table.clone())
    }

    #[getter]
    fn ceiling<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        fraction(py, &self.0.ceiling)
    }

    #[getter]
    fn conflicts<'py>(&self, py: Python<'py>) -> PyResult<Vec<Vec<Bound<'py, PyAny>>>> {
        self.0.conflicts.iter().map(|x| point(py, x)).collect()
    }

    /// The observed table as ledger fields: `record observed`, each input with its values, the
    /// classes, each point as given, `ceiling` and each conflict. The inputs are written with
    /// `features` when given, one name for each, so names are written beside the table and
    /// `from_points` keeps its `x0, x1, …`. `Observed.read` reads them back.
    #[pyo3(signature = (features = None))]
    fn bytes<'py>(
        &self,
        py: Python<'py>,
        features: Option<Vec<String>>,
    ) -> PyResult<Bound<'py, PyBytes>> {
        let written = self.0.bytes(features.as_deref()).map_err(refused)?;
        Ok(PyBytes::new(py, &written))
    }

    /// The SHA-256 of `bytes()` with the table's own names, in hex.
    fn digest(&self) -> String {
        self.0.digest()
    }

    /// An observed table read back from `bytes()`, with the names written there. The points go
    /// through `from_points`, whose checks run in its words; the ceiling and conflicts must be
    /// the ones it finds.
    #[staticmethod]
    fn read(data: &[u8]) -> PyResult<Self> {
        data::Observed::read(data).map(Self).map_err(refused)
    }

    fn __repr__(&self) -> String {
        format!(
            "Observed({} points, ceiling {}, {} conflicts)",
            self.0.table.points.len(),
            self.0.ceiling,
            self.0.conflicts.len()
        )
    }
}

/// A split whose report part was given: `split`, aim and select from the table and report as
/// given; and `shared`, the inputs of the report part the table also holds, in increasing order.
#[pyclass(frozen, module = "fastwsp.make.data", name = "SplitGiven")]
struct PySplitGiven(data::SplitGiven);

#[pymethods]
impl PySplitGiven {
    #[getter]
    fn split(&self) -> PySplit {
        PySplit(self.0.split.clone())
    }

    #[getter]
    fn shared<'py>(&self, py: Python<'py>) -> PyResult<Vec<Vec<Bound<'py, PyAny>>>> {
        self.0.shared.iter().map(|x| point(py, x)).collect()
    }

    /// The split as ledger fields: `record split-given`, each shared input, then the split's
    /// fields. `SplitGiven.read` reads them back.
    fn bytes<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &self.0.bytes())
    }

    /// The SHA-256 of `bytes()`, in hex.
    fn digest(&self) -> String {
        self.0.digest()
    }

    /// A split read back from `bytes()`. Refused with `OutsideDomain`, naming the first field
    /// that does not read.
    #[staticmethod]
    fn read(data: &[u8]) -> PyResult<Self> {
        data::SplitGiven::read(data).map(Self).map_err(refused)
    }

    fn __repr__(&self) -> String {
        format!(
            "SplitGiven(split={}, aim={}, select={}, report={}, shared={})",
            self.0.split.split,
            self.0.split.aim.len(),
            self.0.split.select.len(),
            self.0.split.report.len(),
            self.0.shared.len()
        )
    }
}

/// What `check_every_draw` found: `count`, `smallest_share` (a `Fraction`) and
/// `compiler_exact`.
#[pyclass(frozen, module = "fastwsp.make.data", name = "Draws")]
struct PyDraws(data::Draws);

#[pymethods]
impl PyDraws {
    #[getter]
    fn count(&self) -> usize {
        self.0.count
    }

    #[getter]
    fn smallest_share<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        fraction(py, &self.0.smallest_share)
    }

    #[getter]
    fn compiler_exact(&self) -> bool {
        self.0.compiler_exact
    }

    fn __repr__(&self) -> String {
        format!(
            "Draws(count={}, smallest_share={}, compiler_exact={})",
            self.0.count, self.0.smallest_share, self.0.compiler_exact
        )
    }
}

/// A table by name, `"D1"` to `"D8"`, its parameters drawn from `seed` where it has any; or
/// the table of a rule list of one's own, given as `compile_rules` takes it, with `default`,
/// `actions`, the number of classes, and `domain`, which lists every value of each input:
/// `[0, 7]` is the two values 0 and 7, and `range(8)` is 0 to 7.
#[pyfunction]
#[pyo3(signature = (rules, seed = None, default = None, actions = None, domain = None))]
fn data_from_rule(
    rules: &Bound<'_, PyAny>,
    seed: Option<Count<u64>>,
    default: Option<Count<usize>>,
    actions: Option<Count<usize>>,
    domain: Option<Vec<Vec<Exact>>>,
) -> PyResult<PyTable> {
    let outside = |reason: &str| {
        refused(fastwsp::Error::OutsideDomain {
            operation: "a rule table",
            reason: reason.into(),
        })
    };
    if let Ok(name) = rules.cast::<PyString>() {
        if default.is_some() || actions.is_some() || domain.is_some() {
            return Err(outside(
                "a named table brings its own default, actions and domain",
            ));
        }
        let name: String = name.extract()?;
        return data::from_rule(&name, seed.map(|s| seed::Seed(s.0)))
            .map(PyTable)
            .map_err(refused);
    }
    let (Some(default), Some(actions), Some(domain)) = (default, actions, domain) else {
        return Err(outside("a rule list needs its default, actions and domain"));
    };
    let rules: Vec<PyRule> = rules.extract()?;
    let rules = rules.into_iter().map(rule).collect::<PyResult<Vec<_>>>()?;
    data::from_rules(&rules, default.0, actions.0, &self::domain(domain))
        .map(PyTable)
        .map_err(refused)
}

/// Every table the ranges of `"D1"`, `"D2"` or `"D6"` allow, built and checked.
#[pyfunction]
fn data_check_every_draw(name: &str) -> PyResult<PyDraws> {
    data::check_every_draw(name).map(PyDraws).map_err(refused)
}

/// The relabelled twin: label `y` becomes `permutation[y]`, by default `(y + 1) mod a`, and the
/// reference's output rows move the same way.
#[pyfunction]
#[pyo3(signature = (table, permutation = None))]
fn data_relabel_twin(table: &PyTable, permutation: Option<Vec<Count<usize>>>) -> PyResult<PyTable> {
    let p: Option<Vec<usize>> = permutation.map(|p| p.into_iter().map(|v| v.0).collect());
    data::relabel_twin(&table.0, p.as_deref())
        .map(PyTable)
        .map_err(refused)
}

/// The feature twin: inputs `i` and `j` exchanged, in the points, the rules and the reference's
/// first layer.
#[pyfunction]
fn data_feature_twin(table: &PyTable, i: Count<usize>, j: Count<usize>) -> PyResult<PyTable> {
    data::feature_twin(&table.0, i.0, j.0)
        .map(PyTable)
        .map_err(refused)
}

/// Aim, select and report, class by class and input by input, from the stream `data.split` of
/// `seed`, every point of one input in the same part. A table of
/// fewer than `4 · minimum` points is not split; a part under `minimum` is refused.
#[pyfunction]
#[pyo3(signature = (table, seed, minimum = Count(data::MINIMUM)))]
fn data_split(table: &PyTable, seed: Count<u64>, minimum: Count<usize>) -> PyResult<PySplit> {
    data::split(&table.0, seed::Seed(seed.0), minimum.0)
        .map(PySplit)
        .map_err(refused)
}

/// The table of observed points, each `(point, class)` with the class an index into `classes`,
/// on `domain`, which lists every value of each input.
#[pyfunction]
fn data_from_points(
    domain: Vec<Vec<Exact>>,
    classes: Vec<String>,
    points: Vec<(Vec<Exact>, Count<usize>)>,
) -> PyResult<PyObserved> {
    data::from_points(&self::domain(domain), &classes, &labelled(points))
        .map(PyObserved)
        .map_err(refused)
}

/// What a stream teaches by counting, then compiling: `rules`, one for each input kept, its
/// commonest class; `default`, the commonest class of all; `reference`, the list compiled;
/// `ceiling`, a `Fraction`; `slack`, how far under the ceiling of every point seen `ceiling` may
/// be, 0 unless the k commonest dropped points; and `conflicts`.
#[pyclass(frozen, module = "fastwsp.make.data", name = "Lookup")]
struct PyLookup(data::Lookup);

#[pymethods]
impl PyLookup {
    #[getter]
    fn rules<'py>(&self, py: Python<'py>) -> PyResult<Vec<PlainRule<'py>>> {
        self.0.rules.iter().map(|r| py_rule(py, r)).collect()
    }

    #[getter]
    fn default(&self) -> usize {
        self.0.default
    }

    #[getter]
    fn reference(&self) -> PyNetwork {
        PyNetwork(self.0.reference.clone())
    }

    #[getter]
    fn ceiling<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        fraction(py, &self.0.ceiling)
    }

    #[getter]
    fn slack<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        fraction(py, &self.0.slack)
    }

    #[getter]
    fn conflicts<'py>(&self, py: Python<'py>) -> PyResult<Vec<Vec<Bound<'py, PyAny>>>> {
        self.0.conflicts.iter().map(|x| point(py, x)).collect()
    }

    fn __repr__(&self) -> String {
        format!(
            "Lookup({} rules, default {}, ceiling {}, slack {}, {} conflicts)",
            self.0.rules.len(),
            self.0.default,
            self.0.ceiling,
            self.0.slack,
            self.0.conflicts.len()
        )
    }
}

/// Teaching by counting, then compiling: `from_points` as a fold the caller holds. `add(x, y,
/// role)` and `add_all(points, role)` add labelled points of a role, `aim` or `select`; the
/// report part never teaches. `result()` is the `Lookup` of the points kept, compiled now. `keep`
/// is `all`, `commonest k`, `last w`, or `only` with a filter on `role` or `class`; `seen` and
/// `kept` count the points. `bytes()`, `digest()` and `ObservedFold.read(data)` write it, name it
/// and read it back.
#[pyclass(frozen, module = "fastwsp.make.data", name = "ObservedFold")]
struct PyObservedFold(std::sync::Mutex<data::ObservedFold>);

#[pymethods]
impl PyObservedFold {
    #[new]
    #[pyo3(signature = (domain, classes, keep = None))]
    fn new(domain: Vec<Vec<Exact>>, classes: Vec<String>, keep: Option<&str>) -> PyResult<Self> {
        data::ObservedFold::new(&self::domain(domain), &classes, keep_of(keep)?)
            .map(|f| Self(std::sync::Mutex::new(f)))
            .map_err(refused)
    }

    /// Adds one labelled point of a role, `aim` or `select`.
    fn add(&self, x: Vec<Exact>, y: Count<usize>, role: &str) -> PyResult<()> {
        let role: table::Role = role.parse().map_err(refused)?;
        let added = locked(&self.0).add(&values(x), y.0, role);
        added.map_err(refused)
    }

    /// Adds every `(point, class)` of the list, all of one role, in order; a point refused adds
    /// none.
    fn add_all(&self, points: Vec<(Vec<Exact>, Count<usize>)>, role: &str) -> PyResult<()> {
        let role: table::Role = role.parse().map_err(refused)?;
        let added = locked(&self.0).add_all(&labelled(points), role);
        added.map_err(refused)
    }

    /// Adds the rows of `x`, a `Block` of shape `[n, inputs]`, each with its class from `y`, a
    /// `Block` of shape `[n]`, all of one role, in order; a point refused adds none.
    fn add_block(&self, x: &PyBlock, y: &PyBlock, role: &str) -> PyResult<()> {
        let role: table::Role = role.parse().map_err(refused)?;
        let added = locked(&self.0).add_block(&x.0, &y.0, role);
        added.map_err(refused)
    }

    /// Adds every point of `other`, a fold of the same domain, classes and policy.
    fn merge(&self, other: &PyObservedFold) -> PyResult<()> {
        let theirs = locked(&other.0).clone();
        let merged = locked(&self.0).merge(&theirs);
        merged.map_err(refused)
    }

    /// The majority lookup of the points kept, compiled now.
    fn result(&self) -> PyResult<PyLookup> {
        let got = locked(&self.0).result();
        got.map(PyLookup).map_err(refused)
    }

    #[getter]
    fn seen(&self) -> u64 {
        locked(&self.0).seen()
    }

    #[getter]
    fn kept(&self) -> u64 {
        locked(&self.0).kept()
    }

    #[getter]
    fn keep(&self) -> String {
        locked(&self.0).keep().to_string()
    }

    /// The fold as ledger fields: `record observed-fold`, `keep`, each input's `values`, each
    /// `class`, each `count` or `item` kept, `totals` and `drops` for the k commonest, and
    /// `seen`. `ObservedFold.read` reads them back.
    fn bytes<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &locked(&self.0).bytes())
    }

    /// The SHA-256 of `bytes()`, in hex.
    fn digest(&self) -> String {
        locked(&self.0).digest()
    }

    /// A fold read back from `bytes()`, to go on as it would have.
    #[staticmethod]
    fn read(data: &[u8]) -> PyResult<Self> {
        data::ObservedFold::read(data)
            .map(|f| Self(std::sync::Mutex::new(f)))
            .map_err(refused)
    }

    fn __repr__(&self) -> String {
        let f = locked(&self.0);
        format!(
            "ObservedFold(seen={}, kept={}, keep={:?})",
            f.seen(),
            f.kept(),
            f.keep().to_string()
        )
    }
}

/// Aim and select from the table, input by input, from the stream `data.split` of `seed`, and
/// `report`, a part given as `(point, class)` pairs, kept apart. A table of fewer than
/// `3 · minimum` points is not split; a part under `minimum` is refused.
#[pyfunction]
#[pyo3(signature = (table, report, seed, minimum = Count(data::MINIMUM)))]
fn data_split_given(
    table: &PyTable,
    report: Vec<(Vec<Exact>, Count<usize>)>,
    seed: Count<u64>,
    minimum: Count<usize>,
) -> PyResult<PySplitGiven> {
    data::split_given(&table.0, &labelled(report), seed::Seed(seed.0), minimum.0)
        .map(PySplitGiven)
        .map_err(refused)
}

type Pair = (Count<usize>, Count<usize>);

/// Plants one fault: `"hot_unit"` with `unit=`, `"output_bias"` with `row=`,
/// `"swapped_outputs"` with `rows=(i, j)`, or `"mirrored_inputs"` with `columns=(i, j)`.
#[pyfunction]
#[pyo3(signature = (net, kind, *, unit = None, row = None, rows = None, columns = None))]
fn fault_plant(
    net: &PyNetwork,
    kind: &str,
    unit: Option<Count<usize>>,
    row: Option<Count<usize>>,
    rows: Option<Pair>,
    columns: Option<Pair>,
) -> PyResult<PyNetwork> {
    let kind: fault::Kind = kind.parse().map_err(refused)?;
    let given = [
        unit.is_some(),
        row.is_some(),
        rows.is_some(),
        columns.is_some(),
    ];
    let f = match (kind, unit, row, rows, columns) {
        (fault::Kind::HotUnit, Some(u), ..) => fault::Fault::HotUnit { unit: u.0 },
        (fault::Kind::OutputBias, _, Some(r), ..) => fault::Fault::OutputBias { row: r.0 },
        (fault::Kind::SwappedOutputs, _, _, Some((i, j)), _) => {
            fault::Fault::SwappedOutputs { rows: (i.0, j.0) }
        }
        (fault::Kind::MirroredInputs, _, _, _, Some((i, j))) => fault::Fault::MirroredInputs {
            columns: (i.0, j.0),
        },
        _ => {
            return Err(refused(fastwsp::Error::OutsideDomain {
                operation: "a planted fault",
                reason: format!("{kind} needs {}", fault_keyword(kind)),
            }))
        }
    };
    if given.iter().filter(|g| **g).count() != 1 {
        return Err(refused(fastwsp::Error::OutsideDomain {
            operation: "a planted fault",
            reason: format!("{kind} takes {} and nothing else", fault_keyword(kind)),
        }));
    }
    fault::plant(&net.0, f).map(PyNetwork).map_err(refused)
}

const fn fault_keyword(kind: fault::Kind) -> &'static str {
    match kind {
        fault::Kind::HotUnit => "unit=",
        fault::Kind::OutputBias => "row=",
        fault::Kind::SwappedOutputs => "rows=(i, j)",
        fault::Kind::MirroredInputs => "columns=(i, j)",
    }
}

/// True when `faulty` holds the same numbers as `healthy` in other places: the same shape, and
/// in each layer the same multiset of weights and of biases.
#[pyfunction]
fn fault_is_invisible(faulty: &PyNetwork, healthy: &PyNetwork) -> bool {
    fault::is_invisible(&faulty.0, &healthy.0)
}

/// A reading: a first-match rule list over `inputs` inputs and `outputs` outputs, read from its
/// text, `RuleList(text, inputs, outputs)`. Two readings are equal when their normal forms are.
#[pyclass(frozen, eq, module = "fastwsp.know.read", name = "RuleList")]
#[derive(PartialEq)]
struct PyRuleList(read::RuleList);

#[pymethods]
impl PyRuleList {
    #[new]
    fn new(text: &str, inputs: Count<usize>, outputs: Count<usize>) -> PyResult<Self> {
        read::RuleList::parse(text, inputs.0, outputs.0)
            .map(Self)
            .map_err(refused)
    }

    /// A reading from rules as `compile_rules` takes them, `(comparisons, action)`; `<=`, `>`
    /// and `==` are read as the two basic comparisons.
    #[staticmethod]
    fn from_rules(
        rules: Vec<PyRule>,
        default: Count<usize>,
        inputs: Count<usize>,
        outputs: Count<usize>,
    ) -> PyResult<Self> {
        let rules = rules.into_iter().map(rule).collect::<PyResult<Vec<_>>>()?;
        read::RuleList::from_rules(&rules, default.0, inputs.0, outputs.0)
            .map(Self)
            .map_err(refused)
    }

    /// The lookup table of the points `(x, label)`: one rule for each point whose label is not
    /// `default`.
    #[staticmethod]
    fn lookup(
        points: Vec<(Vec<Exact>, Count<usize>)>,
        default: Count<usize>,
        inputs: Count<usize>,
        outputs: Count<usize>,
    ) -> PyResult<Self> {
        read::RuleList::lookup(&labelled(points), default.0, inputs.0, outputs.0)
            .map(Self)
            .map_err(refused)
    }

    /// The rules as `(comparisons, action)`, each comparison `(coefficients, op, rhs)` with `op`
    /// `">="` or `"<"`, as written.
    #[getter]
    fn rules<'py>(&self, py: Python<'py>) -> PyResult<Vec<PlainRule<'py>>> {
        self.0.rules().iter().map(|r| py_rule(py, r)).collect()
    }

    #[getter]
    fn default(&self) -> usize {
        self.0.default()
    }

    #[getter]
    fn inputs(&self) -> usize {
        self.0.inputs()
    }

    #[getter]
    fn outputs(&self) -> usize {
        self.0.outputs()
    }

    /// The number of comparisons.
    #[getter]
    fn size(&self) -> usize {
        self.0.size()
    }

    /// The normal form: each rule's comparisons sorted and without repeats.
    fn normal_form(&self) -> Self {
        Self(self.0.normal_form())
    }

    /// The answer at `x`, one whole number for each input. A value that is not whole is
    /// `OutsideDomain`: `x <= c` is stored as `x < c + 1`, the same comparison only on whole
    /// numbers, so a reading has no answer between them.
    fn decide(&self, x: Vec<Exact>) -> PyResult<usize> {
        let x: Vec<num::Rational> = x.into_iter().map(|v| v.0).collect();
        self.0.decide(&x).map_err(refused)
    }

    fn __str__(&self) -> String {
        self.0.to_string()
    }

    fn __repr__(&self) -> String {
        format!(
            "RuleList({:?}, {}, {})",
            self.0.to_string(),
            self.0.inputs(),
            self.0.outputs()
        )
    }
}

/// The grade of a reading of a network on a domain: `(agreement, size)`, the agreement an exact
/// `Fraction`. A domain holding a value that is not whole is `OutsideDomain`, as a reading has
/// no answer there.
#[pyfunction]
fn read_grade<'py>(
    py: Python<'py>,
    reading: &PyRuleList,
    net: &PyNetwork,
    domain: Vec<Vec<Exact>>,
) -> PyResult<(Bound<'py, PyAny>, usize)> {
    let (a, size) = read::grade(&reading.0, &net.0, &self::domain(domain)).map_err(refused)?;
    Ok((fraction(py, &a)?, size))
}

/// The structure reader: the reading of a network of the compiler's kind, the same for every
/// permutation and positive rescaling of its hidden units, or `None`.
#[pyfunction]
fn read_by_structure(net: &PyNetwork) -> PyResult<Option<PyRuleList>> {
    read::by_structure(&net.0)
        .map(|r| r.map(PyRuleList))
        .map_err(refused)
}

/// The general reader: a reading of any relu network on a finite domain that agrees with it at
/// every point, by structure when the normalized network reads, else the least list of the
/// network's own first-layer steps within `cap` comparisons; `None` when none agrees.
#[pyfunction]
#[pyo3(signature = (net, domain, cap = Count(read::GENERAL_CAP)))]
fn read_general(
    net: &PyNetwork,
    domain: Vec<Vec<Exact>>,
    cap: Count<usize>,
) -> PyResult<Option<PyRuleList>> {
    read::general(&net.0, &self::domain(domain), cap.0)
        .map(|r| r.map(PyRuleList))
        .map_err(refused)
}

/// The smallest reading in a declared class: lists whose comparisons have whole coefficients in
/// `-weight..=weight`, searched by size up to `cap`. Returns `(lower, best, exact)`: no list in
/// the class smaller than `lower` agrees; `best` agrees at every point, or is `None`; and
/// `exact` when `best` has size `lower`. The bound holds for the class only.
#[pyfunction]
#[pyo3(signature = (net, domain, weight = Count(1), cap = Count(read::GENERAL_CAP)))]
fn read_smallest(
    net: &PyNetwork,
    domain: Vec<Vec<Exact>>,
    weight: Count<u32>,
    cap: Count<usize>,
) -> PyResult<(usize, Option<PyRuleList>, bool)> {
    read::smallest(&net.0, &self::domain(domain), weight.0, cap.0)
        .map(|s| (s.lower, s.best.map(PyRuleList), s.exact))
        .map_err(refused)
}

/// The position reader, the control: the reading of a network exactly as the compiler lays it
/// out, or `None`.
#[pyfunction]
fn read_by_position(net: &PyNetwork) -> Option<PyRuleList> {
    read::by_position(&net.0).map(PyRuleList)
}

/// A problem posed on a table (NB §5): what it gives the programmer, and how an answer is
/// scored. Built by `write`, `repair`, `grow`, `read`, `healthy` or `choose`.
#[pyclass(frozen, eq, module = "fastwsp.host.task", name = "Task")]
#[derive(PartialEq)]
struct PyTask(task::Task);

#[pymethods]
impl PyTask {
    /// P1: write a network at `arch` (an arch line) for the table's rule, using at most `limit`
    /// weights. `names` is `(input names, output names)`.
    #[staticmethod]
    fn write(
        table: &PyTable,
        names: (Vec<String>, Vec<String>),
        arch: &str,
        limit: Count<u64>,
        budget: Count<u32>,
    ) -> PyResult<Self> {
        task::Task::write(&table.0, (&names.0, &names.1), arch, limit.0, budget.0)
            .map(Self)
            .map_err(refused)
    }

    /// P2: repair `faulty`, scored on the report part of `split`. As NB §5 poses P2, the view
    /// gives the faulty network, that one fault exists and the healthy network's aim score, and
    /// never the rule, the inputs' and outputs' names, or the fault's kind or place: what the
    /// network should do is learned only through the oracle.
    #[staticmethod]
    fn repair(
        table: &PyTable,
        faulty: &PyNetwork,
        budget: Count<u32>,
        split: &PySplit,
    ) -> PyResult<Self> {
        task::Task::repair(&table.0, &faulty.0, budget.0, &split.0)
            .map(Self)
            .map_err(refused)
    }

    /// P3: grow `net` to `arch`, one unit or one layer larger, keeping its outputs.
    #[staticmethod]
    fn grow(table: &PyTable, net: &PyNetwork, arch: &str, budget: Count<u32>) -> PyResult<Self> {
        task::Task::grow(&table.0, &net.0, arch, budget.0)
            .map(Self)
            .map_err(refused)
    }

    /// P4: read `net` as a rule.
    #[staticmethod]
    fn read(table: &PyTable, net: &PyNetwork) -> PyResult<Self> {
        task::Task::read(&table.0, &net.0)
            .map(Self)
            .map_err(refused)
    }

    /// P5: the negative control, a network right on the whole table.
    #[staticmethod]
    fn healthy(table: &PyTable, net: &PyNetwork, budget: Count<u32>) -> PyResult<Self> {
        task::Task::healthy(&table.0, &net.0, budget.0)
            .map(Self)
            .map_err(refused)
    }

    /// P6: keep one of `candidates`, a list of networks. The answer is the kept one's index, an
    /// `int` from 0.
    #[staticmethod]
    fn choose(
        table: &PyTable,
        candidates: Vec<PyRef<'_, PyNetwork>>,
        budget: Count<u32>,
    ) -> PyResult<Self> {
        let nets: Vec<net::Network<num::Rational>> =
            candidates.iter().map(|c| c.0.clone()).collect();
        task::Task::choose(&table.0, &nets, budget.0)
            .map(Self)
            .map_err(refused)
    }

    /// The kind: `write`, `repair`, `grow`, `read`, `healthy` or `choose`.
    #[getter]
    fn kind(&self) -> &'static str {
        self.0.kind().name()
    }

    /// The problem's number in NB §5: `P1` to `P6`.
    #[getter]
    fn problem(&self) -> &'static str {
        self.0.kind().problem()
    }

    /// The view's bytes, each field as the ledger writes one.
    fn bytes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyBytes>> {
        let b = self.0.bytes().map_err(refused)?;
        Ok(PyBytes::new(py, &b))
    }

    /// The SHA-256 of the view's bytes, in hex.
    fn digest(&self) -> PyResult<String> {
        self.0.digest().map_err(refused)
    }

    /// The programmer's whole view: `(name, value)` pairs in the kind's order.
    fn view(&self) -> PyResult<Vec<(String, String)>> {
        self.0.view().map_err(refused)
    }

    /// The score of an answer, exact: a tuple in the kind's order, or `("refused", [reasons])`.
    /// A bad answer is never raised.
    fn score<'py>(&self, py: Python<'py>, answer: Answer) -> PyResult<Bound<'py, PyAny>> {
        verdict(py, &self.0.score(&answer.0).map_err(refused)?)
    }

    fn __repr__(&self) -> String {
        format!("Task.{}({})", self.0.kind().name(), self.0.table().name)
    }
}

/// An answer as a programmer hands it: a `str` is a text, an `int` (not a `bool`) of at least 0
/// is an index, and anything else is nothing, which the score refuses.
struct Answer(task::Reply);

impl<'py> FromPyObject<'_, 'py> for Answer {
    type Error = PyErr;

    fn extract(ob: pyo3::Borrowed<'_, 'py, PyAny>) -> PyResult<Self> {
        if let Ok(t) = ob.extract::<String>() {
            return Ok(Answer(task::Reply::Text(t)));
        }
        if ob.is_instance_of::<PyInt>() && !ob.is_instance_of::<PyBool>() {
            if let Ok(i) = ob.extract::<usize>() {
                return Ok(Answer(task::Reply::Index(i)));
            }
        }
        Ok(Answer(task::Reply::Nothing))
    }
}

/// A verdict as a tuple: its figures in the kind's order, or `("refused", [reasons])`.
fn verdict<'py>(py: Python<'py>, v: &task::Verdict) -> PyResult<Bound<'py, PyAny>> {
    use task::Verdict as V;
    Ok(match v {
        V::Write {
            right,
            used,
            within,
        } => (fraction(py, right)?, *used, *within)
            .into_pyobject(py)?
            .into_any(),
        V::Repair {
            recovery,
            edit,
            full,
        } => {
            let r = recovery.as_ref().map(|r| fraction(py, r)).transpose()?;
            (r, fraction(py, edit)?, *full)
                .into_pyobject(py)?
                .into_any()
        }
        V::Grow { unchanged, right } => (*unchanged, fraction(py, right)?)
            .into_pyobject(py)?
            .into_any(),
        V::Read { agreement, size } => (fraction(py, agreement)?, *size)
            .into_pyobject(py)?
            .into_any(),
        V::Healthy { unchanged, damage } => (*unchanged, fraction(py, damage)?)
            .into_pyobject(py)?
            .into_any(),
        V::Choose {
            any_right,
            kept_right,
            chance,
        } => (*any_right, *kept_right, fraction(py, chance)?)
            .into_pyobject(py)?
            .into_any(),
        V::Refused(reasons) => ("refused", reasons.clone()).into_pyobject(py)?.into_any(),
    })
}

/// A protocol run: its seed, the calls declared before it, the order, every call as
/// `(repeat, slot, position, arm, view digest, answer digest, spent, member)`, and each arm's
/// judgement: `(successes, repeats, first reason)` for P1 and P3, `(successes, repeats, first
/// reason, network right, copy right, twin right)` for P4, and `(tag, unmet, figures)` for P2,
/// P5 and P6. `bytes()` keeps it, and `Record.read` reads it back in any process.
#[pyclass(frozen, eq, module = "fastwsp.host.protocol", name = "Record")]
#[derive(PartialEq)]
struct PyProtocolRecord(protocol::Record);

type CallTuple = (
    usize,
    usize,
    u64,
    String,
    String,
    String,
    u32,
    Option<&'static str>,
);

#[pymethods]
impl PyProtocolRecord {
    /// The run's seed.
    #[getter]
    fn seed(&self) -> u64 {
        self.0.seed.0
    }

    /// The calls the server answered before the run, as declared.
    #[getter]
    fn before(&self) -> u64 {
        self.0.before
    }

    /// The arms' order in each repeat.
    #[getter]
    fn order(&self) -> Vec<Vec<usize>> {
        self.0.order.clone()
    }

    /// Every call, in the order made.
    #[getter]
    fn calls(&self) -> Vec<CallTuple> {
        self.0
            .calls
            .iter()
            .map(|c| {
                (
                    c.repeat,
                    c.slot,
                    c.position,
                    c.arm.clone(),
                    c.view.clone(),
                    c.answer.clone(),
                    c.spent,
                    c.member,
                )
            })
            .collect()
    }

    /// Each arm's name with its judgement.
    #[getter]
    fn judgements<'py>(&self, py: Python<'py>) -> PyResult<Vec<(String, Bound<'py, PyAny>)>> {
        self.0
            .judgements
            .iter()
            .map(|(name, j)| {
                let value = match j {
                    protocol::Judgement::Tally {
                        successes,
                        repeats,
                        first,
                    } => (*successes, *repeats, first.clone())
                        .into_pyobject(py)?
                        .into_any(),
                    protocol::Judgement::Members {
                        successes,
                        repeats,
                        first,
                        network,
                        copy,
                        twin,
                    } => (*successes, *repeats, first.clone(), *network, *copy, *twin)
                        .into_pyobject(py)?
                        .into_any(),
                    protocol::Judgement::Verdict(v) => {
                        judged(py, v.clone())?.into_pyobject(py)?.into_any()
                    }
                    other => {
                        return Err(outside(
                            "a run's record",
                            format!("this release does not know the judgement {other:?}"),
                        ))
                    }
                };
                Ok((name.clone(), value))
            })
            .collect()
    }

    /// The run as ledger fields, each `<name> SP <byte length> LF <value> LF`: everything the
    /// record holds, judgements too. `Record.read` reads the bytes back, in any process.
    fn bytes<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &self.0.bytes())
    }

    /// The SHA-256 of `bytes()`, in hex: the run's name.
    fn digest(&self) -> String {
        self.0.digest()
    }

    /// A record read back from `bytes()`, so `replay(a, Record.read(kept))` checks a kept run.
    /// Refused with `OutsideDomain`, naming the first field that does not read, and for bytes
    /// that do not write back to themselves.
    #[staticmethod]
    fn read(data: &[u8]) -> PyResult<Self> {
        protocol::Record::read(data).map(Self).map_err(refused)
    }

    fn __repr__(&self) -> String {
        format!(
            "Record({} calls, seed {}, before {})",
            self.0.calls.len(),
            self.0.seed.0,
            self.0.before
        )
    }
}

/// The arms' order in each repeat: a cyclic Latin square drawn on the stream `protocol.order`.
#[pyfunction]
fn protocol_order(
    seed: Count<u64>,
    k: Count<usize>,
    repeats: Count<usize>,
) -> PyResult<Vec<Vec<usize>>> {
    protocol::order(seed::Seed(seed.0), k.0, repeats.0).map_err(refused)
}

/// Whether `b` replays `a`: `("yes", equal answers)` or `("no", the first difference)`. It is the
/// same run only with the same seed, `before` and order, then the same calls in the same order; a
/// run on another seed is another run, even where its order coincides.
#[pyfunction]
fn protocol_replay<'py>(
    py: Python<'py>,
    a: &PyProtocolRecord,
    b: &PyProtocolRecord,
) -> PyResult<Bound<'py, PyAny>> {
    Ok(match protocol::replay(&a.0, &b.0) {
        protocol::Replay::Yes(n) => ("yes", n).into_pyobject(py)?.into_any(),
        protocol::Replay::No(why) => ("no", why).into_pyobject(py)?.into_any(),
    })
}

/// A network written by code, as data: one expression of named constructions, read and never
/// run. `str(recipe)` is its canonical text, and `realize` builds it.
#[pyclass(frozen, eq, hash, module = "fastwsp.make.build", name = "Recipe")]
#[derive(PartialEq, Eq, Hash)]
struct PyRecipe(build::Recipe);

#[pymethods]
impl PyRecipe {
    #[new]
    fn new(text: &str) -> PyResult<Self> {
        build::Recipe::parse(text).map(Self).map_err(refused)
    }

    /// The construction's name.
    #[getter]
    fn name(&self) -> &'static str {
        self.0.name()
    }

    /// The length of the canonical text, in characters.
    #[getter]
    fn length(&self) -> usize {
        self.0.length()
    }

    fn __str__(&self) -> String {
        self.0.to_string()
    }

    fn __repr__(&self) -> String {
        format!("Recipe({:?})", self.0.to_string())
    }
}

/// The network a recipe describes, built exactly.
#[pyfunction]
fn build_realize(recipe: &PyRecipe) -> PyResult<PyNetwork> {
    build::realize(&recipe.0).map(PyNetwork).map_err(refused)
}

/// A programmer's answer as Python hands it: a `Recipe`, or a `dict` whose key `"recipe"` holds a
/// `Recipe` or a recipe's text, a recipe, or nothing when it does not read; a `str`, read as the
/// task's kind asks; an `int` (not a `bool`) of at least 0, a choice; anything else, nothing. A
/// recipe is taken in both shapes, as JavaScript takes it.
fn socket_answer(kind: task::Kind, ob: &Bound<'_, PyAny>) -> socket::Answer {
    if let Ok(r) = ob.cast::<PyRecipe>() {
        return socket::Answer::Recipe(r.get().0.clone());
    }
    if let Ok(d) = ob.cast::<PyDict>() {
        let recipe = d
            .get_item("recipe")
            .ok()
            .flatten()
            .and_then(|v| match v.cast::<PyRecipe>() {
                Ok(r) => Some(r.get().0.clone()),
                Err(_) => v
                    .extract::<String>()
                    .ok()
                    .and_then(|t| build::Recipe::parse(&t).ok()),
            });
        return recipe.map_or(socket::Answer::Nothing, socket::Answer::Recipe);
    }
    if let Ok(t) = ob.extract::<String>() {
        return socket::Answer::text(kind, &t);
    }
    if ob.is_instance_of::<PyInt>() && !ob.is_instance_of::<PyBool>() {
        if let Ok(i) = ob.extract::<usize>() {
            return socket::Answer::Choice(i);
        }
    }
    socket::Answer::Nothing
}

/// What a session gives back: the answer as given, its verdict (a tuple in the kind's order, or
/// `("refused", [reasons])`), the scored calls the programmer spent, and the view's digest.
#[pyclass(frozen, eq, module = "fastwsp.host.socket", name = "Outcome")]
#[derive(PartialEq)]
struct PySocketOutcome(socket::Outcome);

#[pymethods]
impl PySocketOutcome {
    /// The answer: a `str` for a network, an edit or a reading, a `Recipe`, an `int` for a
    /// choice, or `None`.
    #[getter]
    fn answer<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        use socket::Answer as A;
        Ok(match &self.0.answer {
            A::Network(t) | A::Edit(t) | A::Reading(t) => t.clone().into_pyobject(py)?.into_any(),
            A::Recipe(r) => Bound::new(py, PyRecipe(r.clone()))?.into_any(),
            A::Choice(i) => (*i).into_pyobject(py)?.into_any(),
            A::Nothing => py.None().into_bound(py),
        })
    }

    /// The answer's form: `network`, `edit`, `recipe`, `reading`, `choice` or `nothing`.
    #[getter]
    fn form(&self) -> &'static str {
        self.0.answer.form()
    }

    /// The verdict, exact: a tuple in the kind's order, or `("refused", [reasons])`.
    #[getter]
    fn verdict<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        verdict(py, &self.0.verdict)
    }

    /// The scored calls the programmer spent.
    #[getter]
    fn calls(&self) -> u32 {
        self.0.calls
    }

    /// The digest of the view shown.
    #[getter]
    fn view(&self) -> &str {
        &self.0.view
    }

    fn __repr__(&self) -> String {
        format!(
            "Outcome({}, {} calls, view {})",
            self.0.answer.form(),
            self.0.calls,
            &self.0.view[..12]
        )
    }
}

/// What a `Reader` gives back: the four outcomes (`network`, `twin`, `copy`, `random`),
/// whether the copy reads the same, whether the random network has a reading within the cap,
/// whether the answer on it is right, and the order they were posed in.
#[pyclass(frozen, eq, module = "fastwsp.host.socket", name = "Readings")]
#[derive(PartialEq)]
struct PyReadings(socket::Readings);

#[pymethods]
impl PyReadings {
    /// The network's outcome.
    #[getter]
    fn network(&self) -> PySocketOutcome {
        PySocketOutcome(self.0.network.clone())
    }

    /// The relabelled twin's outcome.
    #[getter]
    fn twin(&self) -> PySocketOutcome {
        PySocketOutcome(self.0.twin.clone())
    }

    /// The symmetric copy's outcome.
    #[getter]
    fn copy(&self) -> PySocketOutcome {
        PySocketOutcome(self.0.copy.clone())
    }

    /// The random network's outcome.
    #[getter]
    fn random(&self) -> PySocketOutcome {
        PySocketOutcome(self.0.random.clone())
    }

    /// Whether the copy's reading is the network's.
    #[getter]
    fn same(&self) -> bool {
        self.0.same
    }

    /// Whether the exact reader finds a reading of the random network within the cap.
    #[getter]
    fn exists(&self) -> bool {
        self.0.exists
    }

    /// Whether the answer on the random network is right.
    #[getter]
    fn random_right(&self) -> bool {
        self.0.random_right
    }

    /// The names of the four, in the order they were posed.
    #[getter]
    fn order(&self) -> Vec<&'static str> {
        self.0
            .order
            .iter()
            .map(|&i| socket::READER_NETWORKS[i])
            .collect()
    }

    fn __repr__(&self) -> String {
        format!(
            "Readings(same={}, exists={}, random_right={})",
            self.0.same, self.0.exists, self.0.random_right
        )
    }
}

fn session_over() -> PyErr {
    refused(fastwsp::Error::OutsideDomain {
        operation: "a session",
        reason: "the answer has been submitted".into(),
    })
}

/// A task posed in a setting (`"once"`, `"budgeted"`, `"recipe"` or `"healthy"`) on a host of its
/// own, made from the host's arguments, and driven by the caller with no call outward: show
/// `view` to the programmer, `offer` the candidates it sends and `score` them in any order or at
/// once, then `submit` its answer for its `Outcome`. The session holds
/// the host, with the select and the report part, and nothing else reaches it.
/// `mode` is `"exact"` when none is given.
#[pyclass(frozen, module = "fastwsp.host.socket", name = "Session")]
struct PySocketSession(std::sync::Mutex<Option<socket::Session>>);

impl PySocketSession {
    fn of(s: socket::Session) -> Self {
        Self(std::sync::Mutex::new(Some(s)))
    }

    fn with<T>(&self, f: impl FnOnce(&mut socket::Session) -> T) -> PyResult<T> {
        let mut guard = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.as_mut().map(f).ok_or_else(session_over)
    }
}

#[pymethods]
impl PySocketSession {
    #[new]
    #[pyo3(signature = (setting, task, table, parts, budget, batch = None, mode = None, seed = None, max_params = None))]
    #[allow(clippy::too_many_arguments)]
    fn new(
        setting: &str,
        task: &PyTask,
        table: &PyTable,
        parts: &PySplit,
        budget: &PyBudget,
        batch: Option<&PyBatch>,
        mode: Option<&str>,
        seed: Option<Count<u64>>,
        max_params: Option<Count<u128>>,
    ) -> PyResult<Self> {
        let setting: socket::Setting = setting.parse().map_err(refused)?;
        let mode: net::Mode = mode.unwrap_or("exact").parse().map_err(refused)?;
        let host = oracle::Host::new(
            &table.0,
            parts.0.clone(),
            budget.0,
            batch.map(|b| b.0),
            mode,
            seed.map(|s| seed::Seed(s.0)),
            max_params.map(|m| m.0),
        )
        .map_err(refused)?;
        socket::Session::start(setting, &task.0, host)
            .map(Self::of)
            .map_err(refused)
    }

    /// The setting's name.
    #[getter]
    fn setting(&self) -> PyResult<&'static str> {
        self.with(|s| s.setting().name())
    }

    /// The view's bytes, for the programmer.
    #[getter]
    fn view<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyBytes>> {
        self.with(|s| PyBytes::new(py, s.view()))
    }

    /// The view's digest.
    #[getter]
    fn digest(&self) -> PyResult<String> {
        self.with(|s| s.digest().to_string())
    }

    /// Offers a candidate (a `Network`, a text, or plain layers) for a call: its gates, its place
    /// in the budget and its batch are fixed now.
    fn offer(&self, candidate: Candidate) -> PyResult<PyTicket> {
        self.with(|s| PyTicket::of(s.offer(&candidate.0)))
    }

    /// The answer to an offered call: `(score, failed)`, or its refusal raised. It changes
    /// nothing, so tickets may be scored in any order or at once.
    fn score<'py>(
        &self,
        py: Python<'py>,
        ticket: &PyTicket,
    ) -> PyResult<(Option<Bound<'py, PyAny>>, Vec<&'static str>)> {
        let result = self.with(|s| ticket.answer(|t| s.score(t)))?;
        evaluated(py, &result)
    }

    /// The scored calls spent since the start.
    #[getter]
    fn calls(&self) -> PyResult<u32> {
        self.with(|s| s.calls())
    }

    /// The scored calls left.
    #[getter]
    fn remaining(&self) -> PyResult<u32> {
        self.with(|s| s.remaining())
    }

    /// Submits the one answer, read as a socket reads a programmer's (a `Recipe` or
    /// `{"recipe": ...}`, a `str` for the task's kind, an `int` choice, anything else nothing), and
    /// ends the session.
    fn submit(&self, answer: &Bound<'_, PyAny>) -> PyResult<PySocketOutcome> {
        let session = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take()
            .ok_or_else(session_over)?;
        let answer = socket_answer(session.kind(), answer);
        session.submit(answer).map(PySocketOutcome).map_err(refused)
    }

    fn __repr__(&self) -> String {
        self.with(|s| {
            format!(
                "Session({}, calls={}, remaining={})",
                s.setting().name(),
                s.calls(),
                s.remaining()
            )
        })
        .unwrap_or_else(|_| "Session(submitted)".into())
    }
}

/// The reader setting driven by the caller: the four networks (`network`, `twin`, `copy`,
/// `random`), the `order` to pose them in, drawn from `seed`, and whether the random one has a
/// reading within `cap`, all fixed at the start. `view(name)` gives a network's view, and
/// `submit({name: answer})` gives their `Readings`; a name not given is answered with nothing.
#[pyclass(frozen, module = "fastwsp.host.socket", name = "Reader")]
struct PyReader(socket::Reader);

fn reader_index(name: &str) -> PyResult<usize> {
    socket::READER_NETWORKS
        .iter()
        .position(|n| *n == name)
        .ok_or_else(|| {
            refused(fastwsp::Error::OutsideDomain {
                operation: "a socket",
                reason: format!("{name:?} is not one of network, twin, copy and random"),
            })
        })
}

#[pymethods]
impl PyReader {
    #[new]
    #[pyo3(signature = (task, seed, cap = Count(read::GENERAL_CAP)))]
    fn new(task: &PyTask, seed: Count<u64>, cap: Count<usize>) -> PyResult<Self> {
        socket::Reader::start(&task.0, seed::Seed(seed.0), cap.0)
            .map(Self)
            .map_err(refused)
    }

    /// The names of the four, in the order to pose them.
    #[getter]
    fn order(&self) -> Vec<&'static str> {
        self.0
            .order()
            .iter()
            .map(|&i| socket::READER_NETWORKS[i])
            .collect()
    }

    /// The view of the network named `name`.
    fn view<'py>(&self, py: Python<'py>, name: &str) -> PyResult<Bound<'py, PyBytes>> {
        let bytes = self.0.view(reader_index(name)?).map_err(refused)?;
        Ok(PyBytes::new(py, &bytes))
    }

    /// The readings for the answers, a mapping from each network's name to its answer.
    fn submit(&self, answers: &Bound<'_, PyDict>) -> PyResult<PyReadings> {
        let mut given = [
            socket::Answer::Nothing,
            socket::Answer::Nothing,
            socket::Answer::Nothing,
            socket::Answer::Nothing,
        ];
        for (name, answer) in answers.iter() {
            given[reader_index(&name.extract::<String>()?)?] =
                socket_answer(task::Kind::Read, &answer);
        }
        self.0
            .clone()
            .submit(given)
            .map(PyReadings)
            .map_err(refused)
    }

    fn __repr__(&self) -> String {
        format!("Reader(order={:?})", self.order())
    }
}

/// A protocol run settled before its first call: every refusal of `run`, the order, and each
/// call's place, arm, member and view. `calls` lists them as `(repeat, slot, position, arm,
/// view, member)`; `start(i)` is call i's `Session`, on a fresh host of its own; `judge(plan,
/// outcomes)` makes the run's `Record` from one outcome for each call, however they were made.
#[pyclass(frozen, module = "fastwsp.host.protocol", name = "Plan")]
struct PyPlan(protocol::Plan);

type PlannedTuple = (usize, usize, u64, String, String, Option<&'static str>);

#[pymethods]
impl PyPlan {
    /// Every call, in the order a run makes them.
    #[getter]
    fn calls(&self) -> Vec<PlannedTuple> {
        self.0
            .calls()
            .iter()
            .map(|c| {
                (
                    c.repeat,
                    c.slot,
                    c.position,
                    c.arm.clone(),
                    c.view.clone(),
                    c.member,
                )
            })
            .collect()
    }

    /// The arms' order in each repeat.
    #[getter]
    fn order(&self) -> Vec<Vec<usize>> {
        self.0.order().to_vec()
    }

    /// Call `call`'s session: its task on a fresh host, in the zero-feedback setting at budget 0
    /// and the budgeted one otherwise.
    fn start(&self, call: Count<usize>) -> PyResult<PySocketSession> {
        self.0
            .start(call.0)
            .map(PySocketSession::of)
            .map_err(refused)
    }

    fn __repr__(&self) -> String {
        format!("Plan({} calls)", self.0.calls().len())
    }
}

/// The plan of a protocol run: `run`'s refusals, before any call. `arms` are the arms' names.
#[pyfunction]
#[pyo3(signature = (task, rule, recorded, arms, repeats, seed, before = Count(0)))]
#[allow(clippy::too_many_arguments)]
fn protocol_plan(
    task: &PyTask,
    rule: &PySuccessRule,
    recorded: &str,
    arms: Vec<String>,
    repeats: Count<usize>,
    seed: Count<u64>,
    before: Count<u64>,
) -> PyResult<PyPlan> {
    let names: Vec<&str> = arms.iter().map(String::as_str).collect();
    protocol::plan(
        &task.0,
        &rule.0,
        recorded,
        &names,
        repeats.0,
        seed::Seed(seed.0),
        before.0,
    )
    .map(PyPlan)
    .map_err(refused)
}

/// The record of a planned run from its calls' outcomes, one for each call in `plan.calls`'s
/// order: the report pass, the controls and the judgements, as `run` gives them.
#[pyfunction]
fn protocol_judge(
    plan: &PyPlan,
    outcomes: Vec<PyRef<'_, PySocketOutcome>>,
) -> PyResult<PyProtocolRecord> {
    let outcomes: Vec<socket::Outcome> = outcomes.iter().map(|o| o.0.clone()).collect();
    protocol::judge(&plan.0, &outcomes)
        .map(PyProtocolRecord)
        .map_err(refused)
}

/// The budget: at most `calls` scored calls. `Budget(0)` is the zero-feedback setting.
#[pyclass(frozen, eq, hash, module = "fastwsp.measure.oracle", name = "Budget")]
#[derive(PartialEq, Eq, Hash)]
struct PyBudget(oracle::Budget);

#[pymethods]
impl PyBudget {
    #[new]
    fn new(calls: Count<u32>) -> Self {
        Self(oracle::Budget(calls.0))
    }

    #[getter]
    fn calls(&self) -> u32 {
        self.0 .0
    }

    fn __repr__(&self) -> String {
        format!("Budget({})", self.0 .0)
    }
}

/// Fresh batches of `size ≥ 1` points, drawn with replacement from the aim part.
#[pyclass(frozen, eq, hash, module = "fastwsp.measure.oracle", name = "Batch")]
#[derive(PartialEq, Eq, Hash)]
struct PyBatch(oracle::Batch);

#[pymethods]
impl PyBatch {
    #[new]
    fn new(size: Count<usize>) -> PyResult<Self> {
        oracle::Batch::new(size.0).map(Self).map_err(refused)
    }

    #[getter]
    fn size(&self) -> usize {
        self.0.size()
    }

    fn __repr__(&self) -> String {
        format!("Batch({})", self.0.size())
    }
}

/// The host of one table and its parts. The programmer is handed only `aim`; the host alone
/// `keeps` on the select part, and the report part is read once.
///
/// `mode` is `"exact"` or `"float"`; with a `batch`, a `seed` is required, and every call scores
/// on a fresh batch drawn from its stream `oracle.batch`. `max_params` is the size gate's limit,
/// by default the reference's parameter count.
#[pyclass(frozen, module = "fastwsp.measure.oracle", name = "Host")]
struct PyHost(std::sync::Mutex<oracle::Host>);

impl PyHost {
    fn host(&self) -> std::sync::MutexGuard<'_, oracle::Host> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

#[pymethods]
impl PyHost {
    #[new]
    #[pyo3(signature = (table, parts, budget, batch = None, mode = None, seed = None, max_params = None))]
    fn new(
        table: &PyTable,
        parts: &PySplit,
        budget: &PyBudget,
        batch: Option<&PyBatch>,
        mode: Option<&str>,
        seed: Option<Count<u64>>,
        max_params: Option<Count<u128>>,
    ) -> PyResult<Self> {
        let mode: net::Mode = mode.unwrap_or("exact").parse().map_err(refused)?;
        oracle::Host::new(
            &table.0,
            parts.0.clone(),
            budget.0,
            batch.map(|b| b.0),
            mode,
            seed.map(|s| seed::Seed(s.0)),
            max_params.map(|m| m.0),
        )
        .map(|h| Self(std::sync::Mutex::new(h)))
        .map_err(refused)
    }

    /// The programmer's only handle: it scores on the aim part and reaches nothing else.
    #[getter]
    fn aim(slf: &Bound<'_, Self>) -> PyAim {
        PyAim::of(slf)
    }

    /// The scored calls made so far.
    #[getter]
    fn calls(&self) -> u32 {
        self.host().calls()
    }

    /// The scored calls left.
    #[getter]
    fn remaining(&self) -> u32 {
        self.host().remaining()
    }

    /// The size gate's limit: the `max_params` given, and the reference's parameter count
    /// otherwise. For an observed table that is its majority lookup's size, which grows with the
    /// inputs seen.
    #[getter]
    fn max_params(&self) -> u128 {
        self.host().max_params()
    }

    /// True when `candidate` scores at least as well as `incumbent` on the select part. It costs
    /// nothing.
    fn keeps(&self, candidate: &PyNetwork, incumbent: &PyNetwork) -> PyResult<bool> {
        let kept = self.host().keeps(&candidate.0, &incumbent.0);
        kept.map_err(refused)
    }

    /// The score on the report part, as a `Fraction`. It costs no call, and can be read once:
    /// the second reading raises `ReportRead`.
    fn report<'py>(&self, py: Python<'py>, net: &PyNetwork) -> PyResult<Bound<'py, PyAny>> {
        let read = self.host().report(&net.0);
        fraction(py, &read.map_err(refused)?)
    }

    fn __repr__(&self) -> String {
        let h = self.host();
        format!("Host(calls={}, remaining={})", h.calls(), h.remaining())
    }
}

/// The programmer's view of a host: `evaluate`, `calls` and `remaining`, and nothing else.
#[pyclass(frozen, module = "fastwsp.measure.oracle", name = "Aim")]
struct PyAim(Py<PyHost>);

impl PyAim {
    fn of(host: &Bound<'_, PyHost>) -> Self {
        Self(host.clone().unbind())
    }
}

#[pymethods]
impl PyAim {
    /// Scores a candidate (a `Network`, a text, or plain layers) on the aim part: `(score, [])`
    /// with `score` a `Fraction`, or `(None, failed)` naming the gates it fails, which costs no
    /// call. The call after the last raises `BudgetSpent`.
    fn evaluate<'py>(
        &self,
        py: Python<'py>,
        candidate: Candidate,
    ) -> PyResult<(Option<Bound<'py, PyAny>>, Vec<&'static str>)> {
        let answer = self.0.get().host().aim().evaluate(&candidate.0);
        let (score, failed) = answer.map_err(refused)?;
        let score = score.map(|s| fraction(py, &s)).transpose()?;
        Ok((score, failed.into_iter().map(gate::Gate::name).collect()))
    }

    /// The scored calls made so far.
    #[getter]
    fn calls(&self) -> u32 {
        self.0.get().host().calls()
    }

    /// The scored calls left.
    #[getter]
    fn remaining(&self) -> u32 {
        self.0.get().host().remaining()
    }

    fn __repr__(&self) -> String {
        let h = self.0.get().host();
        format!("Aim(calls={}, remaining={})", h.calls(), h.remaining())
    }
}

/// The exact share of the points `(x, class)` the network decides right: the re-score that checks
/// a float-mode result, as a `Fraction`.
#[pyfunction]
fn oracle_rescore_exact<'py>(
    py: Python<'py>,
    net: &PyNetwork,
    points: Vec<(Vec<Exact>, Count<usize>)>,
) -> PyResult<Bound<'py, PyAny>> {
    let points: Vec<table::Point> = points
        .into_iter()
        .map(|(x, c)| (x.into_iter().map(|v| v.0).collect(), c.0))
        .collect();
    fraction(
        py,
        &oracle::rescore_exact(&net.0, &points).map_err(refused)?,
    )
}

/// The standard error of an accuracy `p` on `m` items, `√(p(1 − p)/m)`, as a `float`.
#[pyfunction]
fn stat_se(p: Exact, m: Count<u64>) -> PyResult<f64> {
    stat::se(&p.0, m.0).map_err(refused)
}

/// The square of the standard error, `p(1 − p)/m`, as an exact `Fraction`.
#[pyfunction]
fn stat_se_variance<'py>(py: Python<'py>, p: Exact, m: Count<u64>) -> PyResult<Bound<'py, PyAny>> {
    fraction(py, &stat::se_variance(&p.0, m.0).map_err(refused)?)
}

/// The standard error of a difference on one shared batch of `m` items, `w` won and `l` lost,
/// `(1/m)·√(w + l − (w − l)²/m)`, as a `float`.
#[pyfunction]
fn stat_se_paired(w: Count<u64>, l: Count<u64>, m: Count<u64>) -> PyResult<f64> {
    stat::se_paired(w.0, l.0, m.0).map_err(refused)
}

/// The square of the paired standard error, `(w + l − (w − l)²/m)/m²`, as an exact `Fraction`.
#[pyfunction]
fn stat_se_paired_variance<'py>(
    py: Python<'py>,
    w: Count<u64>,
    l: Count<u64>,
    m: Count<u64>,
) -> PyResult<Bound<'py, PyAny>> {
    fraction(
        py,
        &stat::se_paired_variance(w.0, l.0, m.0).map_err(refused)?,
    )
}

/// The false gain from choosing the best of `k` candidates of true accuracy `p`, scored on `m`
/// items, over `trials` trials drawn from the stream `stat.selection` of `seed`: `(gain, bound)`,
/// the gain an exact `Fraction`, the bound `√(2 ln k)·SE(p, m)` a `float`.
#[pyfunction]
#[pyo3(signature = (k, p, m, trials, seed))]
fn stat_selection_gain<'py>(
    py: Python<'py>,
    k: Count<u64>,
    p: Exact,
    m: Count<u64>,
    trials: Count<u64>,
    seed: Count<u64>,
) -> PyResult<(Bound<'py, PyAny>, f64)> {
    let (gain, bound) =
        stat::selection_gain(k.0, &p.0, m.0, trials.0, seed::Seed(seed.0)).map_err(refused)?;
    Ok((fraction(py, &gain)?, bound))
}

/// The offer: the chance a right one is among `k` candidates, each right with chance `q`,
/// `1 − (1 − q)^k`, as an exact `Fraction`.
#[pyfunction]
fn stat_offer<'py>(py: Python<'py>, q: Exact, k: Count<u64>) -> PyResult<Bound<'py, PyAny>> {
    fraction(py, &stat::offer(&q.0, k.0).map_err(refused)?)
}

/// The chance a pick at random among `k` candidates is right: `q`, whatever `k` is.
#[pyfunction]
fn stat_random_pick<'py>(py: Python<'py>, q: Exact, k: Count<u64>) -> PyResult<Bound<'py, PyAny>> {
    fraction(py, &stat::random_pick(&q.0, k.0).map_err(refused)?)
}

/// The expected score of a pick at random over cases `[(right, offered), ...]`: the mean of
/// `right/offered`, as an exact `Fraction`.
#[pyfunction]
fn stat_random_pick_cases<'py>(
    py: Python<'py>,
    cases: Vec<(Count<u64>, Count<u64>)>,
) -> PyResult<Bound<'py, PyAny>> {
    let cases: Vec<(u64, u64)> = cases.into_iter().map(|(r, k)| (r.0, k.0)).collect();
    fraction(py, &stat::random_pick_cases(&cases).map_err(refused)?)
}

/// Width: `k` fresh candidates under a perfect chooser, `1 − (1 − q)^k`, as a `Fraction`.
#[pyfunction]
fn stat_width<'py>(py: Python<'py>, q: Exact, k: Count<u64>) -> PyResult<Bound<'py, PyAny>> {
    fraction(py, &stat::width(&q.0, k.0).map_err(refused)?)
}

/// Depth: one candidate revised `k − 1` times, `1 − (1 − q)(1 − rho)^(k−1)`, as a `Fraction`.
#[pyfunction]
fn stat_depth<'py>(
    py: Python<'py>,
    q: Exact,
    rho: Exact,
    k: Count<u64>,
) -> PyResult<Bound<'py, PyAny>> {
    fraction(py, &stat::depth(&q.0, &rho.0, k.0).map_err(refused)?)
}

/// What a call answers: `(score, gates failed)`, or its refusal.
type Evaluated = Result<(Option<num::Rational>, Vec<gate::Gate>), fastwsp::Error>;

/// A call's answer as Python takes it: `(score, failed)` with `score` a `Fraction`, or the
/// refusal raised.
fn evaluated<'py>(
    py: Python<'py>,
    result: &Evaluated,
) -> PyResult<(Option<Bound<'py, PyAny>>, Vec<&'static str>)> {
    let (score, failed) = result.clone().map_err(refused)?;
    let score = score.map(|s| fraction(py, &s)).transpose()?;
    Ok((score, failed.into_iter().map(gate::Gate::name).collect()))
}

/// An offered call, as the host fixed it at the offer: `offer`, its place among the host's
/// offers, and `call`, its place among the scored calls, or `None` for an offer answered at once.
/// Scoring it keeps the answer with it, for its commit.
#[pyclass(frozen, module = "fastwsp.measure.oracle", name = "Ticket")]
struct PyTicket {
    ticket: oracle::Ticket,
    result: std::sync::OnceLock<Evaluated>,
}

impl PyTicket {
    fn of(ticket: oracle::Ticket) -> Self {
        Self {
            ticket,
            result: std::sync::OnceLock::new(),
        }
    }

    /// Its answer, scored by `score` the first time and kept.
    fn answer(&self, score: impl FnOnce(&oracle::Ticket) -> Evaluated) -> Evaluated {
        self.result.get_or_init(|| score(&self.ticket)).clone()
    }
}

#[pymethods]
impl PyTicket {
    /// Its place among the host's offers, from 0.
    #[getter]
    fn offer(&self) -> u64 {
        self.ticket.offer()
    }

    /// The scored calls when it was offered, itself included, or `None` when it costs nothing.
    #[getter]
    fn call(&self) -> Option<u32> {
        self.ticket.call()
    }

    fn __repr__(&self) -> String {
        match self.ticket.call() {
            Some(c) => format!("Ticket(offer {}, call {c})", self.ticket.offer()),
            None => format!("Ticket(offer {}, answered at once)", self.ticket.offer()),
        }
    }
}

/// The host's record of a run: `start`, `best` and `final`, the `calls` spent, `seen` (the first
/// and the best score seen, or `None`), `aim` and `held_out` (the scores of `start` and `best` on
/// the aim and the report part), `reported` (the final network on the report part) and `ceiling`
/// (the reference on the report part). Scores are `Fraction`s.
#[pyclass(frozen, module = "fastwsp.measure.oracle", name = "Run")]
struct PyRun(oracle::Run);

type Scores<'py> = (Bound<'py, PyAny>, Bound<'py, PyAny>);

fn pair<'py>(py: Python<'py>, p: &(num::Rational, num::Rational)) -> PyResult<Scores<'py>> {
    Ok((fraction(py, &p.0)?, fraction(py, &p.1)?))
}

#[pymethods]
impl PyRun {
    #[getter]
    fn start(&self) -> PyNetwork {
        PyNetwork(self.0.start.clone())
    }

    #[getter]
    fn best(&self) -> PyNetwork {
        PyNetwork(self.0.best.clone())
    }

    #[getter]
    fn r#final(&self) -> PyNetwork {
        PyNetwork(self.0.r#final.clone())
    }

    #[getter]
    fn calls(&self) -> u32 {
        self.0.calls
    }

    #[getter]
    fn seen<'py>(&self, py: Python<'py>) -> PyResult<Option<Scores<'py>>> {
        self.0.seen.as_ref().map(|p| pair(py, p)).transpose()
    }

    #[getter]
    fn aim<'py>(&self, py: Python<'py>) -> PyResult<Scores<'py>> {
        pair(py, &self.0.aim)
    }

    #[getter]
    fn held_out<'py>(&self, py: Python<'py>) -> PyResult<Scores<'py>> {
        pair(py, &self.0.held_out)
    }

    #[getter]
    fn reported<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        fraction(py, &self.0.reported)
    }

    #[getter]
    fn ceiling<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        fraction(py, &self.0.ceiling)
    }

    /// The run as ledger fields: `record arm-run`, `calls`, `seen`, `aim`, `held-out`,
    /// `reported`, `ceiling`, then `start`, `best` and `final` in the network grammar. A score is
    /// exact in either mode, a count of points over their number. `Run.read` reads them back.
    fn bytes<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &self.0.bytes())
    }

    /// The SHA-256 of `bytes()`, in hex.
    fn digest(&self) -> String {
        self.0.digest()
    }

    /// A run read back from `bytes()`. Refused with `OutsideDomain`, naming the first field that
    /// does not read.
    #[staticmethod]
    fn read(data: &[u8]) -> PyResult<Self> {
        oracle::Run::read(data).map(Self).map_err(refused)
    }

    fn __repr__(&self) -> String {
        format!(
            "Run(calls={}, reported={}, ceiling={})",
            self.0.calls, self.0.reported, self.0.ceiling
        )
    }
}

/// The four gains and the recovery of a run, or their means over runs, as `Fraction`s: `seen`,
/// `true`, `held_out`, `in_place` and `recovery` (`seen` and `recovery` may be `None`), with
/// `full`, the number of full repairs, and `runs`.
#[pyclass(frozen, module = "fastwsp.measure.stat", name = "Gains")]
struct PyGains(stat::Gains);

#[pymethods]
impl PyGains {
    #[getter]
    fn seen<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        self.0.seen.as_ref().map(|r| fraction(py, r)).transpose()
    }

    #[getter]
    fn r#true<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        fraction(py, &self.0.r#true)
    }

    #[getter]
    fn held_out<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        fraction(py, &self.0.held_out)
    }

    #[getter]
    fn in_place<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        fraction(py, &self.0.in_place)
    }

    #[getter]
    fn recovery<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        self.0
            .recovery
            .as_ref()
            .map(|r| fraction(py, r))
            .transpose()
    }

    #[getter]
    fn full(&self) -> usize {
        self.0.full
    }

    #[getter]
    fn runs(&self) -> usize {
        self.0.runs
    }

    fn __repr__(&self) -> String {
        let opt = |r: &Option<num::Rational>| r.map_or("None".to_string(), |r| r.to_string());
        format!(
            "Gains(seen={}, true={}, held_out={}, in_place={}, recovery={}, full={}, runs={})",
            opt(&self.0.seen),
            self.0.r#true,
            self.0.held_out,
            self.0.in_place,
            opt(&self.0.recovery),
            self.0.full,
            self.0.runs
        )
    }
}

/// What a classifier that may abstain did: the counts `right`, `wrong` and `asked`, with
/// `coverage`, the share answered, and `risk`, the share of the answers that are wrong (`None`
/// when nothing was answered), as `Fraction`s.
#[pyclass(frozen, module = "fastwsp.measure.stat", name = "Selective")]
struct PySelective(stat::Selective);

#[pymethods]
impl PySelective {
    #[getter]
    fn right(&self) -> u64 {
        self.0.right
    }

    #[getter]
    fn wrong(&self) -> u64 {
        self.0.wrong
    }

    #[getter]
    fn asked(&self) -> u64 {
        self.0.asked
    }

    #[getter]
    fn coverage<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        fraction(py, &self.0.coverage)
    }

    #[getter]
    fn risk<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        self.0.risk.as_ref().map(|r| fraction(py, r)).transpose()
    }

    fn __repr__(&self) -> String {
        format!(
            "Selective(right={}, wrong={}, asked={}, coverage={}, risk={})",
            self.0.right,
            self.0.wrong,
            self.0.asked,
            self.0.coverage,
            self.0.risk.map_or("None".to_string(), |r| r.to_string())
        )
    }
}

/// Fisher's two-way analysis of variance of a table with one value a cell (STAT-TWO-WAY-ANOVA):
/// the sums of squares between the rows, between the columns, the remainder and the total, with
/// their degrees of freedom and mean squares, as `Fraction`s and ints, and the ratio of each mean
/// square to the remainder's (`None` where the remainder is 0).
#[pyclass(frozen, module = "fastwsp.measure.stat", name = "TwoWay")]
struct PyTwoWay(stat::TwoWay);

#[pymethods]
impl PyTwoWay {
    #[getter]
    fn rows(&self) -> u64 {
        self.0.rows
    }

    #[getter]
    fn columns(&self) -> u64 {
        self.0.columns
    }

    #[getter]
    fn ss_rows<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        fraction(py, &self.0.ss_rows)
    }

    #[getter]
    fn ss_columns<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        fraction(py, &self.0.ss_columns)
    }

    #[getter]
    fn ss_remainder<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        fraction(py, &self.0.ss_remainder)
    }

    #[getter]
    fn ss_total<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        fraction(py, &self.0.ss_total)
    }

    #[getter]
    fn df_rows(&self) -> u64 {
        self.0.df_rows
    }

    #[getter]
    fn df_columns(&self) -> u64 {
        self.0.df_columns
    }

    #[getter]
    fn df_remainder(&self) -> u64 {
        self.0.df_remainder
    }

    #[getter]
    fn df_total(&self) -> u64 {
        self.0.df_total
    }

    #[getter]
    fn ms_rows<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        fraction(py, &self.0.ms_rows)
    }

    #[getter]
    fn ms_columns<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        fraction(py, &self.0.ms_columns)
    }

    #[getter]
    fn ms_remainder<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        fraction(py, &self.0.ms_remainder)
    }

    #[getter]
    fn f_rows<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        self.0.f_rows.as_ref().map(|r| fraction(py, r)).transpose()
    }

    #[getter]
    fn f_columns<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        self.0
            .f_columns
            .as_ref()
            .map(|r| fraction(py, r))
            .transpose()
    }

    fn __eq__(&self, other: &PyTwoWay) -> bool {
        self.0 == other.0
    }

    fn __repr__(&self) -> String {
        format!(
            "TwoWay(rows={}, columns={}, ss_rows={}, ss_columns={}, ss_remainder={}, ss_total={})",
            self.0.rows,
            self.0.columns,
            self.0.ss_rows,
            self.0.ss_columns,
            self.0.ss_remainder,
            self.0.ss_total
        )
    }
}

/// The table of a two-way analysis, folded a row at a time (STAT-TWO-WAY-ANOVA): `add_row` takes
/// one value a column, `merge` another fold of the same columns, and `result()` the analysis.
/// Its memory is in its columns, never in its rows.
#[pyclass(frozen, module = "fastwsp.measure.stat", name = "TwoWayFold")]
struct PyTwoWayFold(std::sync::Mutex<stat::TwoWayFold>);

#[pymethods]
impl PyTwoWayFold {
    #[new]
    fn new(columns: Count<usize>) -> PyResult<Self> {
        stat::TwoWayFold::new(columns.0)
            .map(|f| Self(std::sync::Mutex::new(f)))
            .map_err(refused)
    }

    /// Adds one row, a value for each column; a refused row adds nothing.
    fn add_row(&self, row: Vec<Exact>) -> PyResult<()> {
        let row: Vec<num::Rational> = row.into_iter().map(|v| v.0).collect();
        let added = locked(&self.0).add_row(&row);
        added.map_err(refused)
    }

    /// Adds every row of `other`, a fold of the same columns.
    fn merge(&self, other: &PyTwoWayFold) -> PyResult<()> {
        let theirs = locked(&other.0).clone();
        let merged = locked(&self.0).merge(&theirs);
        merged.map_err(refused)
    }

    /// The analysis: refused for fewer than two rows or two columns.
    fn result(&self) -> PyResult<PyTwoWay> {
        let got = locked(&self.0).result();
        got.map(PyTwoWay).map_err(refused)
    }

    #[getter]
    fn rows(&self) -> u64 {
        locked(&self.0).rows()
    }

    #[getter]
    fn columns(&self) -> usize {
        locked(&self.0).columns()
    }

    #[getter]
    fn column_sums<'py>(&self, py: Python<'py>) -> PyResult<Vec<Bound<'py, PyAny>>> {
        let sums = locked(&self.0).column_sums().to_vec();
        fractions(py, &sums)
    }

    fn __eq__(&self, other: &PyTwoWayFold) -> bool {
        let theirs = locked(&other.0).clone();
        *locked(&self.0) == theirs
    }

    fn __repr__(&self) -> String {
        let f = locked(&self.0);
        format!("TwoWayFold(rows={}, columns={})", f.rows(), f.columns())
    }
}

/// The two-way analysis of a whole table, a list of rows of exact numbers.
#[pyfunction]
fn stat_two_way(table: Vec<Vec<Exact>>) -> PyResult<PyTwoWay> {
    let table: Vec<Vec<num::Rational>> = table
        .into_iter()
        .map(|r| r.into_iter().map(|v| v.0).collect())
        .collect();
    stat::two_way(&table).map(PyTwoWay).map_err(refused)
}

/// Two coders' agreement beyond chance (STAT-COHEN-KAPPA, STAT-SCOTT-PI): the items, the items
/// agreed on, and as `Fraction`s the agreement observed, the agreement expected by chance under
/// each coder's own distribution (Cohen's) and under one distribution for both (Scott's), and
/// Cohen's kappa and Scott's pi.
#[pyclass(frozen, module = "fastwsp.measure.stat", name = "InterCoder")]
struct PyInterCoder(stat::InterCoder);

#[pymethods]
impl PyInterCoder {
    #[getter]
    fn items(&self) -> u64 {
        self.0.items
    }

    #[getter]
    fn agreed(&self) -> u64 {
        self.0.agreed
    }

    #[getter]
    fn observed<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        fraction(py, &self.0.observed)
    }

    #[getter]
    fn cohen_expected<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        fraction(py, &self.0.cohen_expected)
    }

    #[getter]
    fn cohen_kappa<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        fraction(py, &self.0.cohen_kappa)
    }

    #[getter]
    fn scott_expected<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        fraction(py, &self.0.scott_expected)
    }

    #[getter]
    fn scott_pi<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        fraction(py, &self.0.scott_pi)
    }

    fn __eq__(&self, other: &PyInterCoder) -> bool {
        self.0 == other.0
    }

    fn __repr__(&self) -> String {
        format!(
            "InterCoder(items={}, agreed={}, cohen_kappa={}, scott_pi={})",
            self.0.items, self.0.agreed, self.0.cohen_kappa, self.0.scott_pi
        )
    }
}

/// Two coders' labels, folded an item at a time (STAT-COHEN-KAPPA, STAT-SCOTT-PI): `add` takes
/// one item's two categories, `add_count` a cell of a confusion table, `add_all` two lists of
/// labels, `merge` another fold over the same categories, and `result()` kappa and pi. Its
/// memory is in its categories, never in its items.
#[pyclass(frozen, module = "fastwsp.measure.stat", name = "InterCoderFold")]
struct PyInterCoderFold(std::sync::Mutex<stat::InterCoderFold>);

#[pymethods]
impl PyInterCoderFold {
    #[new]
    fn new(categories: Count<usize>) -> PyResult<Self> {
        stat::InterCoderFold::new(categories.0)
            .map(|f| Self(std::sync::Mutex::new(f)))
            .map_err(refused)
    }

    /// Adds one item, put in category `first` by the first coder and `second` by the second; a
    /// refused item adds nothing.
    fn add(&self, first: Count<usize>, second: Count<usize>) -> PyResult<()> {
        let added = locked(&self.0).add(first.0, second.0);
        added.map_err(refused)
    }

    /// Adds `count` items, each put in category `first` by the first coder and `second` by the
    /// second: a cell of a confusion table.
    fn add_count(
        &self,
        first: Count<usize>,
        second: Count<usize>,
        count: Count<u64>,
    ) -> PyResult<()> {
        let added = locked(&self.0).add_count(first.0, second.0, count.0);
        added.map_err(refused)
    }

    /// Adds the items of two lists of labels, item by item; a refused call adds nothing.
    fn add_all(&self, first: Vec<Count<usize>>, second: Vec<Count<usize>>) -> PyResult<()> {
        let first: Vec<usize> = first.into_iter().map(|c| c.0).collect();
        let second: Vec<usize> = second.into_iter().map(|c| c.0).collect();
        let added = locked(&self.0).add_all(&first, &second);
        added.map_err(refused)
    }

    /// Adds every item of `other`, a fold over the same categories.
    fn merge(&self, other: &PyInterCoderFold) -> PyResult<()> {
        let theirs = locked(&other.0).clone();
        let merged = locked(&self.0).merge(&theirs);
        merged.map_err(refused)
    }

    /// Kappa and pi: refused for no items, and where both coders put every item in one category.
    fn result(&self) -> PyResult<PyInterCoder> {
        let got = locked(&self.0).result();
        got.map(PyInterCoder).map_err(refused)
    }

    #[getter]
    fn items(&self) -> u64 {
        locked(&self.0).items()
    }

    #[getter]
    fn agreed(&self) -> u64 {
        locked(&self.0).agreed()
    }

    #[getter]
    fn categories(&self) -> usize {
        locked(&self.0).categories()
    }

    #[getter]
    fn first_counts(&self) -> Vec<u64> {
        locked(&self.0).first_counts().to_vec()
    }

    #[getter]
    fn second_counts(&self) -> Vec<u64> {
        locked(&self.0).second_counts().to_vec()
    }

    fn __eq__(&self, other: &PyInterCoderFold) -> bool {
        let theirs = locked(&other.0).clone();
        *locked(&self.0) == theirs
    }

    fn __repr__(&self) -> String {
        let f = locked(&self.0);
        format!(
            "InterCoderFold(items={}, agreed={}, categories={})",
            f.items(),
            f.agreed(),
            f.categories()
        )
    }
}

/// Kappa and pi of two lists of labels, item by item, over `categories` categories.
#[pyfunction]
fn stat_inter_coder(
    first: Vec<Count<usize>>,
    second: Vec<Count<usize>>,
    categories: Count<usize>,
) -> PyResult<PyInterCoder> {
    let first: Vec<usize> = first.into_iter().map(|c| c.0).collect();
    let second: Vec<usize> = second.into_iter().map(|c| c.0).collect();
    stat::inter_coder(&first, &second, categories.0)
        .map(PyInterCoder)
        .map_err(refused)
}

/// How far a segmentation agrees with a reference, probe by probe (STAT-PK, STAT-WINDOWDIFF):
/// the probes, the probes Pk and WindowDiff each penalise, and as `Fraction`s Pk and WindowDiff.
#[pyclass(frozen, module = "fastwsp.measure.stat", name = "SegmentProbes")]
struct PySegmentProbes(stat::SegmentProbes);

#[pymethods]
impl PySegmentProbes {
    #[getter]
    fn probes(&self) -> u64 {
        self.0.probes
    }

    #[getter]
    fn pk_penalties(&self) -> u64 {
        self.0.pk_penalties
    }

    #[getter]
    fn window_diff_penalties(&self) -> u64 {
        self.0.window_diff_penalties
    }

    #[getter]
    fn pk<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        fraction(py, &self.0.pk)
    }

    #[getter]
    fn window_diff<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        fraction(py, &self.0.window_diff)
    }

    fn __eq__(&self, other: &PySegmentProbes) -> bool {
        self.0 == other.0
    }

    fn __repr__(&self) -> String {
        format!(
            "SegmentProbes(probes={}, pk={}, window_diff={})",
            self.0.probes, self.0.pk, self.0.window_diff
        )
    }
}

/// Pk and WindowDiff of the `hypothesis` segmentation of a text of `units` units against the
/// `reference` one, by a probe of `k` units; a segmentation is its boundaries as gaps, gap `g`
/// between unit `g` and unit `g + 1`, strictly increasing.
#[pyfunction]
fn stat_segment_probes(
    units: Count<usize>,
    reference: Vec<Count<usize>>,
    hypothesis: Vec<Count<usize>>,
    k: Count<usize>,
) -> PyResult<PySegmentProbes> {
    let reference: Vec<usize> = reference.into_iter().map(|c| c.0).collect();
    let hypothesis: Vec<usize> = hypothesis.into_iter().map(|c| c.0).collect();
    stat::segment_probes(units.0, &reference, &hypothesis, k.0)
        .map(PySegmentProbes)
        .map_err(refused)
}

/// What knowing an attribute's value tells of the classes of `N` items (STAT-INFORMATION-GAIN), in
/// bits: `prior`, `posterior` and `gain` as `Interval`s holding the true values; `items`, `N`;
/// `is_zero`, true exactly when the value and the class are independent; `order(other)`, -1, 0 or
/// 1 as this gain is below, equal to or above `other`'s, exactly.
#[pyclass(frozen, module = "fastwsp.measure.stat", name = "InformationGain")]
struct PyInformationGain(stat::InformationGain);

#[pymethods]
impl PyInformationGain {
    /// `N`, the items counted.
    #[getter]
    fn items(&self) -> u64 {
        self.0.items()
    }

    /// The classes' entropy before the value is known, in bits.
    #[getter]
    fn prior(&self) -> PyInterval {
        PyInterval(self.0.prior())
    }

    /// The classes' entropy expected once the value is known, in bits.
    #[getter]
    fn posterior(&self) -> PyInterval {
        PyInterval(self.0.posterior())
    }

    /// The gain, prior less posterior, in bits.
    #[getter]
    fn gain(&self) -> PyInterval {
        PyInterval(self.0.gain())
    }

    /// True when the gain is 0 exactly.
    #[getter]
    fn is_zero(&self) -> bool {
        self.0.is_zero()
    }

    /// -1, 0 or 1 as this gain is below, equal to or above `other`'s, exactly.
    fn order(&self, other: &PyInformationGain) -> PyResult<i8> {
        Ok(self.0.order(&other.0).map_err(refused)? as i8)
    }

    fn __eq__(&self, other: &PyInformationGain) -> bool {
        self.0 == other.0
    }

    fn __repr__(&self) -> String {
        let g = self.0.gain();
        format!(
            "InformationGain(items={}, gain=[{:?}, {:?}])",
            self.0.items(),
            g.lo(),
            g.hi()
        )
    }
}

/// The largest of some gains, found exactly: `best`, every index whose gain is the largest, in
/// increasing order; `multiplied`, the comparisons whole numbers settled.
#[pyclass(frozen, module = "fastwsp.measure.stat", name = "Choice")]
struct PyChoice(stat::Choice);

#[pymethods]
impl PyChoice {
    /// Every index whose gain is the largest, in increasing order.
    #[getter]
    fn best(&self) -> Vec<usize> {
        self.0.best().to_vec()
    }

    /// The comparisons the fixed point could not settle, and whole numbers did.
    #[getter]
    fn multiplied(&self) -> usize {
        self.0.multiplied()
    }

    fn __eq__(&self, other: &PyChoice) -> bool {
        self.0 == other.0
    }

    fn __repr__(&self) -> String {
        format!(
            "Choice(best={:?}, multiplied={})",
            self.0.best(),
            self.0.multiplied()
        )
    }
}

/// The largest gain so far, given one gain at a time: `add(gain)`, its index the number added
/// before it; `seen`; `choice`, a `Choice` or `None` while no gain added is above 0. Only the best
/// gain seen is held.
#[pyclass(module = "fastwsp.measure.stat", name = "ChoiceFold")]
struct PyChoiceFold(stat::ChoiceFold);

#[pymethods]
impl PyChoiceFold {
    #[new]
    fn new() -> Self {
        Self(stat::ChoiceFold::new())
    }

    /// Adds the next gain; refused, the fold unchanged, as `InformationGain.order` is.
    fn add(&mut self, gain: &PyInformationGain) -> PyResult<()> {
        self.0.add(&gain.0).map_err(refused)
    }

    /// The gains added.
    #[getter]
    fn seen(&self) -> usize {
        self.0.seen()
    }

    /// The choice so far.
    #[getter]
    fn choice(&self) -> Option<PyChoice> {
        self.0.choice().map(PyChoice)
    }

    fn __repr__(&self) -> String {
        format!("ChoiceFold(seen={})", self.0.seen())
    }
}

/// The gain of an attribute whose values split `N` items among classes: `table[i][j]` the items
/// with value `i` and class `j`, whole counts.
#[pyfunction]
fn stat_information_gain(table: Vec<Vec<Count<u64>>>) -> PyResult<PyInformationGain> {
    let table: Vec<Vec<u64>> = table
        .into_iter()
        .map(|row| row.into_iter().map(|c| c.0).collect())
        .collect();
    stat::information_gain(&table)
        .map(PyInformationGain)
        .map_err(refused)
}

/// The gain of a split of `N` items into parts of `counts`, each item its own class: the entropy
/// of the split.
#[pyfunction]
fn stat_split_gain(counts: Vec<Count<u64>>) -> PyResult<PyInformationGain> {
    let counts: Vec<u64> = counts.into_iter().map(|c| c.0).collect();
    stat::split_gain(&counts)
        .map(PyInformationGain)
        .map_err(refused)
}

/// The largest gain among `gains`, exactly: `None` when no gain is above 0.
#[pyfunction]
fn stat_choose(gains: Vec<PyRef<'_, PyInformationGain>>) -> PyResult<Option<PyChoice>> {
    let mut fold = stat::ChoiceFold::new();
    for g in &gains {
        fold.add(&g.0).map_err(refused)?;
    }
    Ok(fold.choice().map(PyChoice))
}

/// The exact McNemar test of two classifiers compared item by item, and its mid-p (STAT-MCNEMAR,
/// STAT-MCNEMAR-MID-P): `exact` and `mid_exact` as `Fraction`s where they fit in `i128`, else
/// `None`, and `bounds` and `mid_bounds`, intervals of doubles that hold them, always.
#[pyclass(frozen, module = "fastwsp.measure.stat", name = "McNemar")]
struct PyMcNemar(stat::McNemar);

#[pymethods]
impl PyMcNemar {
    /// The items the first classifier won.
    #[getter]
    fn wins(&self) -> u64 {
        self.0.wins()
    }

    /// The items it lost.
    #[getter]
    fn losses(&self) -> u64 {
        self.0.losses()
    }

    /// The exact conditional p, or `None` where it does not fit.
    #[getter]
    fn exact<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        self.0.exact().map(|r| fraction(py, &r)).transpose()
    }

    /// An interval of doubles holding the exact p.
    #[getter]
    fn bounds(&self) -> PyInterval {
        PyInterval(self.0.bounds())
    }

    /// The mid-p, or `None` where it does not fit.
    #[getter]
    fn mid_exact<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        self.0.mid_exact().map(|r| fraction(py, &r)).transpose()
    }

    /// An interval of doubles holding the mid-p.
    #[getter]
    fn mid_bounds(&self) -> PyInterval {
        PyInterval(self.0.mid_bounds())
    }

    fn __eq__(&self, other: &PyMcNemar) -> bool {
        self.0 == other.0
    }

    fn __repr__(&self) -> String {
        let (b, m) = (self.0.bounds(), self.0.mid_bounds());
        format!(
            "McNemar(wins={}, losses={}, bounds=[{:?}, {:?}], mid_bounds=[{:?}, {:?}])",
            self.0.wins(),
            self.0.losses(),
            b.lo(),
            b.hi(),
            m.lo(),
            m.hi()
        )
    }
}

/// The exact McNemar test and its mid-p from the items two classifiers disagree on: `wins` where
/// the first did better, `losses` where it did worse, as `selective_paired` gives them.
#[pyfunction]
fn stat_mcnemar(wins: Count<u64>, losses: Count<u64>) -> PyResult<PyMcNemar> {
    stat::mcnemar(wins.0, losses.0)
        .map(PyMcNemar)
        .map_err(refused)
}

/// The arrangements of a permutation test within blocks (STAT-PERMUTATION-TEST): `blocks` gives
/// each block's number of units; every arrangement but the identity where they number at most
/// `draws`, else `draws` drawn from `seed` on the stream `name`. `arrangement(k)` is a list of the
/// units, the unit put in each place; `p_value(observed, statistics)` judges the caller's
/// statistics, one an arrangement, by Phipson and Smyth's `(b + 1)/(m + 1)`.
#[pyclass(frozen, module = "fastwsp.measure.stat", name = "Permutations")]
struct PyPermutations(stat::Permutations);

#[pymethods]
impl PyPermutations {
    #[new]
    fn new(
        blocks: Vec<Count<usize>>,
        draws: Count<usize>,
        seed: Count<u64>,
        name: &str,
    ) -> PyResult<Self> {
        let blocks: Vec<usize> = blocks.into_iter().map(|b| b.0).collect();
        stat::Permutations::new(&blocks, draws.0, seed::Seed(seed.0), name)
            .map(Self)
            .map_err(refused)
    }

    #[getter]
    fn count(&self) -> usize {
        self.0.count()
    }

    #[getter]
    fn exhaustive(&self) -> bool {
        self.0.exhaustive()
    }

    /// Every arrangement within the blocks, the identity included, or `None` past 2^128.
    #[getter]
    fn total(&self) -> Option<u128> {
        self.0.total()
    }

    #[getter]
    fn units(&self) -> usize {
        self.0.units()
    }

    /// Arrangement `k`, for `k` below `count`.
    fn arrangement(&self, k: Count<usize>) -> PyResult<Vec<usize>> {
        self.0.arrangement(k.0).map_err(refused)
    }

    /// The p-value of `observed` against `statistics`, one for each arrangement in order.
    fn p_value(&self, observed: Exact, statistics: Vec<Exact>) -> PyResult<PyPValue> {
        let statistics: Vec<num::Rational> = statistics.into_iter().map(|v| v.0).collect();
        self.0
            .p_value(&observed.0, &statistics)
            .map(PyPValue)
            .map_err(refused)
    }

    fn __repr__(&self) -> String {
        format!(
            "Permutations(units={}, count={}, exhaustive={})",
            self.0.units(),
            self.0.count(),
            if self.0.exhaustive() { "True" } else { "False" }
        )
    }
}

/// A permutation test's judgement: `extreme`, the statistics at least the observed one;
/// `arrangements`, their number; `p`, `(extreme + 1)/(arrangements + 1)` as a `Fraction`; and
/// `exact`, whether the arrangements were every one but the identity.
#[pyclass(frozen, module = "fastwsp.measure.stat", name = "PValue")]
struct PyPValue(stat::PValue);

#[pymethods]
impl PyPValue {
    #[getter]
    fn extreme(&self) -> usize {
        self.0.extreme
    }

    #[getter]
    fn arrangements(&self) -> usize {
        self.0.arrangements
    }

    #[getter]
    fn p<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        fraction(py, &self.0.p)
    }

    #[getter]
    fn exact(&self) -> bool {
        self.0.exact
    }

    fn __eq__(&self, other: &PyPValue) -> bool {
        self.0 == other.0
    }

    fn __repr__(&self) -> String {
        format!(
            "PValue(extreme={}, arrangements={}, p={}, exact={})",
            self.0.extreme,
            self.0.arrangements,
            self.0.p,
            if self.0.exact { "True" } else { "False" }
        )
    }
}

fn answers(v: Vec<Option<Count<usize>>>) -> Vec<Option<usize>> {
    v.into_iter().map(|a| a.map(|a| a.0)).collect()
}

fn keys(v: Vec<Count<usize>>) -> Vec<usize> {
    v.into_iter().map(|k| k.0).collect()
}

/// Counts `answers` against `key`, item by item, where `None` is an abstention. Refused with
/// `OutsideDomain` when there are no items, or the answers and keys differ in number.
#[pyfunction]
fn stat_selective(
    answers: Vec<Option<Count<usize>>>,
    key: Vec<Count<usize>>,
) -> PyResult<PySelective> {
    stat::selective(&self::answers(answers), &keys(key))
        .map(PySelective)
        .map_err(refused)
}

/// Compares two classifiers that may abstain on the same items, right beating asked and asked
/// beating wrong: `(wins, losses)` of `a` against `b`, ready for `se_paired`.
#[pyfunction]
fn stat_selective_paired(
    a: Vec<Option<Count<usize>>>,
    b: Vec<Option<Count<usize>>>,
    key: Vec<Count<usize>>,
) -> PyResult<(u64, u64)> {
    stat::selective_paired(&answers(a), &answers(b), &keys(key)).map_err(refused)
}

/// `selective` as a fold the caller holds: `add(answer, key)` and `add_all(answers, key)` add
/// items, `None` an abstention, and `result()` is the `Selective` of the items kept. `keep` is
/// `all`, or `only` with a filter on `form` (answer or ask), `outcome` or `class`; `seen` and
/// `kept` count the items. `bytes()`, `digest()` and `SelectiveFold.read(data)` write it, name it
/// and read it back.
#[pyclass(frozen, module = "fastwsp.measure.stat", name = "SelectiveFold")]
struct PySelectiveFold(std::sync::Mutex<stat::SelectiveFold>);

#[pymethods]
impl PySelectiveFold {
    #[new]
    #[pyo3(signature = (keep = None))]
    fn new(keep: Option<&str>) -> PyResult<Self> {
        stat::SelectiveFold::new(keep_of(keep)?)
            .map(|f| Self(std::sync::Mutex::new(f)))
            .map_err(refused)
    }

    /// Adds one item: its answer, `None` for an abstention, and its key.
    fn add(&self, answer: Option<Count<usize>>, key: Count<usize>) -> PyResult<()> {
        let added = locked(&self.0).add(answer.map(|a| a.0), key.0);
        added.map_err(refused)
    }

    /// Adds every item of the lists, in order; lists that differ in length add none.
    fn add_all(&self, answers: Vec<Option<Count<usize>>>, key: Vec<Count<usize>>) -> PyResult<()> {
        let added = locked(&self.0).add_all(&self::answers(answers), &keys(key));
        added.map_err(refused)
    }

    /// Adds every item of `other`, a fold of the same policy.
    fn merge(&self, other: &PySelectiveFold) -> PyResult<()> {
        let theirs = locked(&other.0).clone();
        let merged = locked(&self.0).merge(&theirs);
        merged.map_err(refused)
    }

    /// The measures of the items kept.
    fn result(&self) -> PyResult<PySelective> {
        let got = locked(&self.0).result();
        got.map(PySelective).map_err(refused)
    }

    #[getter]
    fn seen(&self) -> u64 {
        locked(&self.0).seen()
    }

    #[getter]
    fn kept(&self) -> u64 {
        locked(&self.0).kept()
    }

    #[getter]
    fn keep(&self) -> String {
        locked(&self.0).keep().to_string()
    }

    /// The fold as ledger fields: `record selective-fold`, `keep`, `right`, `wrong`, `asked` and
    /// `seen`. `SelectiveFold.read` reads them back.
    fn bytes<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &locked(&self.0).bytes())
    }

    /// The SHA-256 of `bytes()`, in hex.
    fn digest(&self) -> String {
        locked(&self.0).digest()
    }

    /// A fold read back from `bytes()`, to go on as it would have.
    #[staticmethod]
    fn read(data: &[u8]) -> PyResult<Self> {
        stat::SelectiveFold::read(data)
            .map(|f| Self(std::sync::Mutex::new(f)))
            .map_err(refused)
    }

    fn __repr__(&self) -> String {
        let f = locked(&self.0);
        format!(
            "SelectiveFold(seen={}, kept={}, keep={:?})",
            f.seen(),
            f.kept(),
            f.keep().to_string()
        )
    }
}

/// `selective_paired` as a fold the caller holds: `add(a, b, key)` and `add_all(a, b, key)` add
/// items, and `result()` is `(wins, losses)` of `a` against `b` over the items kept. `keep` is
/// `all`, or `only class c`; `seen` and `kept` count the items. `bytes()`, `digest()` and
/// `SelectivePairedFold.read(data)` write it, name it and read it back.
#[pyclass(frozen, module = "fastwsp.measure.stat", name = "SelectivePairedFold")]
struct PySelectivePairedFold(std::sync::Mutex<stat::SelectivePairedFold>);

#[pymethods]
impl PySelectivePairedFold {
    #[new]
    #[pyo3(signature = (keep = None))]
    fn new(keep: Option<&str>) -> PyResult<Self> {
        stat::SelectivePairedFold::new(keep_of(keep)?)
            .map(|f| Self(std::sync::Mutex::new(f)))
            .map_err(refused)
    }

    /// Adds one item: the answers of `a` and `b`, `None` for an abstention, and its key.
    fn add(
        &self,
        a: Option<Count<usize>>,
        b: Option<Count<usize>>,
        key: Count<usize>,
    ) -> PyResult<()> {
        let added = locked(&self.0).add(a.map(|x| x.0), b.map(|x| x.0), key.0);
        added.map_err(refused)
    }

    /// Adds every item of the lists, in order; lists that differ in length add none.
    fn add_all(
        &self,
        a: Vec<Option<Count<usize>>>,
        b: Vec<Option<Count<usize>>>,
        key: Vec<Count<usize>>,
    ) -> PyResult<()> {
        let added = locked(&self.0).add_all(&answers(a), &answers(b), &keys(key));
        added.map_err(refused)
    }

    /// Adds every item of `other`, a fold of the same policy.
    fn merge(&self, other: &PySelectivePairedFold) -> PyResult<()> {
        let theirs = locked(&other.0).clone();
        let merged = locked(&self.0).merge(&theirs);
        merged.map_err(refused)
    }

    /// `(wins, losses)` of `a` against `b` over the items kept.
    fn result(&self) -> PyResult<(u64, u64)> {
        let got = locked(&self.0).result();
        got.map_err(refused)
    }

    #[getter]
    fn seen(&self) -> u64 {
        locked(&self.0).seen()
    }

    #[getter]
    fn kept(&self) -> u64 {
        locked(&self.0).kept()
    }

    #[getter]
    fn keep(&self) -> String {
        locked(&self.0).keep().to_string()
    }

    /// The fold as ledger fields: `record selective-pair-fold`, `keep`, `wins`, `losses`, `kept`
    /// and `seen`. `SelectivePairedFold.read` reads them back.
    fn bytes<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &locked(&self.0).bytes())
    }

    /// The SHA-256 of `bytes()`, in hex.
    fn digest(&self) -> String {
        locked(&self.0).digest()
    }

    /// A fold read back from `bytes()`, to go on as it would have.
    #[staticmethod]
    fn read(data: &[u8]) -> PyResult<Self> {
        stat::SelectivePairedFold::read(data)
            .map(|f| Self(std::sync::Mutex::new(f)))
            .map_err(refused)
    }

    fn __repr__(&self) -> String {
        let f = locked(&self.0);
        format!(
            "SelectivePairedFold(seen={}, kept={}, keep={:?})",
            f.seen(),
            f.kept(),
            f.keep().to_string()
        )
    }
}

/// What one item got from a classifier that may abstain: `Reply("answer", c)`, an ask
/// `Reply("ask", lean, tie=False)` whose lean may be `None`, or `Reply("nothing")`. `form` is
/// `answer`, `ask` or `nothing`; `choice` is the class an answer names or an ask leans to; `tie`
/// is whether an ask leans only on a tie.
#[pyclass(frozen, eq, hash, module = "fastwsp.measure.stat", name = "Reply")]
#[derive(PartialEq, Eq, Hash)]
struct PyReply(stat::Reply);

#[pymethods]
impl PyReply {
    #[new]
    #[pyo3(signature = (form, choice = None, tie = false))]
    fn new(form: &str, choice: Option<Count<usize>>, tie: bool) -> PyResult<Self> {
        stat::Reply::new(form, choice.map(|c| c.0), tie)
            .map(Self)
            .map_err(refused)
    }

    #[getter]
    fn form(&self) -> &'static str {
        self.0.form()
    }

    #[getter]
    fn choice(&self) -> Option<usize> {
        self.0.choice()
    }

    #[getter]
    fn tie(&self) -> bool {
        self.0.tie()
    }

    /// The reply as ledger fields: `form`, `class` (the class, the lean or `-`) and, for an ask,
    /// `tie` (`yes` or `no`). A list's bytes are its replies' bytes joined, and `Reply.read_all`
    /// reads them back.
    fn bytes<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &self.0.bytes())
    }

    /// The replies the bytes hold, in order. Refused with `OutsideDomain`, naming the first field
    /// that does not read, and as `Reply` refuses a reply.
    #[staticmethod]
    fn read_all(data: &[u8]) -> PyResult<Vec<Self>> {
        stat::Reply::read_all(data)
            .map(|r| r.into_iter().map(Self).collect())
            .map_err(refused)
    }

    fn __repr__(&self) -> String {
        match self.0 {
            stat::Reply::Answer(c) => format!("Reply('answer', {c})"),
            stat::Reply::Ask { lean: None, .. } => "Reply('ask')".into(),
            stat::Reply::Ask { lean: Some(c), tie } => {
                format!("Reply('ask', {c}{})", if tie { ", tie=True" } else { "" })
            }
            stat::Reply::Nothing => "Reply('nothing')".into(),
        }
    }
}

/// The reply of a network at `x`: the answer `decide_or_abstain` gives, or an ask that leans to
/// `decide`'s class, with `tie` when the two largest outputs are equal. `mode` is `exact` or
/// `float`. Refused as `decide_or_abstain` refuses.
#[pyfunction]
#[pyo3(signature = (net, x, margin, mode = None))]
fn stat_reply(
    net: &PyNetwork,
    x: Vec<Exact>,
    margin: Exact,
    mode: Option<&str>,
) -> PyResult<PyReply> {
    let x: Vec<num::Rational> = x.into_iter().map(|v| v.0).collect();
    let mode = net::Mode::named(mode.unwrap_or("exact"), None).map_err(refused)?;
    stat::reply(&net.0, &x, &margin.0, mode)
        .map(PyReply)
        .map_err(refused)
}

/// What a classifier that may abstain did, keeping each ask's lean: `right`, `wrong`, `asked`
/// and `nothing`; `asked_with_lean`, `asked_without_lean`, `asked_on_tie` and
/// `asked_lean_right`; `top_right` with its divisor `top_of`; and `coverage` and `risk` over the
/// items that are not nothing, as `Fraction`s or `None`.
#[pyclass(frozen, module = "fastwsp.measure.stat", name = "SelectiveLean")]
struct PySelectiveLean(stat::SelectiveLean);

#[pymethods]
impl PySelectiveLean {
    #[getter]
    fn right(&self) -> u64 {
        self.0.right
    }

    #[getter]
    fn wrong(&self) -> u64 {
        self.0.wrong
    }

    #[getter]
    fn asked(&self) -> u64 {
        self.0.asked
    }

    #[getter]
    fn nothing(&self) -> u64 {
        self.0.nothing
    }

    #[getter]
    fn asked_with_lean(&self) -> u64 {
        self.0.asked_with_lean
    }

    #[getter]
    fn asked_without_lean(&self) -> u64 {
        self.0.asked_without_lean
    }

    #[getter]
    fn asked_on_tie(&self) -> u64 {
        self.0.asked_on_tie
    }

    #[getter]
    fn asked_lean_right(&self) -> u64 {
        self.0.asked_lean_right
    }

    #[getter]
    fn top_right(&self) -> u64 {
        self.0.top_right
    }

    #[getter]
    fn top_of(&self) -> u64 {
        self.0.top_of
    }

    #[getter]
    fn coverage<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        self.0
            .coverage
            .as_ref()
            .map(|r| fraction(py, r))
            .transpose()
    }

    #[getter]
    fn risk<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        self.0.risk.as_ref().map(|r| fraction(py, r)).transpose()
    }

    fn __repr__(&self) -> String {
        let s = &self.0;
        let share = |r: &Option<num::Rational>| r.map_or("None".to_string(), |r| r.to_string());
        format!(
            "SelectiveLean(right={}, wrong={}, asked={}, nothing={}, top_right={}, top_of={}, \
             coverage={}, risk={})",
            s.right,
            s.wrong,
            s.asked,
            s.nothing,
            s.top_right,
            s.top_of,
            share(&s.coverage),
            share(&s.risk)
        )
    }
}

/// A count of replies that grows item by item: `add(reply, key)`, `add_all(replies, key)`,
/// `merge(other)`, and `result()`, which is `selective_lean` over the items kept, however they
/// were split. `keep` is `all`, or `only` with a filter on `form`, `outcome` or `class`; `seen`
/// and `kept` count the items, and `items` is `seen`. `bytes()`, `digest()` and
/// `SelectiveLeanFold.read(data)` write it, name it and read it back.
#[pyclass(frozen, module = "fastwsp.measure.stat", name = "SelectiveLeanFold")]
struct PySelectiveLeanFold(std::sync::Mutex<stat::SelectiveLeanFold>);

impl PySelectiveLeanFold {
    fn get(&self) -> std::sync::MutexGuard<'_, stat::SelectiveLeanFold> {
        locked(&self.0)
    }
}

#[pymethods]
impl PySelectiveLeanFold {
    #[new]
    #[pyo3(signature = (keep = None))]
    fn new(keep: Option<&str>) -> PyResult<Self> {
        stat::SelectiveLeanFold::keeping(keep_of(keep)?)
            .map(|f| Self(std::sync::Mutex::new(f)))
            .map_err(refused)
    }

    /// Adds one item: its reply and its key.
    fn add(&self, reply: &PyReply, key: Count<usize>) -> PyResult<()> {
        let added = self.get().add(reply.0, key.0);
        added.map_err(refused)
    }

    /// Adds every item of the lists, each reply a `Reply`, in order; a refused item adds none.
    fn add_all(&self, replies: Vec<Bound<'_, PyReply>>, key: Vec<Count<usize>>) -> PyResult<()> {
        let added = self.get().add_all(&self::replies(&replies), &keys(key));
        added.map_err(refused)
    }

    /// Adds every item of `other`, a fold of the same policy.
    fn merge(&self, other: &PySelectiveLeanFold) -> PyResult<()> {
        let theirs = other.get().clone();
        let merged = self.get().merge(&theirs);
        merged.map_err(refused)
    }

    #[getter]
    fn items(&self) -> u64 {
        self.get().items()
    }

    #[getter]
    fn seen(&self) -> u64 {
        self.get().seen()
    }

    #[getter]
    fn kept(&self) -> u64 {
        self.get().kept()
    }

    #[getter]
    fn keep(&self) -> String {
        self.get().keep().to_string()
    }

    /// The count of the items kept so far.
    fn result(&self) -> PyResult<PySelectiveLean> {
        let got = self.get().result();
        got.map(PySelectiveLean).map_err(refused)
    }

    /// The fold as ledger fields: `record selective-lean-fold`, `keep`, `right`, `wrong`,
    /// `nothing`, `lean-right`, `lean-wrong`, `no-lean`, `on-tie` and `seen`.
    /// `SelectiveLeanFold.read` reads them back.
    fn bytes<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &self.get().bytes())
    }

    /// The SHA-256 of `bytes()`, in hex.
    fn digest(&self) -> String {
        self.get().digest()
    }

    /// A fold read back from `bytes()`, to go on as it would have.
    #[staticmethod]
    fn read(data: &[u8]) -> PyResult<Self> {
        stat::SelectiveLeanFold::read(data)
            .map(|f| Self(std::sync::Mutex::new(f)))
            .map_err(refused)
    }

    fn __repr__(&self) -> String {
        let f = self.get();
        if *f.keep() == table::Keep::All {
            format!("SelectiveLeanFold(items={})", f.items())
        } else {
            format!(
                "SelectiveLeanFold(seen={}, kept={}, keep={:?})",
                f.seen(),
                f.kept(),
                f.keep().to_string()
            )
        }
    }
}

fn replies(v: &[Bound<'_, PyReply>]) -> Vec<stat::Reply> {
    v.iter().map(|r| r.get().0).collect()
}

/// Counts `replies`, each a `Reply`, against `key`, item by item.
#[pyfunction]
fn stat_selective_lean(
    replies: Vec<Bound<'_, PyReply>>,
    key: Vec<Count<usize>>,
) -> PyResult<PySelectiveLean> {
    stat::selective_lean(&self::replies(&replies), &keys(key))
        .map(PySelectiveLean)
        .map_err(refused)
}

/// Two classifiers that may abstain, compared item by item under a declared order: `wins`,
/// `losses` and `items`, ready for `se_paired`, and beside them `wins_with_nothing`,
/// `losses_with_nothing` and `items_with_nothing`.
#[pyclass(frozen, module = "fastwsp.measure.stat", name = "SelectiveLeanPaired")]
struct PySelectiveLeanPaired(stat::SelectiveLeanPaired);

#[pymethods]
impl PySelectiveLeanPaired {
    #[getter]
    fn wins(&self) -> u64 {
        self.0.wins
    }

    #[getter]
    fn losses(&self) -> u64 {
        self.0.losses
    }

    #[getter]
    fn items(&self) -> u64 {
        self.0.items
    }

    #[getter]
    fn wins_with_nothing(&self) -> u64 {
        self.0.wins_with_nothing
    }

    #[getter]
    fn losses_with_nothing(&self) -> u64 {
        self.0.losses_with_nothing
    }

    #[getter]
    fn items_with_nothing(&self) -> u64 {
        self.0.items_with_nothing
    }

    fn __repr__(&self) -> String {
        let p = &self.0;
        format!(
            "SelectiveLeanPaired(wins={}, losses={}, items={}, wins_with_nothing={}, \
             losses_with_nothing={}, items_with_nothing={})",
            p.wins,
            p.losses,
            p.items,
            p.wins_with_nothing,
            p.losses_with_nothing,
            p.items_with_nothing
        )
    }
}

/// Compares `a` against `b`, each a list of `Reply`, on the same items, under `order`:
/// `right-asked-wrong` or `right-or-not`. Nothing is never right.
#[pyfunction]
fn stat_selective_lean_paired(
    a: Vec<Bound<'_, PyReply>>,
    b: Vec<Bound<'_, PyReply>>,
    key: Vec<Count<usize>>,
    order: &str,
) -> PyResult<PySelectiveLeanPaired> {
    let order = chosen::<stat::PairOrder>(order)?;
    stat::selective_lean_paired(&replies(&a), &replies(&b), &keys(key), order)
        .map(PySelectiveLeanPaired)
        .map_err(refused)
}

fn outside(operation: &'static str, reason: impl Into<String>) -> PyErr {
    refused(fastwsp::Error::OutsideDomain {
        operation,
        reason: reason.into(),
    })
}

/// A success rule fixed before a run: `SuccessRule("P2", budget=50)`. A keyword's underscores are
/// the rule's hyphens, so `over_placebo` is the value `over-placebo`. A value left out takes its
/// default, and `text` shows every value: `SuccessRule("P2", budget=50)` also has `repeats` 3.
#[pyclass(
    frozen,
    eq,
    hash,
    module = "fastwsp.measure.stat",
    name = "SuccessRule"
)]
#[derive(PartialEq, Eq, Hash)]
struct PySuccessRule(stat::SuccessRule);

#[pymethods]
impl PySuccessRule {
    #[new]
    #[pyo3(signature = (problem, **values))]
    fn new(problem: &str, values: Option<&Bound<'_, PyDict>>) -> PyResult<Self> {
        let mut given: Vec<(String, num::Rational)> = Vec::new();
        if let Some(values) = values {
            for (k, v) in values.iter() {
                let name: String = k.extract()?;
                given.push((name.replace('_', "-"), v.extract::<Exact>()?.0));
            }
        }
        let given: Vec<(&str, num::Rational)> =
            given.iter().map(|(n, v)| (n.as_str(), *v)).collect();
        stat::SuccessRule::new(problem, &given)
            .map(Self)
            .map_err(refused)
    }

    #[getter]
    fn problem(&self) -> &'static str {
        self.0.problem()
    }

    /// The values, in the rule's order, as `(name, Fraction)`.
    #[getter]
    fn values<'py>(&self, py: Python<'py>) -> PyResult<Vec<(&'static str, Bound<'py, PyAny>)>> {
        self.0
            .values()
            .iter()
            .map(|(n, v)| Ok((*n, fraction(py, v)?)))
            .collect()
    }

    #[getter]
    fn text(&self) -> String {
        self.0.text()
    }

    /// The SHA-256 of the rule's text, in hex. A method, as `digest` is on every record and fold.
    fn digest(&self) -> String {
        self.0.digest()
    }

    fn __repr__(&self) -> String {
        let values: Vec<String> = self
            .0
            .values()
            .iter()
            .map(|(n, v)| format!("{}={v}", n.replace('-', "_")))
            .collect();
        format!("SuccessRule({:?}, {})", self.0.problem(), values.join(", "))
    }
}

/// One run's bits, each a `bool` or the `int` 0 or 1.
fn bits_in(items: Vec<Bound<'_, PyAny>>) -> PyResult<Vec<bool>> {
    items
        .iter()
        .map(|b| {
            if b.is_instance_of::<PyBool>() {
                b.extract::<bool>()
            } else {
                match b.extract::<i64>() {
                    Ok(0) => Ok(false),
                    Ok(1) => Ok(true),
                    _ => Err(outside("evidence", "a bit is True, False, 0 or 1")),
                }
            }
        })
        .collect()
}

/// What a run gives a success rule to judge, built for its problem: `write`, `repair`, `grow`,
/// `read` or `healthy`.
#[pyclass(frozen, module = "fastwsp.measure.stat", name = "Evidence")]
struct PyEvidence(stat::Evidence);

#[pymethods]
impl PyEvidence {
    /// P1: the agreement on the whole table and the weights used.
    #[staticmethod]
    fn write(agreement: Exact, params: Count<u128>) -> Self {
        Self(stat::Evidence::Write {
            agreement: agreement.0,
            params: params.0,
        })
    }

    /// P2: per-item bits on the shared report part of `m` items. `arm` and `search` are lists of
    /// `(bits, calls)`, search run r beside repeat r; `placebo` is a list of bits.
    #[staticmethod]
    fn repair(
        m: Count<usize>,
        start: Count<usize>,
        ceiling: Count<usize>,
        arm: Vec<(Vec<Bound<'_, PyAny>>, Count<u32>)>,
        search: Vec<(Vec<Bound<'_, PyAny>>, Count<u32>)>,
        placebo: Vec<Vec<Bound<'_, PyAny>>>,
    ) -> PyResult<Self> {
        let runs =
            |r: Vec<(Vec<Bound<'_, PyAny>>, Count<u32>)>| -> PyResult<Vec<(Vec<bool>, u32)>> {
                r.into_iter().map(|(b, c)| Ok((bits_in(b)?, c.0))).collect()
            };
        Ok(Self(stat::Evidence::Repair {
            m: m.0,
            start: start.0,
            ceiling: ceiling.0,
            arm: runs(arm)?,
            search: runs(search)?,
            placebo: placebo.into_iter().map(bits_in).collect::<PyResult<_>>()?,
        }))
    }

    /// P3: the outputs at every point of the table, before and after growth, each a list of
    /// exact numbers.
    #[staticmethod]
    fn grow(before: Vec<Vec<Exact>>, after: Vec<Vec<Exact>>) -> Self {
        Self(stat::Evidence::Grow {
            before: domain(before),
            after: domain(after),
        })
    }

    /// P4: the reading's agreement on the whole table, its size, and whether the symmetric copy
    /// reads the same.
    #[staticmethod]
    fn read(agreement: Exact, size: Count<u128>, same: bool) -> Self {
        Self(stat::Evidence::Read {
            agreement: agreement.0,
            size: size.0,
            same,
        })
    }

    /// P5: for each repeat, whether the final network differs from the start.
    #[staticmethod]
    fn healthy(changed: Vec<bool>) -> Self {
        Self(stat::Evidence::Healthy { changed })
    }

    /// P6: for each repeat, `(any right, kept right, chance)`, the chance the random pick's.
    #[staticmethod]
    fn choose(repeats: Vec<(bool, bool, Exact)>) -> Self {
        Self(stat::Evidence::Choose {
            repeats: repeats.into_iter().map(|(a, k, c)| (a, k, c.0)).collect(),
        })
    }
}

type Judged<'py> = (
    &'static str,
    Vec<(&'static str, String)>,
    Option<Bound<'py, PyTuple>>,
);

/// The verdict of `rule` on `evidence`, once its digest equals the one `recorded` before the run:
/// `(tag, unmet, figures)`, the tag `"success"`, `"partial"` or `"failed"`, the unmet conditions
/// as `(name, reason)`, and the figures: for P2 `(mean recovery, mean placebo recovery, mean
/// paired difference to random search, variance of that mean)`, for P6 `(kept right, repeats,
/// sum of the random pick's chances)`.
#[pyfunction]
fn stat_judge<'py>(
    py: Python<'py>,
    rule: &PySuccessRule,
    evidence: &PyEvidence,
    recorded: &str,
) -> PyResult<Judged<'py>> {
    judged(
        py,
        stat::judge(&rule.0, &evidence.0, recorded).map_err(refused)?,
    )
}

/// A verdict as `(tag, unmet, figures)`.
fn judged(py: Python<'_>, v: stat::Verdict) -> PyResult<Judged<'_>> {
    let figures = match v.figures {
        Some(values) => Some(PyTuple::new(
            py,
            values
                .iter()
                .map(|x| fraction(py, x))
                .collect::<PyResult<Vec<_>>>()?,
        )?),
        None => None,
    };
    Ok((v.tag, v.unmet, figures))
}

/// Whether the paired differences, one for each repeat, are above 0 by `k` standard errors of
/// their mean, run by run: mean > 0 and mean² > k² V. Equality is not above.
#[pyfunction]
fn stat_above(differences: Vec<Exact>, k: Exact) -> PyResult<bool> {
    let d: Vec<num::Rational> = differences.into_iter().map(|v| v.0).collect();
    stat::above(&d, &k.0).map_err(refused)
}

/// The gains of one `Run`, or their means over a list of runs.
#[pyfunction]
fn stat_gains(runs: &Bound<'_, PyAny>) -> PyResult<PyGains> {
    let runs: Vec<oracle::Run> = match runs.cast::<PyRun>() {
        Ok(one) => vec![one.get().0.clone()],
        Err(_) => runs
            .try_iter()?
            .map(|r| Ok(r?.cast::<PyRun>()?.get().0.clone()))
            .collect::<PyResult<_>>()?,
    };
    stat::gains(&runs).map(PyGains).map_err(refused)
}

/// The arm that leaves the network as it is.
/// Returns a `Run`, whose `final` is the network the host left in place.
#[pyfunction]
fn arm_no_edit(host: &PyHost, net: &PyNetwork) -> PyResult<PyRun> {
    let run = arm::no_edit(&mut host.host(), &net.0);
    run.map(PyRun).map_err(refused)
}

/// The reference repair: the healthy network, left in place.
/// Returns a `Run`, whose `final` is the network the host left in place.
#[pyfunction]
fn arm_reference(host: &PyHost, net: &PyNetwork, healthy: &PyNetwork) -> PyResult<PyRun> {
    let run = arm::reference(&mut host.host(), &net.0, &healthy.0);
    run.map(PyRun).map_err(refused)
}

/// The placebo: one random edit of `size` weights, from the stream `arm.placebo` of `seed`.
/// Returns a `Run`, whose `final` is the network the host left in place.
#[pyfunction]
#[pyo3(signature = (host, net, size, seed))]
fn arm_placebo(
    host: &PyHost,
    net: &PyNetwork,
    size: Count<usize>,
    seed: Count<u64>,
) -> PyResult<PyRun> {
    let run = arm::placebo(&mut host.host(), &net.0, size.0, seed::Seed(seed.0));
    run.map(PyRun).map_err(refused)
}

/// Random search under the host's budget: random edits of `size` weights of `net`, from the
/// stream `arm.search` of `seed`; the best proposed, and kept if the select part does not object.
/// Returns a `Run`, whose `final` is the network the host left in place.
#[pyfunction]
#[pyo3(signature = (host, net, size, seed))]
fn arm_random_search(
    host: &PyHost,
    net: &PyNetwork,
    size: Count<usize>,
    seed: Count<u64>,
) -> PyResult<PyRun> {
    let run = arm::random_search(&mut host.host(), &net.0, size.0, seed::Seed(seed.0));
    run.map(PyRun).map_err(refused)
}

/// The majority floor: the network that answers the aim part's commonest class everywhere.
/// Returns a `Run`, whose `final` is the network the host left in place.
#[pyfunction]
fn arm_majority(host: &PyHost, net: &PyNetwork) -> PyResult<PyRun> {
    let run = arm::majority(&mut host.host(), &net.0);
    run.map(PyRun).map_err(refused)
}

/// The trained arm: the start's architecture fitted by `steps` full-batch steps of size `rate` on
/// `labels` points of the aim part, drawn from the stream `arm.trained` of `seed`, the weights
/// rounded to 4 decimals. It spends no call; its price is in labels. `rate` is exact in either
/// mode, an `int` or a `Fraction`; a `float` is refused with `InexactRefused`.
/// Returns a `Run`, whose `final` is the network the host left in place.
#[pyfunction]
fn arm_trained(
    host: &PyHost,
    start: &PyNetwork,
    labels: Count<usize>,
    steps: Count<u32>,
    rate: Exact,
    seed: Count<u64>,
) -> PyResult<PyRun> {
    arm::trained(
        &mut host.host(),
        &start.0,
        labels.0,
        steps.0,
        &rate.0,
        seed::Seed(seed.0),
    )
    .map(PyRun)
    .map_err(refused)
}

/// The candidate to keep, by index: the one scoring highest on the host's select part, a tie
/// going to the lowest index; one that does not read or fails a free gate is never kept, and
/// `None` when none is left. It costs no call, and no score leaves the host.
#[pyfunction]
fn choose_pick(host: &PyHost, candidates: Vec<String>) -> PyResult<Option<usize>> {
    let candidates: Vec<gate::Candidate> = candidates
        .iter()
        .map(|c| gate::Candidate::read(c))
        .collect();
    choose::pick(&host.host(), &candidates).map_err(refused)
}

type Repaired<'py> = (Option<PyNetwork>, Option<Bound<'py, PyTuple>>);

/// A repair as Python: `(network, move)`, `(network, None)` for a network left as it is, or
/// `(None, None)`. A move is `("outputs", order)`, `("inputs", order)` or `("program", text)`.
fn repaired<'py>(py: Python<'py>, r: repair::Repair) -> PyResult<Repaired<'py>> {
    let Some((net, how)) = r else {
        return Ok((None, None));
    };
    let how = match how {
        None => None,
        Some(repair::Move::Outputs(o)) => Some(("outputs", o).into_pyobject(py)?),
        Some(repair::Move::Inputs(o)) => Some(("inputs", o).into_pyobject(py)?),
        Some(repair::Move::Program(t)) => Some(("program", t).into_pyobject(py)?),
    };
    Ok((Some(PyNetwork(net)), how))
}

/// The repair of a visible fault by structure: units with a common factor divided by it, and the
/// output biases set by the margin law, kept if the network then agrees with `spec` everywhere on
/// `domain`.
#[pyfunction]
fn repair_visible<'py>(
    py: Python<'py>,
    net: &PyNetwork,
    spec: &PyRuleList,
    domain: Vec<Vec<Exact>>,
) -> PyResult<Repaired<'py>> {
    let r = repair::visible(&net.0, &spec.0, &self::domain(domain)).map_err(refused)?;
    repaired(py, r)
}

/// The repair of an invisible fault by its class: the first transposition of two output rows,
/// then of two input columns, that agrees with `spec` everywhere on `domain`.
#[pyfunction]
fn repair_invisible<'py>(
    py: Python<'py>,
    net: &PyNetwork,
    spec: &PyRuleList,
    domain: Vec<Vec<Exact>>,
) -> PyResult<Repaired<'py>> {
    let r = repair::invisible(&net.0, &spec.0, &self::domain(domain)).map_err(refused)?;
    repaired(py, r)
}

/// The candidates of `invisible`, in its order: `[(network, move), ...]`.
#[pyfunction]
fn repair_invisible_candidates<'py>(
    py: Python<'py>,
    net: &PyNetwork,
) -> PyResult<Vec<(PyNetwork, Bound<'py, PyTuple>)>> {
    repair::invisible_candidates(&net.0)
        .map_err(refused)?
        .into_iter()
        .map(|(n, m)| {
            let (n, m) = repaired(py, Some((n, Some(m))))?;
            Ok((n.expect("a candidate"), m.expect("a move")))
        })
        .collect()
}

/// The repair guided by the structure reader's reading: a renaming of the outputs, then of the
/// inputs, that makes the reading the specification, kept if it agrees everywhere on `domain`.
#[pyfunction]
fn repair_from_reading<'py>(
    py: Python<'py>,
    net: &PyNetwork,
    spec: &PyRuleList,
    domain: Vec<Vec<Exact>>,
) -> PyResult<Repaired<'py>> {
    let r = repair::from_reading(&net.0, &spec.0, &self::domain(domain)).map_err(refused)?;
    repaired(py, r)
}

/// What a learning repair gives: `network`, the network learned; `edit`, the `Edit` from where
/// it began; `mistakes`, each `(pass, point, chosen)` in the order made; `passes`, the passes run;
/// and `converged`, whether the last made no mistake.
#[pyclass(frozen, eq, module = "fastwsp.search.repair", name = "Learned")]
#[derive(PartialEq)]
struct PyLearned(repair::Learned);

#[pymethods]
impl PyLearned {
    /// The network learned.
    #[getter]
    fn network(&self) -> PyNetwork {
        PyNetwork(self.0.network.clone())
    }

    /// The edit from the starting network to `network`.
    #[getter]
    fn edit(&self) -> PyEdit {
        PyEdit(self.0.edit.clone())
    }

    /// Every mistake as `(pass, point, chosen)`, in the order made.
    #[getter]
    fn mistakes(&self) -> Vec<(usize, usize, usize)> {
        self.0
            .mistakes
            .iter()
            .map(|m| (m.pass, m.point, m.chosen))
            .collect()
    }

    /// The passes over the points that were run.
    #[getter]
    fn passes(&self) -> usize {
        self.0.passes
    }

    /// Whether the last pass made no mistake.
    #[getter]
    fn converged(&self) -> bool {
        self.0.converged
    }

    fn __repr__(&self) -> String {
        format!(
            "Learned(mistakes={}, passes={}, converged={}, edit={} statements)",
            self.0.mistakes.len(),
            self.0.passes,
            if self.0.converged { "True" } else { "False" },
            self.0.edit.len()
        )
    }
}

/// The perceptron (Collins 2002, Figure 2) on `start`, one linear layer, over the labelled
/// `points` (each `(x, class)`), at most `passes` passes: at a mistake, the choice a tie to the
/// lowest class, `x` and 1 move from the chosen class's row and bias to the point's own.
#[pyfunction]
fn repair_perceptron(
    start: &PyNetwork,
    points: Vec<(Vec<Exact>, Count<usize>)>,
    passes: Count<usize>,
) -> PyResult<PyLearned> {
    repair::perceptron(&start.0, &labelled(points), passes.0)
        .map(PyLearned)
        .map_err(refused)
}

/// The averaged perceptron (Collins 2002, §2.5): the run `perceptron` makes from the same
/// arguments, its network each weight and bias's exact mean over every point of every pass, a run
/// that converges early holding its last weights through the passes it does not run.
#[pyfunction]
fn repair_averaged_perceptron(
    start: &PyNetwork,
    points: Vec<(Vec<Exact>, Count<usize>)>,
    passes: Count<usize>,
) -> PyResult<PyLearned> {
    repair::averaged_perceptron(&start.0, &labelled(points), passes.0)
        .map(PyLearned)
        .map_err(refused)
}

/// Winnow (Littlestone 1988) over `points` of 0 and 1 with a class 0 or 1, the weights all 1 at
/// first, choosing 1 where the sum passes `theta`: `variant` `"eliminate"` (WINNOW1) or `"demote"`
/// (WINNOW2), the weights multiplied or divided by `alpha`, at most `passes` passes. The network
/// is `[0, s − theta]`, read by `decide`.
#[pyfunction]
fn repair_winnow(
    points: Vec<(Vec<Exact>, Count<usize>)>,
    alpha: Exact,
    theta: Exact,
    variant: &str,
    passes: Count<usize>,
) -> PyResult<PyLearned> {
    let variant = chosen::<repair::Winnow>(variant)?;
    repair::winnow(&labelled(points), alpha.0, theta.0, variant, passes.0)
        .map(PyLearned)
        .map_err(refused)
}

/// SHA-256 of `data`, in lowercase hex: the hash the ledger chains with, implemented in the crate.
#[pyfunction]
fn ledger_sha256(data: &[u8]) -> String {
    ledger::hex(&ledger::sha256(data))
}

/// A ledger passing through: `append(kind, fields, streams="-")` and `end()` each give the
/// record's bytes for the caller to keep where it likes, and the chain keeps only `head`, `count`
/// and `ended`. The bytes it gives, joined, are a `Ledger`'s `bytes()` for the same records.
/// `Chain.resume(head, count)` goes on from a chain's own head and count.
#[pyclass(frozen, module = "fastwsp.measure.ledger", name = "Chain")]
struct PyChain(std::sync::Mutex<ledger::Chain>);

impl PyChain {
    fn get(&self) -> std::sync::MutexGuard<'_, ledger::Chain> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

#[pymethods]
impl PyChain {
    #[new]
    fn new() -> Self {
        Self(std::sync::Mutex::new(ledger::Chain::new()))
    }

    /// A chain that goes on from `count` records whose last has the hash `head`. Refused with
    /// `OutsideDomain`: a head that is not 64 lowercase hex digits, and a count of 0 with a head
    /// that is not 64 zeros, or the reverse.
    #[staticmethod]
    fn resume(head: &str, count: Count<usize>) -> PyResult<Self> {
        ledger::Chain::resume(head, count.0)
            .map(|c| Self(std::sync::Mutex::new(c)))
            .map_err(refused)
    }

    /// Chains a record of `kind` with `fields`, a list of `(name, value)` strings, and gives its
    /// bytes. Refused as `Ledger.append` refuses.
    #[pyo3(signature = (kind, fields, streams = "-"))]
    fn append<'py>(
        &self,
        py: Python<'py>,
        kind: &str,
        fields: Vec<(String, String)>,
        streams: &str,
    ) -> PyResult<Bound<'py, PyBytes>> {
        let mut record = ledger::Record::new(kind, streams, &[]);
        record.fields = fields;
        let appended = self.get().append(&record);
        appended.map(|b| PyBytes::new(py, &b)).map_err(refused)
    }

    /// Ends the chain with the record `end` and gives its bytes.
    fn end<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyBytes>> {
        let ended = self.get().end();
        ended.map(|b| PyBytes::new(py, &b)).map_err(refused)
    }

    #[getter]
    fn head(&self) -> String {
        self.get().head().to_string()
    }

    #[getter]
    fn count(&self) -> usize {
        self.get().count()
    }

    #[getter]
    fn ended(&self) -> bool {
        self.get().ended()
    }

    fn __repr__(&self) -> String {
        let c = self.get();
        format!(
            "Chain({} records, head {}{})",
            c.count(),
            c.head(),
            if c.ended() { ", ended" } else { "" }
        )
    }
}

/// An append-only chain of records: `append(kind, fields, streams="-")`, `end()`, `records`
/// (a list of `bytes`), `head` and `bytes()`.
#[pyclass(frozen, module = "fastwsp.measure.ledger", name = "Ledger")]
struct PyLedger(std::sync::Mutex<ledger::Ledger>);

impl PyLedger {
    fn of(l: ledger::Ledger) -> Self {
        Self(std::sync::Mutex::new(l))
    }

    fn get(&self) -> std::sync::MutexGuard<'_, ledger::Ledger> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

#[pymethods]
impl PyLedger {
    #[new]
    fn new() -> Self {
        Self::of(ledger::Ledger::new())
    }

    /// Appends a record of `kind` with `fields`, a list of `(name, value)` strings, chained to
    /// the record before.
    #[pyo3(signature = (kind, fields, streams = "-"))]
    fn append(&self, kind: &str, fields: Vec<(String, String)>, streams: &str) -> PyResult<()> {
        let mut record = ledger::Record::new(kind, streams, &[]);
        record.fields = fields;
        let appended = self.get().append(&record);
        appended.map_err(refused)
    }

    /// Ends the ledger with the record `end`.
    fn end(&self) -> PyResult<()> {
        let ended = self.get().end();
        ended.map_err(refused)
    }

    #[getter]
    fn records<'py>(&self, py: Python<'py>) -> Vec<Bound<'py, PyBytes>> {
        self.get()
            .records()
            .iter()
            .map(|r| PyBytes::new(py, r))
            .collect()
    }

    #[getter]
    fn head(&self) -> String {
        self.get().head()
    }

    /// Every record's bytes, one after another.
    fn bytes<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &self.get().bytes())
    }

    fn __len__(&self) -> usize {
        self.get().records().len()
    }

    fn __repr__(&self) -> String {
        let l = self.get();
        format!("Ledger({} records, head {})", l.records().len(), l.head())
    }
}

/// An oracle session that records itself in a ledger: `evaluate(answer)` and `report(answer)` as
/// the oracle answers them, `ledger` so far, and `finish()`, which ends and returns the ledger.
/// `mode` is `"exact"` when none is given.
#[pyclass(frozen, module = "fastwsp.measure.ledger", name = "Session")]
struct PySession(std::sync::Mutex<Option<ledger::Session>>);

impl PySession {
    fn with<T>(&self, f: impl FnOnce(&mut ledger::Session) -> T) -> PyResult<T> {
        let mut guard = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        match guard.as_mut() {
            Some(s) => Ok(f(s)),
            None => Err(refused(fastwsp::Error::OutsideDomain {
                operation: "a session",
                reason: "the session has finished".into(),
            })),
        }
    }
}

#[pymethods]
impl PySession {
    #[new]
    #[pyo3(signature = (task, seed, budget, batch = None, mode = None, rule = None, view = None, before = None))]
    #[allow(clippy::too_many_arguments)]
    fn new(
        task: &str,
        seed: Count<u64>,
        budget: &PyBudget,
        batch: Option<&PyBatch>,
        mode: Option<&str>,
        rule: Option<&PySuccessRule>,
        view: Option<String>,
        before: Option<Count<u64>>,
    ) -> PyResult<Self> {
        let mode: net::Mode = mode.unwrap_or("exact").parse().map_err(refused)?;
        let (seed, batch) = (seed::Seed(seed.0), batch.map(|b| b.0));
        let declared = ledger::Declared {
            rule: rule.map(|r| r.0.clone()),
            view,
            before: before.map(|b| b.0),
        };
        ledger::Session::declared(task, seed, budget.0, batch, mode, &declared)
            .map(|s| Self(std::sync::Mutex::new(Some(s))))
            .map_err(refused)
    }

    /// Scores the answer (a text) on the aim part and records it: `(score, failed)` as
    /// `Aim.evaluate` gives it, or its refusal, raised after it is recorded.
    fn evaluate<'py>(
        &self,
        py: Python<'py>,
        answer: &str,
    ) -> PyResult<(Option<Bound<'py, PyAny>>, Vec<&'static str>)> {
        let (score, failed) = self.with(|s| s.evaluate(answer))?.map_err(refused)?;
        let score = score.map(|s| fraction(py, &s)).transpose()?;
        Ok((score, failed.into_iter().map(gate::Gate::name).collect()))
    }

    /// Offers the answer (a text) for a call: its gates, its place in the budget and its batch
    /// are fixed now, in offer order, and its record waits for `commit`.
    fn offer(&self, answer: &str) -> PyResult<PyTicket> {
        self.with(|s| PyTicket::of(s.offer(answer)))
    }

    /// The answer to an offered call, `(score, failed)` as `evaluate` gives it, or its refusal
    /// raised. It changes nothing, and the ticket keeps the answer for its commit.
    fn score<'py>(
        &self,
        py: Python<'py>,
        ticket: &PyTicket,
    ) -> PyResult<(Option<Bound<'py, PyAny>>, Vec<&'static str>)> {
        let result = self.with(|s| ticket.answer(|t| s.score(t)))?;
        evaluated(py, &result)
    }

    /// Commits an offered call with the answer its ticket keeps, scoring it now if it was never
    /// scored, and chains every record that no longer waits, in offer order: how many it chained.
    /// A ticket that is not an offer of this session waiting for its answer raises
    /// `OutsideDomain`.
    fn commit(&self, ticket: &PyTicket) -> PyResult<usize> {
        self.with(|s| {
            let result = ticket.answer(|t| s.score(t));
            s.commit(&ticket.ticket, result)
        })?
        .map_err(refused)
    }

    /// Reads the report part for the answer (a text) and records it.
    fn report<'py>(&self, py: Python<'py>, answer: &str) -> PyResult<Bound<'py, PyAny>> {
        let score = self.with(|s| s.report(answer))?.map_err(refused)?;
        fraction(py, &score)
    }

    /// The ledger so far, as a copy.
    #[getter]
    fn ledger(&self) -> PyResult<PyLedger> {
        self.with(|s| PyLedger::of(s.ledger().clone()))
    }

    /// Ends the session and returns its ledger. The session cannot be used after.
    fn finish(&self) -> PyResult<PyLedger> {
        let mut guard = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard
            .take()
            .map(|s| PyLedger::of(s.finish()))
            .ok_or_else(|| {
                refused(fastwsp::Error::OutsideDomain {
                    operation: "a session",
                    reason: "the session has finished".into(),
                })
            })
    }
}

/// Replays a session's records (a list of `bytes`): `None` when every byte is reproduced, else
/// `(record, field)` for the first field that differs, or `("end", None)` when there is no end.
#[pyfunction]
fn ledger_replay(py: Python<'_>, records: Vec<Vec<u8>>) -> PyResult<Option<Bound<'_, PyTuple>>> {
    Ok(match ledger::replay(&records) {
        None => None,
        Some(ledger::Divergence::At { record, field }) => Some((record, field).into_pyobject(py)?),
        Some(ledger::Divergence::NoEnd) => Some(("end", py.None()).into_pyobject(py)?),
    })
}

/// The first record whose `prev` is not the hash of the record before it, or `None`.
#[pyfunction]
fn ledger_first_break(records: Vec<Vec<u8>>) -> Option<usize> {
    ledger::first_break(&records)
}

/// The name of every `fastwsp::Error` variant: one Python exception each.
#[pyfunction]
fn error_names() -> Vec<&'static str> {
    fastwsp::Error::NAMES.to_vec()
}

#[pymodule]
fn _fastwsp(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let py = m.py();
    m.add("__version__", fastwsp::VERSION)?;
    // The profile the module was built with: a release build runs with debug assertions off.
    // Every wheel CI publishes is a release build, and tests/test_layout.py holds it to that.
    m.add(
        "__profile__",
        if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        },
    )?;
    m.add("Refused", py.get_type::<Refused>())?;
    m.add("GrammarError", py.get_type::<GrammarError>())?;
    m.add("BudgetSpent", py.get_type::<BudgetSpent>())?;
    m.add("ReportRead", py.get_type::<ReportRead>())?;
    m.add("InexactRefused", py.get_type::<InexactRefused>())?;
    m.add("Overflow", py.get_type::<Overflow>())?;
    m.add("OutsideDomain", py.get_type::<OutsideDomain>())?;
    m.add("num_Rational", py.get_type::<PyRational>())?;
    m.add("num_Interval", py.get_type::<PyInterval>())?;
    m.add_function(wrap_pyfunction!(num_float_error, m)?)?;
    m.add_function(wrap_pyfunction!(num_log2_fixed, m)?)?;
    m.add_function(wrap_pyfunction!(num_cos_fixed, m)?)?;
    m.add_function(wrap_pyfunction!(count_params, m)?)?;
    m.add_function(wrap_pyfunction!(count_edit_size, m)?)?;
    m.add_function(wrap_pyfunction!(count_edit_share, m)?)?;
    m.add_function(wrap_pyfunction!(edit_project_out, m)?)?;
    m.add_function(wrap_pyfunction!(table_tabulate, m)?)?;
    m.add_function(wrap_pyfunction!(table_same_function, m)?)?;
    m.add_function(wrap_pyfunction!(table_support, m)?)?;
    m.add("table_AgreementFold", py.get_type::<PyAgreementFold>())?;
    m.add("table_SupportFold", py.get_type::<PySupportFold>())?;
    m.add_function(wrap_pyfunction!(table_agreement, m)?)?;
    m.add_function(wrap_pyfunction!(table_majority_floor, m)?)?;
    m.add_function(wrap_pyfunction!(sym_permute, m)?)?;
    m.add_function(wrap_pyfunction!(sym_rescale, m)?)?;
    m.add_function(wrap_pyfunction!(sym_flip, m)?)?;
    m.add_function(wrap_pyfunction!(sym_canonical, m)?)?;
    m.add_function(wrap_pyfunction!(sym_symmetric_copy, m)?)?;
    m.add_function(wrap_pyfunction!(count_compiled_size, m)?)?;
    m.add_function(wrap_pyfunction!(count_signature, m)?)?;
    m.add_function(wrap_pyfunction!(count_rounding_shift, m)?)?;
    m.add_function(wrap_pyfunction!(build_step, m)?)?;
    m.add_function(wrap_pyfunction!(build_conj, m)?)?;
    m.add_function(wrap_pyfunction!(build_disj, m)?)?;
    m.add_function(wrap_pyfunction!(build_neg, m)?)?;
    m.add_function(wrap_pyfunction!(build_xor, m)?)?;
    m.add_function(wrap_pyfunction!(build_parity, m)?)?;
    m.add_function(wrap_pyfunction!(build_priority, m)?)?;
    m.add_function(wrap_pyfunction!(build_priority_layer, m)?)?;
    m.add_function(wrap_pyfunction!(build_compile_rules, m)?)?;
    m.add_function(wrap_pyfunction!(build_curve, m)?)?;
    m.add_function(wrap_pyfunction!(build_soft_step, m)?)?;
    m.add_function(wrap_pyfunction!(build_compile_symmetric, m)?)?;
    m.add_function(wrap_pyfunction!(build_compile_truth_table, m)?)?;
    m.add_function(wrap_pyfunction!(grow_add_silent_unit, m)?)?;
    m.add_function(wrap_pyfunction!(grow_add_silent_input, m)?)?;
    m.add_function(wrap_pyfunction!(grow_split_unit, m)?)?;
    m.add_function(wrap_pyfunction!(grow_add_identity_layer, m)?)?;
    m.add_function(wrap_pyfunction!(grow_add_near_identity_layer, m)?)?;
    m.add_function(wrap_pyfunction!(bound_interval, m)?)?;
    m.add_function(wrap_pyfunction!(bound_unit_status, m)?)?;
    m.add_function(wrap_pyfunction!(bound_linear, m)?)?;
    m.add_function(wrap_pyfunction!(bound_decision_safe, m)?)?;
    m.add_function(wrap_pyfunction!(bound_complete, m)?)?;
    m.add_function(wrap_pyfunction!(bound_query, m)?)?;
    m.add_function(wrap_pyfunction!(bound_verify, m)?)?;
    m.add_function(wrap_pyfunction!(shrink_drop_unheard, m)?)?;
    m.add_function(wrap_pyfunction!(shrink_drop_unheard_input, m)?)?;
    m.add_function(wrap_pyfunction!(shrink_merge_duplicates, m)?)?;
    m.add_function(wrap_pyfunction!(shrink_drop_identity_layers, m)?)?;
    m.add_function(wrap_pyfunction!(shrink_drop_dead, m)?)?;
    m.add_function(wrap_pyfunction!(gate_check, m)?)?;
    m.add_function(wrap_pyfunction!(gate_spot_check, m)?)?;
    m.add_function(wrap_pyfunction!(data_from_rule, m)?)?;
    m.add_function(wrap_pyfunction!(data_check_every_draw, m)?)?;
    m.add_function(wrap_pyfunction!(data_relabel_twin, m)?)?;
    m.add_function(wrap_pyfunction!(data_feature_twin, m)?)?;
    m.add_function(wrap_pyfunction!(data_split, m)?)?;
    m.add_function(wrap_pyfunction!(data_from_points, m)?)?;
    m.add_function(wrap_pyfunction!(data_split_given, m)?)?;
    m.add_function(wrap_pyfunction!(fault_plant, m)?)?;
    m.add_function(wrap_pyfunction!(fault_is_invisible, m)?)?;
    m.add("data_Table", py.get_type::<PyTable>())?;
    m.add("data_Split", py.get_type::<PySplit>())?;
    m.add("data_Draws", py.get_type::<PyDraws>())?;
    m.add("data_Observed", py.get_type::<PyObserved>())?;
    m.add("data_ObservedFold", py.get_type::<PyObservedFold>())?;
    m.add("data_NaiveBayesFold", py.get_type::<PyNaiveBayesFold>())?;
    m.add("data_Lookup", py.get_type::<PyLookup>())?;
    m.add("data_SplitGiven", py.get_type::<PySplitGiven>())?;
    m.add_function(wrap_pyfunction!(read_grade, m)?)?;
    m.add_function(wrap_pyfunction!(read_by_structure, m)?)?;
    m.add_function(wrap_pyfunction!(read_by_position, m)?)?;
    m.add_function(wrap_pyfunction!(read_general, m)?)?;
    m.add_function(wrap_pyfunction!(read_smallest, m)?)?;
    m.add("read_RuleList", py.get_type::<PyRuleList>())?;
    m.add("oracle_Budget", py.get_type::<PyBudget>())?;
    m.add("oracle_Batch", py.get_type::<PyBatch>())?;
    m.add("oracle_Host", py.get_type::<PyHost>())?;
    m.add("oracle_Aim", py.get_type::<PyAim>())?;
    m.add_function(wrap_pyfunction!(oracle_rescore_exact, m)?)?;
    m.add_function(wrap_pyfunction!(stat_se, m)?)?;
    m.add_function(wrap_pyfunction!(stat_se_variance, m)?)?;
    m.add_function(wrap_pyfunction!(stat_se_paired, m)?)?;
    m.add_function(wrap_pyfunction!(stat_se_paired_variance, m)?)?;
    m.add_function(wrap_pyfunction!(stat_selection_gain, m)?)?;
    m.add_function(wrap_pyfunction!(stat_offer, m)?)?;
    m.add_function(wrap_pyfunction!(stat_random_pick, m)?)?;
    m.add_function(wrap_pyfunction!(stat_random_pick_cases, m)?)?;
    m.add_function(wrap_pyfunction!(stat_width, m)?)?;
    m.add_function(wrap_pyfunction!(stat_depth, m)?)?;
    m.add("oracle_Run", py.get_type::<PyRun>())?;
    m.add("oracle_Ticket", py.get_type::<PyTicket>())?;
    m.add("stat_Gains", py.get_type::<PyGains>())?;
    m.add("stat_Selective", py.get_type::<PySelective>())?;
    m.add_function(wrap_pyfunction!(stat_selective, m)?)?;
    m.add_function(wrap_pyfunction!(stat_selective_paired, m)?)?;
    m.add("stat_Reply", py.get_type::<PyReply>())?;
    m.add_function(wrap_pyfunction!(stat_reply, m)?)?;
    m.add("stat_SelectiveLean", py.get_type::<PySelectiveLean>())?;
    m.add(
        "stat_SelectiveLeanFold",
        py.get_type::<PySelectiveLeanFold>(),
    )?;
    m.add("stat_SelectiveFold", py.get_type::<PySelectiveFold>())?;
    m.add(
        "stat_SelectivePairedFold",
        py.get_type::<PySelectivePairedFold>(),
    )?;
    m.add_function(wrap_pyfunction!(stat_selective_lean, m)?)?;
    m.add(
        "stat_SelectiveLeanPaired",
        py.get_type::<PySelectiveLeanPaired>(),
    )?;
    m.add_function(wrap_pyfunction!(stat_selective_lean_paired, m)?)?;
    m.add("stat_TwoWay", py.get_type::<PyTwoWay>())?;
    m.add("stat_TwoWayFold", py.get_type::<PyTwoWayFold>())?;
    m.add_function(wrap_pyfunction!(stat_two_way, m)?)?;
    m.add("stat_InterCoder", py.get_type::<PyInterCoder>())?;
    m.add("stat_InterCoderFold", py.get_type::<PyInterCoderFold>())?;
    m.add_function(wrap_pyfunction!(stat_inter_coder, m)?)?;
    m.add("stat_SegmentProbes", py.get_type::<PySegmentProbes>())?;
    m.add_function(wrap_pyfunction!(stat_segment_probes, m)?)?;
    m.add("stat_InformationGain", py.get_type::<PyInformationGain>())?;
    m.add("stat_Choice", py.get_type::<PyChoice>())?;
    m.add("stat_ChoiceFold", py.get_type::<PyChoiceFold>())?;
    m.add_function(wrap_pyfunction!(stat_information_gain, m)?)?;
    m.add_function(wrap_pyfunction!(stat_split_gain, m)?)?;
    m.add_function(wrap_pyfunction!(stat_choose, m)?)?;
    m.add("stat_McNemar", py.get_type::<PyMcNemar>())?;
    m.add_function(wrap_pyfunction!(stat_mcnemar, m)?)?;
    m.add("stat_Permutations", py.get_type::<PyPermutations>())?;
    m.add("stat_PValue", py.get_type::<PyPValue>())?;
    m.add("stat_SuccessRule", py.get_type::<PySuccessRule>())?;
    m.add("stat_Evidence", py.get_type::<PyEvidence>())?;
    m.add_function(wrap_pyfunction!(stat_gains, m)?)?;
    m.add_function(wrap_pyfunction!(stat_judge, m)?)?;
    m.add_function(wrap_pyfunction!(stat_above, m)?)?;
    m.add_function(wrap_pyfunction!(arm_no_edit, m)?)?;
    m.add_function(wrap_pyfunction!(arm_reference, m)?)?;
    m.add_function(wrap_pyfunction!(arm_placebo, m)?)?;
    m.add_function(wrap_pyfunction!(arm_random_search, m)?)?;
    m.add_function(wrap_pyfunction!(arm_majority, m)?)?;
    m.add_function(wrap_pyfunction!(arm_trained, m)?)?;
    m.add_function(wrap_pyfunction!(choose_pick, m)?)?;
    m.add("task_Task", py.get_type::<PyTask>())?;
    m.add("build_Recipe", py.get_type::<PyRecipe>())?;
    m.add_function(wrap_pyfunction!(build_realize, m)?)?;
    m.add("protocol_Record", py.get_type::<PyProtocolRecord>())?;
    m.add_function(wrap_pyfunction!(protocol_order, m)?)?;
    m.add_function(wrap_pyfunction!(protocol_replay, m)?)?;
    m.add("protocol_Plan", py.get_type::<PyPlan>())?;
    m.add_function(wrap_pyfunction!(protocol_plan, m)?)?;
    m.add_function(wrap_pyfunction!(protocol_judge, m)?)?;
    m.add("socket_Outcome", py.get_type::<PySocketOutcome>())?;
    m.add("socket_Readings", py.get_type::<PyReadings>())?;
    m.add("socket_Session", py.get_type::<PySocketSession>())?;
    m.add("socket_Reader", py.get_type::<PyReader>())?;
    m.add_function(wrap_pyfunction!(repair_visible, m)?)?;
    m.add_function(wrap_pyfunction!(repair_invisible, m)?)?;
    m.add_function(wrap_pyfunction!(repair_invisible_candidates, m)?)?;
    m.add_function(wrap_pyfunction!(repair_from_reading, m)?)?;
    m.add_function(wrap_pyfunction!(repair_perceptron, m)?)?;
    m.add_function(wrap_pyfunction!(repair_averaged_perceptron, m)?)?;
    m.add_function(wrap_pyfunction!(repair_winnow, m)?)?;
    m.add("repair_Learned", py.get_type::<PyLearned>())?;
    m.add_function(wrap_pyfunction!(ledger_sha256, m)?)?;
    m.add_function(wrap_pyfunction!(ledger_replay, m)?)?;
    m.add_function(wrap_pyfunction!(ledger_first_break, m)?)?;
    m.add("ledger_Chain", py.get_type::<PyChain>())?;
    m.add("ledger_Ledger", py.get_type::<PyLedger>())?;
    m.add("ledger_Session", py.get_type::<PySession>())?;
    m.add("net_Network", py.get_type::<PyNetwork>())?;
    m.add("seed_Seed", py.get_type::<PySeed>())?;
    m.add("block_Block", py.get_type::<PyBlock>())?;
    m.add("lex_Splitter", py.get_type::<PySplitter>())?;
    m.add("lex_Pieces", py.get_type::<PyPieces>())?;
    m.add("lex_SuffixRules", py.get_type::<PySuffixRules>())?;
    m.add("lex_TermMap", py.get_type::<PyTermMap>())?;
    m.add("lex_Vocabulary", py.get_type::<PyVocabulary>())?;
    m.add_function(wrap_pyfunction!(lex_hashed_counts, m)?)?;
    m.add_function(wrap_pyfunction!(lex_fnv1a64, m)?)?;
    m.add_function(wrap_pyfunction!(lex_block_scores, m)?)?;
    m.add_function(wrap_pyfunction!(lex_tile, m)?)?;
    m.add("lex_Tiling", py.get_type::<PyTiling>())?;
    m.add("lex_PunktFold", py.get_type::<PyPunktFold>())?;
    m.add("lex_PunktTypes", py.get_type::<PyPunktTypes>())?;
    m.add("lex_PunktType", py.get_type::<PyPunktType>())?;
    m.add_function(wrap_pyfunction!(lex_punkt_types, m)?)?;
    m.add("lex_LogLikelihood", py.get_type::<PyLogLikelihood>())?;
    m.add_function(wrap_pyfunction!(lex_log_likelihood, m)?)?;
    m.add_function(wrap_pyfunction!(lex_pair_likelihood, m)?)?;
    m.add("lex_PunktContextFold", py.get_type::<PyPunktContextFold>())?;
    m.add("lex_PunktContext", py.get_type::<PyPunktContext>())?;
    m.add("lex_PunktMark", py.get_type::<PyPunktMark>())?;
    m.add_function(wrap_pyfunction!(lex_punkt_marks, m)?)?;
    m.add("vec_Int8Vectors", py.get_type::<PyInt8Vectors>())?;
    m.add_function(wrap_pyfunction!(lp_maximize, m)?)?;
    m.add_function(wrap_pyfunction!(lp_verify, m)?)?;
    m.add("graph_Rows", py.get_type::<PyRows>())?;
    m.add("graph_Propagated", py.get_type::<PyPropagated>())?;
    m.add_function(wrap_pyfunction!(graph_propagate, m)?)?;
    m.add("bits_Bits", py.get_type::<PyBits>())?;
    m.add("rank_Collection", py.get_type::<PyCollection>())?;
    m.add_function(wrap_pyfunction!(rank_pagerank, m)?)?;
    m.add_function(wrap_pyfunction!(rank_precision_at_k, m)?)?;
    m.add("rank_AveragePrecision", py.get_type::<PyAveragePrecision>())?;
    m.add_function(wrap_pyfunction!(rank_average_precision, m)?)?;
    m.add_function(wrap_pyfunction!(rank_cumulated_gain, m)?)?;
    m.add_function(wrap_pyfunction!(rank_discounted_cumulated_gain, m)?)?;
    m.add_function(wrap_pyfunction!(rank_normalized_cumulated_gain, m)?)?;
    m.add_function(wrap_pyfunction!(
        rank_normalized_discounted_cumulated_gain,
        m
    )?)?;
    m.add("rank_PageRank", py.get_type::<PyPageRank>())?;
    m.add("net_Address", py.get_type::<PyAddress>())?;
    m.add_function(wrap_pyfunction!(net_forward, m)?)?;
    m.add_function(wrap_pyfunction!(net_decide, m)?)?;
    m.add_function(wrap_pyfunction!(net_decide_or_abstain, m)?)?;
    m.add_function(wrap_pyfunction!(net_decide_or_abstain_among, m)?)?;
    m.add_function(wrap_pyfunction!(net_scaled, m)?)?;
    m.add("net_Scaled", py.get_type::<PyScaled>())?;
    m.add_function(wrap_pyfunction!(text_parse, m)?)?;
    m.add_function(wrap_pyfunction!(text_render, m)?)?;
    m.add_function(wrap_pyfunction!(text_length, m)?)?;
    m.add("edit_Edit", py.get_type::<PyEdit>())?;
    m.add_function(wrap_pyfunction!(edit_apply, m)?)?;
    m.add_function(wrap_pyfunction!(edit_diff, m)?)?;
    m.add_class::<PyCapability>()?;
    m.add_class::<PyStratum>()?;
    m.add_class::<PyBand>()?;
    m.add_class::<PyCheckGroup>()?;
    m.add("registry_Capability", py.get_type::<PyCapability>())?;
    m.add("registry_Stratum", py.get_type::<PyStratum>())?;
    m.add("registry_Band", py.get_type::<PyBand>())?;
    m.add("registry_CheckGroup", py.get_type::<PyCheckGroup>())?;
    m.add_function(wrap_pyfunction!(registry_capabilities, m)?)?;
    m.add_function(wrap_pyfunction!(registry_strata, m)?)?;
    m.add_function(wrap_pyfunction!(registry_bands, m)?)?;
    m.add_function(wrap_pyfunction!(registry_conformance, m)?)?;
    m.add_function(wrap_pyfunction!(error_names, m)?)?;
    align::register(m)?;
    span::register(m)?;
    lp_strict::register(m)?;
    bytes::register(m)?;
    scan::register(m)?;
    pick::register(m)?;
    tally::register(m)?;
    wide::register(m)?;
    token::register(m)?;
    logic::register(m)?;
    infer::register(m)?;
    score::register(m)?;
    graph_parts::register(m)?;
    sample::register(m)?;
    fact::register(m)?;
    rank_match::register(m)?;
    bayes_prefix::register(m)?;
    pattern::register(m)?;
    ledger_claim::register(m)?;
    ledger_supersede::register(m)?;
    ledger_exposure::register(m)?;
    stat_coders::register(m)?;
    stat_block::register(m)?;
    vec_int16::register(m)?;
    vec_space::register(m)?;
    num_shown::register(m)?;
    num_exp::register(m)?;
    seed_draw::register(m)?;
    assign::register(m)?;
    concept::register(m)?;
    Ok(())
}
