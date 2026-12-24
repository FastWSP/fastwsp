// Connected parts with their witness (GRAPH-COMPONENTS), from Node against the npm package: the examples with the
// bytes and digests Rust and Python give, the fold at every cut, the check on true and on forged witnesses, and what
// is refused. The digests are checked against node:crypto, not against the package.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { test } from "node:test";
import { ground } from "@fastwsp/fastwsp";

const { Components, ComponentsFold, Rows, components, componentsCheck } = ground.graph;

const TRIANGLE_PAIR_TAIL = [[0, 1], [1, 2], [2, 0], [2, 3], [3, 4], [4, 3], [5, 4]];
// Nodes, edges, then the labels, the parents, the depths and the first sixteen hex digits of the digest.
const EXAMPLES = [
  [0, [], [], [], [], "d6f865101e067110"],
  [1, [], [0], [0], [0], "6b5cd16e753159f0"],
  [1, [[0, 0]], [0], [0], [0], "6b5cd16e753159f0"],
  [2, [[0, 1], [1, 0]], [0, 0], [0, 0], [0, 1], "80d79032e9f7073f"],
  [4, [[0, 1], [1, 2]], [0, 0, 0, 3], [0, 0, 1, 3], [0, 1, 2, 0], "f03e5b8818514ddd"],
  [6, TRIANGLE_PAIR_TAIL, [0, 0, 0, 0, 0, 0], [0, 0, 1, 2, 3, 4], [0, 1, 2, 3, 4, 5], "c51acd91801c0861"],
  [6, [[0, 5], [5, 3], [3, 5], [3, 4], [4, 2], [2, 4], [1, 1]], [0, 1, 0, 0, 0, 0], [0, 1, 4, 5, 3, 0],
    [0, 0, 4, 2, 3, 1], "3bee04df14d06080"],
  [5, [[3, 1], [4, 1], [2, 0]], [0, 1, 0, 1, 1], [0, 1, 0, 1, 1], [0, 0, 1, 1, 1], "568bd32cca5ecc05"],
  [8, [[0, 1], [1, 2], [1, 7], [2, 3], [2, 6], [3, 4], [4, 2], [4, 5], [6, 3], [6, 5], [7, 0], [7, 6]],
    [0, 0, 0, 0, 0, 0, 0, 0], [0, 0, 1, 2, 3, 4, 2, 1], [0, 1, 2, 3, 4, 5, 3, 2], "a53d70c0d7edff52"],
];
// Not a count, or past what one holds.
const NOT_COUNTS = [-1, 2n ** 64n, 2n ** 127n - 1n, -(2n ** 127n), 1.5, "x", null, NaN];

const sha = (bytes) => createHash("sha256").update(bytes).digest("hex");
const rows = (n, edges) => new Rows(n, edges.map((e) => e[0]), edges.map((e) => e[1]), edges.map(() => 1));
const fold = (n, edges) => {
  const made = new ComponentsFold(n);
  for (const [u, v] of edges) made.push(u, v);
  return made;
};
const merged = (n, ...pieces) => {
  const whole = new ComponentsFold(n);
  for (const piece of pieces) whole.merge(fold(n, piece));
  return whole;
};
const lists = (parts) => [[...parts.labels()], [...parts.parents()], [...parts.depths()]];
// The labels by closure, apart from the package: each node's label is the least node it is joined to.
const closure = (n, edges) => {
  const joined = Array.from({ length: n }, (_, v) => 1 << v);
  for (let changed = true; changed;) {
    changed = false;
    for (const [u, v] of edges) {
      const both = joined[u] | joined[v];
      if (both !== joined[u] || both !== joined[v]) [joined[u], joined[v], changed] = [both, both, true];
    }
  }
  return joined.map((set) => 31 - Math.clz32(set & -set));
};
const nameOf = (call) => {
  try {
    call();
  } catch (e) {
    assert.ok(e instanceof Error);
    return e.name;
  }
  return null;
};
const refusal = (operation, words) => (e) => {
  assert.ok(e instanceof Error);
  assert.equal(e.name, "OutsideDomain");
  assert.equal(e.operation, operation);
  assert.ok(String(e.reason).includes(words), `${e.reason} | ${words}`);
  return true;
};

