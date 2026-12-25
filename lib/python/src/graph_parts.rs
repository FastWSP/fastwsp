//! The binding of the connected parts of `fastwsp::ground::graph`: the parts with their witness,
//! the fold that finds them online, and the check that reads the rows and the witness; and the
//! strongly connected parts with theirs, and their check.

use super::{locked, refused, Count, PyRows};
use fastwsp::ground::graph;
use pyo3::prelude::*;
use pyo3::types::PyBytes;

fn parts_list(v: Vec<Count<u32>>) -> Vec<u32> {
    v.into_iter().map(|x| x.0).collect()
}

/// The connected parts of a graph read without direction, with their witness (GRAPH-COMPONENTS):
/// for each node `labels()`, the least node of its part, `parents()`, the other end of its parent
/// edge (itself for a root), and `depths()`, 0 for a root and else its parent's depth and one.
/// `nodes()`, `count()` the number of parts, `bytes()` the canonical bytes and `digest()` their
/// SHA-256. `Components.from_parts(labels, parents, depths)` makes one from its lists, so that a
/// witness from elsewhere can be put to `components_check`; it refuses only unequal lengths.
#[pyclass(frozen, module = "fastwsp.ground.graph", name = "Components")]
struct PyComponents(graph::Components);

#[pymethods]
impl PyComponents {
    /// Parts from a label, a parent and a depth for each node. Nothing but the lengths is judged.
    #[staticmethod]
    fn from_parts(
        labels: Vec<Count<u32>>,
        parents: Vec<Count<u32>>,
        depths: Vec<Count<u32>>,
    ) -> PyResult<Self> {
        graph::Components::from_parts(parts_list(labels), parts_list(parents), parts_list(depths))
            .map(Self)
            .map_err(refused)
    }

    /// The number of nodes.
    fn nodes(&self) -> usize {
        self.0.nodes()
    }

    /// The number of parts.
    fn count(&self) -> usize {
        self.0.count()
    }

    /// For each node the least node of its part.
    fn labels(&self) -> Vec<u32> {
        self.0.labels().to_vec()
    }

    /// For each node the other end of its parent edge; itself for a root.
    fn parents(&self) -> Vec<u32> {
        self.0.parents().to_vec()
    }

    /// For each node its depth: 0 for a root, else its parent's depth and one.
    fn depths(&self) -> Vec<u32> {
        self.0.depths().to_vec()
    }

    /// The canonical bytes: the line `graph-components <n> <count>` filled to a multiple of 8
    /// bytes, then the labels, the parents and the depths as little-endian `u32`.
    fn bytes<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &self.0.bytes())
    }

    /// The SHA-256 of the bytes, in lowercase hex.
    fn digest(&self) -> String {
        self.0.digest()
    }

    fn __eq__(&self, other: &PyComponents) -> bool {
        self.0 == other.0
    }

    fn __repr__(&self) -> String {
        format!(
            "Components(nodes={}, count={})",
            self.0.nodes(),
            self.0.count()
        )
    }
}

/// Connected parts found online (GRAPH-COMPONENTS): `ComponentsFold(n)` over `n` nodes, at most
/// 16,777,216. `push(u, v)` takes one edge, read without direction, and is `True` where it joined
/// two parts; `merge(other)` takes in another fold over the same nodes; `finish()` gives the
/// `Components` so far; `nodes()`, and `count()` the number of parts so far. The parts do not
/// depend on the order of the edges or on where the stream was cut.
#[pyclass(frozen, module = "fastwsp.ground.graph", name = "ComponentsFold")]
struct PyComponentsFold(std::sync::Mutex<graph::ComponentsFold>);

#[pymethods]
impl PyComponentsFold {
    #[new]
    fn new(n: Count<usize>) -> PyResult<Self> {
        graph::ComponentsFold::new(n.0)
            .map(|fold| Self(std::sync::Mutex::new(fold)))
            .map_err(refused)
    }

    /// The number of nodes.
    fn nodes(&self) -> usize {
        locked(&self.0).nodes()
    }

    /// The number of parts so far.
    fn count(&self) -> usize {
        locked(&self.0).count()
    }

    /// One edge between `u` and `v`: `True` where it joined two parts. A node not below `n` is
    /// refused, and the fold is unchanged.
    fn push(&self, u: Count<usize>, v: Count<usize>) -> PyResult<bool> {
        let pushed = locked(&self.0).push(u.0, v.0);
        pushed.map_err(refused)
    }

    /// Takes in `other`, a fold over the same nodes. A fold merged with itself is unchanged.
    fn merge(&self, other: &PyComponentsFold) -> PyResult<()> {
        let theirs = locked(&other.0).clone();
        let merged = locked(&self.0).merge(&theirs);
        merged.map_err(refused)
    }

    /// The parts so far, each rooted at its least node.
    fn finish(&self) -> PyComponents {
        PyComponents(locked(&self.0).finish())
    }

    fn __repr__(&self) -> String {
        let fold = locked(&self.0);
        format!(
            "ComponentsFold(nodes={}, count={})",
            fold.nodes(),
            fold.count()
        )
    }
}

/// The connected parts of the rows, their edges read without direction and their weights not at
/// all (GRAPH-COMPONENTS), with a parent edge and a depth for each node.
#[pyfunction]
fn graph_components(rows: &PyRows) -> PyComponents {
    PyComponents(graph::components(&rows.0))
}

