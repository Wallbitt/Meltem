// The pages that list what a full check found, and the rows they're made of.

import * as api from "./api.js";
import { fullCheck } from "./checking.js";
import { nameOf, problemLine } from "./clearing.js";
import { button, h, icon } from "./dom.js";
import { compare, count, pair, rich, size, t, when } from "./i18n.js";
import * as settings from "./settings.js";
import { app, lists, state, total } from "./store.js";
import { explain, explained } from "./tips.js";

const FIRST_ITEMS = 5;

/** One of the pages "check", "games" and "keep". */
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
    items.length > 0 && (page === "games" ? games(items) : groups(items)),
    page === "check" && keptList());
}

function groups(findings) {
  return [...Map.groupBy(findings, (f) => f.kind)]
    .map(([kind, items]) => ({ kind, items, size: total(items) }))
    // Your own folders come last: they're listed to explain the space, not to be cleared.
    .sort((a, b) => (a.kind === "personal") - (b.kind === "personal") || b.size - a.size)
    .map(({ kind, items, size: amount }) => {
      const rows = items.map(findingRow);
      return h("article", { className: "group" },
        h("div", { className: "group-head" }, icon(kind), h("h2", {}, t(`kinds.${kind}.name`)), h("strong", {}, size(amount))),
        h("div", { className: "about" },
          h("p", {}, rich(`kinds.${kind}.what`)),
          h("p", {}, h("strong", {}, t("list.ifGone")), " ", rich(`kinds.${kind}.after`))),
        firstFew(kind, rows));
    });
}

function firstFew(id, rows, first = FIRST_ITEMS) {
  const open = state.open.has(id) || rows.length <= first + 1;
  const items = h("ul", { className: "rows" }, open ? rows : rows.slice(0, first));
  if (open) return items;
  const more = button(t("list.showAll", { n: count(rows.length) }), () => {
    state.open.add(id);
    items.replaceChildren(...rows);
    more.remove();
    rows[first].querySelector("input, summary, button")?.focus();
  }, { className: "more" });
  return [items, more];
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
  return row({ name, amount: f.size, notes, tags: f.cautions.map((c) => pair(`cautions.${c}`)),
    action: rowAction(f, name), details: details(f, name) });
}

function rowAction(f, name) {
  if (f.kind === "recycleBin") return act(t("list.openBin"), () => api.open("recycleBin"));
  if (f.kind === "programs" && f.name !== "programData") return act(t("list.openApps"), () => api.open("apps"));
  if (f.how === "windows") return explain(act(t("list.openCleanup"), () => api.open("cleanup")), () => t("explain.byWindows"));
  if (f.verdict === "check") return act(t("list.showInFolder"), () => api.show(f.paths[0]), t("list.showNamed", { name }));
  return null;
}

/** A button that says so, right next to it, when what it does didn't work. */
export function act(label, action, longer) {
  const el = button(label, async () => {
    el.parentElement.querySelector(".problem")?.remove();
    try {
      await action();
    } catch (problem) {
      el.after(problemLine(problem));
    }
  }, { "aria-label": longer });
  return el;
}

export function details(f, name) {
  const showPath = (path) => h("li", {}, h("span", { className: "path" }, path),
    f.kind !== "recycleBin" && act(t("list.showInFolder"), () => api.show(path), t("list.showNamed", { name: path })));
  return h("details", {},
    h("summary", { "aria-label": `${t("list.details")}: ${name}` }, t("list.details")),
    f.inside.length > 0 && [h("h3", {}, t("list.inside")), h("ul", { className: "inside" }, f.inside.map((p) => h("li", {}, h("span", {}, p.name), h("span", {}, size(p.size)))))],
    h("h3", {}, t("list.where")),
    h("ul", { className: "paths" }, f.paths.map(showPath)),
    f.verdict === "check" && explain(button(t("list.keep"), () => {
      settings.keep(f.paths[0], true);
      app.redraw("nav-check");
    }), () => t("explain.keep")));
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
  const rows = sorted.map((g) => {
    const steam = g.launcher === "steam" && g.steamId !== null;
    return row({
      name: g.name,
      amount: g.size,
      notes: [t(`launchers.${g.launcher}`), g.lastPlayed ? t("games.played", { when: when(g.lastPlayed, now) }) : t("games.notKnown")],
      tags: [],
      action: explain(act(t(steam ? "games.uninstallSteam" : "games.uninstall"), () => api.uninstall(g.path), t("games.uninstallNamed", { name: g.name })),
        () => t(steam ? "explain.uninstallSteam" : "explain.uninstallWindows")),
      details: h("details", {}, h("summary", { "aria-label": `${t("list.details")}: ${g.name}` }, t("list.details")),
        h("ul", { className: "paths" }, h("li", {}, h("span", { className: "path" }, g.path), act(t("list.showInFolder"), () => api.show(g.path), t("list.showNamed", { name: g.name }))))),
    });
  });
  return [items.length > 1 && order, h("article", { className: "group" }, firstFew("games", rows, 10))];
}

export function row({ box, name, amount, notes, tags = [], action, details: more }) {
  return h("li", { className: box ? "with-box" : "" },
    box,
    h("div", { className: "row-main" },
      h("strong", { className: "row-name" }, name),
      notes.length > 0 && h("span", { className: "muted" }, notes.map((n) => h("span", { className: "note" }, n))),
      tags.length > 0 && h("div", { className: "tags" }, tags.map(([text, why]) => explained(text, why, "tag"))),
      more),
    h("strong", { className: "row-size" }, size(amount)),
    action && h("div", { className: "row-action" }, action));
}
