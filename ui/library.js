// "All your games smaller at once": a street of white houses, one for each game, that get lower while it works.
// It goes on while somebody looks around elsewhere, and nothing else can run until it's done.

import * as api from "./api.js";
import { fullCheck } from "./checking.js";
import { button, h, s } from "./dom.js";
import { driveName } from "./drives.js";
import { findOut, gives, isGrown, isMissing, isUnplayed, noteResized, takes, whyNot } from "./estimates.js";
import { add } from "./freed.js";
import * as history from "./history.js";
import { duration, size, t } from "./i18n.js";
import { picture } from "./icons.js";
import { row } from "./lists.js";
import { isOn } from "./plan.js";
import { problemLine } from "./problems.js";
import { app, say, setReport, state } from "./store.js";

/** More houses than this get too narrow to read. */
const MOST_HOUSES = 7;
const WAYS_TO_SKIP = ["inUse", "denied", "noRoom", "failed"];
const REPORT_FROM = 2 ** 20;

const sum = (games, of) => games.reduce((n, g) => n + of(g), 0);

/** The games that would give something, the ones an update made bigger again apart from the rest. */
function chances() {
  const { report } = state;
  const all = report.games.filter((g) => gives(g, report)).map((g) => ({ ...g, gives: gives(g, report), isGrown: isGrown(g, report), seconds: takes(g, report) })).sort((a, b) => b.gives - a.gives);
  const grown = all.filter((g) => g.isGrown);
  return { games: grown.length ? grown : all, isAgain: grown.length > 0 };
}

/** What somebody unticked, by the numbers in this report. */
let left = { finishedAt: 0, games: new Set() };
const leftOut = () => {
  const { finishedAt } = state.report;
  if (left.finishedAt !== finishedAt) left = { finishedAt, games: new Set() };
  return left.games;
};

/** What's going on, or null. `part` is how much of `now` is done, and `show` brings what's on screen up to date. */
let run = null;
const isBusy = () => run !== null && !run.isDone;
const gaveOf = (g) => run.results.find((r) => r.id === g.id)?.gave ?? (run.now === g ? g.gives * run.part : 0);
const soFar = () => sum(run.games, gaveOf);

// ---- The first page and the page with the games

/** Says what games could give, once that's known. It keeps itself up to date, so the rest of the page stays as it is. */
export function libraryCard(where) {
  if (!state.full) return null;
  const spot = h("div", { className: "library-spot" });
  spot.refresh = () => spot.replaceChildren(...[card(where)].filter(Boolean));
  spot.refresh();
  if (!isBusy() && isMissing(state.report)) findOut(state.report).then((isDone) => isDone && refreshCards());
  return spot;
}

const refreshCards = () => document.querySelectorAll(".library-spot").forEach((spot) => spot.refresh());

function card(where) {
  const id = `library-${where}`;
  const make = (title, text, go, isMain = false) => h("section", { className: "news library", "aria-labelledby": `${id}-name` }, houses(),
    h("div", {}, h("h2", { id: `${id}-name` }, title), text),
    h("div", { className: "buttons" }, button(go, () => { if (!isBusy()) run = null; app.go("smaller"); }, { id, className: isMain ? "primary" : "" })));
  if (isBusy()) return make(t("library.busy"), h("p", { className: "library-now" }, busyText()), t("library.show"));
  const { games, isAgain } = chances();
  if (!games.length) return null;
  const all = { size: size(sum(games, (g) => g.gives)) };
  return isAgain
    ? make(t("library.grown", all), h("p", {}, games.slice(0, 3).map((g) => t("library.grownBy", { name: g.name, size: size(g.gives) })).join(", "), ". ", t("library.grownText")), t("library.grownGo"), where === "games")
    : make(t("library.could", all), h("p", {}, t("library.couldText")), t("library.go"), where === "games");
}

const busyText = () => t("library.busyText", { size: size(soFar()) });

const houses = () => s("svg", { viewBox: "0 0 92 56", class: "tiny", "aria-hidden": "true" },
  ...[[4, 8, 26, 26], [34, 20, 24, 20], [62, 14, 26, 24]].flatMap(([x, y, w, lower]) => [
    s("rect", { class: "tiny-ghost", x: x + 1, y, width: w - 2, height: 54 - y }),
    s("rect", { class: "tiny-wall", x, y: 54 - lower, width: w, height: lower }),
    s("rect", { class: "tiny-roof", x: x - 1, y: 52 - lower, width: w + 2, height: 4 })]));

