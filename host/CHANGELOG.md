# Changelog of the host packages

What each release of the host line (`host-v*`: `@fastwsp/host` on npm, `fastwsp-host` on PyPI) changes for code that
uses it, newest first. The core's own changes are in the repository's CHANGELOG.md.

## 0.2.0

- `@fastwsp/host/worker`, in JavaScript: `runInWorker(job, input, options)` runs a job module's default export in a
  fresh Worker (a worker thread in Node) that loads the core once and is ended when the job settles, so each run starts
  from the module's memory at load. It gives `{ result, measure }`: the time to load, in the core, in stores and
  elsewhere, and the module's memory at load and at the end, with samples. Aborting its `signal` ends the Worker at
  once.
- `openStore(name, { directory })`: values kept as their bytes in the origin's private file system, each file named by
  the value's digest. `get` refuses bytes whose SHA-256 is not the digest (`DigestMismatch`); `put` checks the quota
  first; each file's use holds a Web Lock where the browser has them.
- `fastwsp-host` moves to 0.2.0 with the line, unchanged.

## 0.1.0

- `run(plan, programmer, limit, timeout)`, in Python and JavaScript: a protocol plan's calls answered by async
  programmers, at most `limit` at once, and the plan judged in its own order.
