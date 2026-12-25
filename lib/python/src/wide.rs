//! The binding of `fastwsp::ground::wide`.

use super::{refused, Count, Exact, PyRational};
use fastwsp::ground::wide;
use pyo3::basic::CompareOp;
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyBytes, PyFloat, PyInt, PyString};

/// The refusal of a float where an exact number is expected.
fn inexact() -> PyErr {
    refused(fastwsp::Error::InexactRefused {
        operation: "a float where an exact number is expected (give an int or a Fraction)",
    })
}

/// A whole number from Python: a `WideInteger` as it is, decimal text, or an `int` of any size,
/// read at `budget`. The `int` goes through the value's canonical bytes, which the core reads.
fn integer(ob: &Bound<'_, PyAny>, budget: u32) -> PyResult<wide::WideInteger> {
    if let Ok(x) = ob.cast::<PyWideInteger>() {
        return Ok(x.get().0.clone());
    }
    if let Ok(text) = ob.cast::<PyString>() {
        return wide::WideInteger::parse(text.to_str()?, budget).map_err(refused);
    }
    if ob.is_instance_of::<PyFloat>() {
        return Err(inexact());
    }
    if ob.is_instance_of::<PyBool>() || !ob.is_instance_of::<PyInt>() {
        return Err(refused(fastwsp::Error::OutsideDomain {
            operation: "an integer",
            reason: format!("{} is not a whole number", ob.repr()?),
        }));
    }
    let bits: usize = ob.call_method0("bit_length")?.extract()?;
    let limbs = bits.div_ceil(64);
    if limbs > wide::MAX_LIMBS as usize {
        // No budget holds it: the budget is checked, and the number refused, before its bytes are made.
        wide::WideInteger::new(0, budget).map_err(refused)?;
        return Err(refused(fastwsp::Error::BudgetSpent { budget }));
    }
    let sign = match (limbs, ob.lt(0)?) {
        (0, _) => '0',
        (_, true) => '-',
        (_, false) => '+',
    };
    let mut bytes = format!("wide integer {sign} {limbs}").into_bytes();
    bytes.resize(23, b' ');
    bytes.push(b'\n');
    let magnitude = ob
        .call_method0("__abs__")?
        .call_method1("to_bytes", (8 * limbs, "little"))?;
    bytes.extend_from_slice(magnitude.cast::<PyBytes>()?.as_bytes());
    wide::WideInteger::read(&bytes, budget).map_err(refused)
}

/// A wide whole number as a Python `int`, through its bytes, so no size is refused.
fn int<'py>(py: Python<'py>, x: &wide::WideInteger) -> PyResult<Bound<'py, PyAny>> {
    let magnitude = py
        .get_type::<PyInt>()
        .call_method1("from_bytes", (PyBytes::new(py, &x.bytes()[24..]), "little"))?;
    if x.signum() < 0 {
        magnitude.neg()
    } else {
        Ok(magnitude)
    }
}

/// A fraction from Python: a `WideRational` or a `WideInteger` as it is; text in the number
/// grammar; a `Rational`, an `int`, or any object with integer `numerator` and `denominator`,
/// such as `fractions.Fraction`, read at `budget`. A `float` is `InexactRefused`.
fn rational(ob: &Bound<'_, PyAny>, budget: u32) -> PyResult<wide::WideRational> {
    if let Ok(x) = ob.cast::<PyWideRational>() {
        return Ok(x.get().0.clone());
    }
    if let Ok(x) = ob.cast::<PyWideInteger>() {
        return Ok(wide::WideRational::integer(&x.get().0));
    }
    if let Ok(text) = ob.cast::<PyString>() {
        return wide::WideRational::parse(text.to_str()?, budget).map_err(refused);
    }
    if let Ok(r) = ob.cast::<PyRational>() {
        return wide::WideRational::from_rational(&r.get().0, budget).map_err(refused);
    }
    if ob.is_instance_of::<PyFloat>() {
        return Err(inexact());
    }
    if ob.is_instance_of::<PyInt>() {
        return Ok(wide::WideRational::integer(&integer(ob, budget)?));
    }
    let (Ok(n), Ok(d)) = (ob.getattr("numerator"), ob.getattr("denominator")) else {
        return Err(refused(fastwsp::Error::OutsideDomain {
            operation: "an exact number",
            reason: "it has no integer numerator and denominator".into(),
        }));
    };
    wide::WideRational::new(&integer(&n, budget)?, &integer(&d, budget)?).map_err(refused)
}

