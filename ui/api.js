// Talks to the Rust side. In a plain browser it plays back a saved report instead,
// so the screens can be worked on without the app.

import { shareOn } from "./plan.js";

const tauri = window.__TAURI__?.core;
const wait = (ms) => new Promise((r) => setTimeout(r, ms));

/** Add ?news to see the notes about a crash and a newer version. */
const isNewsShown = new URLSearchParams(location.search).has("news");
const SAMPLE_ERRORS = isNewsShown
  ? `2026-12-27 07:45 UTC
Meltem 0.3.0, Windows 11 (26100), WebView2 143.0.3650.96
While: full check
Crash: could not open [path] (os error 5)
at scan.rs:120`
  : "";

/** What a sample of each game in the saved report gives, as a part of its size, or why it stays as it is. */
const SAMPLE_LOOKS = [0.24, 0.01, "antiCheat", "noLauncher", 0.2, 0.24, 0.25, "directStorage"];
/** Add ?grown to see games that got big again: every check then finds a third of what was saved gone. */
const isGrownShown = new URLSearchParams(location.search).has("grown");

const preview = {
  report: null,
  job: null,

  async load() {
    const file = new URLSearchParams(location.search).get("report") ?? "../dev/sample.json";
    return (this.report ??= await fetch(file).then((r) => r.json()));
  },
  async work(length, files, bytes) {
    const job = (this.job = { started: Date.now(), length, files, bytes, stopped: false });
    while (Date.now() - job.started < length && !job.stopped) {
      const before = Date.now();
      await wait(40);
      // A pause pushes the start along.
      if (job.paused) job.started += Date.now() - before;
    }
    this.job = null;
    return !job.stopped;
  },
  async drives() {
    return (await this.load()).drives;
  },
  async check({ quick, skip, tempDays }) {
    const report = await this.load();
    // Every check has its own time, which the screens go by.
    Object.assign(report, { tempDays, skipped: quick ? [] : skip, finishedAt: report.finishedAt + 1 });
    const finished = await this.work(quick ? 500 : 1500, report.scannedFiles, report.scannedBytes);
    if (!finished) return null;
    if (isGrownShown && !quick) {
      for (const g of report.games.filter((g) => g.saved > 0)) {
        const back = Math.round(g.saved / 3);
        g.saved -= back;
        g.size += back;
        report.drives.find((d) => g.path.startsWith(d.path)).free -= back;
      }
    }
    if (!quick) return structuredClone(report);
    const own = (f) => f.verdict === "safe" && f.how && f.how !== "windows";
    return { ...structuredClone(report), findings: report.findings.filter(own), games: [], apps: [] };
  },
  async clear({ chosen: choices }) {
    const report = structuredClone(await this.load());
    const chosen = report.findings.flatMap((f) => {
      const choice = choices.find((c) => c.id === f.id);
      const goes = (p) => !choice.pieces || choice.pieces.includes(p.id);
      if (!choice || !f.pieces.length) return choice ? [f] : [];
      return [{ ...f, size: f.pieces.filter(goes).reduce((n, p) => n + p.size, 0), stay: f.pieces.filter((p) => !goes(p)) }];
    });
    await this.work(1500, 100, chosen.reduce((n, f) => n + f.size, 0));
    const results = chosen.map((f, i) => {
      const base = { id: f.id, freed: f.size, left: 0, inUse: 0, denied: 0, failed: 0, refused: null };
      if (f.name === "Firefox") return { ...base, freed: 0, left: f.size, refused: "protected" };
      if (f.kind === "browserCache") return { ...base, freed: 0, left: f.size, refused: "open" };
      if (i === 0) return { ...base, freed: f.size * 0.9, left: f.size * 0.1, inUse: f.size * 0.1 };
      return base;
    });
    for (const r of results) {
      const f = report.findings.find((x) => x.id === r.id);
      const stay = chosen.find((x) => x.id === r.id).stay;
      if (!r.refused && stay) f.pieces = stay;
      if (r.refused === "protected") f.how = "inTheApp";
      const before = f.size;
      for (const d of report.drives) d.free += (r.freed * shareOn(d, f)) / before;
      f.size = r.refused ? f.size : stay ? stay.reduce((n, p) => n + p.size, 0) : r.left;
      f.sizes = f.sizes.map((s) => (s * f.size) / before);
    }
    report.findings = report.findings.filter((f) => f.size > 5e7);
    this.report = report;
    return { results, report: structuredClone(report) };
  },
  /** Made-up ones: the first letter on a colour. */
  async icons() {
    await wait(200);
    const { games, findings, apps } = await this.load();
    const draw = ({ id, name }, at) => {
      const canvas = Object.assign(document.createElement("canvas"), { width: 48, height: 48 });
      const pen = canvas.getContext("2d");
      pen.fillStyle = `hsl(${(at * 67 + 20) % 360} 55% 42%)`;
      pen.roundRect(1, 1, 46, 46, 10);
      pen.fill();
      Object.assign(pen, { fillStyle: "#fff", font: "bold 28px sans-serif", textAlign: "center", textBaseline: "middle" });
      pen.fillText(name[0], 24, 26);
      return [id, canvas.toDataURL().split(",")[1]];
    };
    // Not every game has one.
    return { games: games.slice(0, -1).map(draw), findings: findings.filter((f) => ["browserCache", "appCache", "installer"].includes(f.kind)).map(draw), apps: apps.map(draw) };
  },
  async progress() {
    if (!this.job) return null;
    const part = Math.min(1, (Date.now() - this.job.started) / this.job.length);
    return { files: Math.round(this.job.files * part), bytes: this.job.bytes * part, total: this.job.total ?? 0, waiting: false };
  },
  async cancel() {
    if (this.job) this.job.stopped = true;
  },
  async pause({ on }) {
    if (this.job) this.job.paused = on;
  },
  async show(what) {
    console.info("show", what);
  },
  async look_inside({ steps }) {
    return (await import("../dev/sample-map.js")).lookInside(await this.load(), steps);
  },
  async find_on_map({ words, findings, games }) {
    return (await import("../dev/sample-map.js")).find(await this.load(), words, findings, games);
  },
  async new_since() {
    return (await import("../dev/sample-map.js")).newSince(await this.load());
  },
  async show_on_map({ steps }) {
    console.info("show_on_map", steps);
  },
  async open(what) {
    console.info("open", what);
  },
  async open_browser({ id }) {
    console.info("open_browser", id);
  },
  async look_again({ id }) {
    // The first look comes too early, to see what that says.
    this.looks = (this.looks ?? 0) + 1;
    const report = await this.load();
    const freed = this.looks > 1 ? (report.findings.find((f) => f.id === id)?.size ?? 0) : 0;
    if (freed) report.findings = report.findings.filter((f) => f.id !== id);
    report.drives[0].free += freed;
    return { freed, report: structuredClone(report) };
  },
  async look_at_game({ game }) {
    const { size, saved } = (await this.load()).games.find((g) => g.id === game);
    const sample = SAMPLE_LOOKS[game];
    const refused = typeof sample === "string" ? sample : null;
    if (!(await this.work(300, 0, 0)) || refused) return { size, saved, could: 0, seconds: 0, refused };
    const could = Math.max(0, Math.round((size + saved) * sample) - saved);
    return { size, saved, could, seconds: Math.round(could / 4e7), refused };
  },
  async resize_game({ game: number, smaller }) {
    const report = structuredClone(await this.load());
    const game = report.games.find((g) => g.id === number);
    const before = game.saved;
    const all = game.size + before;
    const working = this.work(2500, 100, all);
    const { job } = this;
    job.total = all;
    const part = (await working) ? 1 : Math.min(1, (Date.now() - job.started) / job.length);
    // The real amount is never quite the one from the sample.
    const goal = smaller ? Math.round(all * SAMPLE_LOOKS[number] * 0.97) : 0;
    game.saved = Math.round(before + (goal - before) * part);
    game.size = all - game.saved;
    report.drives.find((d) => game.path.startsWith(d.path)).free += game.saved - before;
    this.report = report;
    const result = { before, saved: game.saved, inUse: 0, denied: 0, noRoom: 0, failed: smaller ? 3e6 : 0, refused: null };
    return { result, report: structuredClone(report) };
  },
  async move_game({ game: number, drive }) {
    const report = structuredClone(await this.load());
    const game = report.games.find((g) => g.id === number);
    const full = game.size + game.saved;
    const working = this.work(6000, 100, full * 2);
    this.job.total = full * 2;
    if (!(await working)) return { result: { refused: null, isStopped: true, left: 0 }, report };
    // Everything is compared, and the last steps take a moment.
    this.job = { started: 0, length: 1, files: 100, bytes: full * 2, total: full * 2 };
    await wait(600);
    this.job = null;
    const why = new URLSearchParams(location.search).get("stays");
    if (why) return { result: { refused: why, isStopped: false, left: 0 }, report };
    report.drives.find((d) => game.path.startsWith(d.path)).free += game.size;
    report.drives[drive].free -= full;
    Object.assign(game, { path: `${report.drives[drive].path}Games\\${game.path.split("\\").at(-1)}`, size: full, saved: 0 });
    this.report = report;
    return { result: { refused: null, isStopped: false, left: 0 }, report: structuredClone(report) };
  },
  /** Add ?left=unfinished, old or astray. */
  async left_by_move() {
    const what = this.isTidied ? null : new URLSearchParams(location.search).get("left");
    return what && { name: "Galaxy Drift", size: what === "astray" ? 0 : 31e9, isMoved: what === "old", isAstray: what === "astray" };
  },
  async tidy_move() {
    await this.work(600, 0, 0);
    this.isTidied = true;
    return { left: 0, report: this.report && structuredClone(this.report) };
  },
  async uninstall({ path }) {
    console.info("uninstall", path);
    this.uninstalled = path;
  },
  async lookIfGone(list, id) {
    const report = structuredClone(await this.load());
    const item = report[list].find((i) => i.id === id);
    if (item.path !== this.uninstalled) return { freed: 0, report };
    report[list] = report[list].filter((i) => i !== item);
    report.drives.find((d) => item.path.startsWith(d.path)).free += item.size;
    this.report = report;
    return { freed: item.size, report: structuredClone(report) };
  },
  async look_again_at_game({ game }) {
    return this.lookIfGone("games", game);
  },
  async look_again_at_app({ id }) {
    return this.lookIfGone("apps", id);
  },
  async note_error({ text }) {
    this.errors = `${this.errors ?? SAMPLE_ERRORS}\n\n${text}`;
  },
  async error_report() {
    return this.errors ?? SAMPLE_ERRORS;
  },
  async delete_error_report() {
    this.errors = "";
  },
  async crashed() {
    return isNewsShown;
  },
  async updates_from() {
    return "example.com";
  },
  async look_for_update() {
    await wait(300);
    return isNewsShown ? { version: "0.5.0", notes: "Checks twice as fast.\nFinds the caches of ten more programs." } : null;
  },
  async install_update() {
    return this.work(2500, 0, 4e6);
  },
  async version() {
    return "0.0.0";
  },
  async minimise() {
    console.info("minimise");
  },
  async toggle_maximise() {
    this.maximised = !this.maximised;
    window.dispatchEvent(new Event("resize"));
  },
  async is_maximised() {
    return this.maximised ?? false;
  },
  async close_window() {
    console.info("close");
  },
};