// ---- The street

const door = () => s("svg", { viewBox: "0 0 20 26", class: "lot-door", "aria-hidden": "true" }, s("path", { d: "M2 26V10a8 8 0 0 1 16 0v16z" }));

/** One house for each game. A dashed line shows how high it was. `set` changes how much of one is gone and how it looks. */
function street(all, gone, middle = 0) {
  const from = Math.max(0, Math.min(middle - Math.floor(MOST_HOUSES / 2), all.length - MOST_HOUSES));
  const games = all.slice(from, from + MOST_HOUSES);
  const most = Math.max(...games.map((g) => g.size));
  const percent = (bytes) => `${(bytes / most) * 100}%`;
  const lots = new Map(games.map((g) => {
    const ghost = h("span", { className: "ghost" }, h("b", {}, `−${size(g.gave ?? g.gives)}`));
    const low = h("span", { className: "low" }, h("i", {}), door());
    ghost.style.height = percent(g.size);
    low.style.height = percent(g.size - gone(g));
    return [g.id, { low, g, el: h("div", { className: "lot" }, h("div", { className: "lot-room" }, ghost, low), h("span", { className: "lot-name" }, g.name)) }];
  }));
  return {
    el: h("div", { className: "street", "aria-hidden": "true" }, [...lots.values()].map((l) => l.el)),
    set(id, bytes, looks) {
      const lot = lots.get(id);
      if (!lot) return;
      lot.low.style.height = percent(lot.g.size - bytes);
      lot.el.className = `lot ${looks}`;
    },
  };
}

// ---- The page itself

const page = (title, lead, ...rest) => h("div", { className: "sheet library-page" },
  h("header", { className: "page-head" }, h("div", {}, h("h1", { tabIndex: -1 }, title), lead && h("p", { className: "lead" }, lead))), ...rest);

/** A title around a number that changes. */
function titleAround(key) {
  const [before, after] = t(key, { size: "\n" }).split("\n");
  const amount = h("span", { className: "count" });
  return [h("span", {}, before, amount, after), amount];
}

const gameRow = (g, note, end, box = null) => h("li", { className: box ? "with-box" : "" }, box,
  h("div", { className: "row-main pictured" }, picture({ game: g }),
    h("strong", { className: "row-name" }, box ? h("label", { htmlFor: box.id }, g.name) : g.name),
    [note].flat().filter(Boolean).map((text) => h("span", { className: "muted" }, text))),
  h("strong", { className: "row-size" }, end));

export function smaller() {
  if (!state.full) return page(t("library.title"), t("library.before"), problemLine(state.problem), button(t("app.full"), fullCheck, { className: "primary", id: "full" }));
  if (run) return run.isDone ? done() : working();
  return choose();
}

function choose() {
  const { report } = state;
  const { games, isAgain } = chances();
  const trying = tryTheRest();
  const back = button(t("library.back"), () => app.go("games"), { id: "back" });
  if (!games.length) return page(t(trying ? "library.title" : "library.smallest"), !trying && t("library.smallestText"), trying, stays(), back);

  const out = leftOut();
  const [title, amount] = titleAround(isAgain ? "library.again" : "library.choose");
  const note = h("p", { className: "chosen", role: "status" });
  const chosen = () => games.filter((g) => !out.has(g.id));
  const start = button(t("library.start"), () => begin(chosen(), isAgain), { className: "primary", id: "start" });
  const goneOf = (g) => (out.has(g.id) ? 0 : g.gives);
  const picture_ = street(games, goneOf);
  const rows = games.map((g) => {
    const box = h("input", { type: "checkbox", id: `game-${g.id}`, checked: !out.has(g.id), onchange: () => {
      out[box.checked ? "delete" : "add"](g.id);
      update();
    } });
    return gameRow(g, [t(isAgain ? "library.grew" : "library.nowAfter", { size: size(g.gives), now: size(g.size), after: size(g.size - g.gives) }), isUnplayed(g, report) && t("library.old")], `−${size(g.gives)}`, box);
  });
  function update() {
    const some = chosen();
    const gain = size(sum(some, (g) => g.gives));
    amount.textContent = gain;
    note.textContent = some.length ? `${t("library.chosen", { n: some.length, size: gain })} ${t("library.takes", { time: duration(sum(some, (g) => g.seconds)) })}` : t("library.none");
    start.disabled = !some.length;
    for (const g of games) picture_.set(g.id, goneOf(g), out.has(g.id) ? "leave" : "");
  }
  update();
  return page(title, t(isAgain ? "library.againText" : "library.chooseText"),
    problemLine(state.problem),
    picture_.el,
    trying,
    h("article", { className: "group" }, h("ul", { className: "rows" }, rows)),
    !isAgain && h("p", { className: "muted" }, t("library.careful")),
    stays(),
    h("div", { className: "clear-bar" }, note, start));
}