/// What `+`, `-` or `*` of a whole number answers: the result of `op` with the other operand read
/// as a whole number, or `NotImplemented` where that operand is a fraction, so that Python asks
/// the fraction's reflected operator and the two types meet from either side.
fn whole_operator(
    this: &wide::WideInteger,
    o: &Bound<'_, PyAny>,
    op: fn(&wide::WideInteger, &wide::WideInteger) -> Result<wide::WideInteger, fastwsp::Error>,
) -> PyResult<Py<PyAny>> {
    let py = o.py();
    if o.is_instance_of::<PyWideRational>() {
        return Ok(py.NotImplemented());
    }
    let o = integer(o, this.budget())?;
    let value = op(this, &o).map_err(refused)?;
    Ok(Py::new(py, PyWideInteger(value))?.into_any())
}

/// The answer of a comparison, as a Python `bool`.
fn compared(py: Python<'_>, op: CompareOp, order: std::cmp::Ordering) -> PyResult<Py<PyAny>> {
    Ok(op
        .matches(order)
        .into_pyobject(py)?
        .to_owned()
        .into_any()
        .unbind())
}

/// A whole number of any size, under a budget of 64-bit limbs. Arithmetic is exact; a result that
/// needs more limbs than the smaller budget of its operands is refused with `BudgetSpent`.
#[pyclass(frozen, module = "fastwsp.ground.wide", name = "WideInteger")]
struct PyWideInteger(wide::WideInteger);

#[pymethods]
impl PyWideInteger {
    #[new]
    #[pyo3(signature = (value, budget = Count(64)))]
    fn new(value: &Bound<'_, PyAny>, budget: Count<u32>) -> PyResult<Self> {
        let value = integer(value, budget.0)?;
        // A value that came with a budget of its own is restated at the one asked for.
        value.with_budget(budget.0).map(Self).map_err(refused)
    }

    /// Reads decimal text, `-?\d+`, exactly.
    #[staticmethod]
    #[pyo3(signature = (text, budget = Count(64)))]
    fn parse(text: &str, budget: Count<u32>) -> PyResult<Self> {
        wide::WideInteger::parse(text, budget.0)
            .map(Self)
            .map_err(refused)
    }

    /// The value whose canonical bytes these are.
    #[staticmethod]
    #[pyo3(signature = (data, budget = Count(64)))]
    fn read(data: &[u8], budget: Count<u32>) -> PyResult<Self> {
        wide::WideInteger::read(data, budget.0)
            .map(Self)
            .map_err(refused)
    }

