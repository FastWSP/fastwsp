//! The binding of `fastwsp::ground::fact`.

use super::scan::PyNames;
use super::{fraction, locked, refused, Count, Exact, Signed};
use fastwsp::ground::fact;
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyBytes, PyFloat};

/// A statement as the tuple `(subject, relation, kind, value, denied, source, sureness)`.
type FactOut<'py> = (u32, u32, &'static str, i128, bool, u32, Bound<'py, PyAny>);

/// A finding as the tuple `(found, first, second)`.
type FindingOut<'py> = (&'static str, FactOut<'py>, FactOut<'py>);

/// The refusal of a tuple that is not a statement or a finding, or of a word that names no kind.
fn not_carried(operation: &'static str, reason: String) -> PyErr {
    refused(fastwsp::Error::OutsideDomain { operation, reason })
}

/// A kind of finding from its word: `"agrees"`, `"denied"` or `"two_values"`.
fn found_of(word: &str) -> PyResult<fact::Found> {
    match word {
        "agrees" => Ok(fact::Found::Agrees),
        "denied" => Ok(fact::Found::Denied),
        "two_values" => Ok(fact::Found::TwoValues),
        _ => Err(not_carried(
            "a kind of finding",
            format!("{word:?} is not \"agrees\", \"denied\" or \"two_values\""),
        )),
    }
}

/// The word of a kind of finding.
fn found_word(found: fact::Found) -> PyResult<&'static str> {
    match found {
        fact::Found::Agrees => Ok("agrees"),
        fact::Found::Denied => Ok("denied"),
        fact::Found::TwoValues => Ok("two_values"),
        _ => Err(not_carried(
            "a kind of finding",
            "a kind this binding does not carry".into(),
        )),
    }
}

/// A statement read from the tuple `(subject, relation, kind, value, denied, source, sureness)`:
/// `kind` the word `"name"` or `"whole"`, `value` an `int`, `denied` a `bool`, `sureness` an
/// exact number. A float for `value` or `sureness` is `InexactRefused`.
struct FactIn(fact::Fact);

impl<'py> FromPyObject<'_, 'py> for FactIn {
    type Error = PyErr;

    #[allow(clippy::type_complexity)]
    fn extract(ob: pyo3::Borrowed<'_, 'py, PyAny>) -> PyResult<Self> {
        const OP: &str = "a statement";
        let Ok((subject, relation, kind, value, denied, source, sureness)) = ob.extract::<(
            Bound<'py, PyAny>,
            Bound<'py, PyAny>,
            Bound<'py, PyAny>,
            Bound<'py, PyAny>,
            Bound<'py, PyAny>,
            Bound<'py, PyAny>,
            Bound<'py, PyAny>,
        )>() else {
            return Err(not_carried(OP, "it is not a tuple of seven parts".into()));
        };
        let subject = subject.extract::<Count<u32>>()?.0;
        let relation = relation.extract::<Count<u32>>()?.0;
        let Ok(kind) = kind.extract::<String>() else {
            return Err(not_carried(OP, "its kind is not a word".into()));
        };
        if value.is_instance_of::<PyFloat>() {
            return Err(refused(fastwsp::Error::InexactRefused {
                operation: "a float where an exact number is expected (give an int or a Fraction)",
            }));
        }
        let value = match kind.as_str() {
            "name" => fact::Value::Name(value.extract::<Count<u32>>()?.0),
            "whole" => fact::Value::Whole(value.extract::<Signed>()?.0),
            _ => {
                return Err(not_carried(
                    OP,
                    format!("the kind {kind:?} is not \"name\" or \"whole\""),
                ))
            }
        };
        if !denied.is_instance_of::<PyBool>() {
            return Err(not_carried(OP, "its denial is not a bool".into()));
        }
        let denied = denied.is_truthy()?;
        let source = source.extract::<Count<u32>>()?.0;
        let sureness = sureness.extract::<Exact>()?.0;
        fact::Fact::new(subject, relation, value, denied, source, sureness)
            .map(FactIn)
            .map_err(refused)
    }
}

/// A finding read from the tuple `(found, first, second)`: the word of its kind and its two
/// statements.
struct FindingIn(fact::Finding);

impl<'py> FromPyObject<'_, 'py> for FindingIn {
    type Error = PyErr;

    fn extract(ob: pyo3::Borrowed<'_, 'py, PyAny>) -> PyResult<Self> {
        const OP: &str = "a finding";
        let Ok((found, first, second)) =
            ob.extract::<(Bound<'py, PyAny>, Bound<'py, PyAny>, Bound<'py, PyAny>)>()
        else {
            return Err(not_carried(OP, "it is not a tuple of three parts".into()));
        };
        let Ok(found) = found.extract::<String>() else {
            return Err(not_carried(OP, "its kind is not a word".into()));
        };
        let found = found_of(&found)?;
        let first = first.extract::<FactIn>()?.0;
        let second = second.extract::<FactIn>()?.0;
        Ok(FindingIn(fact::Finding::new(found, first, second)))
    }
}

