// Talks to the Rust side. In a plain browser it plays back a saved report instead,
// so the screens can be worked on without the app.

const tauri = window.__TAURI__?.core;
const wait = (ms) => new Promise((r) => setTimeout(r, ms));

const preview = {
  report: null,
  job: null,

  async load() {
    const file = new URLSearchParams(location.search).get("report") ?? "../dev/sample.json";
    return (this.report ??= await fetch(file).then((r) => r.json()));
  },
  async work(length, files, bytes) {
    const job = (this.job = { started: Date.now(), length, files, bytes, stopped: false });
    while (Date.now() - job.started < length && !job.stopped) await wait(40);
    this.job = null;
    return !job.stopped;
  },
  async drives() {
    return (await this.load()).drives;
  },
  async check({ quick }) {
    const report = await this.load();
    const finished = await this.work(quick ? 500 : 1500, report.scannedFiles, report.scannedBytes);
    if (!finished) return null;
    if (!quick) return structuredClone(report);
    const own = (f) => f.verdict === "safe" && f.how && f.how !== "windows";
    return { ...structuredClone(report), findings: report.findings.filter(own), games: [] };
  },
  async clear({ ids }) {
    const report = structuredClone(await this.load());
    const chosen = report.findings.filter((f) => ids.includes(f.id));
    await this.work(1500, 100, chosen.reduce((n, f) => n + f.size, 0));
    const results = chosen.map((f, i) => {
      const base = { id: f.id, freed: f.size, left: 0, inUse: 0, denied: 0, refused: null };
      if (f.kind === "browserCache") return { ...base, freed: 0, left: f.size, refused: "open" };
      if (i === 0) return { ...base, freed: f.size * 0.9, left: f.size * 0.1, inUse: f.size * 0.1 };
      return base;
    });
    for (const r of results) {
      const f = report.findings.find((x) => x.id === r.id);
      f.size = r.left;
      report.drives.find((d) => f.paths[0].startsWith(d.path)).free += r.freed;
    }
    report.findings = report.findings.filter((f) => f.size > 5e7);
    this.report = report;
    return { results, report: structuredClone(report) };
  },
  async progress() {
    if (!this.job) return null;
    const part = Math.min(1, (Date.now() - this.job.started) / this.job.length);
    return { files: Math.round(this.job.files * part), bytes: this.job.bytes * part };
  },
  async cancel() {
    if (this.job) this.job.stopped = true;
  },
  async show(what) {
    console.info("show", what);
  },
  async open(what) {
    console.info("open", what);
  },
  async uninstall(what) {
    console.info("uninstall", what);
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

export const drives = () => call("drives");
/** Resolves to the report, or null if it was stopped. A full check leaves out the drives in `skip`. */
export const check = (quick, skip = []) => call("check", { quick, skip });
/** Clears findings of a report by their number. Resolves to what happened and the new report. */
export const clear = (ids, { finishedAt }) => call("clear", { ids, finishedAt });
export const progress = () => call("progress");
export const cancel = () => call("cancel");
export const show = (path) => call("show", { path });
export const open = (page) => call("open", { page });
export const uninstall = (path) => call("uninstall", { path });
export const version = () => call("version");
export const minimise = () => call("minimise");
export const toggleMaximise = () => call("toggle_maximise");
export const isMaximised = () => call("is_maximised");
export const closeWindow = () => call("close_window");
