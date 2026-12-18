// The Worker's own module in a browser: runInWorker starts a dedicated module Worker on this file and sends it one
// job. The core is the one at the URL the page gave, or @fastwsp/fastwsp by name where a bundler resolves it; its
// module's memory is read where its glue can be reached, beside the entry the page named.
import { failure, work } from "./job.js";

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

onmessage = async ({ data }) => {
  onmessage = null;
  try {
    await work(data, (message, transfer) => postMessage(message, transfer), platform);
  } catch (error) {
    postMessage(failure(error));
  }
};
