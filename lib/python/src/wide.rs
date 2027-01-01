//! The binding of `fastwsp::ground::wide`.

use super::{choice, chosen, refused, Count, Exact, PyRational, Signed};
use fastwsp::ground::wide;
use pyo3::basic::CompareOp;
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyBytes, PyFloat, PyInt, PyString, PyTuple};

/// The refusal of a float where an exact number is expected.
fn inexact() -> PyErr {
    refused(fastwsp::Error::InexactRefused {
        operation: "a float where an exact number is expected (give an int or a Fraction)",
    })
}

/// A whole number from Python: a `WideInteger` as it is, decimal text, or an `int` of any size,
/// read at `budget`. The `int` goes through the value's canonical bytes, which the core reads.
pub(crate) fn integer(ob: &Bound<'_, PyAny>, budget: u32) -> PyResult<wide::WideInteger> {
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
pub(crate) fn int<'py>(py: Python<'py>, x: &wide::WideInteger) -> PyResult<Bound<'py, PyAny>> {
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

/// What `//`, `%` or `divmod` with a whole number on the left answers: the floor of the left by
/// this, read at this number's budget, and what `pick` takes of it, or `NotImplemented` where the
/// left is a `WideRational` or a `Rational`, which have no floor division, so that Python raises
/// `TypeError`, as it does for either of them on its own.
fn reflected_floor(
    this: &wide::WideInteger,
    o: &Bound<'_, PyAny>,
    pick: fn(Python<'_>, wide::Division) -> PyResult<Py<PyAny>>,
) -> PyResult<Py<PyAny>> {
    let py = o.py();
    if o.is_instance_of::<PyWideRational>() || o.is_instance_of::<PyRational>() {
        return Ok(py.NotImplemented());
    }
    let o = integer(o, this.budget())?;
    let q = o
        .div_rem_rounded(this, wide::Rounding::Floor)
        .map_err(refused)?;
    pick(py, q)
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

    /// The quotient `rounding` gives (`"nearest_even"`, `"floor"`, `"ceiling"`, `"towards_zero"`,
    /// `"away_from_zero"` or `"nearest_away"`, no default), and the remainder on the side that
    /// rounding gives.
    fn div_rem_rounded(&self, divisor: &Bound<'_, PyAny>, rounding: &str) -> PyResult<PyDivision> {
        let divisor = integer(divisor, self.0.budget())?;
        self.0
            .div_rem_rounded(&divisor, chosen::<wide::Rounding>(rounding)?)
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

    /// `n // d`: the floor of the quotient, as `int` gives it.
    fn __floordiv__(&self, o: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        whole_operator(&self.0, o, |n, d| {
            n.div_rem_rounded(d, wide::Rounding::Floor)
                .map(|q| q.quotient)
        })
    }

    fn __rfloordiv__(&self, o: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        reflected_floor(&self.0, o, |py, q| {
            Ok(Py::new(py, PyWideInteger(q.quotient))?.into_any())
        })
    }

    /// `n % d`: the remainder of the floor, on the divisor's side, as `int` gives it.
    fn __mod__(&self, o: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        whole_operator(&self.0, o, |n, d| {
            n.div_rem_rounded(d, wide::Rounding::Floor)
                .map(|q| q.remainder)
        })
    }

    fn __rmod__(&self, o: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        reflected_floor(&self.0, o, |py, q| {
            Ok(Py::new(py, PyWideInteger(q.remainder))?.into_any())
        })
    }

    /// `divmod(n, d)`: the floor and its remainder, a tuple of two `WideInteger`s.
    fn __divmod__(&self, o: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        let py = o.py();
        if o.is_instance_of::<PyWideRational>() {
            return Ok(py.NotImplemented());
        }
        let o = integer(o, self.0.budget())?;
        let q = self
            .0
            .div_rem_rounded(&o, wide::Rounding::Floor)
            .map_err(refused)?;
        Ok((Self(q.quotient), Self(q.remainder))
            .into_pyobject(py)?
            .into_any()
            .unbind())
    }

    fn __rdivmod__(&self, o: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        reflected_floor(&self.0, o, |py, q| {
            Ok((PyWideInteger(q.quotient), PyWideInteger(q.remainder))
                .into_pyobject(py)?
                .into_any()
                .unbind())
        })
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

/// A quotient and a remainder: what `WideInteger.div_rem` returns and `check_division` checks, and
/// what `WideInteger.div_rem_rounded` returns and `check_division_rounded` checks.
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

    /// The remainder, below the divisor's magnitude: never negative from `div_rem`, and from
    /// `div_rem_rounded` on the side its rounding gives.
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
pub(crate) struct PyWideRational(pub(crate) wide::WideRational);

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

    /// A `Rational`, an `int` or a `Fraction` of any size, or a wide value, under `budget` limbs,
    /// read exactly and refused with `BudgetSpent` only past `budget`. Text is refused (parse it
    /// with `parse`), a `float` with `InexactRefused` and a `bool` with `OutsideDomain`.
    #[staticmethod]
    #[pyo3(signature = (r, budget = Count(64)))]
    fn from_rational(r: &Bound<'_, PyAny>, budget: Count<u32>) -> PyResult<Self> {
        if r.is_instance_of::<PyString>() {
            return Err(refused(fastwsp::Error::OutsideDomain {
                operation: "an exact number",
                reason: "it has no integer numerator and denominator".into(),
            }));
        }
        rational(r, budget.0)?
            .with_budget(budget.0)
            .map(Self)
            .map_err(refused)
    }

    /// The exact value of a `float`, read from its bits, under `budget` limbs; `-0.0` gives 0.
    /// What is not a `float` is refused, named by its type alone; NaN and the infinities are
    /// refused with `OutsideDomain`, and a part past `budget` with `BudgetSpent`.
    #[staticmethod]
    #[pyo3(signature = (x, budget = Count(64)))]
    fn from_f64(x: &Bound<'_, PyAny>, budget: Count<u32>) -> PyResult<Self> {
        let Ok(x) = x.cast::<PyFloat>() else {
            return Err(refused(fastwsp::Error::OutsideDomain {
                operation: "a float",
                reason: format!("a value of the type {} is not a float", type_name(x)),
            }));
        };
        wide::WideRational::from_f64(x.value(), budget.0)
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

    /// The float `rounding` gives (`"nearest_even"`, `"floor"`, `"ceiling"`, `"towards_zero"`,
    /// `"away_from_zero"` or `"nearest_away"`), with `edge` past the largest finite float (`"refuse"`, `"extended"` or `"largest"`).
    #[pyo3(signature = (rounding = None, edge = None))]
    fn to_f64(&self, rounding: Option<&str>, edge: Option<&str>) -> PyResult<f64> {
        self.0
            .to_f64(
                choice::<wide::Rounding>(rounding)?,
                choice::<wide::Edge>(edge)?,
            )
            .map_err(refused)
    }

    /// The largest float at or below the value and the smallest at or above it, `(lo, hi)`;
    /// `edge="largest"` is refused for every value. `edge` is `"refuse"` when none is given.
    #[pyo3(signature = (edge = None))]
    fn enclose_f64(&self, edge: Option<&str>) -> PyResult<(f64, f64)> {
        self.0
            .enclose_f64(choice::<wide::Edge>(edge)?)
            .map_err(refused)
    }

    /// The whole number `rounding` gives (`"nearest_even"`, `"floor"`, `"ceiling"`,
    /// `"towards_zero"`, `"away_from_zero"` or `"nearest_away"`), at the value's budget; it never
    /// refuses.
    #[pyo3(signature = (rounding = None))]
    fn whole(&self, rounding: Option<&str>) -> PyResult<PyWideInteger> {
        Ok(PyWideInteger(
            self.0.whole(choice::<wide::Rounding>(rounding)?),
        ))
    }

    /// The multiple of `10**-digits` that `rounding` gives; a negative `digits` rounds to tens,
    /// hundreds and so on. A power, a scaled value or a result past the budget is `BudgetSpent`.
    /// `rounding` is `"nearest_even"` when none is given.
    #[pyo3(signature = (digits, rounding = None))]
    fn round_to(&self, digits: Signed, rounding: Option<&str>) -> PyResult<Self> {
        let digits = places(digits, self.0.budget())?;
        self.0
            .round_to(digits, choice::<wide::Rounding>(rounding)?)
            .map(Self)
            .map_err(refused)
    }

    /// `float(x)`: the nearest 64-bit float, as `nearest_f64`.
    fn __float__(&self) -> PyResult<f64> {
        self.0.nearest_f64().map_err(refused)
    }

    /// `math.floor(x)`: the largest `int` at or below the value, exactly.
    fn __floor__<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        int(py, &self.0.whole(wide::Rounding::Floor))
    }

    /// `math.ceil(x)`: the smallest `int` at or above the value, exactly.
    fn __ceil__<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        int(py, &self.0.whole(wide::Rounding::Ceiling))
    }

    /// `math.trunc(x)`: the `int` towards zero, exactly.
    fn __trunc__<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        int(py, &self.0.whole(wide::Rounding::TowardsZero))
    }

    /// `int(x)`: the `int` towards zero, as `int` of a `Fraction` gives it.
    fn __int__<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        int(py, &self.0.whole(wide::Rounding::TowardsZero))
    }

    /// `round(x)` is the nearest `int`, a tie going to the even one. `round(x, n)` is a
    /// `WideRational` with `n` decimal places, at the value's budget.
    #[pyo3(signature = (ndigits = None))]
    fn __round__<'py>(
        &self,
        py: Python<'py>,
        ndigits: Option<Signed>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let Some(n) = ndigits else {
            return int(py, &self.0.whole(wide::Rounding::NearestEven));
        };
        let digits = places(n, self.0.budget())?;
        let r = self
            .0
            .round_to(digits, wide::Rounding::NearestEven)
            .map_err(refused)?;
        Ok(Bound::new(py, Self(r))?.into_any())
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

/// Whether `claimed`, a `float` taken by its bits, is the float nearest to `value`, an exact number
/// of any size. What is not a `float` is refused, never read as one, and named by its type alone,
/// so that no text is made of it, whatever its size.
#[pyfunction]
fn wide_check_nearest(value: &Bound<'_, PyAny>, claimed: &Bound<'_, PyAny>) -> PyResult<bool> {
    let value = exact_value(value)?;
    wide::check_nearest(&value, claimed_float(claimed)?).map_err(refused)
}

/// The name of a value's type, and no text of the value, whatever its size.
fn type_name(x: &Bound<'_, PyAny>) -> String {
    x.get_type()
        .name()
        .map_or_else(|_| "?".into(), |name| name.to_string())
}

/// A claimed float, taken by its bits; what is not a `float` is refused, never read as one.
fn claimed_float(claimed: &Bound<'_, PyAny>) -> PyResult<f64> {
    let Ok(claimed) = claimed.cast::<PyFloat>() else {
        return Err(refused(fastwsp::Error::OutsideDomain {
            operation: "a claimed float",
            reason: format!("a value of the type {} is not a float", type_name(claimed)),
        }));
    };
    Ok(claimed.value())
}

/// An exact number of any size, at the ceiling: a `WideRational` or a `WideInteger` as it is, a
/// `Rational`, an `int` or a `Fraction`. A `float` is `InexactRefused`, text `OutsideDomain`
/// (parse it with `WideRational.parse`), and a `bool` `OutsideDomain`.
fn exact_value(ob: &Bound<'_, PyAny>) -> PyResult<wide::WideRational> {
    if ob.is_instance_of::<PyFloat>() {
        return Err(inexact());
    }
    if ob.is_instance_of::<PyString>() {
        return Err(refused(fastwsp::Error::OutsideDomain {
            operation: "an exact number",
            reason: "text is not read as a number here: parse it with WideRational.parse".into(),
        }));
    }
    rational(ob, wide::MAX_LIMBS)
}

/// The float `rounding` gives for a `Rational`, an `int` or a `Fraction` whose parts fit `i128`;
/// it never refuses such a value. A wider value goes through `WideRational.from_rational`.
/// `rounding` is `"nearest_even"` when none is given.
#[pyfunction]
#[pyo3(signature = (x, rounding = None))]
fn wide_f64_of(x: Exact, rounding: Option<&str>) -> PyResult<f64> {
    Ok(wide::f64_of(&x.0, choice::<wide::Rounding>(rounding)?))
}

/// The nearest float to a `Rational`, an `int` or a `Fraction` whose parts fit `i128`, a tie to
/// the even one.
#[pyfunction]
fn wide_nearest_f64_of(x: Exact) -> f64 {
    wide::nearest_f64_of(&x.0)
}

/// Whether `claimed`, a `float` taken by its bits, is the float `rounding` gives for `value` with
/// `edge`; `value` is an exact number of any size.
/// `rounding` and `edge` are `"nearest_even"` and `"refuse"` when none is given.
#[pyfunction]
#[pyo3(signature = (value, claimed, rounding = None, edge = None))]
fn wide_check_f64(
    value: &Bound<'_, PyAny>,
    claimed: &Bound<'_, PyAny>,
    rounding: Option<&str>,
    edge: Option<&str>,
) -> PyResult<bool> {
    let value = exact_value(value)?;
    let claimed = claimed_float(claimed)?;
    wide::check_f64(
        &value,
        claimed,
        choice::<wide::Rounding>(rounding)?,
        choice::<wide::Edge>(edge)?,
    )
    .map_err(refused)
}

/// Whether `claimed`, an exact number taken by its value, is the value of the float `rounding`
/// gives for `value` with `edge`; a zero claim matches either zero.
/// `rounding` and `edge` are `"nearest_even"` and `"refuse"` when none is given.
#[pyfunction]
#[pyo3(signature = (value, claimed, rounding = None, edge = None))]
fn wide_check_f64_exact(
    value: &Bound<'_, PyAny>,
    claimed: &Bound<'_, PyAny>,
    rounding: Option<&str>,
    edge: Option<&str>,
) -> PyResult<bool> {
    let value = exact_value(value)?;
    let claimed = exact_value(claimed)?;
    wide::check_f64_exact(
        &value,
        &claimed,
        choice::<wide::Rounding>(rounding)?,
        choice::<wide::Edge>(edge)?,
    )
    .map_err(refused)
}

/// Whether `claimed`, an exact number taken by its value, is the value of the float nearest to
/// `value`.
#[pyfunction]
fn wide_check_nearest_exact(
    value: &Bound<'_, PyAny>,
    claimed: &Bound<'_, PyAny>,
) -> PyResult<bool> {
    let value = exact_value(value)?;
    let claimed = exact_value(claimed)?;
    wide::check_nearest_exact(&value, &claimed).map_err(refused)
}

/// Whether `(lo, hi)`, two `float`s taken by their bits, is `value.enclose_f64(edge)`.
/// `edge` is `"refuse"` when none is given.
#[pyfunction]
#[pyo3(signature = (value, lo, hi, edge = None))]
fn wide_check_enclosure(
    value: &Bound<'_, PyAny>,
    lo: &Bound<'_, PyAny>,
    hi: &Bound<'_, PyAny>,
    edge: Option<&str>,
) -> PyResult<bool> {
    let value = exact_value(value)?;
    let (lo, hi) = (claimed_float(lo)?, claimed_float(hi)?);
    wide::check_enclosure(&value, lo, hi, choice::<wide::Edge>(edge)?).map_err(refused)
}

/// A number of decimal places for a wide value: outside `i32` the power `10**|digits|` passes
/// every budget, so it is refused as the value's budget refuses one.
fn places(digits: Signed, budget: u32) -> PyResult<i32> {
    i32::try_from(digits.0).map_err(|_| refused(fastwsp::Error::BudgetSpent { budget }))
}

/// A whole number of any size, at the ceiling: a `WideInteger` as it is, or an `int`. A `float` is
/// `InexactRefused`, text `OutsideDomain` (parse it with `WideInteger.parse`), and a `bool`
/// `OutsideDomain`.
fn whole_value(ob: &Bound<'_, PyAny>) -> PyResult<wide::WideInteger> {
    if ob.is_instance_of::<PyString>() {
        return Err(refused(fastwsp::Error::OutsideDomain {
            operation: "an exact number",
            reason: "text is not read as a number here: parse it with WideInteger.parse".into(),
        }));
    }
    integer(ob, wide::MAX_LIMBS)
}

/// The whole number `rounding` gives for a `Rational`, an `int` or a `Fraction` whose parts fit
/// `i128`, as an `int`; it never refuses such a value.
/// `rounding` is `"nearest_even"` when none is given.
#[pyfunction]
#[pyo3(signature = (r, rounding = None))]
fn wide_whole_of(r: Exact, rounding: Option<&str>) -> PyResult<i128> {
    Ok(wide::whole_of(&r.0, choice::<wide::Rounding>(rounding)?))
}

/// The multiple of `10**-digits` that `rounding` gives for a `Rational`, an `int` or a `Fraction`
/// whose parts fit `i128`, as a `Rational`; with `"nearest_even"`, `round(r, digits)`. Refused
/// with `Overflow` exactly where `round` of a `Rational` refuses.
#[pyfunction]
#[pyo3(signature = (r, digits, rounding = None))]
fn wide_round_of(r: Exact, digits: Signed, rounding: Option<&str>) -> PyResult<PyRational> {
    let digits = i32::try_from(digits.0).map_err(|_| {
        refused(fastwsp::Error::Overflow {
            operation: "rational rounding",
        })
    })?;
    wide::round_of(&r.0, digits, choice::<wide::Rounding>(rounding)?)
        .map(PyRational)
        .map_err(refused)
}

/// Whether `claimed`, a whole number, is the whole number `rounding` gives for `value`, an exact
/// number of any size; it never refuses. `rounding` is `"nearest_even"` when none is given.
#[pyfunction]
#[pyo3(signature = (value, claimed, rounding = None))]
fn wide_check_whole(
    value: &Bound<'_, PyAny>,
    claimed: &Bound<'_, PyAny>,
    rounding: Option<&str>,
) -> PyResult<bool> {
    let value = exact_value(value)?;
    let claimed = whole_value(claimed)?;
    wide::check_whole(&value, &claimed, choice::<wide::Rounding>(rounding)?).map_err(refused)
}

/// Whether `claimed`, an exact number, is the multiple of `10**-digits` that `rounding` gives for
/// `value`; `BudgetSpent` only where `10**|digits|` passes the ceiling.
/// `rounding` is `"nearest_even"` when none is given.
#[pyfunction]
#[pyo3(signature = (value, digits, claimed, rounding = None))]
fn wide_check_rounded(
    value: &Bound<'_, PyAny>,
    digits: Signed,
    claimed: &Bound<'_, PyAny>,
    rounding: Option<&str>,
) -> PyResult<bool> {
    let value = exact_value(value)?;
    let digits = places(digits, wide::MAX_LIMBS)?;
    let claimed = exact_value(claimed)?;
    wide::check_rounded(
        &value,
        digits,
        &claimed,
        choice::<wide::Rounding>(rounding)?,
    )
    .map_err(refused)
}

/// Whether `claimed`, a `Division`, is the quotient `rounding` gives (no default) for
/// `dividend / divisor`, with its remainder; a divisor of zero is `OutsideDomain`.
#[pyfunction]
fn wide_check_division_rounded(
    dividend: &Bound<'_, PyAny>,
    divisor: &Bound<'_, PyAny>,
    claimed: &PyDivision,
    rounding: &str,
) -> PyResult<bool> {
    let (dividend, divisor) = (whole_value(dividend)?, whole_value(divisor)?);
    wide::check_division_rounded(
        &dividend,
        &divisor,
        &claimed.0,
        chosen::<wide::Rounding>(rounding)?,
    )
    .map_err(refused)
}

/// The signed number of doubles from `from_` to `to`, each a `float` taken by its bits: above
/// zero where `to` lies above `from_`, the two infinities one place past the largest float, and
/// the two zeros one place (`"same"`) or two (`"apart"`). A NaN at either end is
/// `OutsideDomain`. `zeros` is `"same"` when none is given.
#[pyfunction]
#[pyo3(signature = (from_, to, zeros = None))]
fn wide_float_steps(
    from_: &Bound<'_, PyAny>,
    to: &Bound<'_, PyAny>,
    zeros: Option<&str>,
) -> PyResult<i128> {
    let (from_, to) = (claimed_float(from_)?, claimed_float(to)?);
    wide::float_steps(from_, to, choice::<wide::Zeros>(zeros)?).map_err(refused)
}

/// Whether `claimed`, an `int` of at most 128 bits, is `float_steps(from_, to, zeros)`, counted
/// by a checker written apart. `zeros` is `"same"` when none is given.
#[pyfunction]
#[pyo3(signature = (from_, to, claimed, zeros = None))]
fn wide_check_float_steps(
    from_: &Bound<'_, PyAny>,
    to: &Bound<'_, PyAny>,
    claimed: i128,
    zeros: Option<&str>,
) -> PyResult<bool> {
    let (from_, to) = (claimed_float(from_)?, claimed_float(to)?);
    wide::check_float_steps(from_, to, claimed, choice::<wide::Zeros>(zeros)?).map_err(refused)
}

/// The error of `claimed`, a `float` taken by its bits, against `value`, an exact number of any
/// size: the claim's exact value less the value, a `WideRational` at the value's budget, as it is
/// (`"exact"`) or in units in the last place of the claim (`"claim_ulp"`) or of the binade that
/// holds the value (`"value_ulp"`). A NaN or infinite claim is `OutsideDomain`, a part past the
/// value's budget `BudgetSpent`. `unit` is `"exact"` when none is given.
#[pyfunction]
#[pyo3(signature = (value, claimed, unit = None))]
fn wide_float_error(
    value: &Bound<'_, PyAny>,
    claimed: &Bound<'_, PyAny>,
    unit: Option<&str>,
) -> PyResult<PyWideRational> {
    let value = exact_value(value)?;
    let claimed = claimed_float(claimed)?;
    wide::float_error(&value, claimed, choice::<wide::ErrorUnit>(unit)?)
        .map(PyWideRational)
        .map_err(refused)
}

/// Whether `error`, an exact number, is `float_error(value, claimed, unit)`, held by a checker
/// written apart, with no budget on its products. `unit` is `"exact"` when none is given.
#[pyfunction]
#[pyo3(signature = (value, claimed, error, unit = None))]
fn wide_check_float_error(
    value: &Bound<'_, PyAny>,
    claimed: &Bound<'_, PyAny>,
    error: &Bound<'_, PyAny>,
    unit: Option<&str>,
) -> PyResult<bool> {
    let (value, error) = (exact_value(value)?, exact_value(error)?);
    let claimed = claimed_float(claimed)?;
    wide::check_float_error(&value, claimed, &error, choice::<wide::ErrorUnit>(unit)?)
        .map_err(refused)
}

/// Exact numbers of any size from a sequence, each read at the ceiling as an exact number is read
/// here: a `WideRational`, a `WideInteger`, a `Rational`, an `int` or a `Fraction`. A `float` is
/// `InexactRefused`; text, whether an entry or the whole sequence, is `OutsideDomain`, so that a
/// string is never read character by character.
fn values(ob: &Bound<'_, PyAny>) -> PyResult<Vec<wide::WideRational>> {
    let not_a_list = || {
        refused(fastwsp::Error::OutsideDomain {
            operation: "a list of exact numbers",
            reason: format!("a value of the type {} is not a list", type_name(ob)),
        })
    };
    if ob.is_instance_of::<PyString>() || ob.is_instance_of::<PyBytes>() {
        return Err(not_a_list());
    }
    let items = ob.try_iter().map_err(|_| not_a_list())?;
    items.map(|x| exact_value(&x?)).collect()
}

/// Wide fractions as a tuple of `WideRational`.
fn wide_tuple<'py>(
    py: Python<'py>,
    values: &[wide::WideRational],
) -> PyResult<Bound<'py, PyTuple>> {
    PyTuple::new(py, values.iter().map(|x| PyWideRational(x.clone())))
}

