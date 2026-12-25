//! The binding of `fastwsp::make::concept`.

use super::{refused, Count};
use fastwsp::ground::bits::Bits;
use fastwsp::make::concept;
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyTuple};

/// A set given as its members: any sequence of whole numbers.
type ConceptMembers = Vec<Count<usize>>;

/// The capacity a set given for `attributes` attributes is read at: one past the most a table
/// may have where `attributes` passes it, so that a count the crate refuses sets no large set
/// aside before it is refused.
fn concept_capacity(attributes: usize) -> usize {
    attributes.min(concept::MAX_ATTRIBUTES + 1)
}

/// The set of `members` below `capacity`, as `Bits::from_members` reads it.
fn concept_set(capacity: usize, members: ConceptMembers) -> PyResult<Bits> {
    let members: Vec<usize> = members.into_iter().map(|x| x.0).collect();
    Bits::from_members(capacity, &members).map_err(refused)
}

/// A set as a tuple of its members, increasing.
fn concept_members<'py>(py: Python<'py>, b: &Bits) -> PyResult<Bound<'py, PyTuple>> {
    PyTuple::new(py, b.members().collect::<Vec<usize>>())
}

/// A table of objects and attributes (CONCEPT-CLOSURE): `rows` holds, for each object in turn,
/// the attributes it has, each a whole number below `attributes`. Refused with `OutsideDomain`
/// past 1,024 attributes, 65,536 rows or 4,194,304 cells, or for a member not below `attributes`.
#[pyclass(frozen, eq, module = "fastwsp.make.concept", name = "Context")]
#[derive(Clone, PartialEq, Eq)]
pub struct PyConceptContext(pub(crate) concept::Context);

impl PyConceptContext {
    /// The class of a table of the crate.
    pub(crate) fn of(context: concept::Context) -> Self {
        Self(context)
    }
}

#[pymethods]
impl PyConceptContext {
    #[new]
    fn new(attributes: Count<usize>, rows: Vec<ConceptMembers>) -> PyResult<Self> {
        let width = concept_capacity(attributes.0);
        let rows = rows
            .into_iter()
            .map(|r| concept_set(width, r))
            .collect::<PyResult<Vec<Bits>>>()?;
        concept::Context::new(attributes.0, rows)
            .map(Self::of)
            .map_err(refused)
    }

    /// The number of objects.
    #[getter]
    fn objects(&self) -> usize {
        self.0.objects()
    }

    /// The number of attributes.
    #[getter]
    fn attributes(&self) -> usize {
        self.0.attributes()
    }

    /// The attributes `object` has, as a tuple; None past the last object.
    fn row<'py>(
        &self,
        py: Python<'py>,
        object: Count<usize>,
    ) -> PyResult<Option<Bound<'py, PyTuple>>> {
        self.0
            .row(object.0)
            .map(|b| concept_members(py, b))
            .transpose()
    }

    /// The group of `attributes`: every object whose row holds them all, as a tuple.
    fn extent<'py>(
        &self,
        py: Python<'py>,
        attributes: ConceptMembers,
    ) -> PyResult<Bound<'py, PyTuple>> {
        let b = concept_set(self.0.attributes(), attributes)?;
        concept_members(py, &self.0.extent(&b).map_err(refused)?)
    }

    /// What `objects` share: every attribute in all their rows, as a tuple; every attribute
    /// when `objects` is empty.
    fn intent<'py>(
        &self,
        py: Python<'py>,
        objects: ConceptMembers,
    ) -> PyResult<Bound<'py, PyTuple>> {
        let a = concept_set(self.0.objects(), objects)?;
        concept_members(py, &self.0.intent(&a).map_err(refused)?)
    }

    /// The closure of `attributes`: what its group shares, as a tuple.
    fn closure<'py>(
        &self,
        py: Python<'py>,
        attributes: ConceptMembers,
    ) -> PyResult<Bound<'py, PyTuple>> {
        let b = concept_set(self.0.attributes(), attributes)?;
        concept_members(py, &self.0.closure(&b).map_err(refused)?)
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
        format!("Context(digest={:?})", self.0.digest())
    }
}