const call = (name, args = {}) => (tauri ? tauri.invoke(name, args) : preview[name](args));

// ---- Jobs. Only one can run at a time, and what somebody asked for goes first.

let asked = 0;
let aside = null;

/** Looks at things on the side, as long as nobody asks for anything else. `work` gets a function that
 *  says whether to stop. Does nothing if something is running already. */
export async function onTheSide(work) {
  if (asked || aside || row) return;
  const mine = (aside = { stopped: false });
  mine.done = (async () => {
    try {
      await work(() => mine.stopped);
    } finally {
      aside = null;
    }
  })();
  // What waits for it only needs to know that it's over.
  await mine.done;
}

/** Set while several jobs belong together, so nothing else gets in between. */
let row = null;

/** Runs `work` with a function that does the same as `resizeGame`. Until it's done, everything else is told to wait. */
export async function inARow(work) {
  if (row) throw "busy";
  const mine = (row = {});
  try {
    await work((number, smaller, { finishedAt }, others) => job("resize_game", { game: number, smaller, others, finishedAt }, mine));
  } finally {
    row = null;
  }
}

async function job(name, args, from = null) {
  if (row !== from) throw "busy";
  asked += 1;
  try {
    if (aside) {
      aside.stopped = true;
      call("cancel");
      await aside.done.catch(() => {});
    }
    return await call(name, args);
  } finally {
    asked -= 1;
  }
}

