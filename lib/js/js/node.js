// The entry for Node: it reads fastwsp_bg.wasm from disk, then offers the namespaces. Browsers
// take web.js instead, which loads the same file.
import { readFile } from "node:fs/promises";
import init, { error_names, version as v } from "../pkg/fastwsp.js";

await init({ module_or_path: await readFile(new URL("../pkg/fastwsp_bg.wasm", import.meta.url)) });

export * from "./api.js";
export const version = v();
export const errorNames = Object.freeze(error_names());