    /// The canonical bytes: a header line of 24 bytes, then the limbs, little-endian.
    fn bytes<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &self.0.bytes())
    }

    /// The SHA-256 of the bytes, in lowercase hex.
    fn digest(&self) -> String {
        self.0.digest()
    }

    /// The number of limbs this value may hold.
    #[getter]
    fn budget(&self) -> u32 {
        self.0.budget()
    }

    /// The limbs held: 0 for zero.
    #[getter]
    fn limbs(&self) -> u32 {
        self.0.limbs()
    }

    /// The bit length of the magnitude: 0 for zero.
    #[getter]
    fn bits(&self) -> u64 {
        self.0.bits()
    }

    /// -1, 0 or 1.
    #[getter]
    fn signum(&self) -> i32 {
        self.0.signum()
    }

    /// The same number under another budget.
    fn with_budget(&self, budget: Count<u32>) -> PyResult<Self> {
        self.0.with_budget(budget.0).map(Self).map_err(refused)
    }

    /// Euclidean division: the quotient and a remainder that is never negative.
    fn div_rem(&self, divisor: &Bound<'_, PyAny>) -> PyResult<PyDivision> {
        self.0
            .div_rem(&integer(divisor, self.0.budget())?)
            .map(PyDivision)
            .map_err(refused)
    }

    /// The greatest common divisor, never negative.
    fn gcd(&self, o: &Bound<'_, PyAny>) -> PyResult<Self> {
        self.0
            .gcd(&integer(o, self.0.budget())?)
            .map(Self)
            .map_err(refused)
    }

    /// The floor of the square root and the remainder, a `Root`.
    fn sqrt_rem(&self) -> PyResult<PyRoot> {
        self.0.sqrt_rem().map(PyRoot).map_err(refused)
    }

    fn __int__<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        int(py, &self.0)
    }

    fn __neg__(&self) -> Self {
        Self(self.0.negated())
    }

    fn __add__(&self, o: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        whole_operator(&self.0, o, wide::WideInteger::checked_add)
    }

    fn __radd__(&self, o: &Bound<'_, PyAny>) -> PyResult<Self> {
        let o = integer(o, self.0.budget())?;
        o.checked_add(&self.0).map(Self).map_err(refused)
    }

    fn __sub__(&self, o: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        whole_operator(&self.0, o, wide::WideInteger::checked_sub)
    }

    fn __rsub__(&self, o: &Bound<'_, PyAny>) -> PyResult<Self> {
        let o = integer(o, self.0.budget())?;
        o.checked_sub(&self.0).map(Self).map_err(refused)
    }

    fn __mul__(&self, o: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        whole_operator(&self.0, o, wide::WideInteger::checked_mul)
    }

    fn __rmul__(&self, o: &Bound<'_, PyAny>) -> PyResult<Self> {
        let o = integer(o, self.0.budget())?;
        o.checked_mul(&self.0).map(Self).map_err(refused)
    }

    /// Compared with a `WideInteger` only: any other type is not compared.
    fn __richcmp__(&self, o: &Bound<'_, PyAny>, op: CompareOp) -> PyResult<Py<PyAny>> {
        let py = o.py();
        match o.cast::<Self>() {
            Ok(o) => compared(py, op, self.0.cmp(&o.borrow().0)),
            Err(_) => Ok(py.NotImplemented()),
        }
    }

    /// The hash of the canonical bytes, so equal numbers hash alike.
    fn __hash__(&self, py: Python<'_>) -> PyResult<isize> {
        PyBytes::new(py, &self.0.bytes()).hash()
    }

    fn __str__(&self) -> String {
        self.0.to_string()
    }

    fn __repr__(&self) -> String {
        format!("WideInteger({}, {})", self.0, self.0.budget())
    }
}

/// A quotient and a remainder: what `WideInteger.div_rem` returns and `check_division` checks.
#[pyclass(frozen, module = "fastwsp.ground.wide", name = "Division")]
struct PyDivision(wide::Division);

#[pymethods]
impl PyDivision {
    #[new]
    fn new(quotient: &PyWideInteger, remainder: &PyWideInteger) -> Self {
        Self(wide::Division::new(quotient.0.clone(), remainder.0.clone()))
    }

    /// The quotient.
    #[getter]
    fn quotient(&self) -> PyWideInteger {
        PyWideInteger(self.0.quotient.clone())
    }

    /// The remainder: never negative, and below the divisor's magnitude.
    #[getter]
    fn remainder(&self) -> PyWideInteger {
        PyWideInteger(self.0.remainder.clone())
    }

