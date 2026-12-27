// Shows the screens in a browser with saved data, for working on the design:
//   node dev/serve.mjs   then open http://127.0.0.1:5178/ui/
// Add ?report=/target/report.json to use a report saved by the `report` example.

import { createServer } from "node:http";
import { readFile } from "node:fs/promises";
import { extname, join, normalize, sep } from "node:path";
import { fileURLToPath } from "node:url";

const root = normalize(fileURLToPath(new URL("..", import.meta.url)));
const types = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".json": "application/json" };

createServer(async (request, response) => {
  const { pathname } = new URL(request.url, "http://127.0.0.1");
  const file = join(root, decodeURIComponent(pathname.endsWith("/") ? `${pathname}index.html` : pathname));
  const type = types[extname(file)];
  if (!file.startsWith(root.endsWith(sep) ? root : root + sep) || !type) {
    response.writeHead(404).end();
    return;
  }
  try {
    const body = await readFile(file);
    response.writeHead(200, { "content-type": `${type}; charset=utf-8`, "cache-control": "no-store" }).end(body);
  } catch {
    response.writeHead(404).end();
  }
}).listen(5178, "127.0.0.1", () => console.log("http://127.0.0.1:5178/ui/"));