/** Tries the games nobody has tried yet, and says how far that is. The page then shows them too. */
function tryTheRest() {
  const { report } = state;
  if (!isMissing(report, true)) return null;
  const line = h("p", { className: "muted", role: "status" }, t("library.trying"));
  const count = h("p", { className: "muted counter" }, "\u00a0");
  findOut(report, true, (n) => (count.textContent = t("library.tryingLeft", { n }))).then((isDone) => {
    if (line.isConnected) isDone ? app.redraw() : spot.remove();
  });
  const spot = h("div", {}, line, count);
  return spot;
}

function stays() {
  const { report } = state;
  const games = report.games.map((g) => ({ ...g, why: whyNot(g, report) })).filter((g) => g.why).sort((a, b) => b.size - a.size);
  return games.length > 0 && h("details", { className: "group kept" },
    h("summary", { id: "stays" }, t("library.stay", { n: games.length })),
    h("ul", { className: "rows" }, games.map((g) => row({ picture: picture({ game: g }), name: g.name, amount: g.size, notes: [g.why === "tight" ? t("smaller.tightText") : t(`smaller.why.${g.why}`)] }))));
}

// ---- Working

async function begin(games, isAgain) {
  if (run) return;
  const mine = (run = { games, isAgain, now: null, part: 0, isPaused: false, isWaiting: false, isStopped: false, isDone: false, problem: null, results: [], show: () => {} });
  state.problem = null;
  app.go("smaller");
  const ids = games.map((g) => g.id);
  const ask = async () => {
    // It may have been pressed between two games, when there was nothing to pause or stop yet.
    if (mine.isStopped) api.cancel();
    else if (mine.isPaused) api.pause(true);
    const now = await api.progress().catch(() => null);
    if (!now || mine.isDone) return;
    mine.isWaiting = now.waiting;
    if (now.total) mine.part = Math.min(1, now.bytes / now.total);
    mine.show();
    document.querySelectorAll(".library-now").forEach((p) => (p.textContent = busyText()));
  };
  const timer = setInterval(ask, 200);
  try {
    await api.inARow(async (resize) => {
      for (const game of games) {
        while (mine.isPaused && !mine.isStopped) await new Promise((r) => setTimeout(r, 100));
        if (mine.isStopped) break;
        Object.assign(mine, { now: game, part: 0 });
        mine.show();
        const { result, report } = await resize(game.id, true, state.report, ids);
        const gave = Math.max(0, result.saved - result.before);
        mine.results.push({ ...game, gave, result });
        mine.now = null;
        setReport(report);
        history.remember(report, { cleared: true });
        add("smaller", gave);
        noteResized(game, result, report, { smaller: true, isStopped: mine.isStopped });
      }
    });
  } catch (problem) {
    mine.problem = problem;
  }
  clearInterval(timer);
  Object.assign(mine, { now: null, isDone: true });
  say(t("library.done", { size: size(soFar()) }));
  if (state.page === "smaller") app.go("smaller");
  // Nobody should lose what they're typing.
  else if (["overview", "games"].includes(state.page) && !document.querySelector("dialog[open]") && document.activeElement?.tagName !== "INPUT") app.redraw();
  else refreshCards();
}

