// Measures the memory of the released app on this PC. It runs a full check, which only reads,
// and never presses a clear button:  node dev/measure.mjs

import { execFileSync, spawn } from "node:child_process";
import { mkdtempSync, rmSync, statSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const exe = fileURLToPath(new URL("../target/release/spare-room.exe", import.meta.url));
const temp = mkdtempSync(join(tmpdir(), "spare-room-measure-"));
const PORT = 9338;
const wait = (s) => new Promise((r) => setTimeout(r, s * 1000));
const app = spawn(exe, [], {
  env: { ...process.env, WEBVIEW2_USER_DATA_FOLDER: temp, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${PORT}` },
  stdio: "ignore",
});

/** The app and the processes it started, not those of other apps with the same name. */
function now() {
  const script = `$all = Get-CimInstance Win32_Process; $ids = @(${app.pid}); do { $n = $ids.Count; $ids = @($ids + ($all | ? { $ids -contains $_.ParentProcessId }).ProcessId | ? { $_ } | sort -Unique) } while ($ids.Count -gt $n); $p = Get-Process -Id $ids -ErrorAction SilentlyContinue; "{0} {1} {2}" -f [math]::Round(($p | measure PrivateMemorySize64 -Sum).Sum / 1MB), $p.Count, ([math]::Round(($p | measure CPU -Sum).Sum, 2)).ToString([cultureinfo]::InvariantCulture)`;
  const [mb, processes, cpu] = execFileSync("powershell", ["-NoProfile", "-Command", script]).toString().trim().split(" ").map(Number);
  return { mb, processes, cpu };
}

try {
  let page;
  while (!page) {
    await wait(0.2);
    page = await fetch(`http://127.0.0.1:${PORT}/json`).then((r) => r.json()).then((l) => l.find((p) => p.type === "page"), () => null);
  }
  const socket = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((r) => socket.addEventListener("open", r));
  let id = 0;
  const js = (expression) => new Promise((done) => {
    const own = ++id;
    const listen = ({ data }) => {
      const m = JSON.parse(data);
      if (m.id === own) { socket.removeEventListener("message", listen); done(m.result.result.value); }
    };
    socket.addEventListener("message", listen);
    socket.send(JSON.stringify({ id: own, method: "Runtime.evaluate", params: { expression } }));
  });

  console.log(`.exe: ${(statSync(exe).size / 2 ** 20).toFixed(1)} MB`);
  await wait(15);
  const a = now();
  await wait(15);
  const b = now();
  console.log(`idle: ${b.mb} MB in ${b.processes} processes, ${(((b.cpu - a.cpu) / 15) * 100).toFixed(1)}% of one processor core`);
  await js("document.querySelector('#full').click()");
  let most = 0;
  while (!(await js("!!document.querySelector('#nav-check .amount')"))) most = Math.max(most, now().mb);
  console.log(`during a full check: up to ${most} MB`);
  await wait(20);
  console.log(`after a check: ${now().mb} MB`);
} finally {
  app.kill();
  await wait(3);
  console.log(`left running after closing: ${now().processes}`);
  rmSync(temp, { recursive: true, force: true, maxRetries: 10, retryDelay: 300 });
}
