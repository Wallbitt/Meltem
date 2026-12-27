// What's behind "Details": what something is, whether it can go, and what happens then.

import * as api from "./api.js";
import { button, h, icon } from "./dom.js";
import { has, pair, rich, size, t, when } from "./i18n.js";
import { problemLine } from "./problems.js";
import * as settings from "./settings.js";
import { app, state } from "./store.js";
import { explain } from "./tips.js";

/** Known things with words of their own, by kind and name. */
const ITEMS = {
  "shaderCache/nvidia": "nvidia",
  "shaderCache/amd": "amd",
  "shaderCache/intel": "intel",
  "shaderCache/windows": "directx",
  "shaderCache/steam": "steamShaders",
  "packageCache/nuget": "nuget",
  "packageCache/npm": "npm",
  "packageCache/pip": "pip",
  "packageCache/cargo": "cargo",
  "appCache/discord": "discord",
  "appCache/spotify": "spotify",
  "appStorage/whatsapp": "whatsapp",
  "appStorage/google chrome (ai)": "chromeAi",
  "appStorage/capcut": "capcut",
  "appStorage/spotifycache": "spotifyCache",
  "appStorage/spotifydownloads": "spotifyDownloads",
  "systemFile/pagefile.sys": "pagefile",
  "systemFile/hiberfil.sys": "hiberfil",
  "systemFile/swapfile.sys": "swapfile",
  "programs/programdata": "programData",
};
const itemOf = (f) => ITEMS[`${f.kind}/${f.name.toLowerCase()}`];

/** What a kind of thing is. */
export const whatIs = (kind) => rich(`kinds.${kind}.what`, { days: state.report.tempDays });
export const whatIsPlain = (kind) => t(`kinds.${kind}.what`, { days: state.report.tempDays });

/** What this one thing is, if there's more to say than for its kind. */
export function whatItemIs(f) {
  const item = itemOf(f);
  return item ? t(`items.${item}.what`) : null;
}

const answer = (title, ...text) => h("div", {}, h("h3", {}, t(title)), h("p", {}, ...text));

const ANSWERS = { safe: "yes", check: "maybe", keep: "no" };
export const verdict = (is, ...text) =>
  h("div", {}, h("h3", {}, t("clean.can")), h("p", { className: `verdict ${ANSWERS[is]}` }, icon(ANSWERS[is]), h("span", {}, ...text)));

/** The answers that count for everything of a kind. */
export const about = (kind, is) => h("div", { className: "answers" },
  answer("clean.what", whatIs(kind)),
  verdict(is, rich(`kinds.${kind}.verdict`)),
  answer("clean.after", rich(`kinds.${kind}.after`)));

/** Everything there is to say about a finding. `short` leaves out what's already said for its kind. */
export function details(f, name, { short = false } = {}) {
  const item = itemOf(f);
  const own = (field) => [`items.${item}.${field}`, `kinds.${f.kind}.${field}`].find(has);
  const better = own("better");
  const showPath = (path) => h("li", {}, h("span", { className: "path" }, path),
    f.kind !== "recycleBin" && act(t("list.showInFolder"), () => api.show(path), t("list.showNamed", { name: path })));
  return h("details", {},
    h("summary", { "aria-label": `${t("list.details")}: ${name}` }, t("list.details")),
    h("div", { className: "answers" },
      item ? answer("clean.what", rich(`items.${item}.what`)) : !short && answer("clean.what", whatIs(f.kind)),
      has(`kinds.${f.kind}.madeBy`) && answer("clean.madeBy", rich(`kinds.${f.kind}.madeBy`, { name: name.split(" (")[0] })),
      !short && verdict(f.verdict, rich(own("verdict"))),
      !short && answer("clean.after", rich(own("after"))),
      better && answer("clean.better", rich(better)),
      f.how === "windows" && windowsOnly(f.kind),
      // Things to look at already say this next to their name.
      f.verdict !== "check" && f.touched > 0 && answer("list.changedTitle", when(f.touched, state.report.finishedAt))),
    f.inside.length > 0 && [h("h3", {}, t("list.inside")), h("ul", { className: "inside" }, f.inside.map((p) => h("li", {}, h("span", {}, p.name), h("span", {}, size(p.size)))))],
    f.cautions.length > 0 && [h("h3", {}, t("list.warnings")), h("ul", { className: "warnings" }, f.cautions.map((c) => {
      const [title, why] = pair(`cautions.${c}`);
      return h("li", {}, h("strong", {}, `${title}.`), ` ${why}`);
    }))],
    h("h3", {}, t("list.where")),
    h("ul", { className: "paths" }, f.paths.map(showPath)),
    f.verdict === "check" && explain(button(t("list.keep"), () => {
      settings.keep(f.paths[0], true);
      app.redraw("nav-check");
    }), () => t("explain.keep")));
}

/** Why Meltem can't clear it, and how to do it in Windows. */
export const windowsOnly = (kind) => [
  answer("clean.whyWindows", t("windowsOnly.why")),
  answer("clean.press", t("windowsOnly.press", { tick: t(`windowsOnly.tick.${kind}`) })),
];

/** Why Meltem is kept away from it, and how to clear it in the program itself. */
export const inTheApp = (f) => [
  answer("clean.whyApp", t("protected.why", { name: f.name })),
  answer("clean.press", t(f.kind === "browserCache" ? "protected.browser" : "protected.other", { name: f.name })),
];

export function gameDetails(game, isSteam) {
  return h("details", {}, h("summary", { "aria-label": `${t("list.details")}: ${game.name}` }, t("list.details")),
    h("div", { className: "answers" },
      answer("clean.what", t("gameHelp.what")),
      verdict("check", t("gameHelp.verdict")),
      answer("clean.after", t("gameHelp.after"), " ", t("gameHelp.saves")),
      answer("clean.better", t(isSteam ? "gameHelp.steam" : "gameHelp.other"))),
    h("h3", {}, t("list.where")),
    h("ul", { className: "paths" }, h("li", {}, h("span", { className: "path" }, game.path),
      act(t("list.showInFolder"), () => api.show(game.path), t("list.showNamed", { name: game.name })))));
}

export function appDetails(program) {
  return h("details", {}, h("summary", { "aria-label": `${t("list.details")}: ${program.name}` }, t("list.details")),
    h("div", { className: "answers" },
      verdict("check", t("apps.verdict")),
      answer("clean.after", t("apps.after")),
      answer("clean.better", t("apps.better"))),
    h("h3", {}, t("list.where")),
    h("ul", { className: "paths" }, h("li", {}, h("span", { className: "path" }, program.path),
      act(t("list.showInFolder"), () => api.show(program.path), t("list.showNamed", { name: program.name })))));
}

/** A button that says so, right next to it, when what it does didn't work. */
export function act(label, action, longer) {
  const el = button(label, async () => {
    el.parentElement.querySelector(".problem")?.remove();
    try {
      await action(el);
    } catch (problem) {
      el.after(problemLine(problem));
    }
  }, { "aria-label": longer });
  return el;
}