test("ground.graph.components: the examples give their parts, their bytes and their digests", () => {
  for (const [n, edges, labels, parents, depths, digest] of EXAMPLES) {
    const parts = components(rows(n, edges));
    assert.ok(parts.labels() instanceof Uint32Array);
    assert.deepEqual(lists(parts), [labels, parents, depths], JSON.stringify(edges));
    assert.deepEqual([parts.nodes(), parts.count()], [n, new Set(labels).size]);
    const line = `graph-components ${n} ${new Set(labels).size}`;
    const data = parts.bytes();
    assert.ok(data instanceof Uint8Array);
    assert.equal(data.length, Math.ceil((line.length + 1) / 8) * 8 + 12 * n);
    assert.equal(new TextDecoder().decode(data.subarray(0, data.length - 12 * n)).trimEnd(), line);
    const view = new DataView(data.buffer, data.byteOffset + data.length - 12 * n);
    const numbers = Array.from({ length: 3 * n }, (_, k) => view.getUint32(4 * k, true));
    assert.deepEqual(numbers, [...labels, ...parents, ...depths]);
    assert.equal(parts.digest().slice(0, 16), digest);
    assert.equal(parts.digest(), sha(data));
    assert.equal(componentsCheck(rows(n, edges), parts), undefined);
    const made = Components.fromParts(labels, parents, depths);
    assert.ok(made.equals(parts));
    assert.ok(Components.fromParts(Uint32Array.from(labels), Uint32Array.from(parents), Uint32Array.from(depths))
      .equals(parts));
    assert.deepEqual([...made.bytes()], [...data]);
  }
  assert.ok(!components(rows(2, [])).equals(components(rows(2, [[0, 1]]))));
});

test("ground.graph.Components: the bytes of two joined nodes are the forty-eight written out", () => {
  const parts = components(rows(2, [[0, 1], [1, 0]]));
  assert.equal(Buffer.from(parts.bytes()).toString("hex"), "67726170682d636f6d706f6e656e7473203220312020200a"
    + "000000000000000000000000000000000000000001000000");
  assert.equal(new TextDecoder().decode(components(rows(0, [])).bytes()), "graph-components 0 0   \n");
});

test("ground.graph.ComponentsFold: the example of Galler & Fisher has their two classes", () => {
  // Galler & Fisher (1964): the statement (2) of p. 301, its groups of p. 302; X, Y, Q, J, K, Z, U, V, M, N as 0 to 9.
  const pairs = [[0, 1], [2, 3], [3, 4], [1, 5], [6, 7], [1, 2], [6, 8], [8, 9]];
  const made = new ComponentsFold(10);
  assert.deepEqual(pairs.map(([u, v]) => made.push(u, v)), Array(8).fill(true));
  assert.equal(made.push(7, 8), false);
  const parts = made.finish();
  assert.deepEqual([...parts.labels()], [0, 0, 0, 0, 0, 0, 6, 6, 6, 6]);
  assert.deepEqual([parts.count(), made.count()], [2, 2]);
  assert.deepEqual([...components(rows(10, pairs)).labels()], [...parts.labels()]);
  componentsCheck(rows(10, pairs), parts);
  // Their tree links the root Q under X, along no pair: as a witness it is refused.
  const theirs = Components.fromParts([0, 0, 0, 0, 0, 0, 6, 6, 6, 6], [0, 0, 0, 2, 2, 0, 6, 6, 6, 6],
    [0, 1, 1, 2, 2, 1, 0, 1, 1, 1]);
  assert.throws(() => componentsCheck(rows(10, pairs), theirs),
    refusal("graph components check", "node 2: no edge joins it to its parent 0"));
});

test("ground.graph.ComponentsFold: a stream of edges is folded, cut and merged", () => {
  const stream = [[5, 4], [0, 1], [4, 3], [1, 2], [2, 0], [2, 3]];
  const whole = new ComponentsFold(6);
  assert.deepEqual(stream.map(([u, v]) => whole.push(u, v)), [true, true, true, true, false, true]);
  assert.deepEqual([whole.nodes(), whole.count()], [6, 1]);
  const parts = whole.finish();
  assert.deepEqual(lists(parts), [[0, 0, 0, 0, 0, 0], [0, 0, 1, 2, 3, 4], [0, 1, 2, 3, 4, 5]]);
  const cut = merged(6, stream.slice(0, 3), stream.slice(3));
  assert.ok(cut.finish().equals(parts));
  componentsCheck(rows(6, stream), cut.finish());
  // A new fold changes nothing on either side, and a fold merged with itself is unchanged.
  whole.merge(new ComponentsFold(6));
  assert.equal(whole.merge(whole), undefined);
  assert.equal(whole.count(), 1);
  assert.ok(whole.finish().equals(parts));
  const ontoNew = new ComponentsFold(6);
  ontoNew.merge(whole);
  assert.ok(ontoNew.finish().equals(parts));
  const half = fold(6, stream.slice(0, 2));
  half.merge(half);
  assert.equal(half.count(), 4);
  assert.ok(half.finish().equals(fold(6, stream.slice(0, 2)).finish()));
  // A loop joins nothing; a BigInt is a count as a number is.
  const alone = new ComponentsFold(3n);
  assert.equal(alone.push(1, 1), false);
  assert.equal(alone.push(2n, 0), true);
  assert.deepEqual([alone.count(), ...lists(alone.finish())], [2, [0, 1, 0], [0, 1, 0], [0, 0, 1]]);
});

