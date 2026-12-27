import * as api from "./api.js";
import { askAndClear, nameOf, problemText } from "./clearing.js";
import { button, h, icon } from "./dom.js";
import { driveName, plainDrives, splitDrives } from "./drives.js";
import * as history from "./history.js";
import { compare, count, date, languages, pair, percent, rich, seconds, size, t, when } from "./i18n.js";
import * as settings from "./settings.js";
import { explain, explained, setUpTips } from "./tips.js";

const FIRST_ITEMS = 5;
const TABS = ["safe", "check", "games", "keep"];
const root = document.getElementById("app");
const state = { drives: [], report: null, grew: null, tab: "safe", order: "biggest", ticked: new Set(), open: new Set(), draw: null };

const total = (items) => items.reduce((sum, item) => sum + item.size, 0);
const canClear = (f) => f.verdict === "safe" && f.how !== null && f.how !== "windows";

/** Shows a screen, and remembers how to draw it again when the language changes. */
function screen(draw) {
  state.draw = draw;
  root.replaceChildren(topBar(), h("main", {}, draw()));
}

function redraw(focusId) {
  const y = window.scrollY;
  screen(state.draw);
  window.scrollTo(0, y);
  if (focusId) document.getElementById(focusId)?.focus();
}

/** Says something out loud for screen readers, without showing it. */
function say(text) {
  document.getElementById("said").textContent = text;
}

// ---- Top bar and display choices

function topBar() {
  const language = h("select", { id: "language", "aria-label": "Language / Γλώσσα", onchange: () => {
    settings.set("language", language.value);
    redraw("language");
  } }, Object.entries(languages).map(([code, words]) => h("option", { value: code, lang: code, selected: code === settings.get("language") }, words.language)));
  return h("header", { className: "top" },
    h("p", { className: "brand" }, t("app.name")),
    h("div", { className: "top-tools" }, language, button(t("display.button"), showDisplay, { id: "display" })));
}

function showDisplay() {
  const dialog = h("dialog", { className: "window", "aria-labelledby": "display-title" });
  const choice = (name, legend, words) => h("fieldset", {},
    h("legend", {}, legend),
    settings.options(name).map((value) => h("label", { className: "option" },
      h("input", { type: "radio", name, value, checked: settings.get(name) === value, onchange: () => settings.set(name, value) }),
      t(`${words}.${value}`))));
  const example = h("div", { className: "example" },
    h("strong", {}, t("display.example")),
    h("div", { className: "bar", "aria-hidden": "true" }, ["programs", "games", "check", "safe", "other", "free"].map((p) => h("span", { className: `part ${p}` }))),
    h("ul", { className: "legend" }, TABS.slice(0, 3).map((name) => h("li", { className: `mark ${name}` }, icon(name), t(`tabs.${name}.name`)))));
  dialog.append(
    h("h2", { id: "display-title" }, t("display.title")),
    choice("size", t("display.size"), "display.sizes"),
    choice("theme", t("display.theme"), "display.themes"),
    choice("colors", t("display.colors"), "display.colorSets"),
    example,
    h("div", { className: "buttons" }, button(t("app.close"), () => dialog.close(), { className: "primary" })),
  );
  dialog.addEventListener("close", () => {
    dialog.remove();
    document.getElementById("display")?.focus();
  });
  document.body.append(dialog);
  dialog.showModal();
}

// ---- Start

function start(problem) {
  screen(() => {
    const ready = state.drives.length > 0;
    return h("section", { className: "start" },
      h("h1", {}, t("app.title")),
      problem && h("p", { className: "problem", role: "alert" }, problemText(problem)),
      ready ? plainDrives(state.drives) : h("p", { className: "problem" }, t("problems.noDrives")),
      h("div", { className: "ways" },
        h("div", { className: "way" },
          button(t("app.quick"), quickClean, { className: "primary", disabled: !ready, id: "quick" }),
          h("p", {}, rich("app.quickText"))),
        h("div", { className: "way" },
          button(t("app.full"), fullCheck, { className: "big", disabled: !ready }),
          h("p", {}, rich("app.fullText")))),
      h("p", { className: "muted" }, t("app.promise")));
  });
}