/// A matrix of wide fractions, `rows × columns`, its entries given row by row, under a budget of
/// 64-bit limbs for each entry and for every number its elimination holds. Refused with
/// `OutsideDomain`: a budget outside 1 to 1,024; more than 64 rows or columns; `entries` not
/// `rows * columns` long; or `rows * (columns + rows + 1) * budget` past 2**20. An entry past the
/// budget is `BudgetSpent`.
#[pyclass(frozen, module = "fastwsp.ground.wide", name = "Matrix")]
pub(crate) struct PyMatrix(pub(crate) wide::Matrix);

#[pymethods]
impl PyMatrix {
    #[new]
    #[pyo3(signature = (rows, columns, entries, budget = Count(64)))]
    fn new(
        rows: Count<usize>,
        columns: Count<usize>,
        entries: &Bound<'_, PyAny>,
        budget: Count<u32>,
    ) -> PyResult<Self> {
        wide::Matrix::new(rows.0, columns.0, values(entries)?, budget.0)
            .map(Self)
            .map_err(refused)
    }

    /// The number of rows.
    #[getter]
    fn rows(&self) -> usize {
        self.0.rows()
    }

    /// The number of columns.
    #[getter]
    fn columns(&self) -> usize {
        self.0.columns()
    }

    /// The budget in 64-bit limbs.
    #[getter]
    fn budget(&self) -> u32 {
        self.0.budget()
    }