/// A statement as its tuple, the sureness a `Fraction`.
fn statement_out<'py>(py: Python<'py>, f: &fact::Fact) -> PyResult<FactOut<'py>> {
    let (kind, value) = match f.value() {
        fact::Value::Name(n) => ("name", i128::from(n)),
        fact::Value::Whole(w) => ("whole", w),
        _ => {
            return Err(not_carried(
                "a statement",
                "a value of a kind this binding does not carry".into(),
            ))
        }
    };
    Ok((
        f.subject(),
        f.relation(),
        kind,
        value,
        f.denied(),
        f.source(),
        fraction(py, &f.sureness())?,
    ))
}

/// Findings as their tuples.
fn findings_out<'py>(py: Python<'py>, list: &[fact::Finding]) -> PyResult<Vec<FindingOut<'py>>> {
    list.iter()
        .map(|g| {
            Ok((
                found_word(g.found())?,
                statement_out(py, &g.first())?,
                statement_out(py, &g.second())?,
            ))
        })
        .collect()
}

/// Tuples as findings.
fn findings_in(list: Vec<FindingIn>) -> Vec<fact::Finding> {
    list.into_iter().map(|g| g.0).collect()
}

/// A set of statements over the numbers of a table of names (FACT-STORE): `Store(names, single,
/// limit)`, holding no statement yet, `single` the relations allowed one value a subject and
/// `limit` the most statements it may hold (at most 4,194,304). A statement is the tuple
/// `(subject, relation, kind, value, denied, source, sureness)`: `subject`, `relation` and
/// `source` numbers of names, `kind` the word `"name"` or `"whole"`, `value` a name's number or a
/// whole number, `denied` a `bool` and `sureness` a `Fraction` from 0 to 1. The statements are
/// kept in one order whatever order they arrive in: `insert(fact)`, `len(s)`, `get(index)`
/// (`None` for none), `contains(fact)`, `range(subject, relation=None)`, and `bytes()`,
/// `digest()` and `Store.read(data, names, limit)`, which write the set, name it and read it
/// back. `count(found)` and `findings(found, skip, most)` (FACT-MERGE) give its agreements and
/// clashes, `found` the word `"agrees"`, `"denied"` or `"two_values"`.
#[pyclass(frozen, module = "fastwsp.ground.fact", name = "Store")]
struct PyFactStore(std::sync::Mutex<fact::Store>);

#[pymethods]
impl PyFactStore {
    /// The store of no statements over `names`. Refused with `OutsideDomain`: a `limit` above
    /// 4,194,304, and a relation of `single` that is not the number of a name.
    #[new]
    fn new(names: &PyNames, single: Vec<Count<u32>>, limit: Count<u32>) -> PyResult<Self> {
        let single: Vec<u32> = single.into_iter().map(|r| r.0).collect();
        fact::Store::new(&names.0, &single, limit.0)
            .map(|store| Self(std::sync::Mutex::new(store)))
            .map_err(refused)
    }

    /// Adds `fact`: `True` where it is new, `False` where it was already held. Refused with
    /// `OutsideDomain`, the store unchanged: a subject, relation, source or name that is not the
    /// number of a name, and a new statement in a store that already holds `limit()`.
    fn insert(&self, fact: FactIn) -> PyResult<bool> {
        locked(&self.0).insert(fact.0).map_err(refused)
    }

    /// How many statements the store holds.
    fn __len__(&self) -> usize {
        locked(&self.0).len()
    }

