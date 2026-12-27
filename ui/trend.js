// How the free space changes over the days, and when a drive would be full. It knows nothing about
// the screens, so dev/test-trend.mjs can try it alone.

import { thin } from "./grown.js";

const GB = 2 ** 30;
const DAY = 86400;
/** One for each day of four months, and further apart for longer ago. */
const MOST = 120;

const dayOf = (at) => new Date(at * 1000).toDateString();

/** Adds how much is free at the moment. The last word of a day counts. Sorted by date, whatever the clock said before. */
export function add(points, drives, at) {
  const today = points.find((p) => dayOf(p.at) === dayOf(at));
  // A check can leave drives out, so what's known from earlier today stays.
  const known = { ...today?.drives, ...Object.fromEntries(drives.map((d) => [d.path, [d.free, d.total]])) };
  return thin([...points.filter((p) => p !== today), { at, drives: known }].sort((a, b) => a.at - b.at), MOST);
}

/** What's known about a drive, oldest first. A drive with another size is another drive, whatever its letter. */
export function lineOf(points, drive, now) {
  const all = points.filter((p) => p.at <= now && p.drives[drive.path]).map((p) => ({ at: p.at, free: p.drives[drive.path][0], total: p.drives[drive.path][1] }));
  return all.slice(all.findLastIndex((p) => Math.abs(p.total - drive.total) > drive.total / 100) + 1);
}

/** When a drive is full if it goes on like lately. Null unless it has been filling up steadily, and soon will be. */
export function forecast(line) {
  // Whatever happened before a big clean-up says nothing about now.
  const cameBack = (p, i) => i > 0 && p.free - line[i - 1].free >= Math.max(2 * GB, p.total / 50);
  const last = line.at(-1);
  const recent = line.slice(Math.max(0, line.findLastIndex(cameBack))).filter((p) => last.at - p.at <= 90 * DAY);
  if (recent.length < 5 || last.at - recent[0].at < 14 * DAY) return null;

  const mean = (of) => recent.reduce((sum, p) => sum + of(p), 0) / recent.length;
  const [at, free] = [mean((p) => p.at), mean((p) => p.free)];
  const both = mean((p) => (p.at - at) * (p.free - free));
  const [spreadAt, spreadFree] = [mean((p) => (p.at - at) ** 2), mean((p) => (p.free - free) ** 2)];
  const perDay = (-both / spreadAt) * DAY;
  // How close all of it is to a straight line. One or two big installs stay below this.
  const isSteady = spreadFree > 0 && both ** 2 / (spreadAt * spreadFree) >= 0.9;
  const days = last.free / perDay;
  return isSteady && perDay * 7 >= GB / 2 && days <= 182 ? { since: recent[0].at, weekly: perDay * 7, days } : null;
}
