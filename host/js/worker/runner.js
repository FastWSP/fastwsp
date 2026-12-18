// The Worker's own module in a browser: runInWorker and startWorker start a dedicated module Worker on this file. The
// core is the one at the URL the page gave, or @fastwsp/fastwsp by name where a bundler resolves it, or none; its
// module's memory is read where its glue can be reached, beside the entry the page named.
import { runner } from "./job.js";

const platform = {
  core: (url) => (url ? import(url) : import("@fastwsp/fastwsp")),
  async memory(url) {
    if (!url) return null;
    // The glue's init gives back the instance the entry already made; its memory is the module's own.
    const wasm = await (await import(new URL("../pkg/fastwsp.js", url).href)).default();
    return () => wasm.memory.buffer.byteLength;
  },
  subtle: () => globalThis.crypto?.subtle,
};

const handle = runner((message, transfer) => postMessage(message, transfer), platform);
onmessage = ({ data }) => handle(data);