    /// The entry at `row` and `column`, counted from 0, or `None` outside the matrix.
    fn entry(&self, row: Count<usize>, column: Count<usize>) -> Option<PyWideRational> {
        self.0.entry(row.0, column.0).cloned().map(PyWideRational)
    }

    /// The canonical bytes: the line `wide matrix <rows> <columns>`, filled to a multiple of 8
    /// bytes, then the bytes of each entry, row by row. The budget is not in them.
    fn bytes<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &self.0.bytes())
    }

    /// The SHA-256 of the bytes, in lowercase hex.
    fn digest(&self) -> String {
        self.0.digest()
    }

    /// Equal when the shapes and the entries are, whatever the budgets.
    fn __eq__(&self, other: &PyMatrix) -> bool {
        self.0 == other.0
    }

    /// The hash of the canonical bytes, so equal matrices hash alike.
    fn __hash__(&self, py: Python<'_>) -> PyResult<isize> {
        PyBytes::new(py, &self.0.bytes()).hash()
    }

    fn __repr__(&self) -> String {
        format!(
            "Matrix(rows={}, columns={}, budget={})",
            self.0.rows(),
            self.0.columns(),
            self.0.budget()
        )
    }
}

/// What `eliminate` gives and `verify_elimination` checks: the rank, the pivot rows in the order
/// taken and the pivot columns, increasing; the factors of the pivot rows, `lower` (rank by rank, 1
/// on its diagonal and 0 above it) and `upper` (rank by columns, row `k` 0 before its pivot column
/// and not 0 at it), with `lower * upper` the pivot rows of the matrix; the reduced rows (rank by
/// columns, the identity on the pivot columns), of which every row of the matrix is a combination;
/// and, for a square matrix, the determinant (`None` for any other). The constructor tests the
/// shapes alone; whether the value belongs to a matrix is the checker's.
#[pyclass(frozen, module = "fastwsp.ground.wide", name = "Elimination")]
struct PyElimination(wide::Elimination);

