//! The binary module `corewsp._corewsp`: it carries calls into the `corewsp` crate and does no
//! work of its own.
//!
//! The carrier contract:
//! - a `#[pyfunction]` body is one call to one `corewsp::` path, plus conversions;
//! - a flat name is `<module>_<name>`, and a Python file re-exports it as `<name>`;
//! - every `corewsp::Error` variant is an exception of the same name, a subclass of `Refused`.

use corewsp::ground::{edit, net, num, text};
use corewsp::law::count;
use corewsp::registry;
use pyo3::basic::CompareOp;
use pyo3::create_exception;
use pyo3::exceptions::PyException;
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyInt};

create_exception!(
    corewsp,
    Refused,
    PyException,
    "corewsp refused an input or a request. Each subclass names what was refused."
);
create_exception!(
    corewsp,
    GrammarError,
    Refused,
    "A text did not read under the one grammar."
);
create_exception!(
    corewsp,
    GateFailed,
    Refused,
    "A candidate failed one of the validity gates."
);
create_exception!(
    corewsp,
    BudgetSpent,
    Refused,
    "The oracle's budget is spent."
);
create_exception!(
    corewsp,
    ReportRead,
    Refused,
    "The report part was asked for a second time."
);
create_exception!(
    corewsp,
    InexactRefused,
    Refused,
    "Exact mode was asked for something it cannot compute exactly."
);
create_exception!(
    corewsp,
    Overflow,
    Refused,
    "An exact integer operation would overflow."
);
create_exception!(
    corewsp,
    OutsideDomain,
    Refused,
    "An input lies outside the domain of the operation."
);

/// A `corewsp::Error` as the Python exception of the same name, its fields as attributes:
/// `GrammarError.errors` lists `(line, reason)` pairs; `OutsideDomain` has `operation` and
/// `reason`; `Overflow` and `InexactRefused` have `operation`.
fn refused(e: corewsp::Error) -> PyErr {
    let message = e.to_string();
    let err = match e.name() {
        "GrammarError" => GrammarError::new_err(message),
        "GateFailed" => GateFailed::new_err(message),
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
            corewsp::Error::GrammarError { errors } => value.setattr("errors", errors),
            corewsp::Error::OutsideDomain { operation, reason } => value
                .setattr("operation", operation)
                .and_then(|()| value.setattr("reason", reason)),
            corewsp::Error::Overflow { operation }
            | corewsp::Error::InexactRefused { operation } => value.setattr("operation", operation),
            _ => Ok(()),
        };
        set.map(|()| err).unwrap_or_else(|e| e)
    })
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

/// A layer width: a Python `int` of at least 1 (a `bool` is not a width). Anything else is
/// refused as `OutsideDomain`, and a width past 64 bits as `Overflow`, never as a builtin error.
struct Width(u64);

impl<'py> FromPyObject<'_, 'py> for Width {
    type Error = PyErr;

    fn extract(ob: pyo3::Borrowed<'_, 'py, PyAny>) -> PyResult<Self> {
        let outside = |reason: String| {
            refused(corewsp::Error::OutsideDomain {
                operation: "a width",
                reason,
            })
        };
        if ob.is_instance_of::<PyBool>() || !ob.is_instance_of::<PyInt>() {
            return Err(outside(format!(
                "{} is not a whole number of units",
                ob.repr()?
            )));
        }
        if ob.lt(1)? {
            return Err(outside(format!(
                "{} is not a width; a width is at least 1",
                ob.repr()?
            )));
        }
        ob.extract::<u64>().map(Width).map_err(|_| {
            refused(corewsp::Error::Overflow {
                operation: "a width",
            })
        })
    }
}

fn to_widths(ws: Vec<Width>) -> Vec<u64> {
    ws.into_iter().map(|w| w.0).collect()
}

/// A Python number read as an exact rational: a `Rational`, an `int`, or any object with integer
/// `numerator` and `denominator`, such as `fractions.Fraction`.
struct Exact(num::Rational);

impl<'py> FromPyObject<'_, 'py> for Exact {
    type Error = PyErr;

    fn extract(ob: pyo3::Borrowed<'_, 'py, PyAny>) -> PyResult<Self> {
        if let Ok(r) = ob.cast::<PyRational>() {
            return Ok(Exact(r.get().0));
        }
        let n: i128 = ob.getattr("numerator")?.extract()?;
        let d: i128 = ob.getattr("denominator")?.extract()?;
        num::Rational::new(n, d).map(Exact).map_err(refused)
    }
}