test("ground.graph.components: every graph of up to three nodes has its parts and passes the check", () => {
  for (let n = 0; n <= 3; n += 1) {
    const pairs = [];
    for (let u = 0; u < n; u += 1) for (let v = 0; v < n; v += 1) pairs.push([u, v]);
    for (let mask = 0; mask < 2 ** pairs.length; mask += 1) {
      const edges = pairs.filter((_, k) => (mask >> k) & 1);
      const parts = components(rows(n, edges));
      assert.deepEqual([...parts.labels()], closure(n, edges), JSON.stringify(edges));
      assert.equal(parts.count(), new Set(parts.labels()).size);
      componentsCheck(rows(n, edges), parts);
      // The edges above are in row order: the fold pushed with them gives the same value.
      assert.ok(fold(n, edges).finish().equals(parts), JSON.stringify(edges));
    }
  }
});

test("ground.graph.ComponentsFold: every sequence of up to three edges on three nodes, at every cut", () => {
  const pairs = [];
  for (let u = 0; u < 3; u += 1) for (let v = 0; v < 3; v += 1) pairs.push([u, v]);
  for (let length = 0; length <= 3; length += 1) {
    for (let code = 0; code < 9 ** length; code += 1) {
      const sequence = Array.from({ length }, (_, at) => pairs[Math.floor(code / 9 ** at) % 9]);
      const whole = fold(3, sequence);
      const labels = [...whole.finish().labels()];
      assert.deepEqual(labels, closure(3, sequence), JSON.stringify(sequence));
      const counted = new ComponentsFold(3);
      const kept = sequence.filter(([u, v]) => counted.push(u, v)).length;
      assert.deepEqual([whole.count(), whole.finish().count()], [3 - kept, 3 - kept]);
      const turned = sequence.map(([u, v]) => [v, u]).reverse();
      assert.deepEqual([...fold(3, turned).finish().labels()], labels);
      for (let cut = 0; cut <= length; cut += 1) {
        for (const pieces of [[sequence.slice(0, cut), sequence.slice(cut)], [sequence.slice(cut), sequence.slice(0, cut)]]) {
          const both = merged(3, ...pieces);
          assert.deepEqual([...both.finish().labels()], labels);
          assert.equal(both.count(), whole.count());
          componentsCheck(rows(3, sequence), both.finish());
        }
      }
    }
  }
});

test("ground.graph.ComponentsFold: what is refused is refused and leaves the fold as it was", () => {
  for (const n of [2 ** 24 + 1, 2 ** 31]) {
    assert.throws(() => new ComponentsFold(n), refusal("graph components", "past the 16777216 a fold takes"));
  }
  const two = new ComponentsFold(2);
  for (const [u, v] of [[0, 2], [2, 0], [2, 2], [2 ** 30, 0]]) {
    assert.throws(() => two.push(u, v), refusal("graph components", "names a node not below the 2 nodes"));
  }
  // What is no count is refused as the rows refuse it, before anything is read.
  for (const bad of NOT_COUNTS) {
    const name = nameOf(() => new Rows(bad, [], [], []));
    assert.notEqual(name, null, String(bad));
    assert.equal(nameOf(() => new ComponentsFold(bad)), name, String(bad));
    assert.equal(nameOf(() => two.push(bad, 0)), name, String(bad));
    assert.equal(nameOf(() => two.push(0, bad)), name, String(bad));
    assert.equal(nameOf(() => Components.fromParts([bad], [0], [0])), name, String(bad));
  }
  assert.equal(two.count(), 2);
  assert.ok(two.finish().equals(new ComponentsFold(2).finish()));
  const none = new ComponentsFold(0);
  assert.throws(() => none.push(0, 0), refusal("graph components", "not below the 0 nodes"));
  assert.deepEqual([none.nodes(), none.count(), none.finish().nodes()], [0, 0, 0]);
  assert.equal(two.push(1, 0), true);
  assert.throws(() => two.merge(fold(3, [[1, 2]])),
    refusal("graph components", "a fold over 3 nodes merged into one over 2"));
  assert.deepEqual([two.count(), ...two.finish().labels()], [1, 0, 0]);
  for (const [labels, parents, depths] of [[[0], [], [0]], [[0], [0], []], [[], [0], [0]], [[0, 0], [0], [0]]]) {
    assert.throws(() => Components.fromParts(labels, parents, depths), refusal("graph components", "each node has one"));
  }
  // A list holds whole numbers below 2^32: the largest is taken, and judged by the check alone.
  const most = 2 ** 32 - 1;
  const largest = Components.fromParts([most], [most], [most]);
  assert.deepEqual(lists(largest), [[most], [most], [most]]);
  assert.notEqual(nameOf(() => Components.fromParts([2 ** 32], [0], [0])), null);
  assert.notEqual(nameOf(() => Components.fromParts("0", [0], [0])), null);
  assert.throws(() => componentsCheck(rows(1, []), largest), refusal("graph components check", "node 0"));
  assert.throws(() => components([]));
  assert.throws(() => componentsCheck(rows(1, []), [0]));
});