/** Shows progress while `api.check` runs. Resolves to the report, or null after Stop or a problem. */
async function look(quick) {
  const used = total(state.drives.map((d) => ({ size: d.total - d.free })));
  const counter = h("p", { className: "muted counter" });
  const fill = h("span", { className: "fill" });
  const bar = h("div", { className: `progress ${quick ? "unsure" : ""}`, role: "progressbar" }, fill);
  let counts = { files: 0, bytes: 0 };
  const update = () => {
    counter.textContent = t("app.counter", { files: count(counts.files), size: size(counts.bytes) });
    // Some files are listed twice and add up to more than the drive holds, so stop short of the end.
    if (!quick) {
      const part = Math.min(99, Math.round((counts.bytes / used) * 100));
      fill.style.width = `${part}%`;
      bar.setAttribute("aria-valuenow", String(part));
    }
  };
  screen(() => {
    update();
    const title = t(quick ? "app.lookingQuick" : "app.looking");
    bar.setAttribute("aria-label", title);
    const stop = button(t("app.stop"), () => { stop.disabled = true; api.cancel(); }, { id: "stop" });
    return h("section", { className: "start" }, h("h1", {}, title), bar, counter, stop);
  });
  document.getElementById("stop").focus();

  const timer = setInterval(async () => {
    counts = (await api.progress().catch(() => null)) ?? counts;
    update();
  }, 150);
  try {
    const report = await api.check(quick);
    if (!report) start();
    return report;
  } catch (problem) {
    start(problem);
    return null;
  } finally {
    clearInterval(timer);
  }
}

async function quickClean() {
  const report = await look(true);
  if (!report) return;
  state.drives = report.drives;
  start();
  const after = await askAndClear(report, report.findings, { quick: true });
  if (after) {
    state.drives = after.drives;
    start();
  }
  document.getElementById("quick").focus();
}

async function fullCheck() {
  const report = await look(false);
  if (!report) return;
  state.grew = history.compare(report);
  history.remember(report);
  state.ticked.clear();
  state.open.clear();
  setReport(report);
  state.tab = report.findings.some((f) => f.verdict === "safe") ? "safe" : "check";
  results();
  window.scrollTo(0, 0);
  document.querySelector("h1").focus();
}

function setReport(report) {
  state.report = report;
  state.drives = report.drives;
}

// ---- Results

function lists() {
  const shown = state.report.findings.filter((f) => !settings.isKept(f));
  const by = (verdict) => shown.filter((f) => f.verdict === verdict);
  return { safe: by("safe"), check: by("check"), games: state.report.games, keep: by("keep") };
}

function results() {
  screen(() => {
    const all = lists();
    const r = state.report;
    return [
      h("div", { className: "headline" },
        headline(total(all.safe), total(all.check)),
        h("div", { className: "headline-buttons" }, button(t("app.home"), () => start()), button(t("app.again"), fullCheck))),
      splitDrives(r),
      grew(),
      tabBar(all),
      h("section", { id: "panel", role: "tabpanel", "aria-labelledby": `tab-${state.tab}` }, panel(all)),
      h("footer", { className: "muted" },
        h("p", {}, t("app.footnote", { files: count(r.scannedFiles), time: seconds(r.seconds) }),
          r.unreadable > 0 && ` ${t("app.unreadable", { folders: count(r.unreadable) })}`),
        copySummary(all)),
    ];
  });
}

function headline(safe, check) {
  const [first, second] = safe
    ? [t("headline.safe", { size: size(safe) }), check ? t("headline.alsoCheck", { size: size(check) }) : t("headline.onlySafe")]
    : check
      ? [t("headline.check", { size: size(check) }), t("headline.onlyCheck")]
      : [t("headline.tidy"), t("headline.nothing")];
  return h("h1", { tabIndex: -1 }, h("span", { className: "good" }, first), " ", second);
}

const groupName = (kind) => t(kind === "games" ? "tabs.games.name" : `kinds.${kind}.name`);