/// Checks parts against the rows, reading both and nothing else (GRAPH-COMPONENTS): `None` where
/// the labels are the connected parts of the rows, each named by its least node, or the refusal
/// that names the first node or edge that fails.
#[pyfunction]
fn graph_components_check(rows: &PyRows, parts: &PyComponents) -> PyResult<()> {
    graph::components_check(&rows.0, &parts.0).map_err(refused)
}

/// The strongly connected parts of a graph (GRAPH-STRONG), numbered so that every edge between two
/// parts goes from a lower number to a higher, with their witness: for each node `part()`, its
/// part's number; `out_parent()` and `out_depth()`, its place in a tree out of the part's least
/// node by shortest paths inside the part; `in_parent()` and `in_depth()`, the same in a tree into
/// it; and `cycle()`, a cycle of the graph, empty where it has none. `nodes()`, `count()` the
/// number of parts, `order()` the nodes by part number and then by node, `bytes()` the canonical
/// bytes and `digest()` their SHA-256. `StrongComponents.from_parts(part, out_parent, out_depth,
/// in_parent, in_depth, cycle)` makes one from its lists, so that a witness from elsewhere can be
/// put to `strong_check`; it refuses only unequal lengths and a part number not below the nodes.
#[pyclass(frozen, module = "fastwsp.ground.graph", name = "StrongComponents")]
struct PyStrongComponents(graph::StrongComponents);

#[pymethods]
impl PyStrongComponents {
    /// Strong parts from their six lists. Nothing but the lengths and the part numbers is judged.
    #[staticmethod]
    fn from_parts(
        part: Vec<Count<u32>>,
        out_parent: Vec<Count<u32>>,
        out_depth: Vec<Count<u32>>,
        in_parent: Vec<Count<u32>>,
        in_depth: Vec<Count<u32>>,
        cycle: Vec<Count<u32>>,
    ) -> PyResult<Self> {
        graph::StrongComponents::from_parts(
            parts_list(part),
            parts_list(out_parent),
            parts_list(out_depth),
            parts_list(in_parent),
            parts_list(in_depth),
            parts_list(cycle),
        )
        .map(Self)
        .map_err(refused)
    }

    /// The number of nodes.
    fn nodes(&self) -> usize {
        self.0.nodes()
    }

    /// The number of parts.
    fn count(&self) -> usize {
        self.0.count()
    }

    /// For each node its part's number.
    fn part(&self) -> Vec<u32> {
        self.0.part().to_vec()
    }

    /// For each node the node before it in the tree out of its part's root; itself for the root.
    fn out_parent(&self) -> Vec<u32> {
        self.0.out_parent().to_vec()
    }

    /// For each node the length of the shortest path from its part's root to it.
    fn out_depth(&self) -> Vec<u32> {
        self.0.out_depth().to_vec()
    }

    /// For each node the node after it in the tree into its part's root; itself for the root.
    fn in_parent(&self) -> Vec<u32> {
        self.0.in_parent().to_vec()
    }

    /// For each node the length of the shortest path from it to its part's root.
    fn in_depth(&self) -> Vec<u32> {
        self.0.in_depth().to_vec()
    }

    /// A cycle of the graph, each node once; empty where the graph has none.
    fn cycle(&self) -> Vec<u32> {
        self.0.cycle().to_vec()
    }

    /// The nodes by part number, and by node within a part.
    fn order(&self) -> Vec<u32> {
        self.0.order()
    }

    /// The canonical bytes: the line `graph-strong <n> <count> <c>` filled to a multiple of 8
    /// bytes, then the six lists as little-endian `u32`.
    fn bytes<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &self.0.bytes())
    }

    /// The SHA-256 of the bytes, in lowercase hex.
    fn digest(&self) -> String {
        self.0.digest()
    }

    fn __eq__(&self, other: &PyStrongComponents) -> bool {
        self.0 == other.0
    }

    fn __repr__(&self) -> String {
        format!(
            "StrongComponents(nodes={}, count={})",
            self.0.nodes(),
            self.0.count()
        )
    }
}

/// The strongly connected parts of the rows, their weights not read (GRAPH-STRONG), numbered so
/// that every edge between two parts goes forward, each with a tree out of its least node and a
/// tree into it, and a cycle where the graph has one.
#[pyfunction]
fn graph_strong_components(rows: &PyRows) -> PyStrongComponents {
    PyStrongComponents(graph::strong_components(&rows.0))
}

/// Checks strong parts against the rows, reading both and nothing else (GRAPH-STRONG): `None`
/// where the parts are the strongly connected parts of the rows, every edge between two going
/// forward, and the cycle a cycle of the rows, or else the rows have none; or the refusal that
/// names the first node or edge that fails.
#[pyfunction]
fn graph_strong_check(rows: &PyRows, parts: &PyStrongComponents) -> PyResult<()> {
    graph::strong_check(&rows.0, &parts.0).map_err(refused)
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let py = m.py();
    m.add("graph_Components", py.get_type::<PyComponents>())?;
    m.add("graph_ComponentsFold", py.get_type::<PyComponentsFold>())?;
    m.add_function(wrap_pyfunction!(graph_components, m)?)?;
    m.add_function(wrap_pyfunction!(graph_components_check, m)?)?;
    m.add(
        "graph_StrongComponents",
        py.get_type::<PyStrongComponents>(),
    )?;
    m.add_function(wrap_pyfunction!(graph_strong_components, m)?)?;
    m.add_function(wrap_pyfunction!(graph_strong_check, m)?)?;
    Ok(())
}
