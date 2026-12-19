// examples/live/web/app.js: the page. It starts a Worker for each run (worker.js), draws what the Worker reports while
// it runs, and closes the Worker when the run is done, which gives the module's memory back.
const $ = (id) => document.getElementById(id);
const mb = (bytes) => bytes / 1048576;
const MB = (bytes) => `${mb(bytes).toFixed(2)} MB`;
const num = (v) => Math.round(v).toLocaleString("en");
const css = (name) => getComputedStyle(document.documentElement).getPropertyValue(name).trim();
// The page's own JS heap: Chrome only, and not the Worker's, whose module memory the Worker reports itself.
const heap = () => performance.memory?.usedJSHeapSize;

const RUNS = {
  forward: { title: "Forward passes", unit: "points forwarded" },
  stream: { title: "Fold stream", unit: "points folded" },
  table: { title: "Observed tables", unit: "points tabled" },
  text: { title: "Text to vectors", unit: "words read" },
};

let run = null;
const runs = [];

function options(name) {
  if (name === "forward") return { passes: Number($("passes").value) };
  if (name === "stream") return { batches: Number($("batches").value), keep: $("keep").value, as: $("as").value };
  if (name === "text") return { documents: Number($("documents").value), slots: Number($("slots").value) };
  return { max: Number($("max").value) };
}

function describe(name, o) {
  if (name === "forward") return `${o.passes} passes`;
  if (name === "stream") return `${num(o.batches)} batches, keep ${o.keep}, points as ${o.as}`;
  if (name === "text") return `${num(o.documents)} documents, ${num(o.slots)} slots`;
  return `up to ${num(o.max)} inputs`;
}

// A run is one Worker, except the observed tables: each size gets a Worker of its own, so each figure is what one
// table costs, and the memory chart shows each Worker's memory given back when it is closed.
async function start(name) {
  const o = options(name);
  const parts = name === "table"
    ? Array.from({ length: Math.floor(Math.min(o.max, 4096) / 250) }, (_, i) => ({ n: 250 * (i + 1) }))
    : [o];
  const current = { name, options: o, samples: [], heaps: [], rows: [], ready: null, done: null, error: null };
  run = current;
  busy(true);
  draw();
  const sum = { t: 0, items: 0, opfs: 0, core: 0, disk: 0, peak: 0 };
  for (const part of parts) {
    const done = await worker(current, name, part, sum);
    if (!done) break;
    Object.assign(sum, {
      t: sum.t + done.t, items: sum.items + done.items, opfs: sum.opfs + done.opfs,
      core: sum.core + done.spent.core, disk: sum.disk + done.spent.opfs, peak: Math.max(sum.peak, done.peak),
    });
  }
  if (!current.error) {
    current.done = { t: sum.t, items: sum.items, opfs: sum.opfs, peak: sum.peak, spent: { core: sum.core, opfs: sum.disk } };
    runs.push(current);
  }
  busy(false);
  draw();
}

// One Worker: its samples are shifted by what the run's earlier Workers did, so the charts run on.
function worker(current, name, options, base) {
  return new Promise((resolve) => {
    const w = new Worker("worker.js", { type: "module" });
    const shift = (d) => ({
      ...d, t: base.t + d.t, items: base.items + d.items, opfs: base.opfs + d.opfs,
      spent: { core: base.core + d.spent.core, opfs: base.disk + d.spent.opfs },
    });
    const finish = (done) => {
      w.terminate();
      resolve(done);
    };
    w.onmessage = ({ data }) => {
      if (data.type === "ready") {
        current.ready ??= data;
        w.postMessage({ run: name, options });
      } else if (data.type === "sample") {
        const s = shift(data);
        current.samples.push(s);
        const h = heap();
        if (h !== undefined) current.heaps.push([s.t, h]);
      } else if (data.type === "row") {
        current.rows.push(data.row);
      } else if (data.type === "done") {
        current.samples.push(shift({ ...data, memory: data.memory }));
        finish(data);
        return;
      } else if (data.type === "error") {
        current.error = data.message;
        finish(null);
        return;
      }
      schedule();
    };
    w.onerror = (e) => {
      current.error = e.message || "the Worker could not start";
      finish(null);
    };
  });
}

