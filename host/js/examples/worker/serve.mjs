// host/js/examples/worker/serve.mjs: serves this example, @fastwsp/host as it is in host/js, and the npm package as
// built in lib/js, on localhost only. It is never packed.
//
//   node host/js/examples/worker/serve.mjs [port]      (default 8796)
//
//   /                  this folder: the page and its job
//   /host/...          host/js, the package @fastwsp/host
//   /fastwsp/js/...    lib/js/js, the core's entries
//   /fastwsp/pkg/...   lib/js/pkg, the WebAssembly module and its glue, which tools/npm.sh builds
//
// It has no dependencies, and nothing it serves is cached, so the page always loads both packages as they are.
import fs from "node:fs";
import http from "node:http";
import path from "node:path";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(here, "../../../..");
const port = Number(process.argv[2] || 8796);
const MOUNTS = [
  ["/host/", path.join(root, "host/js")],
  ["/fastwsp/js/", path.join(root, "lib/js/js")],
  ["/fastwsp/pkg/", path.join(root, "lib/js/pkg")],
  ["/", here],
];
const TYPES = {
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript; charset=utf-8",
  ".wasm": "application/wasm",
};

if (!fs.existsSync(path.join(root, "lib/js/pkg/fastwsp_bg.wasm"))) {
  console.error("serve: lib/js/pkg/fastwsp_bg.wasm is missing; build the package first with tools/npm.sh");
  process.exit(1);
}

http
  .createServer((req, res) => {
    res.setHeader("Cache-Control", "no-store");
    let name;
    try {
      name = decodeURIComponent(new URL(req.url, "http://localhost").pathname);
    } catch {
      res.writeHead(400).end();
      return;
    }
    if (name === "/") name = "/index.html";
    const [prefix, dir] = MOUNTS.find(([p]) => name.startsWith(p));
    const file = path.resolve(dir, name.slice(prefix.length));
    if (!file.startsWith(dir + path.sep) || !fs.statSync(file, { throwIfNoEntry: false })?.isFile()) {
      res.writeHead(404, { "Content-Type": "text/plain" }).end("not found\n");
      return;
    }
    res.writeHead(200, { "Content-Type": TYPES[path.extname(file)] ?? "application/octet-stream" });
    fs.createReadStream(file).pipe(res);
  })
  .listen(port, "127.0.0.1", () => console.log(`serve: http://127.0.0.1:${port}/`));