/// An exact rational: a numerator and a positive denominator, always reduced. Arithmetic is exact;
/// overflow and division by zero are refused, never approximated.
#[pyclass(frozen, module = "corewsp.ground.num", name = "Rational")]
struct PyRational(num::Rational);

#[pymethods]
impl PyRational {
    #[new]
    #[pyo3(signature = (numerator, denominator = 1))]
    fn new(numerator: i128, denominator: i128) -> PyResult<Self> {
        num::Rational::new(numerator, denominator)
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

    fn __str__(&self) -> String {
        self.0.to_string()
    }

    fn __repr__(&self) -> String {
        format!("Rational({}, {})", self.0.numerator(), self.0.denominator())
    }
}

/// The number of weights and biases of a fully connected network with these widths, input first.
#[pyfunction]
fn count_params(widths: Vec<Width>) -> PyResult<u128> {
    count::params(&to_widths(widths)).map_err(refused)
}

/// A feed-forward network with exact weights. Built by `text.parse`, changed by `edit.apply`;
/// equal networks have equal hashes. `str(net)` is its dense, exact text.
#[pyclass(frozen, eq, hash, module = "corewsp.ground.net", name = "Network")]
#[derive(PartialEq, Eq, Hash)]
struct PyNetwork(net::Network<num::Rational>);

#[pymethods]
impl PyNetwork {
    /// The all-zero network with the architecture and layer names of `net`.
    #[staticmethod]
    fn zeros_like(net: &Self) -> Self {
        Self(net.0.zeros_like())
    }

    /// The widths, input first: `[n_0, n_1, …, n_L]`.
    #[getter]
    fn widths(&self) -> Vec<usize> {
        self.0.widths()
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

    /// The weight at an address, as a `Fraction`.
    fn get<'py>(&self, py: Python<'py>, address: &PyAddress) -> PyResult<Bound<'py, PyAny>> {
        fraction(py, self.0.get(&address.0).map_err(refused)?)
    }

    fn __str__(&self) -> String {
        text::render(&self.0, text::Layout::Dense, text::Digits::Exact)
    }

    fn __repr__(&self) -> String {
        let arch = text::Arch {
            widths: self.0.widths(),
            acts: self.0.acts(),
        };
        format!("Network({arch})")
    }
}

/// Where one weight lives: `Address("L1", row, col)` is `L1.W[row, col]`, and
/// `Address("L1", row)` is `L1.b[row]`.
#[pyclass(frozen, eq, hash, module = "corewsp.ground.net", name = "Address")]
#[derive(PartialEq, Eq, Hash)]
struct PyAddress(net::Address);

#[pymethods]
impl PyAddress {
    #[new]
    #[pyo3(signature = (layer, row, col = None))]
    fn new(layer: String, row: usize, col: Option<usize>) -> Self {
        let place = col.map_or(net::Place::B { row }, |col| net::Place::W { row, col });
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

/// The outputs of `net` at input `x`: `Fraction`s in mode `"exact"`, `float`s in mode `"float"`.
/// Exact mode refuses a tanh layer with `InexactRefused`.
#[pyfunction]
#[pyo3(signature = (net, x, mode = "exact"))]
fn net_forward<'py>(
    py: Python<'py>,
    net: &PyNetwork,
    x: Vec<Exact>,
    mode: &str,
) -> PyResult<Vec<Bound<'py, PyAny>>> {
    let x: Vec<num::Rational> = x.into_iter().map(|v| v.0).collect();
    match net::evaluate(&net.0, &x, mode.parse().map_err(refused)?).map_err(refused)? {
        net::Outputs::Exact(out) => fractions(py, &out),
        net::Outputs::Float(out) => out
            .into_iter()
            .map(|v| Ok(v.into_pyobject(py)?.into_any()))
            .collect(),
    }
}

/// The decision at input `x`: the index of the largest exact output, a tie going to the lowest.
#[pyfunction]
fn net_decide(net: &PyNetwork, x: Vec<Exact>) -> PyResult<usize> {
    let x: Vec<num::Rational> = x.into_iter().map(|v| v.0).collect();
    net::decide(&net.0, &x).map_err(refused)
}

/// Reads a network from its text. `GrammarError.errors` lists every unreadable line.
#[pyfunction]
fn text_parse(text: &str) -> PyResult<PyNetwork> {
    text::parse(text).map(PyNetwork).map_err(refused)
}