/// Closed sets that follow one another in the order (CONCEPT-CLOSURE): `after`, the set it
/// starts after (None: from the first closed set), and the sets listed. Built as a value to be
/// checked by `verify_listing`; refused with `OutsideDomain` past 1,024 attributes or 65,536
/// sets, for a member not below `attributes`, or for sets not strictly rising in the order after
/// `after`.
#[pyclass(frozen, eq, module = "fastwsp.make.concept", name = "Listing")]
#[derive(Clone, PartialEq, Eq)]
pub struct PyConceptListing(pub(crate) concept::Listing);

impl PyConceptListing {
    /// The class of a listing of the crate.
    pub(crate) fn of(listing: concept::Listing) -> Self {
        Self(listing)
    }
}

#[pymethods]
impl PyConceptListing {
    #[new]
    fn new(
        attributes: Count<usize>,
        after: Option<ConceptMembers>,
        intents: Vec<ConceptMembers>,
    ) -> PyResult<Self> {
        let width = concept_capacity(attributes.0);
        let after = after.map(|a| concept_set(width, a)).transpose()?;
        let intents = intents
            .into_iter()
            .map(|b| concept_set(width, b))
            .collect::<PyResult<Vec<Bits>>>()?;
        concept::Listing::new(attributes.0, after, intents)
            .map(Self::of)
            .map_err(refused)
    }

    /// The number of attributes of its table.
    #[getter]
    fn attributes(&self) -> usize {
        self.0.attributes()
    }

    /// The set it starts after, as a tuple; None: from the first closed set.
    #[getter]
    fn after<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyTuple>>> {
        self.0.after().map(|b| concept_members(py, b)).transpose()
    }

    /// The sets listed, in the order, as a tuple of tuples.
    #[getter]
    fn intents<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        let sets = self
            .0
            .intents()
            .iter()
            .map(|b| concept_members(py, b))
            .collect::<PyResult<Vec<_>>>()?;
        PyTuple::new(py, sets)
    }

    /// The set to go on from: the last listed, else the set it starts after; None for neither.
    #[getter]
    fn last<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyTuple>>> {
        self.0.last().map(|b| concept_members(py, b)).transpose()
    }

    /// True when the last set is the whole attribute set: no closed set follows.
    #[getter]
    fn ended(&self) -> bool {
        self.0.ended()
    }

    /// True when it starts at the first closed set and has ended: every closed set of a table.
    #[getter]
    fn whole(&self) -> bool {
        self.0.whole()
    }

    fn __len__(&self) -> usize {
        self.0.len()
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
        format!("Listing(digest={:?})", self.0.digest())
    }
}

/// Rules over a table's attributes (CONCEPT-IMPLICATIONS): `rules` holds pairs
/// `(premise, conclusion)`, the premises strictly rising in the order. Built as a value to be
/// checked by `verify_basis`; refused with `OutsideDomain` past 1,024 attributes or 65,536 rules,
/// for a member not below `attributes`, an empty conclusion or one that shares a member with its
/// premise, or premises not strictly rising.
#[pyclass(frozen, eq, module = "fastwsp.make.concept", name = "Basis")]
#[derive(Clone, PartialEq, Eq)]
pub struct PyConceptBasis(pub(crate) concept::Basis);

impl PyConceptBasis {
    /// The class of a base of the crate.
    pub(crate) fn of(basis: concept::Basis) -> Self {
        Self(basis)
    }
}

#[pymethods]
impl PyConceptBasis {
    #[new]
    fn new(
        attributes: Count<usize>,
        rules: Vec<(ConceptMembers, ConceptMembers)>,
    ) -> PyResult<Self> {
        let width = concept_capacity(attributes.0);
        let rules = rules
            .into_iter()
            .map(|(p, q)| Ok((concept_set(width, p)?, concept_set(width, q)?)))
            .collect::<PyResult<Vec<(Bits, Bits)>>>()?;
        concept::Basis::new(attributes.0, rules)
            .map(Self::of)
            .map_err(refused)
    }

    /// The number of attributes of its table.
    #[getter]
    fn attributes(&self) -> usize {
        self.0.attributes()
    }

