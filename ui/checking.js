// Runs checks and shows how far they are. Only one runs at a time.

import * as api from "./api.js";
import { button, h } from "./dom.js";
import * as history from "./history.js";
import { count, size, t } from "./i18n.js";
import * as icons from "./icons.js";
import * as settings from "./settings.js";
import { app, setReport, state, total } from "./store.js";

/** After this many seconds it says why it takes so long. Most PCs are done by then. */
const LONG = 20;

/** How far the running check is. It keeps itself up to date while it's on screen. */
export function progress() {
  const { job } = state;
  const wanted = state.drives.filter((d) => !settings.isSkipped(d));
  const used = total((wanted.length ? wanted : state.drives).map((d) => ({ size: d.total - d.free })));
  const title = t(job.quick ? "app.lookingQuick" : "app.looking");
  const counter = h("p", { className: "counter" });
  const fill = h("span", { className: "fill" });
  const bar = h("div", { className: `progress ${job.quick ? "unsure" : ""}`, role: "progressbar", "aria-label": title }, fill);
  const stop = button(t(job.stopping ? "app.stopping" : "app.stop"), () => {
    job.stopping = stop.disabled = true;
    stop.textContent = t("app.stopping");
    api.cancel();
  }, { id: "stop", disabled: job.stopping });
  // It's there from the start, so screen readers notice when it gets its text.
  const patience = h("p", { className: "patience", role: "status" });
  job.show = () => {
    if (Date.now() - job.started > LONG * 1000 && !patience.textContent) patience.textContent = t("app.patience");
    counter.textContent = t("app.counter", { files: count(job.files), size: size(job.bytes) });
    // Some files are listed twice and add up to more than the drive holds, so stop short of the end.
    if (job.quick) return;
    const part = Math.min(99, Math.round((job.bytes / Math.max(1, used)) * 100));
    fill.style.width = `${part}%`;
    bar.setAttribute("aria-valuenow", String(part));
  };
  job.show();
  return [bar, counter, patience, stop];
}

/** Resolves to whether the check finished. */
async function look(quick) {
  if (state.job) return false;
  const job = (state.job = { quick, started: Date.now(), files: 0, bytes: 0, stopping: false, show: null });
  state.problem = null;
  app.redraw("stop");
  const timer = setInterval(async () => {
    const now = await api.progress().catch(() => null);
    if (state.job !== job || !now) return;
    Object.assign(job, now);
    job.show();
  }, 150);
  try {
    const report = await api.check(quick, settings.skippedDrives(), Number(settings.get("tempDays")));
    if (!report) return false;
    setReport(report);
    icons.load(report);
    state.full = !quick;
    state.open.clear();
    return true;
  } catch (problem) {
    state.problem = problem;
    return false;
  } finally {
    clearInterval(timer);
    state.job = null;
  }
}

export async function quickClean() {
  // A full check found everything a quick one would, and clearing looks again anyway.
  if (state.full) return app.go("clean");
  const from = state.page;
  if ((await look(true)) && state.page === from) app.go("clean");
  else app.redraw("quick");
}

export async function fullCheck() {
  if (!(await look(false))) return app.redraw("full");
  history.remember(state.report);
  // The settings stay as they are, so whoever is busy there keeps their place.
  if (state.page === "settings") return app.redraw();
  state.fresh = true;
  app.go(state.page);
  state.fresh = false;
}