    fn __repr__(&self) -> String {
        format!("Division({}, {})", self.0.quotient, self.0.remainder)
    }
}

/// Whether `claimed` is the Euclidean division of `dividend` by `divisor`, by multiplication alone.
#[pyfunction]
fn wide_check_division(
    dividend: &PyWideInteger,
    divisor: &PyWideInteger,
    claimed: &PyDivision,
) -> PyResult<bool> {
    wide::check_division(&dividend.0, &divisor.0, &claimed.0).map_err(refused)
}

/// The floor of a square root with its remainder: what `WideInteger.sqrt_rem` returns and
/// `check_root` checks.
#[pyclass(frozen, module = "fastwsp.ground.wide", name = "Root")]
struct PyRoot(wide::Root);

#[pymethods]
impl PyRoot {
    #[new]
    fn new(root: &PyWideInteger, remainder: &PyWideInteger) -> Self {
        Self(wide::Root::new(root.0.clone(), remainder.0.clone()))
    }

    /// The root: the largest whole number whose square is not above the number.
    #[getter]
    fn root(&self) -> PyWideInteger {
        PyWideInteger(self.0.root.clone())
    }

    /// The remainder: never negative, and at most twice the root.
    #[getter]
    fn remainder(&self) -> PyWideInteger {
        PyWideInteger(self.0.remainder.clone())
    }

    fn __repr__(&self) -> String {
        format!("Root({}, {})", self.0.root, self.0.remainder)
    }
}

/// Whether `claimed` is the floor of the square root of `n` with its remainder, by one product and
/// one sum.
#[pyfunction]
fn wide_check_root(n: &PyWideInteger, claimed: &PyRoot) -> PyResult<bool> {
    wide::check_root(&n.0, &claimed.0).map_err(refused)
}

/// The quotient and remainder of two digit lists, with the count of the two rare steps.
#[pyclass(frozen, module = "fastwsp.ground.wide", name = "DigitDivision")]
struct PyDigitDivision(wide::DigitDivision);

#[pymethods]
impl PyDigitDivision {
    /// The digits of the quotient, least significant first, with no zero on top.
    #[getter]
    fn quotient(&self) -> Vec<u64> {
        self.0.quotient.clone()
    }

    /// The digits of the remainder, in the same form.
    #[getter]
    fn remainder(&self) -> Vec<u64> {
        self.0.remainder.clone()
    }

    /// How many times an estimated digit was lowered before the subtraction.
    #[getter]
    fn corrections(&self) -> u32 {
        self.0.corrections
    }

    /// How many times the divisor was added back after a subtraction went below zero.
    #[getter]
    fn add_backs(&self) -> u32 {
        self.0.add_backs
    }
}

/// Long division of two digit lists in base `2**bits`, digits least significant first.
#[pyfunction]
fn wide_divide_digits(
    dividend: Vec<Count<u64>>,
    divisor: Vec<Count<u64>>,
    bits: Count<u32>,
) -> PyResult<PyDigitDivision> {
    let digits = |list: Vec<Count<u64>>| list.into_iter().map(|d| d.0).collect::<Vec<u64>>();
    wide::divide_digits(&digits(dividend), &digits(divisor), bits.0)
        .map(PyDigitDivision)
        .map_err(refused)
}

/// A fraction of two wide whole numbers, in lowest terms, with a positive denominator. Arithmetic
/// is exact; a result either part of which needs more limbs than the budget is refused.
#[pyclass(frozen, module = "fastwsp.ground.wide", name = "WideRational")]
struct PyWideRational(wide::WideRational);

