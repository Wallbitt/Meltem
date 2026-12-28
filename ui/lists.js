// The pages that list what a full check found, and the rows they're made of.

import * as api from "./api.js";
import { fullCheck } from "./checking.js";
import { nameOf } from "./clearing.js";
import { act, appDetails, details, gameDetails, whatIs, whatItemIs } from "./details.js";
import { button, h, icon } from "./dom.js";
import { compare, pair, size, t, when } from "./i18n.js";
import { mayHaveOne, picture } from "./icons.js";
import { gives, isGrown } from "./estimates.js";
import { libraryCard } from "./library.js";
import { problemLine } from "./problems.js";
import { moveButton } from "./moving.js";
import * as settings from "./settings.js";
import { resizeButton, savedNote } from "./shrinking.js";
import { app, lists, state, total } from "./store.js";
import { explain, explained } from "./tips.js";
import { goneNote, isSteam, uninstallButton, whereItOpens } from "./uninstalling.js";

const FIRST_ITEMS = 5;

/** One of the pages "check", "games", "apps" and "keep". */
export function list(page) {
  const items = lists()[page];
  const head = (...rest) => h("header", { className: "page-head" }, h("div", {}, h("h1", { tabIndex: -1 }, t(`tabs.${page}.name`)), ...rest));
  if (!state.full) {
    return h("div", { className: "sheet" }, head(h("p", { className: "lead" }, t(`before.${page}`))),
      problemLine(state.problem),
      button(t("app.full"), fullCheck, { className: "primary", id: "full" }));
  }
  return h("div", { className: "sheet" },
    head(items.length > 0 && h("p", { className: "page-size" }, size(total(items))), h("p", { className: "lead" }, t(`tabs.${page}.${items.length ? "text" : "empty"}`))),
    ["games", "apps"].includes(page) && goneNote(),
    page === "games" && libraryCard("games"),
    items.length > 0 && ({ games, apps }[page] ?? groups)(items),
    page === "apps" && h("p", { className: "with-button" }, act(t("list.openApps"), () => api.open("apps")), h("span", { className: "muted" }, t("apps.store"))),
    page === "check" && keptList());
}

function groups(findings) {
  return [...Map.groupBy(findings, (f) => f.kind)]
    .map(([kind, items]) => ({ kind, items, size: total(items) }))
    // Your own folders come last: they're listed to explain the space, not to be cleared.
    .sort((a, b) => (a.kind === "personal") - (b.kind === "personal") || b.size - a.size)
    .map(({ kind, items, size: amount }) => h("article", { className: "group" },
      h("div", { className: "group-head" }, icon(kind), h("h2", {}, t(`kinds.${kind}.name`)), h("strong", {}, size(amount))),
      h("p", { className: "about" }, whatIs(kind)),
      firstFew(kind, items, findingRow)));
}

/** Rows for the first few items, and a button for the rest. `rowOf` only makes the ones that show, because there can be thousands. */
export function firstFew(id, items, rowOf, first = FIRST_ITEMS) {
  const open = state.open.has(id) || items.length <= first + 1;
  const rows = h("ul", { className: "rows" }, (open ? items : items.slice(0, first)).map((i) => rowOf(i)));
  if (open) return rows;
  const more = button(t("list.showAll", { n: items.length }), () => {
    state.open.add(id);
    const rest = items.slice(first).map((i) => rowOf(i));
    rows.append(...rest);
    more.remove();
    rest[0].querySelector("input, summary, button")?.focus();
  }, { className: "more" });
  return [rows, more];
}

function findingRow(f) {
  const name = nameOf(f);
  const now = state.report.finishedAt;
  const notes = [
    f.unpackedTo && t("list.unpackedTo", { path: f.unpackedTo }),
    f.kind === "copies" && t("list.copies", { n: f.paths.length }),
    f.how === "windows" && t("list.byWindows"),
    f.verdict === "check" && f.touched > 0 && t("list.changed", { when: when(f.touched, now) }),
  ].filter(Boolean);
  const what = whatItemIs(f);
  return row({ picture: mayHaveOne(f) && picture({ finding: f }), name: what ? explained(name, what) : name, amount: f.size, notes, tags: f.cautions.map((c) => pair(`cautions.${c}`)),
    action: rowAction(f, name), details: details(f, name) });
}

