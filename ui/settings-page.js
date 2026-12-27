// How the app looks, what it ticks and checks, and what it is. Every choice is saved at once.

import * as api from "./api.js";
import { button, h, icon } from "./dom.js";
import { driveName } from "./drives.js";
import { date, languages, percent, size, t } from "./i18n.js";
import { showReport } from "./problems.js";
import * as settings from "./settings.js";
import { app, lists, say, state, total } from "./store.js";
import { updateSettings } from "./updates.js";

/** What can be cleared, and so can start ticked. */
const CLEARABLE = ["browserCache", "tempFiles", "appCache", "crashReports", "shaderCache", "packageCache"];
const PARTS = ["programs", "games", "check", "safe", "other", "free"];

const section = (name, ...content) => h("section", { className: "group", "aria-labelledby": `about-${name}` }, h("h2", { id: `about-${name}` }, t(`settings.${name}`)), content);

/** One choice out of a few. `picture` can add something to look at. */
function choice(name, words, className, picture = () => null) {
  return h("fieldset", { className }, h("legend", {}, t(`settings.${words}`)),
    h("div", { className: "options" }, settings.options(name).map((value) => h("label", {},
      h("input", { type: "radio", name, id: `${name}-${value}`, checked: settings.get(name) === value, onchange: () => settings.set(name, value) }),
      picture(value), h("span", {}, t(`settings.${words}s.${value}`))))));
}

const smallWindow = (theme) => h("span", { className: "swatch small-window", "data-theme": theme, "aria-hidden": "true" }, h("i"), h("b"), h("u"));
const smallBar = (colors) => h("span", { className: "swatch small-bar", "data-colors": colors, "aria-hidden": "true" }, PARTS.map((p) => h("i", { className: `part ${p}` })));

function tick(id, label, checked, onchange, more = {}) {
  return h("label", { className: "option" }, h("input", { type: "checkbox", id, checked, onchange: (event) => onchange(event.target.checked), ...more }), h("span", {}, label));
}

function look() {
  const language = h("select", { id: "language", "aria-label": t("settings.language"), onchange: () => settings.set("language", language.value) },
    // Drawn by Windows' own list on PCs where the nicer one doesn't exist yet.
    Object.entries(languages).map(([code, words]) => h("option", { value: code, lang: code, selected: code === settings.get("language") }, words.language)));
  return [
    section("look",
      choice("theme", "theme", "cards", smallWindow),
      h("fieldset", { className: "cards wide" }, h("legend", {}, t("settings.colors")),
        h("div", { className: "options" }, settings.options("colors").map((value) => h("label", {},
          h("input", { type: "radio", name: "colors", id: `colors-${value}`, checked: settings.get("colors") === value, onchange: () => settings.set("colors", value) }),
          smallBar(value), h("span", {}, t(`settings.colorSets.${value}`)))))),
      choice("size", "size", "segments"),
      h("p", { className: "example" }, t("settings.example")),
      choice("motion", "motion", "segments")),
    section("language", h("label", { className: "language", htmlFor: "language" }, icon("browserCache"), language)),
  ];
}

function cleaning() {
  return section("cleaning",
    h("fieldset", {}, h("legend", {}, t("settings.ticked")), h("p", { className: "muted" }, t("settings.tickedText")),
      CLEARABLE.map((kind) => tick(`starts-${kind}`, t(`kinds.${kind}.name`), settings.startsTicked(kind), (on) => settings.setStartsTicked(kind, on)))),
    choice("tempDays", "tempDay", "segments"),
    h("p", { className: "muted" }, t("settings.tempText")),
    tick("ask", t("settings.ask"), true, () => {}, { disabled: true, "aria-describedby": "ask-text" }),
    h("p", { className: "muted under", id: "ask-text" }, t("settings.askText")));
}

function checking() {
  const drives = state.drives.map((d) => {
    const name = [driveName(d), d.label].filter(Boolean).join(" ");
    const isLast = !settings.isSkipped(d) && state.drives.filter((other) => !settings.isSkipped(other)).length === 1;
    return tick(`drive-${driveName(d)}`, `${name} (${size(d.total)})`, !settings.isSkipped(d), (on) => {
      settings.skipDrive(d, !on);
      app.redraw(`drive-${driveName(d)}`);
    }, { disabled: isLast });
  });
  const hidden = settings.kept();
  return section("checking",
    h("fieldset", {}, h("legend", {}, t("settings.drives")), h("p", { className: "muted" }, t("settings.drivesText")), drives),
    h("h3", {}, t("settings.hidden")),
    hidden.length === 0 ? h("p", { className: "muted" }, t("settings.hiddenNone"))
      : h("ul", { className: "paths" }, hidden.map((path) => h("li", {}, h("span", { className: "path" }, path),
        button(t("list.unkeep"), () => { settings.keep(path, false); app.redraw("nav-settings"); }, { "aria-label": `${t("list.unkeep")}: ${path}` })))));
}

/** Totals to send to someone who's helping. No file names. */
function summary() {
  const all = lists();
  const groups = { safe: [...all.clean, ...all.byWindows], check: all.check, games: all.games, keep: all.keep };
  return [
    t("summary.title", { date: date(state.report.finishedAt) }),
    ...state.report.drives.map((d) => `${driveName(d)} ${t("drives.free", { free: size(d.free), total: size(d.total) })} (${percent(d.free / d.total)})`),
    ...Object.entries(groups).flatMap(([name, items]) => ["", `${t(`tabs.${name}.name`)}: ${size(total(items))}`,
      ...(name === "games" ? [] : [...Map.groupBy(items, (f) => f.kind)].map(([kind, own]) => `  ${t(`kinds.${kind}.name`)}: ${size(total(own))}`))]),
  ].join("\n");
}

function about() {
  const version = h("p", {});
  api.version().then((v) => (version.textContent = t("settings.version", { version: v })), () => {});
  const copy = button(t("summary.button"), async () => {
    try {
      await navigator.clipboard.writeText(summary());
      copy.textContent = t("summary.done");
      say(t("summary.done"));
    } catch {
      copy.after(h("pre", {}, summary()));
    }
  }, { id: "copy", disabled: !state.full });
  return section("about", version, h("p", {}, t("settings.never")),
    h("p", { className: "with-button" }, copy, " ", h("span", { className: "muted" }, t(state.full ? "summary.hint" : "settings.summaryLater"))),
    h("p", { className: "with-button" }, button(t("report.button"), showReport, { id: "report" }), h("span", { className: "muted" }, t("report.hint"))));
}

function updates() {
  const content = updateSettings();
  return content && section("updates", content);
}

export const settingsPage = () => h("div", { className: "sheet" },
  h("header", { className: "page-head" }, h("h1", { tabIndex: -1 }, t("settings.title"))), look(), cleaning(), checking(), updates(), about());