#[pymethods]
impl PyWideRational {
    #[new]
    #[pyo3(signature = (numerator, denominator = None, budget = Count(64)))]
    fn new(
        numerator: &Bound<'_, PyAny>,
        denominator: Option<&Bound<'_, PyAny>>,
        budget: Count<u32>,
    ) -> PyResult<Self> {
        let numerator = integer(numerator, budget.0)?;
        let denominator = match denominator {
            Some(d) => integer(d, budget.0)?,
            None => wide::WideInteger::new(1, budget.0).map_err(refused)?,
        };
        wide::WideRational::new(&numerator, &denominator)
            .and_then(|r| r.with_budget(budget.0))
            .map(Self)
            .map_err(refused)
    }

    /// Reads `p`, `p/q` or a decimal such as `-2.5`, exactly.
    #[staticmethod]
    #[pyo3(signature = (text, budget = Count(64)))]
    fn parse(text: &str, budget: Count<u32>) -> PyResult<Self> {
        wide::WideRational::parse(text, budget.0)
            .map(Self)
            .map_err(refused)
    }

    /// The value whose canonical bytes these are.
    #[staticmethod]
    #[pyo3(signature = (data, budget = Count(64)))]
    fn read(data: &[u8], budget: Count<u32>) -> PyResult<Self> {
        wide::WideRational::read(data, budget.0)
            .map(Self)
            .map_err(refused)
    }

    /// A `Rational`, an `int` or a `Fraction` under `budget` limbs.
    #[staticmethod]
    #[pyo3(signature = (r, budget = Count(64)))]
    fn from_rational(r: Exact, budget: Count<u32>) -> PyResult<Self> {
        wide::WideRational::from_rational(&r.0, budget.0)
            .map(Self)
            .map_err(refused)
    }

    /// The fraction as a `Rational`, refused with `Overflow` where a part does not fit one.
    fn to_rational(&self) -> PyResult<PyRational> {
        self.0.to_rational().map(PyRational).map_err(refused)
    }

    /// The canonical bytes: a header line, then the numerator's limbs and the denominator's.
    fn bytes<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &self.0.bytes())
    }

    /// The SHA-256 of the bytes, in lowercase hex.
    fn digest(&self) -> String {
        self.0.digest()
    }

    /// The numerator: it carries the sign.
    #[getter]
    fn numerator(&self) -> PyWideInteger {
        PyWideInteger(self.0.numerator().clone())
    }

    /// The denominator: always positive.
    #[getter]
    fn denominator(&self) -> PyWideInteger {
        PyWideInteger(self.0.denominator().clone())
    }

    /// The number of limbs each part may hold.
    #[getter]
    fn budget(&self) -> u32 {
        self.0.budget()
    }

    /// The same fraction under another budget.
    fn with_budget(&self, budget: Count<u32>) -> PyResult<Self> {
        self.0.with_budget(budget.0).map(Self).map_err(refused)
    }

    /// The nearest 64-bit float, a tie going to the even one; `Overflow` from `2**1024 - 2**970`.
    fn nearest_f64(&self) -> PyResult<f64> {
        self.0.nearest_f64().map_err(refused)
    }

    /// `float(x)`: the nearest 64-bit float, as `nearest_f64`.
    fn __float__(&self) -> PyResult<f64> {
        self.0.nearest_f64().map_err(refused)
    }

    fn __neg__(&self) -> Self {
        Self(self.0.negated())
    }

    fn __add__(&self, o: &Bound<'_, PyAny>) -> PyResult<Self> {
        let o = rational(o, self.0.budget())?;
        self.0.checked_add(&o).map(Self).map_err(refused)
    }

    fn __radd__(&self, o: &Bound<'_, PyAny>) -> PyResult<Self> {
        let o = rational(o, self.0.budget())?;
        o.checked_add(&self.0).map(Self).map_err(refused)
    }

    fn __sub__(&self, o: &Bound<'_, PyAny>) -> PyResult<Self> {
        let o = rational(o, self.0.budget())?;
        self.0.checked_sub(&o).map(Self).map_err(refused)
    }

    fn __rsub__(&self, o: &Bound<'_, PyAny>) -> PyResult<Self> {
        let o = rational(o, self.0.budget())?;
        o.checked_sub(&self.0).map(Self).map_err(refused)
    }

    fn __mul__(&self, o: &Bound<'_, PyAny>) -> PyResult<Self> {
        let o = rational(o, self.0.budget())?;
        self.0.checked_mul(&o).map(Self).map_err(refused)
    }

    fn __rmul__(&self, o: &Bound<'_, PyAny>) -> PyResult<Self> {
        let o = rational(o, self.0.budget())?;
        o.checked_mul(&self.0).map(Self).map_err(refused)
    }

    fn __truediv__(&self, o: &Bound<'_, PyAny>) -> PyResult<Self> {
        let o = rational(o, self.0.budget())?;
        self.0.checked_div(&o).map(Self).map_err(refused)
    }

    fn __rtruediv__(&self, o: &Bound<'_, PyAny>) -> PyResult<Self> {
        let o = rational(o, self.0.budget())?;
        o.checked_div(&self.0).map(Self).map_err(refused)
    }

    /// Compared with a `WideRational` only: any other type is not compared.
    fn __richcmp__(&self, o: &Bound<'_, PyAny>, op: CompareOp) -> PyResult<Py<PyAny>> {
        let py = o.py();
        match o.cast::<Self>() {
            Ok(o) => compared(py, op, self.0.cmp(&o.borrow().0)),
            Err(_) => Ok(py.NotImplemented()),
        }
    }

    /// The hash of the canonical bytes, so equal numbers hash alike.
    fn __hash__(&self, py: Python<'_>) -> PyResult<isize> {
        PyBytes::new(py, &self.0.bytes()).hash()
    }

    fn __str__(&self) -> String {
        self.0.to_string()
    }

    fn __repr__(&self) -> String {
        format!(
            "WideRational({:?}, {})",
            self.0.to_string(),
            self.0.budget()
        )
    }
}

