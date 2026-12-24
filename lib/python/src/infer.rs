//! The binding of `fastwsp::know::infer`.

use super::{refused, Count};
use fastwsp::know::infer;
use pyo3::prelude::*;
use pyo3::types::PyBytes;

/// The most occurrences `HornRules` takes, one a rule and one a body atom: `2^24`.
const HORN_OCCURRENCES: usize = 1 << 24;

/// The rules as given, pairs `(body, head)`, read one by one into the core's form. The
/// occurrences, one a rule and one a body atom, are counted as they are read, and the reading
/// stops at the first one past `2^24`: what was read is by then more than `HornRules` takes, so
/// the core refuses it in its own words and the rest of the list is never held. No other test
/// is made here.
fn horn_rules_of(rules: &Bound<'_, PyAny>) -> PyResult<Vec<(Vec<u32>, u32)>> {
    let mut seen = 0usize;
    let mut out = Vec::new();
    for item in rules.try_iter()? {
        let (body, head): (Bound<'_, PyAny>, Count<u32>) = item?.extract()?;
        seen += 1;
        let mut atoms = Vec::new();
        for atom in body.try_iter()? {
            if seen > HORN_OCCURRENCES {
                break;
            }
            atoms.push(atom?.extract::<Count<u32>>()?.0);
            seen += 1;
        }
        out.push((atoms, head.0));
        if seen > HORN_OCCURRENCES {
            break;
        }
    }
    Ok(out)
}

/// If-then rules over the atoms `0..atoms` (INFER-HORN), in one canonical form: `rules` is a
/// list of pairs `(body, head)`, "if every atom of the body follows, the head follows", and a
/// fact is a rule with an empty body. Each body is kept sorted without repeats and the rules
/// sorted by head, then body, without repeats; a rule's index is its place in that order.
/// Refused with `OutsideDomain`: more than `2^22` atoms; more than `2^24` occurrences, counted
/// as given, one a rule and one a body atom; a head or a body atom that is not below `atoms`.
#[pyclass(frozen, eq, module = "fastwsp.know.infer", name = "HornRules")]
#[derive(Clone, PartialEq, Eq)]
pub struct PyHornRules(pub(crate) infer::HornRules);

#[pymethods]
impl PyHornRules {
    #[new]
    fn new(atoms: Count<u32>, rules: &Bound<'_, PyAny>) -> PyResult<Self> {
        infer::HornRules::new(atoms.0, &horn_rules_of(rules)?)
            .map(Self)
            .map_err(refused)
    }

    /// The number of atoms the rules speak of.
    fn atoms(&self) -> u32 {
        self.0.atoms()
    }

    fn __len__(&self) -> usize {
        self.0.len()
    }

    /// The rule at `index` in the canonical order, as `(body, head)` with the body ascending;
    /// None past the end.
    fn rule(&self, index: Count<usize>) -> Option<(Vec<u32>, u32)> {
        self.0
            .rule(index.0)
            .map(|(body, head)| (body.to_vec(), head))
    }

    /// Its canonical bytes.
    fn bytes<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &self.0.bytes())
    }

    /// The SHA-256 of `bytes()`, in hex.
    fn digest(&self) -> String {
        self.0.digest()
    }

    /// The rules whose bytes these are. Refused with `OutsideDomain`: bytes `bytes()` would not
    /// write, rules out of their canonical form among them.
    #[staticmethod]
    fn read(data: &[u8]) -> PyResult<Self> {
        infer::HornRules::read(data).map(Self).map_err(refused)
    }

    fn __repr__(&self) -> String {
        format!("HornRules(digest={:?})", self.0.digest())
    }
}

/// What follows from a set of rules (INFER-HORN), and its own certificate: for every atom its
/// stage, the least round in which it follows (0 where it does not), and its reason, the least
/// rule that gives it there. Made by `horn_closure` or read from bytes; a closure read from
/// bytes is a claim about some rules until `horn_check` accepts it.
#[pyclass(frozen, eq, module = "fastwsp.know.infer", name = "HornClosure")]
#[derive(Clone, PartialEq, Eq)]
pub struct PyHornClosure(pub(crate) infer::HornClosure);

#[pymethods]
impl PyHornClosure {
    /// The number of atoms the closure speaks of.
    fn atoms(&self) -> u32 {
        self.0.atoms()
    }

    /// How many atoms follow.
    fn count(&self) -> u32 {
        self.0.count()
    }

    /// Whether `atom` follows. Refused with `OutsideDomain` for an atom not below `atoms()`.
    fn follows(&self, atom: Count<u32>) -> PyResult<bool> {
        self.0.follows(atom.0).map_err(refused)
    }

    /// The least round in which `atom` follows, from 1; 0 where it does not follow. Refused
    /// with `OutsideDomain` for an atom not below `atoms()`.
    fn stage(&self, atom: Count<u32>) -> PyResult<u32> {
        self.0.stage(atom.0).map_err(refused)
    }

    /// The index of the rule that gives `atom` in its stage, or None where it does not follow.
    /// Refused with `OutsideDomain` for an atom not below `atoms()`.
    fn reason(&self, atom: Count<u32>) -> PyResult<Option<u32>> {
        self.0.reason(atom.0).map_err(refused)
    }

    /// The atoms that follow, ascending.
    fn derived(&self) -> Vec<u32> {
        self.0.derived()
    }

    /// The rules that derive `atom` from the facts, by index, each after the rules that give
    /// its body, the last one the reason of `atom`; empty where `atom` does not follow. Refused
    /// with `OutsideDomain`: an atom not below `atoms()`, rules over another number of atoms,
    /// or a closure that is not a derivation by these rules.
    fn derivation(&self, rules: &PyHornRules, atom: Count<u32>) -> PyResult<Vec<u32>> {
        self.0.derivation(&rules.0, atom.0).map_err(refused)
    }

    /// Its canonical bytes.
    fn bytes<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &self.0.bytes())
    }

    /// The SHA-256 of `bytes()`, in hex.
    fn digest(&self) -> String {
        self.0.digest()
    }

    /// The closure whose bytes these are. Refused with `OutsideDomain`: bytes `bytes()` would
    /// not write.
    #[staticmethod]
    fn read(data: &[u8]) -> PyResult<Self> {
        infer::HornClosure::read(data).map(Self).map_err(refused)
    }

    fn __repr__(&self) -> String {
        format!("HornClosure(digest={:?})", self.0.digest())
    }
}

/// What follows from `rules` (INFER-HORN): the least set of atoms closed under the rules, each
/// atom with its stage and its reason. It cannot be refused: the sizes were refused when the
/// rules were made.
#[pyfunction]
fn infer_horn_closure(rules: &PyHornRules) -> PyHornClosure {
    PyHornClosure(infer::horn_closure(&rules.0))
}

/// Accepts `closure` exactly when it is what follows from `rules`, reading the rules and the
/// closure alone; otherwise refused with `OutsideDomain`, naming the first test that fails with
/// its atom or rule.
#[pyfunction]
fn infer_horn_check(rules: &PyHornRules, closure: &PyHornClosure) -> PyResult<()> {
    infer::horn_check(&rules.0, &closure.0).map_err(refused)
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let py = m.py();
    m.add("infer_HornRules", py.get_type::<PyHornRules>())?;
    m.add("infer_HornClosure", py.get_type::<PyHornClosure>())?;
    m.add_function(wrap_pyfunction!(infer_horn_closure, m)?)?;
    m.add_function(wrap_pyfunction!(infer_horn_check, m)?)?;
    Ok(())
}