/// Writes a network as text: `layout="dense"` or `"sparse"`; `decimals=d` rounds to d digits.
#[pyfunction]
#[pyo3(signature = (net, layout = "dense", decimals = None))]
fn text_render(net: &PyNetwork, layout: &str, decimals: Option<u32>) -> PyResult<String> {
    Ok(text::render(
        &net.0,
        layout.parse().map_err(refused)?,
        decimals.into(),
    ))
}

/// The length of a network's text, in characters.
#[pyfunction]
#[pyo3(signature = (net, layout = "dense", decimals = None))]
fn text_length(net: &PyNetwork, layout: &str, decimals: Option<u32>) -> PyResult<usize> {
    Ok(text::length(
        &net.0,
        layout.parse().map_err(refused)?,
        decimals.into(),
    ))
}

/// An edit: statements of the one grammar, without an `arch` line. `len(edit)` is its number of
/// statements; `str(edit)` its text.
#[pyclass(frozen, eq, hash, module = "corewsp.ground.edit", name = "Edit")]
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

/// One capability of corewsp, as the crate's registry holds it.
#[pyclass(frozen, get_all, module = "corewsp.registry", name = "Capability")]
struct PyCapability {
    code: &'static str,
    name: &'static str,
    stratum: &'static str,
    module: &'static str,
    entry: &'static str,
    anchor: &'static str,
    credit: &'static str,
    guarantee: &'static str,
    g: u8,
    k: u8,
    c: u8,
    s: u8,
    cds: u8,
    band: &'static str,
    status: &'static str,
    extension: bool,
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
            entry: c.entry,
            anchor: c.anchor,
            credit: c.credit,
            guarantee: c.guarantee.letter(),
            g: c.guarantee.points(),
            k: c.check.points(),
            c: c.cost.points(),
            s: c.scope.points(),
            cds: c.cds(),
            band: c.band().name(),
            status: c.status.word(),
            extension: c.is_extension(),
        }
    }
}

/// One stratum of corewsp.
#[pyclass(frozen, get_all, module = "corewsp.registry", name = "Stratum")]
struct PyStratum {
    name: &'static str,
    rank: u8,
    question: &'static str,
    modules: Vec<&'static str>,
    release: &'static str,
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
            release: s.release(),
        }
    }
}

/// One band of the Core Determinism Score.
#[pyclass(frozen, get_all, module = "corewsp.registry", name = "Band")]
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

/// One group of the notebook's checks, to be ported as one conformance test file.
#[pyclass(frozen, get_all, module = "corewsp.registry", name = "CheckGroup")]
struct PyCheckGroup {
    chapter: u8,
    name: &'static str,
    file: String,
    checks: Vec<u16>,
    total: u16,
    modules: Vec<&'static str>,
    stratum: Option<&'static str>,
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
            modules: g.modules.to_vec(),
            stratum: g.stratum().map(registry::Stratum::name),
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

/// The name of every `corewsp::Error` variant: one Python exception each.
#[pyfunction]
fn error_names() -> Vec<&'static str> {
    corewsp::Error::NAMES.to_vec()
}

#[pymodule]
fn _corewsp(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let py = m.py();
    m.add("__version__", corewsp::VERSION)?;
    m.add("Refused", py.get_type::<Refused>())?;
    m.add("GrammarError", py.get_type::<GrammarError>())?;
    m.add("GateFailed", py.get_type::<GateFailed>())?;
    m.add("BudgetSpent", py.get_type::<BudgetSpent>())?;
    m.add("ReportRead", py.get_type::<ReportRead>())?;
    m.add("InexactRefused", py.get_type::<InexactRefused>())?;
    m.add("Overflow", py.get_type::<Overflow>())?;
    m.add("OutsideDomain", py.get_type::<OutsideDomain>())?;
    m.add("num_Rational", py.get_type::<PyRational>())?;
    m.add_function(wrap_pyfunction!(count_params, m)?)?;
    m.add("net_Network", py.get_type::<PyNetwork>())?;
    m.add("net_Address", py.get_type::<PyAddress>())?;
    m.add_function(wrap_pyfunction!(net_forward, m)?)?;
    m.add_function(wrap_pyfunction!(net_decide, m)?)?;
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
    m.add_function(wrap_pyfunction!(registry_capabilities, m)?)?;
    m.add_function(wrap_pyfunction!(registry_strata, m)?)?;
    m.add_function(wrap_pyfunction!(registry_bands, m)?)?;
    m.add_function(wrap_pyfunction!(registry_conformance, m)?)?;
    m.add_function(wrap_pyfunction!(error_names, m)?)?;
    Ok(())
}
