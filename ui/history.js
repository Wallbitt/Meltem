// Remembers the last full checks, to name what grew since then, and how much was free on each day. It stays on this PC.

import { add, compare as compareTwo, snapshot } from "./grown.js";
import { read, write } from "./settings.js";
import { add as addPoint } from "./trend.js";

const A_DAY = 20 * 60 * 60;
const MOST = 8;

/** Whatever isn't a snapshot is left out: a broken memory mustn't stop a check. */
const saved = () => [read("checks", [])].flat().filter((s) => s?.at > 0 && s.free && s.items);
/** By what the check left out, not by what's chosen now: that may have changed since. */
const now = (report) => snapshot(report, [...report.skipped].sort().join());

/** After clearing, today's sizes are replaced, so what comes back counts as grown. */
export function remember(report, { cleared = false } = {}) {
  write("checks", add(saved(), now(report), { day: A_DAY, most: MOST, replace: cleared }));
}

/** When there were checks to compare a report with, newest first. */
export function earlier(report) {
  // With other drives checked, everything on them would look new.
  const { at, skipped } = now(report);
  return saved().filter((s) => at - s.at >= A_DAY && s.skipped === skipped).map((s) => s.at).reverse();
}

/** What changed since the check at `since`, or since the last one. Null if there's nothing to compare with. */
export function compare(report, since = earlier(report)[0]) {
  const before = saved().find((s) => s.at === since);
  return before ? compareTwo(before, now(report)) : null;
}

const isPoint = (p) => p?.at > 0 && Object.values(p.drives ?? { none: null }).every((d) => d?.length === 2 && d.every(Number.isFinite));

/** How much was free on each day the app was open: `{ at, drives: { path: [free, total] } }`, oldest first. */
export const spacePoints = () => [read("space", [])].flat().filter(isPoint);

export function noteSpace(drives) {
  if (drives.length) write("space", addPoint(spacePoints(), drives, Math.floor(Date.now() / 1000)));
}
