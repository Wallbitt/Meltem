// Tries "What grew" on made-up checks. It only calculates. Run: node dev/test-grown.mjs

import assert from "node:assert/strict";
import { add, compare, snapshot } from "../ui/grown.js";

const GB = 2 ** 30;
const DAY = 86400;
const step = (text) => console.log("ok  ", text);

const finding = (kind, path, gb, inside = {}) => ({ kind, name: path.split("\\").at(-1), paths: [path], size: gb * GB, stays: 0, touched: 0, inside: Object.entries(inside).map(([name, n]) => ({ name, size: n * GB })) });
const game = (name, gb) => ({ name, path: `D:\\Games\\${name}`, size: gb * GB });
const app = (name, gb, path = `C:\\Program Files\\${name}`) => ({ name, path, size: gb * GB });
const check = (at, { findings = [], games = [], apps = [], free = { "C:\\": 100 } }) =>
  snapshot({ finishedAt: at, findings, games, apps, drives: Object.entries(free).map(([path, gb]) => ({ path, free: gb * GB })) });
const short = (list) => list.map((c) => [c.name, Math.round((c.by / GB) * 100) / 100]);

const before = check(0, {
  findings: [finding("personal", "C:\\Users\\Sam\\Downloads", 20, { "a.zip": 4, "b.iso": 8 }), finding("appCache", "C:\\cache", 1), finding("oldWindows", "C:\\Windows.old", 18), finding("appCache", "C:\\same", 3)],
  games: [game("Trucks", 80), game("Chess", 2)],
  free: { "C:\\": 60, "D:\\": 500 },
});
const now = check(3 * DAY, {
  findings: [finding("personal", "C:\\users\\sam\\Downloads", 27, { "b.iso": 8, "film.mkv": 6, "a.zip": 4.05 }), finding("appCache", "C:\\cache", 1.2), finding("installer", "C:\\setup.exe", 3), finding("appCache", "C:\\same", 3)],
  games: [game("Trucks", 92), game("Racer", 40)],
  free: { "C:\\": 66, "D:\\": 446 },
});
const changes = compare(before, now);
assert.deepEqual(short(changes.grew), [["Racer", 40], ["Trucks", 12], ["Downloads", 7], ["setup.exe", 3]]);
assert.deepEqual(changes.grew.map((c) => c.isNew), [true, false, false, true]);
assert.deepEqual(changes.grew[2].inside, ["film.mkv"]);
assert.deepEqual(short(changes.shrank), [["Windows.old", -18], ["Chess", -2]]);
assert.deepEqual(changes.drives.map((d) => [d.path, d.by / GB]), [["C:\\", 6], ["D:\\", -54]]);
step("names what grew, what's new, what inside it, and what got smaller");

// 48 GB less is free. The names add up to 42.2, so 5.8 GB went somewhere else.
assert.equal(Math.round((changes.unnamed / GB) * 10), 58);
assert.equal(compare(now, now).unnamed + compare(now, now).grew.length + compare(now, now).shrank.length, 0);
step("says how much it can't name, and nothing when nothing changed");

const none = check(0, {});
const crossed = compare(none, check(DAY, { findings: [finding("unknown", "D:\\stuff", 5.1)], free: { "C:\\": 99.8 } }));
assert.deepEqual(crossed.grew, [], "it may have been 4.9 GB before, unseen");
const fresh = compare(none, check(DAY, { findings: [finding("unknown", "D:\\stuff", 20)] })).grew;
assert.deepEqual([short(fresh), fresh[0].isAtLeast], [[["stuff", 15]], true]);
assert.deepEqual(short(compare(check(0, { findings: [finding("unknown", "D:\\stuff", 5.1)] }), check(DAY, {})).shrank), []);
step("never claims more than it knows about things that weren't listed before");

const deeper = compare(check(0, { findings: [finding("unknown", "D:\\stuff", 10)] }), check(DAY, { findings: [finding("unknown", "D:\\stuff\\data", 12), finding("unknown", "D:\\stuff2", 6)] }));
assert.deepEqual(short(deeper.grew), [["data", 2], ["stuff2", 1]]);
assert.deepEqual(deeper.shrank, []);
step("recognises things that are listed one folder deeper than last time");

