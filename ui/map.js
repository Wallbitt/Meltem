// "Space map": everything on a drive as blocks, true to size, to look into. The list below it says the same in words.

import * as api from "./api.js";
import { fullCheck } from "./checking.js";
import { nameOf } from "./clearing.js";
import { act } from "./details.js";
import { button, h } from "./dom.js";
import { driveName } from "./drives.js";
import { actionFor, names } from "./grew.js";
import { size, t } from "./i18n.js";
import { firstFew, row } from "./lists.js";
import { tiles } from "./plan.js";
import { problemLine } from "./problems.js";
import * as settings from "./settings.js";
import { savedNote } from "./shrinking.js";
import { app, state } from "./store.js";

/** Where we are: the steps from the drive to this folder, their names, and what's here. It belongs to one report. */
let here = { report: null, steps: [], trail: [], place: null };

const drivesToShow = () => state.report.drives.map((drive, step) => ({ drive, step })).filter(({ drive }) => !settings.isSkipped(drive));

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
  const [only, ...others] = here.place.items;
  if (state.page === "map" && here.steps.at(-1) === item.step && only?.opens && !known(only).isAll && others.reduce((n, i) => n + i.size, 0) < only.size / 50) await lookInto(only);
}

export function map() {
  const head = (title, ...rest) => h("header", { className: "page-head" }, h("div", {}, h("h1", { tabIndex: -1 }, title), ...rest));
  if (!state.full) {
    return h("div", { className: "sheet" }, head(t("map.name"), h("p", { className: "lead" }, t("map.before"))), problemLine(state.problem),
      button(t("app.full"), fullCheck, { className: "primary", id: "full" }));
  }
  const drives = drivesToShow();
  if (here.report !== state.report) {
    here = { report: state.report, steps: [], trail: [], place: null };
    // The drive with Windows is the one that fills up.
    const { drive, step } = drives.find(({ drive: d }) => d.hasWindows) ?? drives[0];
    goTo([step], [driveName(drive)]);
  }
  const { steps, trail, place } = here;
  if (!place) return h("div", { className: "sheet" }, head(t("map.name")), problemLine(state.problem));

  const path = h("nav", { className: "trail", "aria-label": t("map.trail") }, h("ol", {}, trail.map((name, n) =>
    h("li", {}, n < trail.length - 1 ? button(name, () => goTo(steps.slice(0, n + 1), trail.slice(0, n + 1))) : h("span", { "aria-current": "location" }, name)))));
  const legend = h("ul", { className: "legend" }, ["programs", "games", "check", "safe", "other"].map((part) =>
    h("li", {}, h("span", { className: `key ${part}` }), t(`drives.parts.${part}`))));

  return h("div", { className: "sheet" },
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
    h("article", { className: "group" }, firstFew(`map-${steps.join("-")}`, place.items.map(blockRow), 10)));
}

// ---- The list

function blockRow(item) {
  const name = nameOfBlock(item);
  const { game, finding, isAll } = known(item);
  const kind = game ? t("tabs.games.name") : finding && t(`kinds.${finding.kind}.name`);
  const notes = item.what === "rest" || item.what === "unseen" ? [t(`map.${item.what}.why`)]
    : [kind && (isAll ? kind !== name && kind : t("map.partOf", { name: game?.name ?? kind })), item.what === "folder" && t("map.files", { n: item.files }), isAll && game && savedNote(game)];
  const show = () => act(t("list.showInFolder"), () => api.showOnMap([...here.steps, item.step], state.report), t("list.showNamed", { name }));
  return row({
    name: [h("span", { className: `key ${colorOf(item)}` }), " ", name],
    amount: item.size,
    notes: notes.filter(Boolean),
    action: item.step === null ? null : [
      item.opens && button(t("map.open"), () => lookInto(item), { "aria-label": `${t("map.open")}: ${name}` }),
      (isAll && actionFor({ game, finding }, name)) || show(),
    ].filter(Boolean),
  });
}

// ---- The picture. It's for the eye and the mouse, the list has the same for everyone else.

/** Measured in the size of its own text: what a block's name needs, and the space around what's inside. */
const HEAD = 3;
const GAP = 0.3;

const put = (el, x, y, width, height) => Object.assign(el.style, { left: `${x}px`, top: `${y}px`, width: `${width}px`, height: `${height}px` });

function picture(items) {
  const el = h("div", { className: "blocks", "aria-hidden": "true" });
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
    el.replaceChildren(...tiles(items, 0, 0, el.clientWidth, el.clientHeight).map((tile) => block(tile, em)));
  });
  // It can only be measured once it's on the page.
  requestAnimationFrame(() => el.isConnected && watch.observe(el));
  return el;
}