function busy(on) {
  for (const id of ["go", "all", "clear"]) $(id).disabled = on;
}

let pending = false;
function schedule() {
  if (pending) return;
  pending = true;
  requestAnimationFrame(() => {
    pending = false;
    draw();
  });
}

// ---- Drawing -------------------------------------------------------------------------------------------------------

function ticks(max, n = 4) {
  if (!(max > 0)) return [0];
  const raw = max / n;
  const step = 10 ** Math.floor(Math.log10(raw));
  const nice = [1, 2, 2.5, 5, 10].map((k) => k * step).find((s) => s >= raw);
  const out = [];
  for (let v = 0; v <= max + 1e-9; v += nice) out.push(v);
  return out;
}

const short = (v) => (v >= 1000 ? `${+(v / 1000).toFixed(1)}k` : `${+v.toFixed(v < 10 ? 2 : 1)}`);

// A line chart: `series` is [{name, color, points: [[x, y], …]}]; `xLabels` names whole x values instead of numbers.
function chart(el, title, series, { xUnit = "", xLabels = null } = {}) {
  const live = series.filter((s) => s.points.length);
  if (!live.length) {
    el.innerHTML = `<h3>${title}</h3><div class="empty">waiting for a run</div>`;
    return;
  }
  const W = 360, H = 190, L = 40, R = 64, T = 8, B = 20;
  const all = live.flatMap((s) => s.points);
  const xmax = xLabels ? xLabels.length - 1 || 1 : Math.max(...all.map((p) => p[0])) || 1;
  const ymax = (Math.max(...all.map((p) => p[1])) || 1) * 1.08;
  const x = (v) => L + (v / xmax) * (W - L - R);
  const y = (v) => H - B - (v / ymax) * (H - T - B);
  const ys = ticks(ymax / 1.08);
  let svg = `<svg viewBox="0 0 ${W} ${H}" preserveAspectRatio="none" role="img" aria-label="${title}">`;
  svg += `<g class="grid">${ys.map((v) => `<line x1="${L}" x2="${W - R}" y1="${y(v)}" y2="${y(v)}"/>`).join("")}</g><g class="axis">`;
  svg += ys.map((v) => `<text x="${L - 5}" y="${y(v) + 3}" text-anchor="end">${short(v)}</text>`).join("");
  const xs = xLabels ? xLabels.map((label, i) => [i, label]) : ticks(xmax, 4).map((v) => [v, `${short(v)}${xUnit}`]);
  svg += xs.map(([v, label]) => `<text x="${x(v)}" y="${H - 5}" text-anchor="middle">${label}</text>`).join("");
  svg += "</g>";
  for (const s of live) {
    const pts = s.points.length > 800 ? s.points.filter((_, i, a) => i % Math.ceil(a.length / 800) === 0 || i === a.length - 1) : s.points;
    const d = pts.map(([px, py], i) => `${i ? "L" : "M"}${x(px).toFixed(1)},${y(py).toFixed(1)}`).join("");
    svg += `<path d="${d}" fill="none" stroke="${s.color}" stroke-width="2" stroke-linejoin="round"${s.dashed ? ' stroke-dasharray="4 3"' : ""}/>`;
    const [lx, ly] = pts[pts.length - 1];
    svg += `<circle cx="${x(lx)}" cy="${y(ly)}" r="2.5" fill="${s.color}"/>`;
    svg += `<text x="${x(lx) + 6}" y="${y(ly) + 4}" fill="${css("--text")}" font-size="11">${short(ly)}</text>`;
  }
  svg += "</svg>";
  const keys = live.map((s) => `<span><i style="background:${s.color}"></i>${s.name}</span>`).join("");
  el.innerHTML = `<h3>${title}</h3>${svg}<div class="keys">${keys}</div>`;
}

function table(el, head, rows) {
  el.innerHTML = `<tr>${head.map((h) => `<th>${h}</th>`).join("")}</tr>`
    + rows.map((r) => `<tr>${r.map((c) => (c && c.bad ? `<td class="bad">${c.text}</td>` : `<td>${c}</td>`)).join("")}</tr>`).join("");
}

