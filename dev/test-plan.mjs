// Tries the plan behind "Make room" on made-up lists. It only calculates. Run: node dev/test-plan.mjs

import assert from "node:assert/strict";
import { candidates, pick, shareOn, tiles } from "../ui/plan.js";

const GB = 2 ** 30;
const NOW = 1_800_000_000;
const DAY = 86400;
const step = (text) => console.log("ok  ", text);

let id = 0;
const finding = (kind, verdict, how, gb, path = `C:\\${kind}${id}`) => ({ id: id++, kind, verdict, how, size: gb * GB, paths: [path], sizes: [], pieces: [] });
const game = (name, gb, daysAgo, path = `C:\\Games\\${name}`) => ({ id: id++, name, size: gb * GB, path, lastPlayed: daysAgo === null ? null : NOW - daysAgo * DAY });
const app = (name, gb, path = `C:\\Program Files\\${name}`) => ({ id: id++, name, size: gb * GB, path });
const drive = { path: "C:\\" };
const report = {
  finishedAt: NOW,
  findings: [
    finding("tempFiles", "safe", "oldThings", 4), finding("appCache", "safe", "everything", 8), finding("shaderCache", "safe", "everything", 6),
    finding("windowsUpdate", "safe", "windows", 2), finding("phoneBackup", "check", null, 17), finding("windows", "keep", null, 30),
    finding("personal", "check", null, 40), finding("appCache", "safe", "everything", 0.01), finding("appCache", "safe", "everything", 9, "D:\\cache"),
  ],
  games: [game("old", 41, 800), game("older", 33, 400), game("current", 60, 3), game("unknown", 20, null), game("elsewhere", 50, 900, "D:\\elsewhere")],
  apps: [app("editor", 7), app("tiny", 0.5), app("far", 9, "D:\\far")],
};
const isFirst = (f) => f.kind !== "shaderCache";
const items = candidates(report, drive, { isFirst });
const names = (list) => list.map((i) => (i.game ?? i.program)?.name ?? i.finding.kind);
const sum = (list) => list.reduce((n, i) => n + i.size / GB, 0);

assert.deepEqual(names(items), ["appCache", "tempFiles", "shaderCache", "windowsUpdate", "old", "older", "unknown", "phoneBackup", "editor"]);
step("lists what could go, least missed first, and nothing that's in use, needed or on another drive");

assert.deepEqual(items.filter((i) => i.by === "meltem").map((i) => i.finding.kind), ["appCache", "tempFiles", "shaderCache"]);
assert(items.every((i) => (i.by === "meltem") === (i.finding?.verdict === "safe" && i.finding.how !== "windows")));
step("Meltem itself only gets what's safe");

const auto = sum(items.filter((i) => i.group !== "yours"));
for (let gb = 0; gb <= 200; gb++) {
  const plan = pick(items, gb * GB);
  assert(sum(plan) >= Math.min(gb, auto), `${gb} GB: only ${sum(plan)}`);
  assert(plan.every((i) => i.group !== "yours"), `${gb} GB: picked something only the owner can judge`);
  // Nothing in it is there for no reason.
  if (gb < auto) for (const i of plan.filter((p) => p.group === plan.at(-1)?.group && p.later === plan.at(-1).later)) assert(sum(plan) - i.size / GB < gb, `${gb} GB: ${names([i])} isn't needed`);
}
assert.deepEqual(pick(items, 0), []);
assert.deepEqual(names(pick(items, 3 * GB)), ["tempFiles"], "the smallest that's enough");
assert.deepEqual(names(pick(items, 45 * GB)), ["appCache", "tempFiles", "shaderCache", "windowsUpdate", "older"]);
step("is enough whenever it can be, with nothing extra and nothing only the owner can judge");

const key = (name) => items.find((i) => names([i])[0] === name).key;
const kept = new Set([key("older"), key("appCache")]);
const other = pick(items, 45 * GB, { kept, added: new Set([key("phoneBackup")]) });
assert.deepEqual(names(other), ["tempFiles", "shaderCache", "windowsUpdate", "old", "phoneBackup"]);
assert.deepEqual(names(pick(items, 0, { added: new Set([key("phoneBackup"), key("old")]) })), ["phoneBackup"]);
assert(!names(candidates(report, drive, { isKept: (f) => f.kind === "phoneBackup" })).includes("phoneBackup"));
step("keeps what should stay, takes the next thing, and counts what was added");

// Copies count for where the needless ones are, and a cache can have a folder on each drive.
const both = {
  ...report, games: [], apps: [],
  findings: [
    { ...finding("copies", "check", null, 6), paths: ["C:\\one.mkv", "D:\\two.mkv", "D:\\three.mkv"], sizes: [0, 3 * GB, 3 * GB] },
    { ...finding("appCache", "safe", "everything", 9), paths: ["C:\\cache", "d:\\cache"], sizes: [2 * GB, 7 * GB] },
  ],
};
const on = (path) => candidates(both, { path }).map((i) => [i.finding.kind, i.size / GB, i.path]);
assert.deepEqual(on("C:\\"), [["appCache", 2, "C:\\cache"]]);
assert.deepEqual(on("D:\\"), [["appCache", 7, "d:\\cache"], ["copies", 6, "D:\\two.mkv"]]);
for (const f of [...both.findings, ...report.findings]) assert.equal(shareOn({ path: "C:\\" }, f) + shareOn({ path: "D:\\" }, f), f.size);
step("counts what's on two drives on each of them, and nothing twice");

const could = new Map(report.games.map((g) => [g.id, 5 * GB]));
const gentle = candidates(report, drive, { isFirst, could });
assert.deepEqual(gentle.filter((i) => i.group === "smaller").map((i) => [i.game.name, i.size / GB, i.by]), [["current", 5, "you"], ["unknown", 5, "you"]]);
assert.deepEqual(gentle.filter((i) => i.group === "unplayed").map((i) => i.game.name), ["old", "older"], "not played for a year: uninstalling gives more");
assert.equal(new Set(gentle.filter((i) => i.game).map((i) => i.game.id)).size, gentle.filter((i) => i.game).length, "each game once");
assert.deepEqual(names(pick(gentle, 28 * GB)), ["appCache", "tempFiles", "shaderCache", "windowsUpdate", "current", "unknown"]);
step("makes games smaller before it uninstalls any");

for (const [w, h] of [[600, 300], [90, 400], [1000, 40]]) {
  const boxes = tiles(items, 10, 20, w, h);
  assert.equal(boxes.length, items.length);
  const scale = (w * h) / sum(items);
  for (const [item, x, y, bw, bh] of boxes) {
    assert(Math.abs(bw * bh - (item.size / GB) * scale) < 0.01, "true to size");
    assert(x > 9.99 && y > 19.99 && x + bw < 10.01 + w && y + bh < 20.01 + h, "inside its box");
  }
  const over = (a, b) => a[1] + 0.01 < b[1] + b[3] && b[1] + 0.01 < a[1] + a[3] && a[2] + 0.01 < b[2] + b[4] && b[2] + 0.01 < a[2] + a[4];
  assert(!boxes.some((a, n) => boxes.slice(n + 1).some((b) => over(a, b))), "none on top of each other");
}
assert.deepEqual(tiles([], 0, 0, 10, 10), []);
step("draws every block true to size, inside its box and apart from the others");