// Things that only start to be listed once they're old haven't grown.
const downloads = (gb) => finding("personal", "C:\\Downloads", gb);
const then = (days, f) => ({ ...f, touched: days * DAY });
const aged = compare(check(40 * DAY, { findings: [downloads(20)] }), check(50 * DAY, { findings: [downloads(18), then(20, finding("installer", "C:\\Downloads\\setup.exe", 2))] }));
assert.deepEqual([aged.grew, aged.shrank, aged.unnamed], [[], [], 0]);
assert.deepEqual(short(compare(check(40 * DAY, {}), check(50 * DAY, { findings: [then(45, finding("archive", "C:\\a.zip", 2)), then(20, finding("oldWindows", "C:\\Windows.old", 18))] })).grew), [["Windows.old", 18], ["a.zip", 2]]);
step("doesn't call something new that was there before and is only listed since");

const moved = compare(check(0, { findings: [finding("unknown", "D:\\a\\films", 20)] }), check(DAY, { findings: [finding("unknown", "D:\\b\\films", 20)] }));
assert.deepEqual([moved.grew, moved.shrank], [[], []]);
const temp = (old, fresh) => ({ ...finding("tempFiles", "C:\\Temp", old), stays: fresh * GB });
const setting = compare(check(0, { findings: [temp(1, 5)] }), check(DAY, { findings: [temp(6, 0)] }));
assert.deepEqual([setting.grew, setting.shrank], [[], []]);
const outside = { findings: [finding("unknown", "E:\\films", 30)], games: [{ ...game("Castle", 60), path: "E:\\Games\\Castle" }], apps: [app("Painter", 2, "E:\\Painter")] };
const plugged = (at, yes) => check(at, yes ? { ...outside, free: { "C:\\": 100, "E:\\": 10 } } : {});
for (const [one, two] of [[true, false], [false, true]]) {
  const { grew, shrank, drives, unnamed } = compare(plugged(0, one), plugged(DAY, two));
  assert.deepEqual([grew, shrank, drives, unnamed], [[], [], [], 0]);
}
step("says nothing about a drive that wasn't there both times");

step("isn't fooled by a moved folder or by another choice of days for temporary files");

const programs = (gb, inside) => finding("programs", "C:\\Program Files", gb, inside);
const old = check(0, { findings: [programs(30, { Editor: 5, Odds: 2 })], apps: [app("Editor", 5), app("Gone", 3)], free: { "C:\\": 50, "D:\\": 6.9 } });
const newer = check(DAY, { findings: [programs(38, { Editor: 9, Odds: 5 })], apps: [app("Editor", 9), app("Fresh", 4), app("Far", 2, "D:\\Apps\\Far")], free: { "C:\\": 42, "D:\\": 5 } });
const byApp = compare(old, newer);
assert.deepEqual(short(byApp.grew), [["Editor", 4], ["Fresh", 3.9], ["Program Files", 3], ["Far", 1.9]]);
assert.deepEqual(byApp.grew.find((c) => c.name === "Program Files").inside, ["Odds"], "without what's named already");
assert.deepEqual(byApp.grew.filter((c) => c.isAtLeast).map((c) => c.name), ["Fresh", "Far"], "it may have been there, but too small to list");
assert.deepEqual(short(byApp.shrank), [["Gone", -2.9]]);
assert.equal(byApp.unnamed, 0);
const { apps: _, ...older } = old;
assert.deepEqual(short(compare(older, newer).grew), [["Program Files", 8]], "a check by an older version");
step("names the app that grew instead of the folder all of them are in");

const how = { day: DAY, most: 4 };
const at = (day, skipped = "") => ({ at: day * DAY, skipped });
const days = (list) => list.map((s) => s.at / DAY);
assert.deepEqual(days(add([at(1), at(5)], at(5.5), how)), [1, 5], "the earlier one from today stays");
assert.deepEqual(days(add([at(1), at(5)], at(5.5), { ...how, replace: true })), [1, 5.5], "unless something was cleared");
assert.deepEqual(days(add([at(1), at(5)], at(5.5, "D:\\"), how)), [1, 5.5], "or other drives were checked");
let all = [];
for (let day = 0; day <= 60; day++) all = add(all, at(day), how);
assert.equal(all.length, 4);
assert.equal(all[0].at, 0, "the oldest stays");
assert.equal(all.at(-1).at, 60 * DAY);
assert(all[1].at < 50 * DAY, `spread out, not only the last days: ${days(all)}`);
step("keeps a few checks from all along, one for each day");
