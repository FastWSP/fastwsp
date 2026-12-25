//! The binding of the connected parts of `fastwsp::ground::graph`: the parts with their witness,
//! the fold that finds them online, and the check that reads the rows and the witness; and the
//! strongly connected parts with theirs, and their check.

use super::{count, nodes_of, refused, JsRows, Out};
use fastwsp::ground::graph;
use std::cell::RefCell;
use wasm_bindgen::prelude::*;

/// A list of nodes or depths going in: a `Uint32Array`, or an array of whole numbers.
fn parts_list(v: &JsValue, what: &'static str) -> Out<Vec<u32>> {
    Ok(nodes_of(v, what)?.into_iter().map(|x| x as u32).collect())
}

/// The connected parts of a graph read without direction, with their witness (GRAPH-COMPONENTS):
/// for each node `labels()`, the least node of its part, `parents()`, the other end of its parent
/// edge (itself for a root), and `depths()`, 0 for a root and else its parent's depth and one,
/// each a `Uint32Array`. `nodes()`, `count()` the number of parts, `bytes()` the canonical bytes,
/// a `Uint8Array`, and `digest()` their SHA-256. `Components.fromParts(labels, parents, depths)`
/// makes one from its lists, so that a witness from elsewhere can be put to `componentsCheck`; it
/// refuses only unequal lengths.
#[wasm_bindgen(js_name = Components)]
pub struct JsComponents(graph::Components);

#[wasm_bindgen(js_class = Components)]
impl JsComponents {
    /// Parts from a label, a parent and a depth for each node. Nothing but the lengths is judged.
    #[wasm_bindgen(js_name = fromParts)]
    pub fn from_parts(labels: JsValue, parents: JsValue, depths: JsValue) -> Out<JsComponents> {
        graph::Components::from_parts(
            parts_list(&labels, "labels")?,
            parts_list(&parents, "parents")?,
            parts_list(&depths, "depths")?,
        )
        .map(JsComponents)
        .map_err(refused)
    }

    /// The number of nodes.
    pub fn nodes(&self) -> usize {
        self.0.nodes()
    }

    /// The number of parts.
    pub fn count(&self) -> usize {
        self.0.count()
    }

    /// For each node the least node of its part.
    pub fn labels(&self) -> Vec<u32> {
        self.0.labels().to_vec()
    }

    /// For each node the other end of its parent edge; itself for a root.
    pub fn parents(&self) -> Vec<u32> {
        self.0.parents().to_vec()
    }

    /// For each node its depth: 0 for a root, else its parent's depth and one.
    pub fn depths(&self) -> Vec<u32> {
        self.0.depths().to_vec()
    }

    /// The canonical bytes: the line `graph-components <n> <count>` filled to a multiple of 8
    /// bytes, then the labels, the parents and the depths as little-endian `u32`.
    pub fn bytes(&self) -> Vec<u8> {
        self.0.bytes()
    }

    /// The SHA-256 of the bytes, in lowercase hex.
    pub fn digest(&self) -> String {
        self.0.digest()
    }

    pub fn equals(&self, other: &JsComponents) -> bool {
        self.0 == other.0
    }
}

/// Connected parts found online (GRAPH-COMPONENTS): `new ComponentsFold(n)` over `n` nodes, at
/// most 16,777,216. `push(u, v)` takes one edge, read without direction, and is `true` where it
/// joined two parts; `merge(other)` takes in another fold over the same nodes; `finish()` gives
/// the `Components` so far; `nodes()`, and `count()` the number of parts so far. The parts do not
/// depend on the order of the edges or on where the stream was cut.
#[wasm_bindgen(js_name = ComponentsFold)]
pub struct JsComponentsFold(RefCell<graph::ComponentsFold>);

#[wasm_bindgen(js_class = ComponentsFold)]
impl JsComponentsFold {
    #[wasm_bindgen(constructor)]
    pub fn new(n: JsValue) -> Out<JsComponentsFold> {
        graph::ComponentsFold::new(count(&n)?)
            .map(|fold| JsComponentsFold(RefCell::new(fold)))
            .map_err(refused)
    }

    /// The number of nodes.
    pub fn nodes(&self) -> usize {
        self.0.borrow().nodes()
    }

    /// The number of parts so far.
    pub fn count(&self) -> usize {
        self.0.borrow().count()
    }

    /// One edge between `u` and `v`: `true` where it joined two parts. A node not below `n` is
    /// refused, and the fold is unchanged.
    pub fn push(&self, u: JsValue, v: JsValue) -> Out<bool> {
        let (u, v) = (count(&u)?, count(&v)?);
        self.0.borrow_mut().push(u, v).map_err(refused)
    }

    /// Takes in `other`, a fold over the same nodes. A fold merged with itself is unchanged.
    pub fn merge(&self, other: &JsComponentsFold) -> Out<()> {
        let theirs = other.0.borrow().clone();
        self.0.borrow_mut().merge(&theirs).map_err(refused)
    }

    /// The parts so far, each rooted at its least node.
    pub fn finish(&self) -> JsComponents {
        JsComponents(self.0.borrow().finish())
    }
}

/// The connected parts of the rows, their edges read without direction and their weights not at
/// all (GRAPH-COMPONENTS), with a parent edge and a depth for each node.
#[wasm_bindgen]
pub fn graph_components(rows: &JsRows) -> JsComponents {
    JsComponents(graph::components(&rows.0))
}