/** `path` is the place to show, if it has more than one. */
export function rowAction(f, name, path = f.paths[0]) {
  if (f.kind === "recycleBin") return act(t("list.openBin"), () => api.open("recycleBin"));
  if (f.kind === "programs" && f.name !== "programData") return act(t("list.openApps"), () => api.open("apps"));
  if (f.how === "windows") return explain(act(t("list.openCleanup"), () => api.open("cleanup")), () => t("explain.byWindows"));
  if (f.verdict === "check") return act(t("list.showInFolder"), () => api.show(path), t("list.showNamed", { name }));
  return null;
}

function keptList() {
  const kept = state.report.findings.filter((f) => f.verdict === "check" && settings.isKept(f));
  if (!kept.length) return null;
  return h("details", { className: "group kept" },
    h("summary", {}, t("list.kept", { n: kept.length })),
    h("ul", { className: "rows" }, kept.map((f) => row({ name: nameOf(f), amount: f.size, notes: [], tags: [],
      action: button(t("list.unkeep"), () => { settings.keep(f.paths[0], false); app.redraw("nav-check"); }) }))));
}

function games(items) {
  const order = h("fieldset", { className: "segments" }, h("legend", {}, t("games.sort")), ["biggest", "unplayed"].map((o) =>
    h("label", {}, h("input", { type: "radio", name: "order", id: `order-${o}`, checked: state.order === o, onchange: () => {
      state.order = o;
      app.redraw(`order-${o}`);
    } }), h("span", {}, t(`games.${o}`)))));
  const sorted = [...items].sort(state.order === "biggest"
    ? (a, b) => b.size - a.size
    // Unknown dates go last: not knowing isn't the same as not playing.
    : (a, b) => (a.lastPlayed ?? Infinity) - (b.lastPlayed ?? Infinity) || compare(a.name, b.name));
  const now = state.report.finishedAt;
  const gameRow = (g) => {
    const steam = isSteam(g);
    return row({
      picture: picture({ game: g }),
      name: g.name,
      amount: g.size,
      notes: [t(`launchers.${g.launcher}`), g.lastPlayed ? t("games.played", { when: when(g.lastPlayed, now) }) : t("games.notKnown"), savedNote(g), isGrown(g, state.report) && t("library.grew", { size: size(gives(g, state.report)) })].filter(Boolean),
      tags: [],
      action: [resizeButton(g), moveButton(g), explain(uninstallButton(g), () => whereItOpens(g))],
      details: gameDetails(g, steam),
    });
  };
  return [items.length > 1 && order, h("article", { className: "group" }, firstFew("games", sorted, gameRow, 10))];
}

function apps(items) {
  const appRow = (program) => row({
    picture: picture({ program }),
    name: program.name,
    amount: program.size,
    notes: [program.publisher].filter(Boolean),
    action: explain(uninstallButton(program), () => whereItOpens(program)),
    details: appDetails(program),
  });
  return h("article", { className: "group" }, firstFew("apps", items, appRow, 10));
}

export function row({ box, picture: image, name, amount, notes, tags = [], action, details: more }) {
  return h("li", { className: box ? "with-box" : "" },
    box,
    h("div", { className: `row-main ${image ? "pictured" : ""}` },
      image,
      h("strong", { className: "row-name" }, name),
      notes.length > 0 && h("span", { className: "muted" }, notes.map((n) => h("span", { className: "note" }, n))),
      tags.length > 0 && h("div", { className: "tags" }, tags.map(([text, why]) => explained(text, why, "tag")))),
    h("strong", { className: "row-size" }, size(amount)),
    action && h("div", { className: "row-action" }, action),
    more);
}
