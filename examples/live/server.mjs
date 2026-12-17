// examples/live/server.mjs: serves the live example, and the npm package as built in lib/js, on localhost only.
//
//   node examples/live/server.mjs [port]      (default 8795)
//
//   /                  the page, examples/live/web/
//   /fastwsp/js/...    lib/js/js/, the package's entries
//   /fastwsp/pkg/...   lib/js/pkg/, the WebAssembly module and its glue, which tools/npm.sh builds
//   /texts/...         tests/'s text values, such as the splitter and Porter's rules, which the text run reads
//
// It has no dependencies. Every response is cross-origin isolated (COOP and COEP), which lets the page ask the browser
// for its own memory, and is never cached, so the page always loads the package as last built.
import fs from "node:fs";
import http from "node:http";
import path from "node:path";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(here, "../..");
const port = Number(process.argv[2] || 8795);
const MOUNTS = [
  ["/fastwsp/js/", path.join(root, "lib/js/js")],
  ["/fastwsp/pkg/", path.join(root, "lib/js/pkg")],
  ["/texts/", path.join(root, "tests")],
  ["/", path.join(here, "web")],
];
const TYPES = {
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".wasm": "application/wasm",
  ".json": "application/json",
  ".txt": "text/plain; charset=utf-8",
};

if (!fs.existsSync(path.join(root, "lib/js/pkg/fastwsp_bg.wasm"))) {
  console.error("live: lib/js/pkg/fastwsp_bg.wasm is missing; build the package first with tools/npm.sh");
  process.exit(1);
}

http
  .createServer((req, res) => {
    res.setHeader("Cross-Origin-Opener-Policy", "same-origin");
    res.setHeader("Cross-Origin-Embedder-Policy", "require-corp");
    res.setHeader("Cross-Origin-Resource-Policy", "same-origin");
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
    const text = prefix !== "/texts/" || path.extname(file) === ".txt";
    if (!text || !file.startsWith(dir + path.sep) || !fs.statSync(file, { throwIfNoEntry: false })?.isFile()) {
      res.writeHead(404, { "Content-Type": "text/plain" }).end("not found\n");
      return;
    }
    res.writeHead(200, { "Content-Type": TYPES[path.extname(file)] ?? "application/octet-stream" });
    fs.createReadStream(file).pipe(res);
  })
  .listen(port, "127.0.0.1", () => console.log(`live: http://127.0.0.1:${port}/`));