#[pymethods]
impl PyElimination {
    #[new]
    #[pyo3(signature = (
        rows, columns, pivot_rows, pivot_columns, lower, upper, reduced, determinant,
        budget = Count(64)
    ))]
    #[allow(clippy::too_many_arguments)]
    fn new(
        rows: Count<usize>,
        columns: Count<usize>,
        pivot_rows: Vec<Count<usize>>,
        pivot_columns: Vec<Count<usize>>,
        lower: &Bound<'_, PyAny>,
        upper: &Bound<'_, PyAny>,
        reduced: &Bound<'_, PyAny>,
        determinant: Option<&Bound<'_, PyAny>>,
        budget: Count<u32>,
    ) -> PyResult<Self> {
        let indexes = |list: Vec<Count<usize>>| list.into_iter().map(|i| i.0).collect();
        let determinant = determinant.map(exact_value).transpose()?;
        wide::Elimination::new(
            rows.0,
            columns.0,
            indexes(pivot_rows),
            indexes(pivot_columns),
            values(lower)?,
            values(upper)?,
            values(reduced)?,
            determinant,
            budget.0,
        )
        .map(Self)
        .map_err(refused)
    }

    /// The number of rows of the matrix.
    #[getter]
    fn rows(&self) -> usize {
        self.0.rows()
    }

    /// The number of columns of the matrix.
    #[getter]
    fn columns(&self) -> usize {
        self.0.columns()
    }

    /// The budget in 64-bit limbs.
    #[getter]
    fn budget(&self) -> u32 {
        self.0.budget()
    }

    /// The rank: the number of pivots.
    #[getter]
    fn rank(&self) -> usize {
        self.0.rank()
    }

    /// The pivot rows, in the order taken.
    #[getter]
    fn pivot_rows<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        PyTuple::new(py, self.0.pivot_rows().iter().copied())
    }

    /// The pivot columns, increasing.
    #[getter]
    fn pivot_columns<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        PyTuple::new(py, self.0.pivot_columns().iter().copied())
    }

    /// `lower`, rank by rank, row by row.
    #[getter]
    fn lower<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        wide_tuple(py, self.0.lower())
    }

    /// `upper`, rank by columns, row by row.
    #[getter]
    fn upper<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        wide_tuple(py, self.0.upper())
    }

    /// The reduced rows, rank by columns, row by row.
    #[getter]
    fn reduced<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        wide_tuple(py, self.0.reduced())
    }

    /// The determinant of a square matrix, or `None`.
    #[getter]
    fn determinant(&self) -> Option<PyWideRational> {
        self.0.determinant().cloned().map(PyWideRational)
    }

    /// A basis of the null space, read from the reduced rows: for each column `f` that is not a
    /// pivot column, increasing, the vector that is 1 at `f`, 0 at every other column that is not a
    /// pivot column, and minus the reduced row's entry at `f` at each pivot column.
    fn null_space<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        let vectors = self
            .0
            .null_space()
            .iter()
            .map(|v| wide_tuple(py, v))
            .collect::<PyResult<Vec<_>>>()?;
        PyTuple::new(py, vectors)
    }

    /// The canonical bytes: the line `wide elimination <rows> <columns> <rank> <d>`, `d` 1 where a
    /// determinant follows and 0 where none does, filled to a multiple of 8 bytes; the pivot rows
    /// and then the pivot columns as little-endian `u64`; then the bytes of `lower`, `upper`,
    /// `reduced` and the determinant. The budget is not in them.
    fn bytes<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &self.0.bytes())
    }

    /// The SHA-256 of the bytes, in lowercase hex.
    fn digest(&self) -> String {
        self.0.digest()
    }

    /// Equal when every part is, whatever the budgets.
    fn __eq__(&self, other: &PyElimination) -> bool {
        self.0 == other.0
    }

    /// The hash of the canonical bytes, so equal eliminations hash alike.
    fn __hash__(&self, py: Python<'_>) -> PyResult<isize> {
        PyBytes::new(py, &self.0.bytes()).hash()
    }

    fn __repr__(&self) -> String {
        format!(
            "Elimination(rows={}, columns={}, rank={})",
            self.0.rows(),
            self.0.columns(),
            self.0.rank()
        )
    }
}

