// Remembers the totals of the last full check, to show what grew since then.

import { read, skippedDrives, write } from "./settings.js";
import { driveName } from "./drives.js";

const WORTH_SHOWING = 500 * 2 ** 20;
const A_DAY = 20 * 60 * 60;

function totals(report) {
  const groups = {};
  for (const f of report.findings) groups[f.kind] = (groups[f.kind] ?? 0) + f.size;
  groups.games = report.games.reduce((sum, g) => sum + g.size, 0);
  const free = Object.fromEntries(report.drives.map((d) => [driveName(d), d.free]));
  return { at: report.finishedAt, groups, free, skipped: skippedDrives().sort().join() };
}

/** Keeps an earlier check from today, so checking twice doesn't hide what changed. */
export function remember(report, { cleared = false } = {}) {
  const before = read("lastCheck");
  if (cleared || !before?.at || (before.skipped ?? "") !== skippedDrives().sort().join() || report.finishedAt - before.at >= A_DAY) write("lastCheck", totals(report));
}

/** What changed since the last check, or null the first time. */
export function compare(report) {
  const before = read("lastCheck");
  if (!before?.groups || !before.free || report.finishedAt - before.at < A_DAY) return null;
  const now = totals(report);
  // With other drives checked, everything on them would look new.
  if (now.skipped !== (before.skipped ?? "")) return null;
  const difference = (a, b) =>
    Object.keys(a)
      .filter((name) => name in b)
      .map((name) => ({ name, by: a[name] - b[name] }));
  return {
    since: before.at,
    drives: difference(now.free, before.free).filter((d) => Math.abs(d.by) >= WORTH_SHOWING),
    // A group that wasn't there before grew from almost nothing.
    grew: Object.keys(now.groups)
      .map((name) => ({ name, by: now.groups[name] - (before.groups[name] ?? 0) }))
      .filter((g) => g.by >= WORTH_SHOWING)
      .sort((a, b) => b.by - a.by)
      .slice(0, 3),
  };
}