    /// The rules, in the order of their premises, as a tuple of pairs of tuples.
    #[getter]
    fn rules<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        let pairs = self
            .0
            .rules()
            .iter()
            .map(|(p, q)| PyTuple::new(py, [concept_members(py, p)?, concept_members(py, q)?]))
            .collect::<PyResult<Vec<_>>>()?;
        PyTuple::new(py, pairs)
    }

    /// The least set that holds `attributes` and keeps every rule, as a tuple.
    fn closure<'py>(
        &self,
        py: Python<'py>,
        attributes: ConceptMembers,
    ) -> PyResult<Bound<'py, PyTuple>> {
        let b = concept_set(concept_capacity(self.0.attributes()), attributes)?;
        concept_members(py, &self.0.closure(&b).map_err(refused)?)
    }

    fn __len__(&self) -> usize {
        self.0.len()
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
        format!("Basis(digest={:?})", self.0.digest())
    }
}

/// The closed set that follows `after` in the order (CONCEPT-CLOSURE), as a tuple; the first
/// closed set when `after` is None; None when none follows. `after` need not be closed.
#[pyfunction]
#[pyo3(signature = (context, after = None))]
fn concept_next_intent<'py>(
    py: Python<'py>,
    context: &PyConceptContext,
    after: Option<ConceptMembers>,
) -> PyResult<Option<Bound<'py, PyTuple>>> {
    let after = after
        .map(|a| concept_set(context.0.attributes(), a))
        .transpose()?;
    concept::next_intent(&context.0, after.as_ref())
        .map_err(refused)?
        .map(|b| concept_members(py, &b))
        .transpose()
}

/// The first `limit` closed sets after `after` (from the first closed set when None), in the
/// order (CONCEPT-CLOSURE); fewer only where they end. Refused with `OutsideDomain` for `limit`
/// past 65,536.
#[pyfunction]
fn concept_concepts(
    context: &PyConceptContext,
    after: Option<ConceptMembers>,
    limit: Count<usize>,
) -> PyResult<PyConceptListing> {
    let after = after
        .map(|a| concept_set(context.0.attributes(), a))
        .transpose()?;
    concept::concepts(&context.0, after.as_ref(), limit.0)
        .map(PyConceptListing::of)
        .map_err(refused)
}

/// The reasons `listing` is not closed sets of `context` that follow one another in the order,
/// read from the table alone; empty when it is.
#[pyfunction]
fn concept_verify_listing(
    context: &PyConceptContext,
    listing: &PyConceptListing,
) -> PyResult<Vec<String>> {
    concept::verify_listing(&context.0, &listing.0).map_err(refused)
}

/// The canonical base of the rules that hold in `context` (CONCEPT-IMPLICATIONS): one rule for
/// each pseudo-closed set, each giving what its closure adds. Refused with `OutsideDomain` past
/// 65,536 rules and with `BudgetSpent` where the closed and pseudo-closed sets outnumber
/// `budget`; `budget` past 2^32 - 1 is refused as `Overflow`.
#[pyfunction]
fn concept_implications(
    context: &PyConceptContext,
    budget: Count<u32>,
) -> PyResult<PyConceptBasis> {
    concept::implications(&context.0, budget.0)
        .map(PyConceptBasis::of)
        .map_err(refused)
}

/// The reasons `basis` is not the canonical base of `context`, proved from the table and
/// `listing`, which must be every closed set of the table; empty when it is.
#[pyfunction]
fn concept_verify_basis(
    context: &PyConceptContext,
    listing: &PyConceptListing,
    basis: &PyConceptBasis,
) -> PyResult<Vec<String>> {
    concept::verify_basis(&context.0, &listing.0, &basis.0).map_err(refused)
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let py = m.py();
    m.add("concept_Context", py.get_type::<PyConceptContext>())?;
    m.add("concept_Listing", py.get_type::<PyConceptListing>())?;
    m.add("concept_Basis", py.get_type::<PyConceptBasis>())?;
    m.add_function(wrap_pyfunction!(concept_next_intent, m)?)?;
    m.add_function(wrap_pyfunction!(concept_concepts, m)?)?;
    m.add_function(wrap_pyfunction!(concept_verify_listing, m)?)?;
    m.add_function(wrap_pyfunction!(concept_implications, m)?)?;
    m.add_function(wrap_pyfunction!(concept_verify_basis, m)?)?;
    Ok(())
}
