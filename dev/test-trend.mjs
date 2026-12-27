// Tries free space over time on made-up days. It only calculates. Run: node dev/test-trend.mjs

import assert from "node:assert/strict";
import { add, forecast, lineOf } from "../ui/trend.js";

const GB = 2 ** 30;
const DAY = 86400;
const START = 1_800_000_000;
const step = (text) => console.log("ok  ", text);
const drive = (free, total = 500, path = "C:\\") => ({ path, free: free * GB, total: total * GB });
/** A line with this much free on each day. */
const line = (days, freeOn, total = 500) => Array.from({ length: days }, (_, i) => ({ at: START + i * DAY, free: freeOn(i) * GB, total: total * GB }));

let points = add([], [drive(100), drive(50, 100, "D:\\")], START);
points = add(points, [drive(90)], START + 60);
assert.equal(points.length, 1, "one for each day");
assert.deepEqual(points[0].drives, { "C:\\": [90 * GB, 500 * GB], "D:\\": [50 * GB, 100 * GB] }, "the last word counts, and a drive left out stays");
points = add(points, [drive(80)], START + 5 * DAY);
points = add(points, [drive(85)], START + 2 * DAY);
assert.deepEqual(points.map((p) => (p.at - START) / DAY), [60 / DAY, 2, 5], "in order, even if the clock was wrong");
assert.equal(lineOf(points, drive(85), START + 3 * DAY).length, 2, "nothing from the future");
step("keeps one point for each day, in order");

let long = [];
for (let i = 0; i < 400; i++) long = add(long, [drive(100)], START + i * DAY);
assert.equal(long.length, 120);
assert(long[0].at === START && long.at(-1).at === START + 399 * DAY);
assert(Math.max(...long.slice(1).map((p, i) => p.at - long[i].at)) <= 8 * DAY, "no long gaps");
step("covers more than a year with few points");

const swapped = add(add(add([], [drive(100)], START), [drive(900, 1000)], START + DAY), [drive(890, 1000)], START + 2 * DAY);
assert.deepEqual(lineOf(swapped, drive(890, 1000), START + 9 * DAY).map((p) => p.free / GB), [900, 890]);
step("another disk with the same letter starts over");

const steady = forecast(line(29, (i) => 100 - i + (i % 3) * 0.4));
assert(steady && Math.abs(steady.weekly / GB - 7) < 0.2 && Math.abs(steady.days - 72) < 3, JSON.stringify(steady));
assert.equal(steady.since, START);
step("says when a drive that fills up steadily is full");

for (const [why, days] of [
  ["nothing changes", line(60, () => 100)],
  ["it gets emptier", line(60, (i) => 100 + i)],
  ["one big game", line(60, (i) => (i < 30 ? 200 : 100))],
  ["two big games", line(60, (i) => (i < 20 ? 200 : i < 40 ? 150 : 100))],
  ["too few days", line(10, (i) => 100 - i * 2)],
  ["too few points", [0, 20, 40].map((d) => line(41, (i) => 100 - i)[d])],
  ["it goes up and down", line(60, (i) => 100 + Math.sin(i) * 1.5 - i * 0.02)],
  ["it takes years", line(60, (i) => 400 - i * 0.1)],
  ["a single day", line(1, () => 5)],
]) assert.equal(forecast(days), null, why);
step("says nothing when that isn't clear");

const cleaned = forecast(line(60, (i) => (i < 30 ? 100 - i * 3 : 150 - (i - 30))));
assert(cleaned && Math.abs(cleaned.weekly / GB - 7) < 0.1 && cleaned.since === START + 30 * DAY, JSON.stringify(cleaned));
step("starts over after a big clean-up");