const yes = (ok) => (ok ? "yes" : { bad: true, text: "no" });

function rowsOf(r) {
  if (r.name === "forward") {
    return [["Weights", "Exact µs a point", "Float µs a point", "Scaled µs a point", "Scaled sum = exact sum"],
      r.rows.map((w) => [w.kind, w.exact.toFixed(2), w.float.toFixed(2), w.scaled.toFixed(2), yes(w.agrees)])];
  }
  if (r.name === "stream") {
    return [["Points as", "Points seen", "Kept", "Keep", "Writes to OPFS", "Fold's bytes", "Rules", "Read back from OPFS = same fold", "Digest"],
      r.rows.map((w) => [w.as, num(w.seen), num(w.kept), w.keep, num(w.writes), `${num(w.size)} B`, num(w.rules), yes(w.readBack), `${w.digest.slice(0, 16)}…`])];
  }
  if (r.name === "text") {
    return [["Step", "What it gave", "Inside fastwsp", "Module memory after"],
      r.rows.map((w) => [w.step, w.gave, `${w.ms.toFixed(0)} ms`, MB(w.memory)])];
  }
  return [["Distinct inputs", "Built in", "Memory grew", "Module memory after", "1 KiB × inputs"],
    r.rows.map((w) => [num(w.n), `${w.ms.toFixed(0)} ms`, MB(w.grew), MB(w.memory), MB(w.n * 1024)])];
}

