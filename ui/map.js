// "Space map": everything on a drive as blocks, true to size, to look into. The list below it says the same in words.

import * as api from "./api.js";
import { fullCheck } from "./checking.js";
import { nameOf } from "./clearing.js";
import { act } from "./details.js";
import { button, h } from "./dom.js";
import { driveName } from "./drives.js";
import { actionFor, names } from "./grew.js";
import { count, size, t } from "./i18n.js";
import { firstFew, row } from "./lists.js";
import { tiles } from "./plan.js";
import { problemLine } from "./problems.js";
import * as settings from "./settings.js";
import { savedNote } from "./shrinking.js";
import { app, drivesToShow, state } from "./store.js";

/** Where we are: the steps from the drive to this folder, their names, and what's here. It belongs to one report. */
let here = { report: null, steps: [], trail: [], place: null };

const drivesWithSteps = () => drivesToShow().map((drive) => ({ drive, step: state.report.drives.indexOf(drive) }));

/** Fetches a place first and shows it then, so nothing flickers. */
async function goTo(steps, trail) {
  const { report } = state;
  const wanted = (here = { ...here, wanted: steps }).wanted;
  let place = null;
  try {
    place = await api.lookInside(steps, report);
    state.problem = null;
  } catch (problem) {
    state.problem = problem;
  }
  // Somebody went elsewhere in the meantime.
  if (here.wanted !== wanted || state.report !== report) return;
  here = { ...here, report, steps, trail, place: place ?? here.place, wanted: null };
  if (state.page === "map") app.go("map");
}

/** Stays in a folder when only a part of the report changed, such as a game that got smaller. If the folder
 *  isn't there any more, `leave` goes somewhere else. */
async function stay(leave) {
  const { report } = state;
  const { steps, place: old } = here;
  const place = await api.lookInside(steps, report).catch(() => null);
  if (state.report !== report || here.steps !== steps || here.wanted) return;
  if (place?.name !== old.name) return leave();
  here = { ...here, place };
  if (state.page === "map") app.redraw();
}

/** What the report says about a block. */
function known({ finding, game, isAll }) {
  const g = game === null ? undefined : state.report.games.find((x) => x.id === game);
  const f = finding === null ? undefined : state.report.findings.find((x) => x.id === finding);
  return { game: g, finding: f, isAll: isAll && Boolean(g ?? f) };
}

const COLORS = { safe: "safe", check: "check", keep: "programs" };
const colorOf = (item) => {
  const { game, finding } = known(item);
  return game ? "games" : (COLORS[finding?.verdict] ?? "other");
};

/** A block goes by the name people know it by, not always the one of its folder. */
function nameOfBlock(item) {
  if (item.what === "rest" || item.what === "unseen") return t(`map.${item.what}.name`);
  const { game, finding, isAll } = known(item);
  // "iPhone / iPad" says more than "MobileSync".
  return isAll ? (game?.name ?? names(finding).name) : item.name;
}

/** Goes into a block, and on through folders that only hold one other folder. */
async function lookInto(item) {
  await goTo([...here.steps, item.step], [...here.trail, nameOfBlock(item)]);
  const [only, ...others] = here.place?.items ?? [];
  if (state.page === "map" && here.steps.at(-1) === item.step && only?.opens && !known(only).isAll && others.reduce((n, i) => n + i.size, 0) < only.size / 50) await lookInto(only);
}

// ---- Finding things by name

/** What's being looked for. It stays while other pages are open. */
let query = "";
let wantsToType = false;
/** One letter finds everything. */
const LEAST_LETTERS = 2;

const bare = (name) => name.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();

/** What goes by a name on the screens that its folder doesn't have. */
function named(words) {
  const wanted = bare(words).split(/\s+/);
  const fits = (...all) => wanted.every((w) => bare(all.join(" ")).includes(w));
  const { findings, games } = state.report;
  return [findings.filter((f) => fits(names(f).name, names(f).kind)).map((f) => f.id), games.filter((g) => fits(g.name)).map((g) => g.id)];
}