/// What `solve` gives and `verify_solution` checks: `Solution.solved(x)`, a point `x` with
/// `A x = b`, one entry a column, or `Solution.refuted(y)`, a combination `y` of the equations with
/// `y A = 0` and `y b != 0`, one entry a row, which proves that no point exists.
#[pyclass(frozen, module = "fastwsp.ground.wide", name = "Solution")]
struct PySolution(wide::Solution);

#[pymethods]
impl PySolution {
    /// A point claimed to solve the system.
    #[staticmethod]
    fn solved(x: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self(wide::Solution::solved(values(x)?)))
    }

    /// A combination of the equations claimed to prove that no point solves the system.
    #[staticmethod]
    fn refuted(y: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self(wide::Solution::refuted(values(y)?)))
    }

    /// Whether it is a point.
    #[getter]
    fn is_solved(&self) -> bool {
        self.0.is_solved()
    }

    /// The point, or `None` for a refutation.
    #[getter]
    fn point<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyTuple>>> {
        self.0.point().map(|x| wide_tuple(py, x)).transpose()
    }

    /// The combination of the equations, or `None` for a point.
    #[getter]
    fn combination<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyTuple>>> {
        self.0.combination().map(|y| wide_tuple(py, y)).transpose()
    }

    /// The smallest budget of its entries, 4,096 when it has none.
    #[getter]
    fn budget(&self) -> u32 {
        self.0.budget()
    }

    /// The canonical bytes: the line `wide solution x <len>` or `wide solution y <len>`, filled to
    /// a multiple of 8 bytes, then the bytes of each entry.
    fn bytes<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &self.0.bytes())
    }

    /// The SHA-256 of the bytes, in lowercase hex.
    fn digest(&self) -> String {
        self.0.digest()
    }

    /// Equal when the kinds and the entries are, whatever the budgets.
    fn __eq__(&self, other: &PySolution) -> bool {
        self.0 == other.0
    }

    /// The hash of the canonical bytes, so equal solutions hash alike.
    fn __hash__(&self, py: Python<'_>) -> PyResult<isize> {
        PyBytes::new(py, &self.0.bytes()).hash()
    }

    fn __repr__(&self) -> String {
        let (kind, len) = match (self.0.point(), self.0.combination()) {
            (Some(x), _) => ("solved", x.len()),
            (_, Some(y)) => ("refuted", y.len()),
            _ => ("?", 0),
        };
        format!("Solution({kind}, len={len})")
    }
}