function draw() {
  if (!run) return;
  const r = run;
  const last = r.done ?? r.samples[r.samples.length - 1];
  const t = last?.t ?? 0;
  const items = last?.items ?? 0;
  const spent = last?.spent ?? { core: 0, opfs: 0 };
  if (r.ready) $("version").textContent = r.ready.version;

  $("status").textContent = r.error ? `${RUNS[r.name].title}: ${r.error}` : r.done ? `${RUNS[r.name].title}: done` : `${RUNS[r.name].title}: running…`;
  $("status").className = r.error ? "bad" : "";
  $("t-elapsed").textContent = `${(t / 1000).toFixed(2)} s`;
  $("t-elapsed-note").textContent = r.done ? "done" : r.error ? "stopped" : "running";
  const tip = r.samples[r.samples.length - 1];
  $("t-memory").textContent = tip ? MB(tip.memory) : "–";
  $("t-memory-note").textContent = r.ready ? `peak ${MB(Math.max(...r.samples.map((s) => s.memory), r.ready.memory))}; never shrinks` : "WebAssembly memory, never shrinks";
  $("t-load").textContent = r.ready ? `${r.ready.loadMs.toFixed(0)} ms` : "–";
  $("t-load-note").textContent = r.ready ? `module memory at load ${MB(r.ready.memory)}` : "";
  $("t-items").textContent = num(items);
  $("t-items-note").textContent = `${RUNS[r.name].unit}${t > 0 ? `, ${num(items / (t / 1000))} a second` : ""}`;
  $("t-opfs").textContent = last ? (last.opfs ? MB(last.opfs) : "0") : "–";
  $("t-opfs-note").textContent = r.name === "stream" ? "the fold's state, rewritten every 100 batches"
    : r.name === "text" ? "the int8 vectors, written once and read back" : "this run writes nothing";
  const h = heap();
  $("t-heap").textContent = h === undefined ? "–" : MB(h);
  $("t-heap-note").textContent = h === undefined ? "Chrome only" : "main thread";

  const s = (v) => v / 1000;
  chart($("c-memory"), "Memory (MB)", [
    { name: "module memory (Worker)", color: css("--c1"), points: r.samples.map((p) => [s(p.t), mb(p.memory)]) },
    { name: "page JS heap", color: css("--c2"), points: r.heaps.map(([pt, ph]) => [s(pt), mb(ph)]) },
  ], { xUnit: "s" });
  chart($("c-items"), `Work done (${RUNS[r.name].unit})`, [
    { name: RUNS[r.name].unit, color: css("--c3"), points: r.samples.map((p) => [s(p.t), p.items]) },
  ], { xUnit: "s" });
  if (r.name === "forward") {
    const kinds = r.rows.map((w) => w.kind);
    chart($("c-result"), "Best pass (µs a point)", [
      { name: "exact", color: css("--c1"), points: r.rows.map((w, i) => [i, w.exact]) },
      { name: "float", color: css("--c2"), points: r.rows.map((w, i) => [i, w.float]) },
      { name: "scaled", color: css("--c3"), points: r.rows.map((w, i) => [i, w.scaled]) },
    ], { xLabels: kinds.length > 1 ? kinds : null });
  } else if (r.name === "stream") {
    chart($("c-result"), "Written to OPFS (KB)", [
      { name: "the fold's bytes, all writes", color: css("--c4"), points: r.samples.map((p) => [s(p.t), p.opfs / 1024]) },
    ], { xUnit: "s" });
  } else if (r.name === "text") {
    chart($("c-result"), "Inside fastwsp, a step (ms)", [
      { name: "time inside fastwsp, step by step", color: css("--c1"), points: r.rows.map((w, i) => [i + 1, w.ms]) },
    ]);
  } else {
    chart($("c-result"), "Module memory against distinct inputs (MB)", [
      { name: "module memory after", color: css("--c1"), points: r.rows.map((w) => [w.n, mb(w.memory)]) },
      { name: "1 KiB × inputs, for scale", color: css("--c2"), dashed: true, points: r.rows.map((w) => [w.n, mb(w.n * 1024)]) },
    ]);
  }

  const other = Math.max(0, t - spent.core - spent.opfs);
  const parts = [
    ["inside fastwsp", spent.core, "--c1"],
    ["OPFS", spent.opfs, "--c3"],
    ["everything else (JavaScript: inputs, reports)", other, "--c4"],
  ];
  const sum = t || 1;
  $("bar").innerHTML = parts.map(([, v, c]) => `<div style="width:${(100 * v) / sum}%;background:${css(c)}"></div>`).join("");
  $("bar-legend").innerHTML = parts.map(([name, v, c]) =>
    `<span><i style="background:${css(c)}"></i>${name}: ${(v / 1000).toFixed(2)} s (${((100 * v) / sum).toFixed(0)}%)</span>`).join("");

  const [head, rows] = rowsOf(r);
  table($("rows"), head, rows);
  table($("runs"), ["Run", "Options", "Time", "Work", "Peak module memory", "Loaded in", "Written to OPFS", "Inside fastwsp / OPFS / JS"],
    runs.map((x) => [RUNS[x.name].title, describe(x.name, x.options), `${(x.done.t / 1000).toFixed(2)} s`,
      `${num(x.done.items)} ${RUNS[x.name].unit}`, MB(x.done.peak), `${x.ready.loadMs.toFixed(0)} ms`, MB(x.done.opfs),
      [x.done.spent.core, x.done.spent.opfs, x.done.t - x.done.spent.core - x.done.spent.opfs].map((v) => (v / 1000).toFixed(2)).join(" / ") + " s"]));
}

// ---- Controls ------------------------------------------------------------------------------------------------------

function showOptions() {
  for (const el of document.querySelectorAll("[data-for]")) el.hidden = el.dataset.for !== $("run").value;
}
$("run").addEventListener("change", showOptions);
$("go").addEventListener("click", () => start($("run").value));
$("all").addEventListener("click", async () => {
  for (const name of Object.keys(RUNS)) {
    $("run").value = name;
    showOptions();
    await start(name);
    if (run.error) break;
  }
});
$("clear").addEventListener("click", async () => {
  const root = await navigator.storage.getDirectory();
  await root.removeEntry("fastwsp-live", { recursive: true }).catch(() => {});
  const { usage } = await navigator.storage.estimate();
  $("status").textContent = `OPFS output deleted; the origin now uses ${MB(usage)}`;
});
showOptions();
for (const id of ["c-memory", "c-items", "c-result"]) chart($(id), { "c-memory": "Memory (MB)", "c-items": "Work done", "c-result": "Result" }[id], []);