function grew() {
  if (!state.grew) return null;
  const { since, drives, grew: groups } = state.grew;
  return h("section", { className: "grew" },
    h("strong", {}, t("grew.title", { date: date(since) })),
    drives.map((d) => h("p", {}, t(d.by < 0 ? "grew.less" : "grew.more", { drive: d.name, size: size(Math.abs(d.by)) }))),
    h("p", {}, groups.length ? [t("grew.most"), " ", groups.map((g) => `${groupName(g.name)} +${size(g.by)}`).join(", ")] : t("grew.nothing")));
}

function tabBar(all) {
  const pick = (name) => {
    state.tab = name;
    redraw(`tab-${name}`);
  };
  const move = (event) => {
    const at = TABS.indexOf(state.tab);
    const next = { ArrowRight: at + 1, ArrowLeft: at - 1, Home: 0, End: TABS.length - 1 }[event.key];
    if (next === undefined) return;
    event.preventDefault();
    pick(TABS[(next + TABS.length) % TABS.length]);
  };
  return h("div", { className: "tabs", role: "tablist", onkeydown: move }, TABS.map((name) => {
    const selected = name === state.tab;
    return h("button", { id: `tab-${name}`, type: "button", role: "tab", className: `tab mark ${name}`, tabIndex: selected ? 0 : -1,
      "aria-selected": String(selected), "aria-controls": "panel", onclick: () => pick(name) },
      h("span", {}, icon(name), t(`tabs.${name}.name`)), h("strong", {}, size(total(all[name]))));
  }));
}

function panel(all) {
  const items = all[state.tab];
  const body = items.length
    ? [h("p", { className: "lead" }, t(`tabs.${state.tab}.text`)), state.tab === "safe" && tickAll(items), state.tab === "games" ? games(items) : groups(items)]
    : h("p", { className: "lead" }, t(`tabs.${state.tab}.empty`));
  return [body, state.tab === "check" && keptList(), state.tab === "safe" && clearBar(items)];
}

// ---- Ticking and clearing

const tickedIn = (items) => items.filter((f) => canClear(f) && state.ticked.has(f.id));

function tickAll(items) {
  const own = items.filter(canClear);
  if (own.length < 2) return null;
  const all = own.every((f) => state.ticked.has(f.id));
  return button(t(all ? "list.tickNone" : "list.tickAll"), () => {
    own.forEach((f) => (all ? state.ticked.delete(f.id) : state.ticked.add(f.id)));
    redraw("tick-all");
  }, { id: "tick-all" });
}

function clearBar(items) {
  const ticked = tickedIn(items);
  if (!ticked.length) return null;
  const label = t("list.ticked", { n: ticked.length });
  say(`${label}, ${size(total(ticked))}`);
  return h("div", { className: "clear-bar" },
    h("span", {}, label),
    button(t("list.clear", { size: size(total(ticked)) }), async () => {
      const report = await askAndClear(state.report, ticked);
      if (!report) return document.getElementById("clear")?.focus();
      state.ticked.clear();
      setReport(report);
      history.remember(report, { cleared: true });
      redraw(`tab-${state.tab}`);
    }, { className: "primary", id: "clear" }));
}

// ---- Lists