/// The rank, the null space and the determinant of `a`, with the factors and the reduced rows that
/// prove them, by elimination free of fractions, each division exact, under the pivot rule `pivot`:
/// `"first"`, the first row not yet taken with an entry not zero in the pivot column, or
/// `"fewest_bits"`, the one whose entry has the fewest bits, the first of those on a tie. The rank,
/// the pivot columns, the reduced rows, the null space and the determinant do not depend on the
/// rule. A number past the matrix's budget is `BudgetSpent`, and nothing partial is returned.
#[pyfunction]
#[pyo3(signature = (a, pivot = None))]
fn wide_eliminate(a: &PyMatrix, pivot: Option<&str>) -> PyResult<PyElimination> {
    let pivot = choice::<wide::Pivot>(pivot)?;
    wide::eliminate(&a.0, pivot)
        .map(PyElimination)
        .map_err(refused)
}

/// The reasons `claimed` is not the elimination of `a`, empty when it is: by products and sums
/// alone, with no division and nothing of `eliminate`; it never refuses what `eliminate` gives.
#[pyfunction]
fn wide_verify_elimination(a: &PyMatrix, claimed: &PyElimination) -> PyResult<Vec<String>> {
    wide::verify_elimination(&a.0, &claimed.0).map_err(refused)
}

