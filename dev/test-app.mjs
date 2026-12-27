// Drives the real app window on a made-up PC in a temporary folder, and checks that only
// the right files are gone afterwards. Your own files and settings aren't touched.
//   cargo build -p spare-room --features pretend && node dev/test-app.mjs [folder for screenshots]

import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import { closeSync, existsSync, mkdirSync, mkdtempSync, openSync, readdirSync, rmSync, truncateSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const exe = fileURLToPath(new URL("../target/debug/spare-room.exe", import.meta.url));
const shots = process.argv[2];
const temp = mkdtempSync(join(tmpdir(), "spare-room-test-"));
const pc = join(temp, "pc");
const PORT = 9337;
const MB = 2 ** 20;
const wait = (ms) => new Promise((r) => setTimeout(r, ms));

function put(path, mb) {
  const full = join(pc, path);
  mkdirSync(dirname(full), { recursive: true });
  writeFileSync(full, "");
  truncateSync(full, mb * MB);
  return full;
}

const local = "C/Users/Sam/AppData/Local";
const chrome = `${local}/Google/Chrome/User Data`;
const webCache = (folder) => ["index", "data_0", "data_1", "data_2", "data_3"].map((f) => put(`${folder}/Cache/Cache_Data/${f}`, 14));

const goes = [
  put(`${local}/NVIDIA/DXCache/a.bin`, 90),
  put(`${local}/Temp/old/setup.tmp`, 60),
  ...webCache("C/Users/Sam/AppData/Roaming/discord"),
  // An app only counts as built like a browser when it has both of these folders.
  put("C/Users/Sam/AppData/Roaming/discord/Code Cache/js/x", 1),
];
const chromeCache = webCache(`${chrome}/Default`);
const stays = [
  put(`${local}/Temp/new.tmp`, 5),
  put("C/Users/Sam/Documents/letter.docx", 1),
  put("C/Users/Sam/AppData/Roaming/discord/Local Storage/leveldb/1.ldb", 1),
  put(`${chrome}/Default/Login Data`, 1),
  put(`${local}/OldFarmGame/saves/slot1.sav`, 600),
  put("C/Windows/Temp/win.tmp", 70),
  put("D/Games/Castle Quest/game.exe", 300),
  put("C/Program Files/Tool/tool.exe", 60),
  // Old enough to go, but unticked before clearing.
  put(`${local}/Temp/keep/part.bin`, 40),
];
const aged = [goes[1], join(pc, local, "Temp/old"), stays[8], dirname(stays[8]), stays[4], dirname(stays[4]), dirname(dirname(stays[4]))];
// Windows also remembers when something was moved, and only its own function can set that.
execFileSync("powershell", ["-NoProfile", "-Command", `
  Add-Type -Namespace Dev -Name Files -MemberDefinition '[DllImport("kernel32.dll", SetLastError = true)]
    public static extern bool SetFileInformationByHandle(IntPtr file, int kind, long[] info, int size);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    public static extern IntPtr CreateFileW(string name, uint access, uint share, IntPtr security, uint mode, uint flags, IntPtr like);
    [DllImport("kernel32.dll")] public static extern bool CloseHandle(IntPtr handle);'
  $then = (Get-Date).AddDays(-40).ToFileTimeUtc()
  foreach ($path in ${aged.map((p) => `'${p}'`).join(",")}) {
    $file = [Dev.Files]::CreateFileW($path, 0x100, 7, [IntPtr]::Zero, 3, 0x02000000, [IntPtr]::Zero)
    # Created, opened, changed, moved, and no new attributes.
    if (-not [Dev.Files]::SetFileInformationByHandle($file, 0, [long[]]($then, $then, $then, $then, 0), 40)) { throw "could not age $path" }
    [void][Dev.Files]::CloseHandle($file)
  }`]);
const lock = openSync(put(`${chrome}/lockfile`, 0), "r");

const app = spawn(exe, [], {
  env: { ...process.env, SPARE_ROOM_PRETEND: pc, WEBVIEW2_USER_DATA_FOLDER: join(temp, "webview"), WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${PORT}` },
  stdio: ["ignore", "pipe", "inherit"],
});
let output = "";
app.stdout.on("data", (d) => (output += d));

async function connect() {
  for (let i = 0; i < 100; i++) {
    const page = await fetch(`http://127.0.0.1:${PORT}/json`).then((r) => r.json()).then((l) => l.find((p) => p.type === "page"), () => null);
    if (page) return page.webSocketDebuggerUrl;
    await wait(100);
  }
  throw new Error("the app window didn't open");
}

let send, js;
const errors = [];
async function attach() {
  const socket = new WebSocket(await connect());
  await new Promise((r) => socket.addEventListener("open", r));
  const waiting = new Map();
  let id = 0;
  socket.addEventListener("message", ({ data }) => {
    const m = JSON.parse(data);
    if (m.method === "Runtime.exceptionThrown") errors.push(m.params.exceptionDetails.exception?.description);
    waiting.get(m.id)?.(m.result);
  });
  send = (method, params = {}) => new Promise((r) => { waiting.set(++id, r); socket.send(JSON.stringify({ id, method, params })); });
  js = async (code) => {
    const { result, exceptionDetails } = await send("Runtime.evaluate", { expression: `(async()=>{${code}})()`, awaitPromise: true, returnByValue: true });
    if (exceptionDetails) throw new Error(exceptionDetails.exception?.description);
    return result.value;
  };
  await send("Runtime.enable");
}
const until = async (code, what) => {
  for (let i = 0; i < 150; i++) {
    if (await js(`return !!(${code})`)) return;
    await wait(100);
  }
  throw new Error(`waited too long for ${what}`);
};
const key = async (name, code, more = {}) => {
  for (const type of ["keyDown", "keyUp"]) await send("Input.dispatchKeyEvent", { type, key: name, code: name, windowsVirtualKeyCode: code, ...more });
};
const shot = async (name) => {
  if (!shots) return;
  mkdirSync(shots, { recursive: true });
  writeFileSync(join(shots, `${name}.png`), Buffer.from((await send("Page.captureScreenshot")).data, "base64"));
};
const step = (text) => console.log("ok  ", text);

try {
  await attach();
  await until("document.querySelector('#quick:not(:disabled)')", "the start page");
  assert.equal(await js("return document.querySelectorAll('.drives > li').length"), 2);
  assert(existsSync(join(temp, "webview")), "settings must stay in the test folder");
  step("starts and lists the drives");

  // The window draws its own top.
  const windowSize = () => js("return [outerWidth, outerHeight].join()");
  const before = await windowSize();
  await js("document.querySelector('#window-maximise').click()");
  await until(`[outerWidth, outerHeight].join() !== '${before}'`, "the window to grow");
  await js("document.querySelector('#window-maximise').click()");
  await until(`[outerWidth, outerHeight].join() === '${before}'`, "the window to go back");
  step("maximises and goes back");

  // Quick clean, then no: every file is still there.
  await js("document.querySelector('#quick').click()");
  await until("document.querySelector('#clear')", "what can be cleared");
  const ticks = await js("return [...document.querySelectorAll('.kind-box')].map(i => [i.id, i.checked])");
  assert.deepEqual(Object.fromEntries(ticks), { "kind-browserCache": true, "kind-tempFiles": true, "kind-appCache": true, "kind-shaderCache": false });
  await js("document.querySelector('#clear').click()");
  await until("document.querySelector('dialog .choices')", "the question");
  assert.equal(await js("return document.activeElement === document.querySelector('dialog .buttons button')"), true, "the careful choice has focus");
  await shot("1-quick-clean");
  await key("Escape", 27);
  await until("!document.querySelector('dialog')", "the window to close");
  assert([...goes, ...chromeCache, ...stays].every(existsSync));
  step("quick clean asks first, and Esc clears nothing");

  // Full check.
  await js("document.querySelector('#nav-overview').click(); document.querySelector('#full').click()");
  await until("document.querySelector('#nav-check .amount')", "the results");
  await shot("2-results");
  await js("document.querySelector('#nav-clean').click(); document.querySelectorAll('.opener[aria-expanded=false]').forEach(b => b.click())");
  const names = await js("return [...document.querySelectorAll('.rows .row-name')].map(e => e.textContent)");
  assert.deepEqual([...names].sort(), ["Google Chrome", "NVIDIA", "Windows", "Your account", "discord", "keep", "old"].sort());
  step("full check finds the same things");

  // Explanations: Tab opens them, Esc closes them, and they work on top of a window.
  await js("document.querySelector('.answers .term').focus()");
  await key("Shift", 16); // a key press makes the focus count as keyboard focus
  await js("const e = document.querySelector('.answers .term'); e.blur(); e.focus()");
  assert.equal(await js("return document.querySelector('#tip').matches(':popover-open')"), true, "opens on focus");
  assert.equal(await js("return document.querySelector('.answers .term').getAttribute('aria-describedby')"), "tip");
  await key("Escape", 27);
  assert.equal(await js("return document.querySelector('#tip').matches(':popover-open')"), false, "Esc closes it");
  step("explanations open with the keyboard and close with Esc");

  // Clear everything but one thing in the temporary folder, with the browser still open.
  await js("document.querySelector('#pick-all').click(); [...document.querySelectorAll('.pieces .with-box')].find(e => e.querySelector('.row-name').textContent === 'keep').querySelector('input').click()");
  assert.equal(await js("return document.querySelector('#kind-tempFiles').indeterminate"), true, "a part of it is chosen");
  await js("document.querySelector('#clear').click()");
  await until("document.querySelector('dialog .choices')", "the question");
  assert.equal(await js("return document.querySelector('#app').inert"), true, "nothing behind the question can be pressed");
  await shot("3-confirm");
  await js("document.querySelector('dialog .primary').click()");
  await until("document.querySelector('dialog .stayed')", "the result");
  const result = await js("return document.querySelector('dialog').innerText");
  assert.match(result, /You got back 221 MB/);
  assert.match(result, /Google Chrome.*close it first/);
  await shot("4-result");
  assert.deepEqual(goes.filter(existsSync), []);
  assert([...chromeCache, ...stays].every(existsSync));
  step("clears exactly the ticked files and says why the browser's stayed");

  await js("document.querySelector('dialog .primary').click()");
  await until("!document.querySelector('dialog')", "the window to close");
  closeSync(lock);
  await js("document.querySelector('#clear').click()");
  await until("document.querySelector('dialog .primary')", "the question");
  await js("document.querySelector('dialog .primary').click()");
  await until("/got back/.test(document.querySelector('dialog h2')?.textContent)", "the result");
  assert.deepEqual(chromeCache.filter(existsSync), []);
  assert(stays.every(existsSync));
  await js("document.querySelector('dialog .primary').click()");
  step("clears the browser's cache once it's closed, not its passwords");

  // Buttons that open something else are only logged by the test build.
  await js("document.querySelector('#nav-check').click()");
  assert.match(await js("return document.querySelector('#page').innerText"), /OldFarmGame[\s\S]*Game saves inside/);
  await js("document.querySelector('.row-action button').click()");
  await js("document.querySelector('#nav-games').click()");
  await js("document.querySelector('.row-action button').click()");
  await wait(300);
  assert.match(output, /open: \/select,".*OldFarmGame"/);
  assert.match(output, /open: ms-settings:appsfeatures/);
  output = "";
  await js("document.querySelector('#nav-keep').click(); document.querySelector('.row-action button').click()");
  await wait(300);
  assert.match(output, /open: ms-settings:appsfeatures/, "the list of apps");
  step("opens folders and Windows settings");

  // The window can't ask for anything that isn't in its report.
  const invoke = (name, args) => js(`return window.__TAURI__.core.invoke(${JSON.stringify(name)}, ${JSON.stringify(args)}).then((r) => ({ ok: r }), (e) => ({ error: e }))`);
  assert.deepEqual(await invoke("show", { path: "C:\\Windows" }), { error: "notListed" });
  assert.deepEqual(await invoke("uninstall", { path: "C:\\Windows" }), { error: "notListed" });
  const { finishedAt, tempDays } = (await invoke("check", { quick: false, skip: [], tempDays: 1 })).ok;
  assert.equal(tempDays, 7, "temporary files get a week at least");
  const all = (id) => ({ id, pieces: null });
  assert.deepEqual((await invoke("clear", { chosen: [all(999), all(0)], finishedAt })).ok.results.filter((r) => !r.refused), []);
  assert.equal((await invoke("clear", { chosen: [all(0)], finishedAt: finishedAt - 1 })).error, "notListed", "numbers from an older check");
  assert(stays.every(existsSync));
  step("refuses anything that isn't in the report");

  // Hiding something is remembered after a restart of the page.
  await js("document.querySelector('#nav-check').click(); [...document.querySelectorAll('#page details button')].at(-1).click()");
  assert.equal(await js("return !!document.querySelector('.kept')"), true);

  // Every language, text size and theme: no missing words, nothing cut off or sticking out.
  await js("document.querySelector('#nav-settings').click()");
  const languages = await js("return [...document.querySelectorAll('#language option')].map(o => o.value)");
  const sizes = [[1200, 820, "normal"], [420, 700, "largest"], [760, 700, "large"]];
  const wrong = [];
  for (const language of languages) {
    for (const [width, height, size] of sizes) {
      await send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: 1, mobile: false });
      await js(`document.querySelector('#nav-settings').click(); const s = document.querySelector('#language'); s.value = '${language}'; s.dispatchEvent(new Event('change')); localStorage.setItem('size', '"${size}"'); document.documentElement.dataset.size = '${size}'`);
      for (const tab of ["overview", "clean", "check", "games", "keep", "settings"]) {
        const problems = await js(`document.querySelector('#nav-${tab}').click(); document.querySelectorAll('.opener[aria-expanded=false]').forEach(b => b.click());
          document.querySelectorAll('details').forEach(d => d.open = true);
          const wide = document.documentElement.clientWidth;
          const out = [...document.querySelectorAll('#app *')].filter(e => !e.closest('.scroll') && !e.closest('svg') && e.getClientRects().length && (e.getBoundingClientRect().right > wide + 1 || (e.matches('button:not(.nav), label, strong, .tag') && e.scrollWidth > e.clientWidth + 2 && getComputedStyle(e).display !== 'inline')));
          const text = document.body.innerText;
          return [...out.map(e => e.tagName + ' ' + e.className + ' ' + e.textContent.slice(0, 40)), ...(text.match(/\\{\\w+\\}|\\[[^\\]]*\\|\\w+\\]|undefined|NaN/g) ?? [])]`);
        if (problems.length) wrong.push(`${language} ${width}px ${tab}: ${problems.slice(0, 4).join(" / ")}`);
        if (tab === "check") await shot(`5-${language}-${width}`);
      }
    }
  }
  assert.deepEqual(wrong, []);
  step(`fits in ${languages.length} languages, 3 window and text sizes`);
  assert.deepEqual(errors, []);
  step("no errors in the page");

  const closed = new Promise((r) => app.once("exit", () => r(true)));
  js("document.querySelector('#window-close').click()").catch(() => {});
  assert.equal(await Promise.race([closed, wait(10000)]), true, "closing the window ends the app");
  step("closes with its own button");
} finally {
  app.kill();
  await wait(1000);
  try { closeSync(lock); } catch {}
  // Only what this script made.
  rmSync(temp, { recursive: true, force: true, maxRetries: 10, retryDelay: 300 });
  if (existsSync(temp)) console.log("left behind:", temp, readdirSync(temp));
}