    /// The statement at `index` in the store's order, or `None` where there is none.
    fn get<'py>(&self, py: Python<'py>, index: Count<usize>) -> PyResult<Option<FactOut<'py>>> {
        let held = locked(&self.0).get(index.0);
        held.map(|f| statement_out(py, &f)).transpose()
    }

    /// Whether the store holds `fact`, every part equal.
    fn contains(&self, fact: FactIn) -> bool {
        locked(&self.0).contains(&fact.0)
    }

    /// Where the statements of `subject` stand, or of `subject` and `relation`: `(start, end)`,
    /// the first index and one past the last; equal where there is none.
    #[pyo3(signature = (subject, relation=None))]
    fn range(&self, subject: Count<u32>, relation: Option<Count<u32>>) -> (usize, usize) {
        locked(&self.0).range(subject.0, relation.map(|r| r.0))
    }

    /// The relations allowed one value a subject, increasing, each once.
    fn single(&self) -> Vec<u32> {
        locked(&self.0).single()
    }

    /// How many names the table holds.
    fn names_count(&self) -> u32 {
        locked(&self.0).names_count()
    }

    /// The digest of the table of names, in hex.
    fn names_digest(&self) -> String {
        locked(&self.0).names_digest()
    }

    /// The most statements the store may hold.
    fn limit(&self) -> u32 {
        locked(&self.0).limit()
    }

    /// The bytes: a line `facts <statements> <singles>`, padded with spaces to a multiple of 8
    /// bytes, the digest of the table of names and its count, the single relations, then each
    /// statement on 88 bytes, in the store's order.
    fn bytes<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &locked(&self.0).bytes())
    }

    /// The SHA-256 of `bytes()`, in hex.
    fn digest(&self) -> String {
        locked(&self.0).digest()
    }

    /// The store whose bytes these are, over `names`. Refused with `OutsideDomain`: bytes
    /// `bytes()` would not write, another table of names, a `limit` above 4,194,304, and more
    /// statements than `limit`.
    #[staticmethod]
    fn read(data: &[u8], names: &PyNames, limit: Count<u32>) -> PyResult<Self> {
        fact::Store::read(data, &names.0, limit.0)
            .map(|store| Self(std::sync::Mutex::new(store)))
            .map_err(refused)
    }

    /// How many findings of the kind `found` the store holds.
    fn count(&self, found: &str) -> PyResult<u64> {
        Ok(locked(&self.0).count(found_of(found)?))
    }

    /// The findings of the kind `found` numbered from `skip`, at most `most` of them, each a
    /// tuple `(found, first, second)` with both statements whole. Refused with `OutsideDomain`
    /// where `most` is above 65,536.
    fn findings<'py>(
        &self,
        py: Python<'py>,
        found: &str,
        skip: Count<u64>,
        most: Count<u32>,
    ) -> PyResult<Vec<FindingOut<'py>>> {
        let list = locked(&self.0)
            .findings(found_of(found)?, skip.0, most.0)
            .map_err(refused)?;
        findings_out(py, &list)
    }

    fn __eq__(&self, other: &Self) -> bool {
        std::ptr::eq(self, other) || *locked(&self.0) == *locked(&other.0)
    }

    fn __repr__(&self) -> String {
        let store = locked(&self.0);
        format!("Store(len={}, limit={})", store.len(), store.limit())
    }
}

/// The union of two stores over one table of names (FACT-MERGE): every statement of both, each
/// part unchanged, the single relations of both and the larger limit. Refused with
/// `OutsideDomain`: two tables of names, and a union of more statements than the larger limit.
#[pyfunction]
fn fact_merge(a: &PyFactStore, b: &PyFactStore) -> PyResult<PyFactStore> {
    let first = locked(&a.0);
    let merged = if std::ptr::eq(a, b) {
        fact::merge(&first, &first)
    } else {
        fact::merge(&first, &locked(&b.0))
    };
    merged
        .map(|store| PyFactStore(std::sync::Mutex::new(store)))
        .map_err(refused)
}

/// The bytes of a list of findings: a line `findings <count>`, padded with spaces to a multiple
/// of 8 bytes, then each finding on 184 bytes: its kind and its two statements.
#[pyfunction]
fn fact_findings_bytes<'py>(py: Python<'py>, findings: Vec<FindingIn>) -> Bound<'py, PyBytes> {
    PyBytes::new(py, &fact::findings_bytes(&findings_in(findings)))
}

/// The SHA-256 of `findings_bytes(findings)`, in hex.
#[pyfunction]
fn fact_findings_digest(findings: Vec<FindingIn>) -> String {
    fact::findings_digest(&findings_in(findings))
}

/// The reasons `merged` is not exactly the union of `a` and `b`, at most the first 8; empty when
/// it is. It trusts no merge: every statement and single relation is looked for by a plain walk.
#[pyfunction]
fn fact_verify_merge(a: &PyFactStore, b: &PyFactStore, merged: &PyFactStore) -> Vec<String> {
    let first = locked(&a.0);
    let second = (!std::ptr::eq(a, b)).then(|| locked(&b.0));
    let second: &fact::Store = second.as_deref().unwrap_or(&first);
    let third = (!std::ptr::eq(merged, a) && !std::ptr::eq(merged, b)).then(|| locked(&merged.0));
    let third: &fact::Store = match &third {
        Some(store) => store,
        None if std::ptr::eq(merged, a) => &first,
        None => second,
    };
    fact::verify_merge(&first, second, third)
}

/// The reasons `findings` is not exactly the findings of the kind `found` in `store`, in order,
/// at most the first 8; empty when it is. Refused with `BudgetSpent` where every finding given
/// is true and the recount needs more than `budget` comparisons.
#[pyfunction]
fn fact_verify(
    store: &PyFactStore,
    found: &str,
    findings: Vec<FindingIn>,
    budget: Count<u32>,
) -> PyResult<Vec<String>> {
    fact::verify(
        &locked(&store.0),
        found_of(found)?,
        &findings_in(findings),
        budget.0,
    )
    .map_err(refused)
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let py = m.py();
    m.add("fact_Store", py.get_type::<PyFactStore>())?;
    m.add_function(wrap_pyfunction!(fact_merge, m)?)?;
    m.add_function(wrap_pyfunction!(fact_findings_bytes, m)?)?;
    m.add_function(wrap_pyfunction!(fact_findings_digest, m)?)?;
    m.add_function(wrap_pyfunction!(fact_verify_merge, m)?)?;
    m.add_function(wrap_pyfunction!(fact_verify, m)?)?;
    Ok(())
}