/// `A x = b` solved, or refuted with a combination of the equations, under the pivot rule `pivot`
/// (`"first"` or `"fewest_bits"`); `b` has one exact number for each row. A point is the same
/// under either rule; a refutation may differ, and each holds.
#[pyfunction]
#[pyo3(signature = (a, b, pivot = None))]
fn wide_solve(a: &PyMatrix, b: &Bound<'_, PyAny>, pivot: Option<&str>) -> PyResult<PySolution> {
    let pivot = choice::<wide::Pivot>(pivot)?;
    wide::solve(&a.0, &values(b)?, pivot)
        .map(PySolution)
        .map_err(refused)
}

/// The reasons `claimed` does not hold for `A x = b`, empty when it does: a point with `A x = b`,
/// or a combination with `y A = 0` and `y b != 0`.
#[pyfunction]
fn wide_verify_solution(
    a: &PyMatrix,
    b: &Bound<'_, PyAny>,
    claimed: &PySolution,
) -> PyResult<Vec<String>> {
    wide::verify_solution(&a.0, &values(b)?, &claimed.0).map_err(refused)
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let py = m.py();
    m.add("wide_WideInteger", py.get_type::<PyWideInteger>())?;
    m.add("wide_Division", py.get_type::<PyDivision>())?;
    m.add("wide_DigitDivision", py.get_type::<PyDigitDivision>())?;
    m.add("wide_WideRational", py.get_type::<PyWideRational>())?;
    m.add("wide_Root", py.get_type::<PyRoot>())?;
    m.add("wide_Matrix", py.get_type::<PyMatrix>())?;
    m.add("wide_Elimination", py.get_type::<PyElimination>())?;
    m.add("wide_Solution", py.get_type::<PySolution>())?;
    m.add_function(wrap_pyfunction!(wide_check_division, m)?)?;
    m.add_function(wrap_pyfunction!(wide_divide_digits, m)?)?;
    m.add_function(wrap_pyfunction!(wide_check_fraction, m)?)?;
    m.add_function(wrap_pyfunction!(wide_check_root, m)?)?;
    m.add_function(wrap_pyfunction!(wide_check_nearest, m)?)?;
    m.add_function(wrap_pyfunction!(wide_f64_of, m)?)?;
    m.add_function(wrap_pyfunction!(wide_nearest_f64_of, m)?)?;
    m.add_function(wrap_pyfunction!(wide_check_f64, m)?)?;
    m.add_function(wrap_pyfunction!(wide_check_f64_exact, m)?)?;
    m.add_function(wrap_pyfunction!(wide_check_nearest_exact, m)?)?;
    m.add_function(wrap_pyfunction!(wide_check_enclosure, m)?)?;
    m.add_function(wrap_pyfunction!(wide_whole_of, m)?)?;
    m.add_function(wrap_pyfunction!(wide_round_of, m)?)?;
    m.add_function(wrap_pyfunction!(wide_check_whole, m)?)?;
    m.add_function(wrap_pyfunction!(wide_check_rounded, m)?)?;
    m.add_function(wrap_pyfunction!(wide_check_division_rounded, m)?)?;
    m.add_function(wrap_pyfunction!(wide_float_steps, m)?)?;
    m.add_function(wrap_pyfunction!(wide_check_float_steps, m)?)?;
    m.add_function(wrap_pyfunction!(wide_float_error, m)?)?;
    m.add_function(wrap_pyfunction!(wide_check_float_error, m)?)?;
    m.add_function(wrap_pyfunction!(wide_eliminate, m)?)?;
    m.add_function(wrap_pyfunction!(wide_verify_elimination, m)?)?;
    m.add_function(wrap_pyfunction!(wide_solve, m)?)?;
    m.add_function(wrap_pyfunction!(wide_verify_solution, m)?)?;
    Ok(())
}
