// Runs a wasm32-wasip1 program under Node's own WASI, with no files, no environment and no clock
// beyond what WASI itself gives. Cargo uses it as the target's runner, so the core's tests run as
// WebAssembly without a separate runtime:
//
//   CARGO_TARGET_WASM32_WASIP1_RUNNER="node tools/wasi.mjs" \
//     cargo test --all-features --locked --target wasm32-wasip1 --test identity
//
// The program's exit code is this script's.
import { readFile } from "node:fs/promises";
import { argv, exit } from "node:process";
import { WASI } from "node:wasi";

const [program, ...args] = argv.slice(2);
if (!program) {
  console.error("usage: node tools/wasi.mjs <program.wasm> [args…]");
  exit(2);
}
const wasi = new WASI({ version: "preview1", args: [program, ...args], env: {}, returnOnExit: true });
const module = await WebAssembly.compile(await readFile(program));
const instance = await WebAssembly.instantiate(module, wasi.getImportObject());
exit(wasi.start(instance));
