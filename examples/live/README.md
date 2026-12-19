# live: fastwsp in a browser Worker, drawn as it runs

A page that runs fastwsp in a Worker and draws what happens while it happens: the time spent inside fastwsp and
elsewhere, the module's memory, the work done, and what goes to the browser's private file system (OPFS). It uses the
npm package exactly as `tools/npm.sh` builds it in `lib/js`, and it has no dependencies.

## Run it

```sh
tools/npm.sh --quick                 # builds lib/js/pkg (needs wasm-pack and the wasm32-unknown-unknown target)
node examples/live/server.mjs        # http://127.0.0.1:8795/ (localhost only; another port as its argument)
```

Open the address in a current Chrome, Edge, Firefox or Safari, choose a run and press **Run**, or **Run all four**. A server
started before the text run existed has no `/texts/`: restart it.

## The runs

| Run | What it does | What to watch |
|---|---|---|
| Forward passes | The timing run's workload (FASTWSP-SPEC-LLD.md §9.5): five networks of widths 16-64-64-16, each with its own kind of weight, over 1,000 points, exact, in floats and scaled to whole weights. Each time is the best pass. | Exact against float against scaled, a kind of weight at a time; the scaled sum must equal the exact sum. Memory stays flat. |
| A fold over a stream | Table D5's 512 points added again and again to an `ObservedFold`, in batches. With points as blocks, the default, they are written to OPFS once as two blocks, the inputs and the classes, and each batch reads them back from OPFS and adds them with `addBlock`; with points as lists, each batch adds them as arrays with `addAll`. Every 100 batches the fold's own bytes are written to OPFS; at the end they are read back from OPFS and must give the same fold, and the fold's result is read. | Memory stays flat however long the stream, and the fold's bytes stay the same size. Reading the result at the end compiles the lookup into a network, which costs what an observed table of D5's 512 inputs costs. |
| Observed tables, growing | `make.data.fromPoints` with one point for each of 250, 500, … distinct inputs of a 64 × 64 domain, each size in a Worker of its own. | What one table costs: the module's memory grows with the distinct inputs, about a KiB each. An observed table's rules never overlap, so from fastwsp 0.8.0 its network has no priority layer. Measured in Node, 1,000 inputs take about 0.9 MB, 1,500 about 1.4 MB and 4,096 about 4.2 MB. Before 0.8.0 the priority layer had a place for every pair of rules, so they grew with the square: about 2, 4 and 21 MB. Each Worker gives its memory back when it is closed. Built one after another in one Worker, the same sizes climb higher still, because what is freed cannot always be reused. |
| Text to vectors | A corpus of documents on three topics, written by the page from word lists of its own, since fastwsp holds no language. Each document is split into words by `tests/lex-splitter.txt` and each word stemmed by Porter's rules in `tests/lex-porter-1980.txt`, both read as values. Its stems are hashed into signed slots and held as int8 vectors, which are written to OPFS and read back. Then document 0 is the query: the others are ranked by the cosine of their vectors. The stems are also indexed in the corpus's vocabulary, and every document is ranked by BM25 for a query of a few words, the top 10 kept in one call to `rank`. Naive Bayes is counted from the even documents and judged on the odd ones, and the perceptron and the averaged perceptron learn from the even documents, from Bayes's network and from zeros. | A row a step: what it gave, its time inside fastwsp, and the module's memory after it. Most of the top 10 should share the query's topic, and the vectors read back from OPFS must be the ones written. |

## What is measured, and how

- **Module memory** is `WebAssembly.Memory.buffer.byteLength` of the instance the package loaded in the Worker. It is
  exact, and it is the same on every machine for the same run. It grows and never shrinks, so the page starts a fresh
  Worker for every run and closes it at the end: closing the Worker is the only way to give that memory back.
- **Page JS heap** is `performance.memory`, which only Chrome offers, and only for the page's main thread. The
  Worker's JS heap is not shown.
- **Time** is split three ways: inside fastwsp (each call timed), OPFS (opening, writing and reading back), and
  everything else, which is JavaScript building inputs and reporting.
- **The tab's whole memory** is not measured here. A browser does not give a page a reliable figure for it; use the
  browser's task manager.

## Files

| File | What it does |
|---|---|
| `server.mjs` | Serves `web/`, the package (`lib/js/js` and `lib/js/pkg`) and the text values of `tests/` on 127.0.0.1, cross-origin isolated, never cached. |
| `web/worker.js` | One run: loads the package, runs fastwsp, reports samples and rows, writes to OPFS through a `SyncAccessHandle`. |
| `web/app.js` | Starts a Worker per run, draws the tiles, the charts over time, the time split and the tables, then closes the Worker. |
| `web/index.html`, `web/style.css` | The page. |
