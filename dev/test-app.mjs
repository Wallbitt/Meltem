// Drives the real app window on a made-up PC in a temporary folder, and checks that only
// the right files are gone afterwards. Your own files and settings aren't touched.
//   cargo build -p spare-room --features pretend && node dev/test-app.mjs [folder for screenshots]

import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import { closeSync, copyFileSync, existsSync, lstatSync, mkdirSync, mkdtempSync, openSync, readdirSync, readFileSync, realpathSync, rmSync, truncateSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { startUpdates } from "./update-server.mjs";

const exe = fileURLToPath(new URL("../target/debug/spare-room.exe", import.meta.url));
const shots = process.argv[2];
// Without short names in it, as the app itself writes paths.
const temp = realpathSync.native(mkdtempSync(join(tmpdir(), "spare-room-test-")));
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

// The app keeps its own things next to the made-up PC.
const data = `${pc}-data`;
const updates = await startUpdates();
let app;
let output = "";
function open() {
  app = spawn(exe, [], {
    env: {
      ...process.env,
      SPARE_ROOM_PRETEND: pc,
      SPARE_ROOM_UPDATES: updates.page,
      SPARE_ROOM_UPDATE_KEY: updates.key,
      WEBVIEW2_USER_DATA_FOLDER: join(temp, "webview"),
      SPARE_ROOM_PORT: PORT,
    },
    stdio: ["ignore", "pipe", "inherit"],
  });
  app.stdout.on("data", (d) => (output += d));
}
updates.offer("old");
open();

async function connect() {
  // The very first start on a PC can take a while.
  for (let i = 0; i < 600; i++) {
    if (app.exitCode !== null) throw new Error(`the app ended by itself with code ${app.exitCode}`);
    const page = await fetch(`http://127.0.0.1:${PORT}/json`).then((r) => r.json()).then((l) => l.find((p) => p.type === "page"), () => null);
    if (page) return page.webSocketDebuggerUrl;
    await wait(100);
  }
  const seen = await fetch(`http://127.0.0.1:${PORT}/json`).then((r) => r.text(), String);
  const web = execFileSync("powershell", ["-NoProfile", "-Command", "Get-CimInstance Win32_Process -Filter \"Name='msedgewebview2.exe'\" | ForEach-Object CommandLine | Out-String -Width 2000"]).toString();
  throw new Error(`the app window didn't open. The port says: ${seen}\n${web.slice(0, 4000)}`);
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
  assert.deepEqual([...names].sort(), ["Google Chrome", "NVIDIA", "Your account", "discord", "keep", "old"].sort());
  assert.deepEqual(await js("return [...document.querySelectorAll('.for-windows .row-name')].map(e => e.textContent)"), ["Temporary files"], "Windows' own can't be ticked");
  step("full check finds the same things");

  // The plan for more room only looks. What Meltem may clear is in it, and the rest is left to the owner.
  await js("document.querySelector('#nav-overview').click(); document.querySelector('#ask').value = 99999; document.querySelector('#to-room').click()");
  assert.equal(await js("return document.querySelector('#need').value"), "99999", "the first page's question leads here");
  const planned = await js("return [...document.querySelectorAll('.room-plan .group')].map(g => [...g.querySelectorAll('.row-name')].map(e => e.textContent))");
  assert.equal(planned.length, 2, JSON.stringify(planned));
  assert(["NVIDIA", "Google Chrome", "discord"].every((name) => planned[0].includes(name)), JSON.stringify(planned));
  assert(planned[1].includes("OldFarmGame") && !planned[0].includes("OldFarmGame"), JSON.stringify(planned));
  await shot("2-room");
  await js("document.querySelector('#nav-clean').click(); document.querySelectorAll('.opener[aria-expanded=false]').forEach(b => b.click())");
  step("plans more room without deciding for the owner");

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
  // The size counts up to its real value.
  await until("document.querySelector('dialog .stayed') && /You got back 221 MB/.test(document.querySelector('dialog h2').textContent)", "the result");
  const result = await js("return document.querySelector('dialog').innerText");
  assert.match(result, /Google Chrome.*close it first/);
  // The volcano plays over the result, if this Windows lets things move, and leaves by itself.
  await until("!document.querySelector('.eruption')", "the lava to be gone");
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
  await js("[...document.querySelectorAll('.row-action button')].find(e => e.getAttribute('aria-label') === 'Uninstall Castle Quest').click()");
  await wait(300);
  assert.match(output, /open: \/select,".*OldFarmGame"/);
  assert.match(output, /open: ms-settings:appsfeatures/);
  output = "";
  await js("document.querySelector('#nav-keep').click(); document.querySelector('.row-action button').click()");
  await wait(300);
  assert.match(output, /open: ms-settings:appsfeatures/, "the list of apps");
  step("opens folders and Windows settings");

  // The made-up drives are too small to move a game, so the button only says why.
  await js("document.querySelector('#nav-games').click(); document.querySelector('[id^=move-]').click()");
  await until("/Castle Quest stays where it is[^]*too little/.test(document.querySelector('dialog')?.innerText)", "the reason");
  await key("Escape", 27);
  await until("!document.querySelector('dialog')", "the window to close");
  step("says why a game can't move");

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

  // A browser that's kept away from other programs, like some antiviruses do.
  const firefox = `${local}/Mozilla/Firefox/Profiles/ab12.default-release`;
  const firefoxCache = put(`${firefox}/cache2/entries/A1`, 90);
  const rights = (...what) => execFileSync("icacls", [join(pc, firefox), ...what], { stdio: "ignore" });
  rights("/deny", "*S-1-1-0:(OI)(CI)(DE,DC)");
  try {
    await js("document.querySelector('#nav-overview').click(); document.querySelector('#full').click()");
    await until("!document.querySelector('#stop')", "the full check");
    await js("document.querySelector('#nav-clean').click()");
    const row = "[...document.querySelectorAll('.kind')].find(e => e.querySelector('.steps'))";
    output = "";
    await js("document.querySelector('#pick-none').click(); document.querySelector('#kind-browserCache').click(); document.querySelector('#clear').click()");
    await until("document.querySelector('dialog .primary')", "the question");
    await js("document.querySelector('dialog .primary').click()");
    await until("document.querySelector('dialog .stayed')", "the result");
    assert.match(await js("return document.querySelector('dialog .stayed').innerText"), /Firefox.*antivirus/);
    await shot("4-antivirus");
    assert(existsSync(firefoxCache));
    await js("[...document.querySelectorAll('dialog button')].find(e => /in Firefox/.test(e.textContent)).click()");
    await until(`${row}?.querySelector('.steps:not([hidden])')`, "what to press");
    await js(`${row}.querySelector('.steps button').click()`);
    await until(`/Nothing has changed/.test(${row}.innerText)`, "the first look");
    assert(existsSync(firefoxCache));
    await wait(300);
    // GitHub's PCs have Firefox. Without it, the screen says it wasn't found.
    if (process.env.GITHUB_ACTIONS) assert.match(output, /launch: .*firefox\.exe/i);
    await shot("4-in-browser");
  } finally {
    rights("/remove:d", "*S-1-1-0");
  }
  rmSync(firefoxCache);
  await js("[...document.querySelectorAll('.kind')].find(e => e.querySelector('.steps')).querySelector('.steps button').click()");
  await until("/Firefox gave back 90 MB/.test(document.querySelector('#page').innerText)", "what came back");
  assert(stays.every(existsSync));
  step("opens a protected browser and says what clearing there gave back");

  // Making a game smaller really happens here, on made-up files with a record from Steam.
  const steam = "C/Program Files (x86)/Steam/steamapps";
  const pattern = Buffer.alloc(120 * MB, (await import("node:crypto")).randomBytes(8192).toString("hex"));
  const world = put(`${steam}/common/Trucks/world.pak`, 0);
  writeFileSync(world, pattern);
  writeFileSync(join(pc, steam, "appmanifest_42.acf"), '"appid" "42"\n"name" "Space Truckers"\n"installdir" "Trucks"\n');
  const truckers = "[...document.querySelectorAll('.rows > li')].find(e => /Space Truckers/.test(e.textContent))";
  const checkGames = async () => {
    await js("document.querySelector('#nav-overview').click(); document.querySelector('#full').click()");
    await until("!document.querySelector('#stop')", "the full check");
    await js("document.querySelector('#nav-games').click()");
  };
  await checkGames();
  await js(`${truckers}.querySelector('[id^=resize]').click()`);
  await until("document.querySelector('dialog .gain')", "the estimate");
  await shot("4-smaller");
  const started = Date.now();
  await js("document.querySelector('dialog .primary').click()");
  await until("/is .* smaller now/.test(document.querySelector('dialog').innerText)", "the smaller game");
  const took = Date.now() - started;
  assert.equal(await js("return document.querySelector('dialog .stayed')?.innerText ?? ''"), "", "nothing was skipped");
  assert(readFileSync(world).equals(pattern), "the same inside");
  await shot("4-smaller-done");
  await js("document.querySelector('dialog .primary').click()");
  await checkGames();
  assert.match(await js(`return ${truckers}.innerText`), /smaller than normal/, "a new check knows");
  await js(`${truckers}.querySelector('[id^=resize]').click()`);
  await until("document.querySelector('dialog .primary')", "the second look");
  await js("[...document.querySelectorAll('dialog button')].find(e => /big again/.test(e.textContent)).click()");
  await until("/normal size/.test(document.querySelector('dialog').innerText)", "the big game");
  assert(readFileSync(world).equals(pattern), "still the same inside");
  await js("document.querySelector('dialog .primary').click()");
  // The page may be trying games on the side. Asked the page's own way, that makes room.
  const { finishedAt: checkedAt } = await js("return (await import('/api.js')).check(false, [], 7)");
  assert.equal((await invoke("resize_game", { game: 99, smaller: true, finishedAt: checkedAt })).error, "notListed");
  assert.equal((await invoke("look_at_game", { game: 0, finishedAt: checkedAt - 1 })).error, "notListed");
  step(`makes a game smaller and big again, and its files stay the same (120 MB in ${took} ms)`);

  // All games at once, from the card to the last page.
  await checkGames();
  await until("document.querySelector('#library-games')", "what all games could give");
  await js("document.querySelector('#library-games').click()");
  await until("document.querySelector('#start:not(:disabled)')", "the list of games");
  await shot("4-library");
  await js("document.querySelector('#start').click()");
  await until("document.querySelector('#done')", "all games to be smaller");
  await shot("4-library-done");
  assert(readFileSync(world).equals(pattern), "the same inside");
  await js("document.querySelector('#to-games').click()");
  assert.match(await js(`return ${truckers}.innerText`), /smaller than normal/);
  await checkGames();
  await wait(1500);
  assert.equal(await js("return document.querySelectorAll('.library').length"), 0, "nothing more to do");
  // An update brings files at full size.
  writeFileSync(world, pattern);
  await checkGames();
  await until("/bigger again[^]*Space Truckers/.test(document.querySelector('.library')?.innerText)", "the game that grew back");
  await js("localStorage.removeItem('smaller')");
  step("makes all games smaller at once, and offers one that grew back again");

  // The plan tries a sample by itself, and a game that's uninstalled leaves without a new check.
  await checkGames();
  await js("document.querySelector('#nav-room').click(); const need = document.querySelector('#need'); need.value = 99999; need.dispatchEvent(new Event('input'))");
  const inPlan = "[...document.querySelectorAll('.room-plan .group')].find(g => /keep playing/.test(g.innerText))";
  await until(inPlan, "the sample");
  assert.match(await js(`return ${inPlan}.innerText`), /Space Truckers[^]*Make smaller/);
  assert(readFileSync(world).equals(pattern), "a sample changes nothing");
  await shot("4-room-smaller");
  output = "";
  await js(`[...${inPlan}.querySelectorAll('button')].find(e => /Uninstall/.test(e.textContent)).click()`);
  await wait(300);
  assert.match(output, /open: steam:\/\/uninstall\/42/);
  rmSync(join(pc, steam), { recursive: true });
  // The window has nobody in front of it here, so it only believes it's being used.
  await send("Emulation.setFocusEmulationEnabled", { enabled: true });
  await js("window.dispatchEvent(new Event('focus'))");
  await until("/Space Truckers is gone/.test(document.querySelector('.gone')?.innerText)", "the uninstalled game");
  await shot("4-uninstalled");
  await send("Emulation.setFocusEmulationEnabled", { enabled: false });
  await js("document.querySelector('#nav-games').click()");
  assert.doesNotMatch(await js("return document.querySelector('#page').innerText"), /Space Truckers/);
  assert.equal((await invoke("look_again_at_game", { game: 99, finishedAt: 1 })).error, "notListed");
  step("offers smaller games in the plan, and notices an uninstalled one");

  // Epic's games aren't always in Windows' list of apps, so its own launcher has to open.
  const islands = dirname(put("D/Epic/SkyIslands/data.pak", 60));
  // A real program with a real icon.
  copyFileSync(process.execPath, join(islands, "SkyIslands.exe"));
  const records = dirname(put(`${local}/com.epicgames.eglv2/installations.jsonl`, 0));
  writeFileSync(join(records, "installations.jsonl"), `{"version":1}\n${JSON.stringify({ installationId: "A", complete: true, dir: islands })}\n`);
  await checkGames();
  await js("document.querySelector('#nav-games').click()");
  assert.match(await js("return document.querySelector('#page').innerText"), /SkyIslands[^]*Epic Games/);
  const image = "[...document.querySelectorAll('.rows > li')].find(e => /SkyIslands/.test(e.innerText)).querySelector('.picture img')";
  await until(`${image}?.naturalWidth >= 32`, "the game's own icon");
  await shot("4-icons");

  // To the other drive and back. The made-up drives are too small for the window, so this goes the way it does after it.
  const inside = readFileSync(join(islands, "SkyIslands.exe"));
  const moveTo = (letter) => js(`const api = await import('/api.js');
    const report = await api.check(false, [], 7);
    const game = report.games.find((g) => g.name === 'SkyIslands');
    const drive = report.drives.findIndex((d) => d.path.endsWith('${letter}'));
    return (await api.moveGame(game.id, drive, report)).result`);
  assert.deepEqual(await moveTo("C"), { refused: null, isStopped: false, left: 0 });
  assert(lstatSync(islands).isSymbolicLink(), "a link stays");
  assert(!lstatSync(join(pc, "C/Games/SkyIslands")).isSymbolicLink());
  assert(readFileSync(join(islands, "SkyIslands.exe")).equals(inside), "found through the link");
  assert.deepEqual(await moveTo("D"), { refused: null, isStopped: false, left: 0 });
  assert(!lstatSync(islands).isSymbolicLink() && readFileSync(join(islands, "SkyIslands.exe")).equals(inside), "back without a link");
  assert.deepEqual(readdirSync(join(pc, "C/Games")), []);
  assert.equal((await invoke("move_game", { game: 0, drive: 99, finishedAt: 1 })).error, "notListed");
  step("moves a game to another drive and back");
  await checkGames();
  output = "";
  await js("[...document.querySelectorAll('.row-action button')].find(e => e.getAttribute('aria-label') === 'Uninstall SkyIslands').click()");
  await wait(300);
  assert.match(output, /open: com\.epicgames\.launcher:\/\/store\/library/);
  rmSync(islands, { recursive: true });
  rmSync(records, { recursive: true });
  step("finds a game by the new Epic launcher's records, shows its own icon, and leads there to uninstall it");

  // A program from Windows' list of apps: its size, the way to Windows, and noticing that it's gone.
  const editor = dirname(put("C/Program Files/Studio/Editor/data.bin", 1100));
  copyFileSync(process.execPath, join(editor, "Editor.exe"));
  writeFileSync(`${pc}.apps`, "Editor|Studio Ltd|C/Program Files/Studio/Editor\nGone|Nobody|C/Program Files/Gone\n");
  await checkGames();
  await js("document.querySelector('#nav-apps').click()");
  const appRows = () => js("return [...document.querySelectorAll('.rows > li')].map(e => e.innerText)");
  assert.equal((await appRows()).length, 1);
  assert.match((await appRows())[0], /Editor[^]*Studio Ltd[^]*1\.\d GB[^]*Uninstall/);
  await until("document.querySelector('.rows .picture img')?.naturalWidth >= 32", "the program's own icon");
  await shot("4-apps");
  output = "";
  await js("document.querySelector('.rows .row-action button').click()");
  await wait(300);
  assert.match(output, /open: ms-settings:appsfeatures/);
  rmSync(editor, { recursive: true });
  await send("Emulation.setFocusEmulationEnabled", { enabled: true });
  await js("window.dispatchEvent(new Event('focus'))");
  await until("/Editor is gone/.test(document.querySelector('.gone')?.innerText)", "the uninstalled program");
  await send("Emulation.setFocusEmulationEnabled", { enabled: false });
  assert.equal((await appRows()).length, 0);
  assert.equal((await invoke("look_again_at_app", { id: 99, finishedAt: 1 })).error, "notListed");
  rmSync(`${pc}.apps`);
  step("lists programs with their real size, leads to Windows, and notices an uninstalled one");

  // A fresh check becomes one from two days ago, and then something big turns up. The film was there, but it's new since then.
  const recording = put("C/Users/Sam/Videos/film.mkv", 600);
  await js("localStorage.removeItem('checks')");
  await checkGames();
  await js("localStorage.setItem('checks', JSON.stringify(JSON.parse(localStorage.getItem('checks')).slice(-1).map(c => ({ ...c, at: c.at - 172800 }))))");
  const newcomer = put("C/Users/Sam/Downloads/newcomer.zip", 1100);
  await checkGames();
  await js("document.querySelector('#nav-grew').click()");
  const rows = await js("return [...document.querySelectorAll('.grew .group:not(.turned-up) .rows > li')].map(e => e.innerText)");
  assert.equal(rows.length, 1, `only what's new: ${rows}`);
  assert.match(rows[0], /newcomer\.zip[^]*New since then[^]*\+1\.1 GB/);
  await until("/Videos[^]*600 MB|film\\.mkv[^]*600 MB/.test(document.querySelector('.turned-up:not([hidden])')?.innerText)", "the new film");
  await shot("4-grew");
  rmSync(newcomer);
  rmSync(recording);
  await js("localStorage.removeItem('checks')");
  await checkGames();
  step("names what grew since an earlier check, and only that");

  // The free space is noted by itself. With a month of made-up days before it, the line and the warning turn up.
  const noted = await js("return JSON.parse(localStorage.getItem('space'))");
  assert.equal(noted.length, 1, "one for today");
  assert.equal(Object.keys(noted[0].drives).length, 2);
  await js(`const [today] = JSON.parse(localStorage.getItem('space'));
    const back = (n) => Object.fromEntries(Object.entries(today.drives).map(([path, [free, total]], i) => [path, [i ? free : free * (1 + n / 30), total]]));
    localStorage.setItem('space', JSON.stringify([...Array.from({ length: 30 }, (_, i) => 30 - i).map(n => ({ at: today.at - n * 86400, drives: back(n) })), today]));
    document.querySelector('#nav-grew').click()`);
  assert.equal(await js("return document.querySelectorAll('.timeline').length"), 2);
  assert.equal(await js("return document.querySelectorAll('.timeline')[1].closest('li').innerText.includes('a week')"), false, "nothing to warn about there");
  await shot("4-free-space");
  await js("document.querySelector('#nav-overview').click()");
  assert.match(await js("return document.querySelector('.full-soon').innerText"), /has lost about .* a week since[^]*full in 4 weeks[^]*Make room/);
  await js("localStorage.removeItem('space')");
  step("shows the free space over time, and says when a drive will be full");

  // The map: into the folders by mouse, back up by the trail, and right after something was cleared.
  const shaders = put(`${local}/NVIDIA/DXCache/map-test.bin`, 300);
  // With only one big folder in it, the map would go straight through this one too.
  const film = put("C/Users/Sam/Documents/film.mkv", 150);
  await checkGames();
  await js("document.querySelector('#nav-map').click()");
  await until("document.querySelector('.block.opens')", "the map");
  await shot("4-map");
  await js("[...document.querySelectorAll('.block.opens')].find(e => /Users/.test(e.textContent)).click()");
  await until("document.querySelector('.trail') && document.querySelector('h1').innerText === 'Sam'", "straight through to the only folder");
  // Blocks are drawn once the page knows how big it is, a moment after the rest.
  await until("document.querySelector('.block[title^=AppData]')", "its blocks");
  assert.match(await js("return document.querySelector('.block[title^=AppData]').innerHTML"), /plot safe" title="NVIDIA/, "the cache shows through");
  await js("document.querySelector('.trail button').click()");
  await until("!document.querySelector('.trail')", "the whole drive again");

  // Finding things by name, from any page.
  await js("document.querySelector('#nav-games').click()");
  await key("f", 70, { code: "KeyF", modifiers: 2 });
  await until("document.activeElement.id === 'find'", "the box to type in");
  const type = (words) => js(`const box = document.querySelector('#find'); box.value = '${words}'; box.dispatchEvent(new Event('input'))`);
  await type("FILM");
  await until("/film\\.mkv/.test(document.querySelector('.found .rows')?.innerText)", "what was found");
  await shot("4-find");
  output = "";
  await js("[...document.querySelectorAll('.found button')].find(e => /Show/.test(e.textContent)).click()");
  await wait(300);
  assert.match(output, /open: \/select,".*film\.mkv"/);
  await type("");
  assert.equal(await js("return document.querySelector('.found').hidden && !!document.querySelector('.blocks').offsetHeight"), true, "the map is back");
  // A drive that's left out is still listed, but the report says that nobody looked at it.
  const other = (await invoke("drives", {})).ok.find((d) => !d.hasWindows).path;
  const partly = (await invoke("check", { quick: false, skip: [other], tempDays: 7 })).ok;
  assert.deepEqual([partly.skipped, partly.drives.length], [[other], 2]);
  const seen = (await invoke("check", { quick: false, skip: [], tempDays: 7 })).ok;
  const lookIn = async (steps) => (await invoke("look_inside", { steps, finishedAt: seen.finishedAt }));
  const walk = async (...names) => {
    const steps = [seen.drives.findIndex((d) => /C$/.test(d.path))];
    for (const name of names) steps.push((await lookIn(steps)).ok.items.find((i) => i.name === name).step);
    return { steps, size: (await lookIn(steps)).ok.size };
  };
  const full = await walk("Users", "Sam", "AppData", "Local");
  assert.equal((await invoke("show_on_map", { steps: full.steps, finishedAt: seen.finishedAt })).ok, null);
  for (const steps of [[], [99], [...full.steps, 99]]) assert.equal((await lookIn(steps)).error, "notListed");
  assert.equal((await invoke("look_inside", { steps: [0], finishedAt: seen.finishedAt - 1 })).error, "notListed");
  assert.equal((await invoke("find_on_map", { words: "film", findings: [], games: [], finishedAt: seen.finishedAt - 1 })).error, "notListed");
  const cache = seen.findings.find((f) => f.kind === "shaderCache" && f.paths.some((p) => /DXCache/.test(p)));
  await invoke("clear", { chosen: [{ id: cache.id, pieces: null }], finishedAt: seen.finishedAt });
  assert(!existsSync(shaders));
  assert.equal(full.size - (await walk("Users", "Sam", "AppData", "Local")).size, cache.size, "the map knows what was cleared");
  rmSync(film);
  await checkGames();
  step("shows a map to look into, and keeps it right after clearing");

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
      for (const tab of ["overview", "room", "clean", "check", "games", "apps", "keep", "settings"]) {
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

  // Updates: only a click installs one, only if it's signed for us, and never next to a check.
  await send("Emulation.clearDeviceMetricsOverride");
  const askedBefore = updates.asked.length;
  await js("localStorage.clear(); location.reload()");
  await until("document.querySelector('#quick:not(:disabled)')", "the start page");
  await until("document.querySelector('.hero')", "the page");
  // The app asks by itself when it opens. Until it has, the page mustn't offer anything else.
  for (let n = 0; updates.asked.length === askedBefore; n++) {
    assert(n < 100, "the app never asked for updates");
    await wait(100);
  }
  assert.equal(await js("return !!document.querySelector('#update-note')"), false, "nothing newer, so no note");
  const tryUpdate = async (kind) => {
    updates.offer(kind);
    assert.equal((await invoke("look_for_update", {})).ok.version, "99.0.0");
    return invoke("install_update", {});
  };
  output = "";
  assert.deepEqual(await tryUpdate("stranger"), { error: "badUpdate" });
  assert.deepEqual(await tryUpdate("renamed"), { error: "badUpdate" });
  assert.deepEqual(await tryUpdate("changed"), { error: "badUpdate" });
  assert.deepEqual(await tryUpdate("broken"), { error: "offline" });
  updates.offer("gone");
  assert.deepEqual(await invoke("look_for_update", {}), { error: "offline" });
  updates.offer("slow");
  await invoke("look_for_update", {});
  const slow = invoke("install_update", {});
  await wait(500);
  assert.deepEqual(await invoke("check", { quick: true, skip: [], tempDays: 7 }), { error: "busy" });
  await invoke("cancel", {});
  assert.deepEqual(await slow, { ok: false }, "it can be stopped");
  assert.doesNotMatch(output, /install:/, "nothing was installed");
  updates.offer("good");
  await js("document.querySelector('#nav-settings').click(); document.querySelector('#check-now').click()");
  await until("/Test notes/.test(document.querySelector('#page').innerText) && document.querySelector('#update-settings')", "the newer version");
  await js("document.querySelector('#nav-overview').click()");
  assert.match(await js("return document.querySelector('.news').innerText"), /Version 99\.0\.0 is available\s+Test notes/);
  await shot("6-update");
  await js("document.querySelector('#update-note').click()");
  await until("/Installing/.test(document.querySelector('dialog h2')?.textContent)", "the update");
  assert.match(output, /install: 99\.0\.0/);
  await key("Escape", 27);
  const headers = [...new Set(updates.asked.flatMap(({ headers }) => Object.keys(headers)))].sort();
  assert.deepEqual(headers.filter((name) => !["accept", "accept-encoding", "connection", "host", "user-agent"].includes(name)), [], "nothing extra is sent");
  assert(updates.asked.every(({ url }) => ["/latest.json", "/setup.exe"].includes(url)));
  step("updates only from us, only after a click, and not during a check");

  // Errors end up in the report without names or paths.
  await js("setTimeout(() => { throw new TypeError('no C:\\\\Users\\\\Sam\\\\tax letter.docx') }); setTimeout(() => { throw new TypeError('OldFarmGame is odd') })");
  await wait(500);
  errors.length = 0;
  await js("document.querySelector('#nav-settings').click(); document.querySelector('#report').click()");
  await until("document.querySelector('dialog .report')", "the error report");
  const errorReport = await js("return document.querySelector('dialog .report').textContent");
  console.log(errorReport);
  assert.match(errorReport, /Meltem \d.*Windows 1[01] \(\d+\), WebView2 \d+\./);
  assert.match(errorReport, /Update refused/);
  assert.match(errorReport, /TypeError: no \[path\]/);
  assert.match(errorReport, /\[name\] is odd/);
  assert.doesNotMatch(errorReport, /Sam|tax|OldFarm|spare-room-test/);
  assert.equal(readFileSync(join(data, "errors.txt"), "utf8").trim(), errorReport);
  await shot("7-report");
  await js("document.querySelector('dialog .buttons button').click()");
  await wait(300);
  assert(!existsSync(join(data, "errors.txt")), "the log can be deleted");
  await key("Escape", 27);
  step("writes down errors without names or paths");

  const closeApp = async () => {
    const closed = new Promise((r) => app.once("exit", () => r(true)));
    js("document.querySelector('#window-close').click()").catch(() => {});
    assert.equal(await Promise.race([closed, wait(10000)]), true, "closing the window ends the app");
  };
  await closeApp();
  step("closes with its own button");

  // The next start is where the last one ended. The numbers are real pixels.
  const place = join(data, "window.json");
  const savedPlace = () => JSON.parse(readFileSync(place, "utf8"));
  const startAt = async (at) => {
    writeFileSync(place, JSON.stringify(at));
    await wait(1000);
    open();
    await attach();
    await until("document.querySelector('#quick:not(:disabled)')", "the start page");
    await wait(500);
  };
  const { scale } = savedPlace();
  const own = { x: 40, y: 30, width: Math.round(900 * scale), height: Math.round(640 * scale), scale, maximised: false };
  writeFileSync(join(data, "crashed"), "");
  // As if the PC had gone off while a game was being copied.
  const game = put("D/Epic/Half/game.pak", 5);
  const copy = put("C/Games/Half.meltem-new/game.pak", 2);
  const from = dirname(game);
  writeFileSync(join(data, "moving.json"), JSON.stringify({ name: "Half", from, old: `${from}.meltem-old`, new: dirname(copy), to: join(pc, "C/Games/Half"), place: from }));
  await startAt(own);
  assert.match(await js("return document.querySelector('#page').innerText"), /Moving Half was cut off/);
  await js("document.querySelector('#move-left').click()");
  await until("!document.querySelector('#move-left')", "the unfinished copy to go");
  assert(existsSync(game) && !existsSync(dirname(copy)) && !existsSync(join(data, "moving.json")));
  assert.match(await js("return document.querySelector('#page').innerText"), /stopped by itself/);
  assert(!existsSync(join(data, "crashed")), "it says so only once");
  await js("document.querySelector('#window-maximise').click()");
  await until("innerWidth > 910", "the window to grow");
  await closeApp();
  assert.deepEqual(savedPlace(), { ...own, maximised: true });
  await startAt(savedPlace());
  assert.equal((await invoke("is_maximised", {})).ok, true);
  await js("document.querySelector('#window-maximise').click()");
  await until("Math.abs(innerWidth - 900) < 20", "the size from before");
  await closeApp();
  assert.deepEqual(savedPlace(), own);
  await startAt({ ...own, x: -20000 });
  await closeApp();
  const { x, y, ...rest } = savedPlace();
  assert(x >= 0 && y >= 0, "back in view");
  assert.deepEqual({ x: 40, y: 30, ...rest }, own);
  // All that a small laptop has left above its taskbar when Windows shows everything at 150 %.
  const low = { ...own, width: Math.round(910 * scale), height: Math.round(464 * scale) };
  await startAt(low);
  assert(await js("return innerHeight <= 464"), "fits on a small laptop");
  await shot("small-laptop");
  await closeApp();
  assert.deepEqual(savedPlace(), low);
  step("opens where it was, and in view if that's gone");
} finally {
  app.kill();
  updates.stop();
  await wait(1000);
  try { closeSync(lock); } catch {}
  // Only what this script made.
  rmSync(temp, { recursive: true, force: true, maxRetries: 10, retryDelay: 300 });
  if (existsSync(temp)) console.log("left behind:", temp, readdirSync(temp));
}