test("ground.graph.componentsCheck: a witness that is not true is refused, and the true one passes", () => {
  const rows6 = rows(6, TRIANGLE_PAIR_TAIL);
  const truth = components(rows6);
  componentsCheck(rows6, truth);
  const forged = (change) => {
    const [labels, parents, depths] = lists(truth);
    change(labels, parents, depths);
    return () => componentsCheck(rows6, Components.fromParts(labels, parents, depths));
  };
  const check = "graph components check";
  assert.throws(forged((l, p, d) => [l.pop(), p.pop(), d.pop()]), refusal(check, "parts of 5 nodes, rows of 6"));
  assert.throws(forged((l, p, d) => { p[3] = 0; d[3] = 1; }), refusal(check, "node 3: no edge joins it to its parent 0"));
  assert.throws(forged((l, p, d) => { d[2] = 1; }), refusal(check, "node 2: its depth or label does not follow"));
  assert.throws(forged((l, p, d) => { [p[3], p[4], d[3], d[4]] = [4, 3, d[4], d[3]]; }),
    refusal(check, "node 4: its depth or label does not follow"));
  assert.throws(forged((l, p, d) => { [p[0], p[1], d[0], d[1]] = [1, 1, 0, 2 ** 32 - 1]; }),
    refusal(check, "node 0: its depth or label does not follow"));
  assert.throws(forged((l, p, d) => { l.fill(3, 3); p[3] = 3; [d[3], d[4], d[5]] = [0, 1, 2]; }),
    refusal(check, "the edge (2, 3) joins two parts"));
  const rows4 = rows(4, [[0, 1], [1, 2]]);
  componentsCheck(rows4, components(rows4));
  assert.throws(() => componentsCheck(rows4, Components.fromParts([0, 0, 0, 0], [0, 0, 1, 3], [0, 1, 2, 0])),
    refusal(check, "node 3: its depth or label does not follow"));
  assert.throws(() => componentsCheck(rows4, Components.fromParts([1, 1, 1, 3], [1, 1, 1, 3], [1, 0, 1, 0])),
    refusal(check, "node 0: its label 1 is above it"));
  // Another true witness of the same parts passes: the check does not ask for the one components gives.
  componentsCheck(rows(3, [[0, 1], [2, 1]]), Components.fromParts([0, 0, 0], [0, 0, 1], [0, 1, 2]));
  assert.throws(() => componentsCheck(rows(6, [[0, 1]]), truth), refusal(check, "node 2: no edge joins it to its parent 1"));
});

test("ground.graph.components: a long ring, a fold of a million nodes, and weights that are not read", () => {
  const n = 200000;
  const from = Uint32Array.from({ length: n }, (_, k) => k);
  const to = Uint32Array.from({ length: n }, (_, k) => (k + 1) % n);
  const ones = new Uint32Array(n).fill(1);
  const path = new Rows(n, from.subarray(0, n - 1), to.subarray(0, n - 1), ones.subarray(0, n - 1));
  const parts = components(path);
  assert.equal(parts.count(), 1);
  assert.ok(parts.depths().every((depth, v) => depth === v));
  assert.ok(parts.parents().every((parent, v) => parent === Math.max(v - 1, 0)));
  const ring = new Rows(n, from, to, ones);
  assert.ok(components(ring).equals(parts));
  componentsCheck(ring, parts);
  const million = new ComponentsFold(2 ** 20);
  assert.deepEqual([million.push(2 ** 20 - 1, 0), million.push(0, 2 ** 20 - 1), million.push(5, 5)], [true, false, false]);
  assert.deepEqual([million.nodes(), million.count(), million.finish().count()], [2 ** 20, 2 ** 20 - 1, 2 ** 20 - 1]);
  assert.equal(million.finish().labels()[2 ** 20 - 1], 0);
  const heavy = new Rows(5, [0, 1, 3, 2, 4], [1, 2, 3, 3, 3], [7n, 2n ** 64n - 1n, 5n, 0n, 0n]);
  assert.ok(components(heavy).equals(components(rows(5, [[0, 1], [1, 2], [3, 3]]))));
  assert.deepEqual([...components(heavy).labels()], [0, 0, 0, 3, 4]);
});