/** The box to type in, then `around`, or what was found while there's something in the box. */
function finder(around) {
  const heading = h("h1", { tabIndex: -1 });
  const status = h("p", { className: "lead", role: "status" });
  const found = h("div", {});
  const results = h("div", { className: "found" }, h("header", { className: "page-head" }, h("div", {}, heading, status)), found);
  const box = h("input", { type: "search", id: "find", value: query, placeholder: `${t("map.find")} (Ctrl+F)`, "aria-label": t("map.find"), autocomplete: "off", spellcheck: false, oninput: look });

  async function look() {
    query = box.value;
    const words = query.trim();
    const isOn = words.length >= LEAST_LETTERS;
    around.hidden = isOn;
    results.hidden = !isOn;
    if (!isOn) return;
    heading.textContent = t("map.results", { name: words });
    let answer;
    try {
      answer = await api.findOnMap(words, ...named(words), state.report);
    } catch (problem) {
      answer = { problem };
    }
    // Somebody typed on in the meantime.
    if (box.value.trim() !== words) return;
    if (answer.problem) {
      status.textContent = "";
      return found.replaceChildren(problemLine(answer.problem));
    }
    const shown = answer.found.filter(({ steps }) => drivesToShow().includes(state.report.drives[steps[0]]));
    status.textContent = shown.length === 0 ? t("map.none")
      : answer.all > answer.found.length ? t("map.foundMost", { n: count(shown.length), all: count(answer.all) }) : t("map.found", { n: shown.length });
    found.replaceChildren(...(shown.length ? [h("article", { className: "group" }, firstFew(`find-${words}`, shown.map(foundRow), 10))] : []));
  }

  if (wantsToType) {
    wantsToType = false;
    // The page puts the focus on its heading first.
    requestAnimationFrame(() => box.select());
  }
  look();
  return [box, around, results];
}

/** Something on the map, seen from elsewhere: with where it is, and a way there. */
export function foundRow({ steps, trail, item }) {
  const above = [driveName(state.report.drives[steps[0]]), ...trail];
  return blockRow(item, steps, [above.join(" › ")], async () => {
    query = "";
    await goTo(steps, [...above, nameOfBlock(item)]);
    if (state.page !== "map") app.go("map");
  });
}

window.addEventListener("keydown", (event) => {
  // By its place on the keyboard, so it works with Greek letters too.
  if (!event.ctrlKey || event.altKey || event.shiftKey || event.code !== "KeyF") return;
  event.preventDefault();
  if (state.job || document.querySelector("dialog[open]")) return;
  wantsToType = state.full;
  app.go("map");
});

// ---- The page

export function map() {
  const head = (title, ...rest) => h("header", { className: "page-head" }, h("div", {}, h("h1", { tabIndex: -1 }, title), ...rest));
  if (!state.full) {
    return h("div", { className: "sheet" }, head(t("map.name"), h("p", { className: "lead" }, t("map.before"))), problemLine(state.problem),
      button(t("app.full"), fullCheck, { className: "primary", id: "full" }));
  }
  const drives = drivesWithSteps();
  if (here.report !== state.report) {
    // The drive with Windows is the one that fills up.
    const { drive, step } = drives.find(({ drive: d }) => d.hasWindows) ?? drives[0];
    const start = () => goTo([step], [driveName(drive)]);
    if (here.place && here.report.finishedAt === state.report.finishedAt) {
      here = { ...here, report: state.report, wanted: null };
      stay(start);
    } else {
      here = { report: state.report, steps: [], trail: [], place: null };
      start();
    }
  }
  const { steps, trail, place } = here;
  if (!place) return h("div", { className: "sheet" }, head(t("map.name")), problemLine(state.problem));

  const path = h("nav", { className: "trail", "aria-label": t("map.trail") }, h("ol", {}, trail.map((name, n) =>
    h("li", {}, n < trail.length - 1 ? button(name, () => goTo(steps.slice(0, n + 1), trail.slice(0, n + 1))) : h("span", { "aria-current": "location" }, name)))));
  const legend = h("ul", { className: "legend" }, ["programs", "games", "check", "safe", "other"].map((part) =>
    h("li", {}, h("span", { className: `key ${part}` }), t(`drives.parts.${part}`))));

  const around = h("div", { className: "around" },
    head(steps.length > 1 ? trail.at(-1) : t("map.title", { drive: trail[0] }),
      h("p", { className: "page-size" }, size(place.size)),
      h("p", { className: "lead" }, t("map.lead"))),
    drives.length > 1 && h("fieldset", { className: "segments" }, h("legend", {}, t("drives.drive")), drives.map(({ drive, step }) =>
      h("label", {}, h("input", { type: "radio", name: "map-drive", id: `map-${driveName(drive)}`, checked: steps[0] === step, onchange: async () => {
        await goTo([step], [driveName(drive)]);
        document.getElementById(`map-${driveName(drive)}`)?.focus();
      } }), h("span", {}, driveName(drive))))),
    problemLine(state.problem),
    steps.length > 1 && path,
    picture(place.items),
    legend,
    h("article", { className: "group" }, firstFew(`map-${steps.join("-")}`, place.items.map((item) => blockRow(item)), 10)));
  return h("div", { className: "sheet" }, finder(around));
}

// ---- The list

