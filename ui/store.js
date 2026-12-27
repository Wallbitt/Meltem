// What the pages share: the latest report and what's on screen.

import { noteSpace } from "./history.js";
import * as settings from "./settings.js";

export const state = {
  page: "overview",
  drives: [],
  report: null,
  /** Whether the report looked at everything, or only at what quick clean needs. */
  full: false,
  /** The check that's running: { quick, files, bytes, stopping, show }. */
  job: null,
  problem: null,
  /** Whether the app crashed last time. */
  crashed: false,
  /** True while drawing the results of a check for the first time. */
  fresh: false,
  order: "biggest",
  open: new Set(),
};

/** Filled in by app.js, so pages can ask for things without knowing about each other. */
export const app = { go: null, redraw: null };

export const total = (items) => items.reduce((sum, item) => sum + item.size, 0);
export const canClear = (f) => f.verdict === "safe" && ["everything", "oldThings"].includes(f.how);

/** The latest report, sorted into the pages that show it. */
export function lists() {
  const { findings = [], games = [], apps = [] } = state.report ?? {};
  const shown = findings.filter((f) => !settings.isKept(f));
  const by = (verdict) => shown.filter((f) => f.verdict === verdict);
  return {
    clean: by("safe").filter(canClear),
    byOthers: by("safe").filter((f) => !canClear(f)),
    check: by("check"),
    games,
    /** These are a part of what must stay, so they don't add to it. */
    apps,
    keep: by("keep"),
  };
}

/** The drives of the report to show: checked, and not left out since. Never none. */
export function drivesToShow({ drives, skipped } = state.report) {
  const checked = drives.filter((d) => !skipped.includes(d.path));
  const wanted = checked.filter((d) => !settings.isSkipped(d));
  return [wanted, checked, drives].find((some) => some.length) ?? [];
}

export function setReport(report) {
  state.report = report;
  state.drives = report.drives;
  noteSpace(report.drives);
}

/** Says something out loud for screen readers, without showing it. */
export function say(text) {
  document.getElementById("said").textContent = text;
}