/// Checks parts against the rows, reading both and nothing else (GRAPH-COMPONENTS): returns
/// where the labels are the connected parts of the rows, each named by its least node, and throws
/// the refusal that names the first node or edge that fails.
#[wasm_bindgen]
pub fn graph_components_check(rows: &JsRows, parts: &JsComponents) -> Out<()> {
    graph::components_check(&rows.0, &parts.0).map_err(refused)
}

/// The strongly connected parts of a graph (GRAPH-STRONG), numbered so that every edge between two
/// parts goes from a lower number to a higher, with their witness: for each node `part()`, its
/// part's number; `outParent()` and `outDepth()`, its place in a tree out of the part's least node
/// by shortest paths inside the part; `inParent()` and `inDepth()`, the same in a tree into it; and
/// `cycle()`, a cycle of the graph, empty where it has none; each a `Uint32Array`. `nodes()`,
/// `count()` the number of parts, `order()` the nodes by part number and then by node, `bytes()`
/// the canonical bytes, a `Uint8Array`, and `digest()` their SHA-256.
/// `StrongComponents.fromParts(part, outParent, outDepth, inParent, inDepth, cycle)` makes one from
/// its lists, so that a witness from elsewhere can be put to `strongCheck`; it refuses only unequal
/// lengths and a part number not below the nodes.
#[wasm_bindgen(js_name = StrongComponents)]
pub struct JsStrongComponents(graph::StrongComponents);

#[wasm_bindgen(js_class = StrongComponents)]
impl JsStrongComponents {
    /// Strong parts from their six lists. Nothing but the lengths and the part numbers is judged.
    #[wasm_bindgen(js_name = fromParts)]
    pub fn from_parts(
        part: JsValue,
        out_parent: JsValue,
        out_depth: JsValue,
        in_parent: JsValue,
        in_depth: JsValue,
        cycle: JsValue,
    ) -> Out<JsStrongComponents> {
        graph::StrongComponents::from_parts(
            parts_list(&part, "part")?,
            parts_list(&out_parent, "outParent")?,
            parts_list(&out_depth, "outDepth")?,
            parts_list(&in_parent, "inParent")?,
            parts_list(&in_depth, "inDepth")?,
            parts_list(&cycle, "cycle")?,
        )
        .map(JsStrongComponents)
        .map_err(refused)
    }

    /// The number of nodes.
    pub fn nodes(&self) -> usize {
        self.0.nodes()
    }

    /// The number of parts.
    pub fn count(&self) -> usize {
        self.0.count()
    }

    /// For each node its part's number.
    pub fn part(&self) -> Vec<u32> {
        self.0.part().to_vec()
    }

    /// For each node the node before it in the tree out of its part's root; itself for the root.
    #[wasm_bindgen(js_name = outParent)]
    pub fn out_parent(&self) -> Vec<u32> {
        self.0.out_parent().to_vec()
    }

    /// For each node the length of the shortest path from its part's root to it.
    #[wasm_bindgen(js_name = outDepth)]
    pub fn out_depth(&self) -> Vec<u32> {
        self.0.out_depth().to_vec()
    }

    /// For each node the node after it in the tree into its part's root; itself for the root.
    #[wasm_bindgen(js_name = inParent)]
    pub fn in_parent(&self) -> Vec<u32> {
        self.0.in_parent().to_vec()
    }

    /// For each node the length of the shortest path from it to its part's root.
    #[wasm_bindgen(js_name = inDepth)]
    pub fn in_depth(&self) -> Vec<u32> {
        self.0.in_depth().to_vec()
    }

    /// A cycle of the graph, each node once; empty where the graph has none.
    pub fn cycle(&self) -> Vec<u32> {
        self.0.cycle().to_vec()
    }

    /// The nodes by part number, and by node within a part.
    pub fn order(&self) -> Vec<u32> {
        self.0.order()
    }

    /// The canonical bytes: the line `graph-strong <n> <count> <c>` filled to a multiple of 8
    /// bytes, then the six lists as little-endian `u32`.
    pub fn bytes(&self) -> Vec<u8> {
        self.0.bytes()
    }

    /// The SHA-256 of the bytes, in lowercase hex.
    pub fn digest(&self) -> String {
        self.0.digest()
    }

    pub fn equals(&self, other: &JsStrongComponents) -> bool {
        self.0 == other.0
    }
}

/// The strongly connected parts of the rows, their weights not read (GRAPH-STRONG), numbered so
/// that every edge between two parts goes forward, each with a tree out of its least node and a
/// tree into it, and a cycle where the graph has one.
#[wasm_bindgen]
pub fn graph_strong_components(rows: &JsRows) -> JsStrongComponents {
    JsStrongComponents(graph::strong_components(&rows.0))
}

/// Checks strong parts against the rows, reading both and nothing else (GRAPH-STRONG): returns
/// where the parts are the strongly connected parts of the rows, every edge between two going
/// forward, and the cycle a cycle of the rows, or else the rows have none; and throws the refusal
/// that names the first node or edge that fails.
#[wasm_bindgen]
pub fn graph_strong_check(rows: &JsRows, parts: &JsStrongComponents) -> Out<()> {
    graph::strong_check(&rows.0, &parts.0).map_err(refused)
}