function working() {
  const { games } = run;
  const [title, amount] = titleAround("library.working");
  const fill = h("span", { className: "fill" });
  const bar = h("div", { className: "progress", role: "progressbar", "aria-label": t("library.busy"), "aria-valuemin": "0", "aria-valuemax": "100" }, fill);
  const status = h("p", { className: "now", role: "status" });
  const spot = h("div", {});
  const ends = new Map(games.map((g) => [g.id, h("span", {})]));
  const pause = button("", () => {
    run.isPaused = !run.isPaused;
    api.pause(run.isPaused);
    run.show();
  }, { id: "pause" });
  const stop = button("", () => {
    run.isStopped = true;
    api.cancel();
    run.show();
  }, { id: "stop-all" });
  let at = null;
  let picture_;
  run.show = () => {
    const now = run.now ?? games[run.results.length];
    if (!now) return;
    const n = games.indexOf(now);
    if (at !== n) {
      at = n;
      picture_ = street(games, gaveOf, n);
      spot.replaceChildren(picture_.el);
    }
    const part = Math.min(99, ((sum(run.results, (g) => g.size) + now.size * run.part) / sum(games, (g) => g.size)) * 100);
    amount.textContent = size(soFar());
    fill.style.width = `${part}%`;
    bar.setAttribute("aria-valuenow", String(Math.round(part)));
    pause.textContent = t(run.isPaused ? "library.goOn" : "library.pause");
    stop.textContent = t(run.isStopped ? "app.stopping" : "app.stop");
    pause.disabled = stop.disabled = run.isStopped;
    const words = run.isStopped ? t("smaller.stopping") : run.isPaused ? t("library.paused", { name: now.name })
      : run.isWaiting ? t("library.waiting") : t("library.now", { name: now.name, n: n + 1, all: games.length });
    // A screen reader says it again every time it's set.
    if (status.textContent !== words) status.textContent = words;
    for (const g of games) {
      const isReady = run.results.some((r) => r.id === g.id);
      picture_.set(g.id, gaveOf(g), g === now ? "busy" : isReady ? "ready" : "waits");
      ends.get(g.id).textContent = isReady ? `−${size(gaveOf(g))}` : g === now ? `${Math.round(run.part * 100)}%` : t("library.waits");
    }
  };
  run.show();
  return page(title, t("library.workingText"), spot,
    h("div", {}, bar, h("div", { className: "under-bar" }, status, h("div", { className: "buttons" }, pause, stop))),
    h("article", { className: "group" }, h("ul", { className: "rows" }, games.map((g) => gameRow(g, t("library.was", { size: size(g.size) }), ends.get(g.id))))));
}

/** Why a game didn't get smaller, or not all of it. */
function troubles({ result }) {
  if (result.refused) return [t(`smaller.why.${result.refused}`)];
  return WAYS_TO_SKIP.filter((why) => result[why] >= REPORT_FROM).map((why) => t(`smaller.${why}`, { size: size(result[why]) }));
}

function done() {
  const { results, isStopped, problem } = run;
  const all = soFar();
  const finish = (to) => {
    run = null;
    app.go(to);
  };
  const drives = state.report.drives.filter((d) => results.some((g) => isOn(d, g.path)));
  const smallerOnes = results.filter((g) => g.gave > 0);
  return page(t(all ? "library.done" : "library.nothing", { size: size(all) }), t(isStopped ? "library.stopped" : all ? "library.doneText" : "library.nothingText"),
    problemLine(problem),
    smallerOnes.length > 0 && street(smallerOnes, (g) => g.gave).el,
    results.length > 0 && h("article", { className: "group" }, h("ul", { className: "rows" }, results.map((g) =>
      gameRow(g, [t("library.beforeNow", { before: size(g.size), now: size(g.size - g.gave) }), ...troubles(g)], `−${size(g.gave)}`)))),
    all > 0 && h("p", { className: "muted" }, t("library.trouble")),
    h("div", { className: "clear-bar" }, h("p", { className: "chosen" }, drives.map((d) => t("library.free", { drive: driveName(d), free: size(d.free) })).join(" ")),
      h("div", { className: "buttons" }, button(t("library.toGames"), () => finish("games"), { id: "to-games" }), button(t("library.finish"), () => finish("overview"), { className: "primary", id: "done" }))));
}