/// Whether `claimed` is the fraction `numerator / denominator`, by cross-multiplication alone.
#[pyfunction]
fn wide_check_fraction(
    numerator: &PyWideInteger,
    denominator: &PyWideInteger,
    claimed: &PyWideRational,
) -> PyResult<bool> {
    wide::check_fraction(&numerator.0, &denominator.0, &claimed.0).map_err(refused)
}

/// Whether `claimed`, a `float` taken by its bits, is the float nearest to `value`. What is not a
/// `float` is refused, never read as one, and named by its type alone, so that no text is made of
/// it, whatever its size.
#[pyfunction]
fn wide_check_nearest(value: &PyWideRational, claimed: &Bound<'_, PyAny>) -> PyResult<bool> {
    let Ok(claimed) = claimed.cast::<PyFloat>() else {
        let kind = claimed
            .get_type()
            .name()
            .map_or_else(|_| "?".into(), |name| name.to_string());
        return Err(refused(fastwsp::Error::OutsideDomain {
            operation: "a claimed float",
            reason: format!("a value of the type {kind} is not a float"),
        }));
    };
    wide::check_nearest(&value.0, claimed.value()).map_err(refused)
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let py = m.py();
    m.add("wide_WideInteger", py.get_type::<PyWideInteger>())?;
    m.add("wide_Division", py.get_type::<PyDivision>())?;
    m.add("wide_DigitDivision", py.get_type::<PyDigitDivision>())?;
    m.add("wide_WideRational", py.get_type::<PyWideRational>())?;
    m.add("wide_Root", py.get_type::<PyRoot>())?;
    m.add_function(wrap_pyfunction!(wide_check_division, m)?)?;
    m.add_function(wrap_pyfunction!(wide_divide_digits, m)?)?;
    m.add_function(wrap_pyfunction!(wide_check_fraction, m)?)?;
    m.add_function(wrap_pyfunction!(wide_check_root, m)?)?;
    m.add_function(wrap_pyfunction!(wide_check_nearest, m)?)?;
    Ok(())
}