function groups(findings) {
  return [...Map.groupBy(findings, (f) => f.kind)]
    .map(([kind, items]) => ({ kind, items, size: total(items) }))
    // Your own folders come last: they're listed to explain the space, not to be cleared.
    .sort((a, b) => (a.kind === "personal") - (b.kind === "personal") || b.size - a.size)
    .map(({ kind, items, size: amount }) => {
      const rows = items.map(findingRow);
      return h("article", { className: "group" },
        h("div", { className: "group-head" }, h("h2", {}, t(`kinds.${kind}.name`)), h("strong", {}, size(amount))),
        h("div", { className: "about" },
          h("p", {}, rich(`kinds.${kind}.what`)),
          h("p", {}, h("strong", {}, t("list.ifGone")), " ", rich(`kinds.${kind}.after`))),
        firstFew(`${state.tab}-${kind}`, rows));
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
  const box = canClear(f) && h("input", { type: "checkbox", id: `tick-${f.id}`, "aria-label": t("list.tick", { name: `${t(`kinds.${f.kind}.name`)}, ${name}, ${size(f.size)}` }), checked: state.ticked.has(f.id), onchange: () => {
    if (box.checked) state.ticked.add(f.id);
    else state.ticked.delete(f.id);
    redraw(box.id);
  } });
  const notes = [
    f.unpackedTo && t("list.unpackedTo", { path: f.unpackedTo }),
    f.kind === "copies" && t("list.copies", { n: f.paths.length }),
    f.how === "windows" && t("list.byWindows"),
    f.stays > 0 && t("list.stays", { size: size(f.stays) }),
    f.verdict === "check" && f.touched > 0 && t("list.changed", { when: when(f.touched, now) }),
  ].filter(Boolean);
  return row({ box, name: box ? h("label", { htmlFor: box.id }, name) : name, amount: f.size, notes, tags: f.cautions.map((c) => pair(`cautions.${c}`)),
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
function act(label, action, longer) {
  const el = button(label, async () => {
    el.parentElement.querySelector(".problem")?.remove();
    try {
      await action();
    } catch (problem) {
      el.after(h("p", { className: "problem", role: "alert" }, problemText(problem)));
    }
  }, { "aria-label": longer });
  return el;
}

function details(f, name) {
  const showPath = (path) => h("li", {}, h("span", { className: "path" }, path),
    f.kind !== "recycleBin" && act(t("list.showInFolder"), () => api.show(path), t("list.showNamed", { name: path })));
  return h("details", {},
    h("summary", { "aria-label": `${t("list.details")}: ${name}` }, t("list.details")),
    f.inside.length > 0 && [h("h3", {}, t("list.inside")), h("ul", { className: "inside" }, f.inside.map((p) => h("li", {}, h("span", {}, p.name), h("span", {}, size(p.size)))))],
    h("h3", {}, t("list.where")),
    h("ul", { className: "paths" }, f.paths.map(showPath)),
    f.verdict === "check" && explain(button(t("list.keep"), () => {
      settings.keep(f, true);
      redraw(`tab-${state.tab}`);
    }), () => t("explain.keep")));
}

function keptList() {
  const kept = state.report.findings.filter((f) => f.verdict === "check" && settings.isKept(f));
  if (!kept.length) return null;
  return h("details", { className: "group kept" },
    h("summary", {}, t("list.kept", { n: kept.length })),
    h("ul", { className: "rows" }, kept.map((f) => row({ name: nameOf(f), amount: f.size, notes: [], tags: [],
      action: button(t("list.unkeep"), () => { settings.keep(f, false); redraw(`tab-${state.tab}`); }) }))));
}

function games(items) {
  const order = h("select", { id: "order", onchange: () => { state.order = order.value; redraw("order"); } },
    ["biggest", "unplayed"].map((o) => h("option", { value: o, selected: state.order === o }, t(`games.${o}`))));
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
  return h("article", { className: "group" },
    h("div", { className: "group-head" }, h("label", { htmlFor: "order" }, t("games.sort")), order),
    firstFew("games", rows, 10));
}

function row({ box, name, amount, notes, tags, action, details: more }) {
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

// ---- Summary for a helper

function copySummary(all) {
  const text = () => [
    t("summary.title", { date: date(state.report.finishedAt) }),
    ...state.report.drives.map((d) => `${driveName(d)} ${t("drives.free", { free: size(d.free), total: size(d.total) })} (${percent(d.free / d.total)})`),
    ...TABS.flatMap((tab) => ["", `${t(`tabs.${tab}.name`)}: ${size(total(all[tab]))}`,
      ...(tab === "games" ? [] : [...Map.groupBy(all[tab], (f) => f.kind)].map(([kind, items]) => `  ${groupName(kind)}: ${size(total(items))}`))]),
  ].join("\n");
  const copy = button(t("summary.button"), async () => {
    try {
      await navigator.clipboard.writeText(text());
      copy.textContent = t("summary.done");
      say(t("summary.done"));
    } catch {
      copy.after(h("pre", {}, text()));
    }
  });
  return h("p", {}, copy, " ", t("summary.hint"));
}

settings.apply();
setUpTips();
try {
  state.drives = await api.drives();
  start();
} catch (problem) {
  start(problem);
}
