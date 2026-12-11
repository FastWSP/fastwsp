// The entry for browsers and bundlers: it loads fastwsp_bg.wasm from beside the module, then
// offers the namespaces. Node takes node.js instead, which loads the same file from disk.
import init, { error_names, version as v } from "../pkg/fastwsp.js";

await init();

export * from "./api.js";
export const version = v();
export const errorNames = Object.freeze(error_names());