export const drives = () => call("drives");
/** Resolves to the report, or null if it was stopped. A full check leaves out the drives in `skip`.
 *  Temporary files count as old after `tempDays`. */
export const check = (quick, skip, tempDays) => job("check", { quick, skip, tempDays });
/** Clears findings of a report, or only some pieces of them, by their numbers. Resolves to what happened and the new report. */
export const clear = (findings, { finishedAt }) =>
  job("clear", { chosen: findings.map(({ id, pieces }) => ({ id, pieces: pieces.length ? pieces.map((p) => p.id) : null })), finishedAt });
/** The icons of games, findings and apps, as [number in the report, .ico file as base64]. */
export const icons = ({ finishedAt }) => call("icons", { finishedAt });
export const progress = () => call("progress");
export const cancel = () => call("cancel");
/** Only making games smaller can be paused. */
export const pause = (on) => call("pause", { on });
export const show = (path) => call("show", { path });
/** What's in a drive or folder. `steps` are the drive's place in the report and then each folder's own step. */
export const lookInside = (steps, { finishedAt }) => call("look_inside", { steps, finishedAt });
export const showOnMap = (steps, { finishedAt }) => call("show_on_map", { steps, finishedAt });
/** Finds folders and files by name, and the findings and games with these numbers. */
export const findOnMap = (words, findings, games, { finishedAt }) => call("find_on_map", { words, findings, games, finishedAt });
/** Finds big things that turned up after `since` and aren't in the report by themselves. */
export const newSince = (since, { finishedAt }) => call("new_since", { since, finishedAt });
export const open = (page) => call("open", { page });
/** Opens the browser a finding belongs to. */
export const openBrowser = ({ id }, { finishedAt }) => call("open_browser", { id, finishedAt });
/** Sizes up one finding again. Resolves to how much smaller it got and the new report. */
export const lookAgain = ({ id }, { finishedAt }) => job("look_again", { id, finishedAt });
/** Looks how much smaller a game could get. `number` is its number in the report. */
export const lookAtGame = (number, { finishedAt }) => job("look_at_game", { game: number, finishedAt });
/** The same on the side, and whether a game or app is still there. Only for `onTheSide`. */
export const sampleGame = (number, { finishedAt }) => call("look_at_game", { game: number, finishedAt });
export const lookAgainAtGame = (number, { finishedAt }) => call("look_again_at_game", { game: number, finishedAt });
export const lookAgainAtApp = (number, { finishedAt }) => call("look_again_at_app", { id: number, finishedAt });
/** Makes a game smaller or big again. Resolves to { result, report }. */
export const resizeGame = (number, smaller, { finishedAt }) => job("resize_game", { game: number, smaller, others: null, finishedAt });
/** Moves a game to the drive at this place in the report's list. */
export const moveGame = (number, drive, { finishedAt }) => job("move_game", { game: number, drive, finishedAt });
/** What a move that was cut off left behind: `{ name, size, isMoved, isAstray }`, or null. */
export const leftByMove = () => call("left_by_move");
/** Removes that. The report is null before the first check. */
export const tidyMove = () => job("tidy_move");
export const uninstall = (path) => call("uninstall", { path });
/** Everything in the error report, as text. Empty if nothing went wrong. */
export const errorReport = () => call("error_report");
export const deleteErrorReport = () => call("delete_error_report");
export const noteError = (text) => call("note_error", { text });
/** Whether the app crashed last time. Only says so once. */
export const crashed = () => call("crashed");
/** The site that's asked for newer versions, or null if there isn't one yet. */
export const updatesFrom = () => call("updates_from");
/** Resolves to { version, notes }, or null if this is the newest. */
export const lookForUpdate = () => call("look_for_update");
/** Installs what was found last. Resolves to false if it was stopped. */
export const installUpdate = () => job("install_update");
export const version = () => call("version");
export const minimise = () => call("minimise");
export const toggleMaximise = () => call("toggle_maximise");
export const isMaximised = () => call("is_maximised");
export const closeWindow = () => call("close_window");