/** `where` is said first. `lookIn` opens it. */
function blockRow(item, steps = [...here.steps, item.step], where = [], lookIn = () => lookInto(item)) {
  const name = nameOfBlock(item);
  const { game, finding, isAll } = known(item);
  const kind = game ? t("tabs.games.name") : finding && t(`kinds.${finding.kind}.name`);
  const notes = item.what === "rest" || item.what === "unseen" ? [t(`map.${item.what}.why`)]
    : [kind && (isAll ? kind !== name && kind : t("map.partOf", { name: game?.name ?? kind })), item.what === "folder" && t("map.files", { n: item.files }), isAll && game && savedNote(game)];
  const show = () => act(t("list.showInFolder"), () => api.showOnMap(steps, state.report), t("list.showNamed", { name }));
  return row({
    name: [h("span", { className: `key ${colorOf(item)}` }), " ", name],
    amount: item.size,
    notes: [...where, ...notes.filter(Boolean)],
    action: item.step === null ? null : [
      item.opens && button(t("map.open"), lookIn, { "aria-label": `${t("map.open")}: ${name}` }),
      (isAll && actionFor({ game, finding }, name)) || show(),
    ].filter(Boolean),
  });
}

// ---- The picture. It's for the eye and the mouse, the list has the same for everyone else.

/** Measured in the size of its own text: what a block's name needs, and the space around what's inside. */
const HEAD = 3;
const GAP = 0.3;

const put = (el, x, y, width, height) => Object.assign(el.style, { left: `${x}px`, top: `${y}px`, width: `${width}px`, height: `${height}px` });

/** What the picture showed last: a report, the steps to a place, and where each block was, by its step. */
let last = { report: null, steps: [], blocks: new Map() };

const startsWith = (steps, others) => others.length < steps.length && others.every((step, n) => step === steps[n]);

/** Going into a block makes it grow until it fills the picture, and going back shrinks it to its place again. */
function zoom(el, now, width, height) {
  const isIn = startsWith(now.steps, last.steps);
  const isOut = startsWith(last.steps, now.steps);
  const block = now.report === last.report && settings.mayMove()
    && (isIn ? last.blocks.get(now.steps[last.steps.length]) : isOut && now.blocks.get(last.steps[now.steps.length]));
  last = now;
  if (!block) return;
  const [x, y, w, tall] = block;
  const from = isIn ? `translate(${x}px, ${y}px) scale(${w / width}, ${tall / height})` : `scale(${width / w}, ${height / tall}) translate(${-x}px, ${-y}px)`;
  el.animate([{ transform: from, opacity: 0.3 }, { transform: "none", opacity: 1 }], { duration: 240, easing: "ease-out" });
}

function picture(items) {
  const all = h("div", {});
  const el = h("div", { className: "blocks", "aria-hidden": "true" }, all);
  const { report, steps } = here;
  let isNew = true;
  const label = (item) => `${nameOfBlock(item)}, ${size(item.size)}`;

  function block([item, x, y, width, height], em) {
    const inside = item.inside.length ? item.inside : [item];
    const isNamed = width > 5 * em && height > (HEAD + 1) * em;
    const top = isNamed ? HEAD * em : GAP * em;
    const plots = tiles(inside, GAP * em, top, width - 2 * GAP * em, height - top - GAP * em).map(([part, px, py, w, tall]) => {
      const isWide = part !== item && w > 6 * em && tall > 2.2 * em;
      const plot = h("div", { className: `plot ${colorOf(part)}`, title: label(part) }, isWide && h("span", {}, nameOfBlock(part)));
      put(plot, px, py, w, tall);
      return plot;
    });
    const made = h("div", { className: `block ${item.opens ? "opens" : ""}`, title: label(item), onclick: () => item.opens && lookInto(item) },
      isNamed && h("div", { className: "block-name" }, h("strong", {}, nameOfBlock(item)), h("span", {}, size(item.size))), plots);
    put(made, x, y, width, height);
    return made;
  }

  const watch = new ResizeObserver(() => {
    if (!el.isConnected) return watch.disconnect();
    const em = parseFloat(getComputedStyle(el).fontSize);
    const { clientWidth: width, clientHeight: height } = el;
    const placed = tiles(items, 0, 0, width, height);
    all.replaceChildren(...placed.map((tile) => block(tile, em)));
    const now = { report, steps, blocks: new Map(placed.map(([item, ...where]) => [item.step, where])) };
    if (isNew) zoom(all, now, width, height);
    isNew = false;
    last = now;
  });
  // It can only be measured once it's on the page.
  requestAnimationFrame(() => el.isConnected && watch.observe(el));
  return el;
}
