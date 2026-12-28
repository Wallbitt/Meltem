// The first page: how full the drives are, how much can go, and where to look next.

import { amount } from "./amount.js";
import { fullCheck, progress, quickClean } from "./checking.js";
import { button, h, icon } from "./dom.js";
import { plainDrives, splitDrives } from "./drives.js";
import { fullSoon } from "./free-space.js";
import { freedShort } from "./freed.js";
import { count, rich, seconds, size, t } from "./i18n.js";
import { grewShort } from "./grew.js";
import { libraryCard } from "./library.js";
import { leftNote } from "./moving.js";
import { problemLine, showReport } from "./problems.js";
import { askForRoom } from "./room.js";
import { scene } from "./scene.js";
import * as settings from "./settings.js";
import { app, lists, state, total } from "./store.js";
import { updateNote } from "./updates.js";

const GB = 2 ** 30;
/** The more there is to clear, the livelier the volcano. Only what's ticked counts, so it's calm once that's gone. */
const pressure = (items) => [GB / 2, 3 * GB, 10 * GB].filter((least) => total(settings.picked(items)) >= least).length;

function hero(all) {
  const ready = state.drives.length > 0;
  const buttons = h("div", { className: "hero-buttons" },
    button(t("app.quick"), quickClean, { className: state.report ? "primary" : "", id: "quick", disabled: !ready }),
    button(t(state.full ? "app.again" : "app.full"), fullCheck, { id: "full", disabled: !ready }));
  const need = () => h("div", { className: "need" }, h("h2", {}, t("home.need")), askForRoom({ isMain: false }));
  const safe = total(all.clean);
  const words = () => {
    if (state.job) return [h("h1", { tabIndex: -1 }, t(state.job.quick ? "app.lookingQuick" : "app.looking")), progress()];
    if (safe) {
      return [
        h("h1", { tabIndex: -1, "aria-label": `${size(safe)} ${t("home.safe")}` }, amount(safe, { grow: state.fresh }), " ", h("span", { className: "safe-words" }, t("home.safe"))),
        h("p", {}, t("app.promise")), buttons, need()];
    }
    if (state.full) {
      const looksTidy = all.check.length === 0;
      return [h("h1", { tabIndex: -1 }, t(looksTidy ? "headline.tidy" : "headline.nothing")), looksTidy && h("p", {}, t("headline.nothing")), buttons, need()];
    }
    return [h("h1", { tabIndex: -1 }, t("home.ask")), h("p", {}, t("app.promise")), askForRoom({ isMain: true }), h("p", {}, t("home.or")), buttons];
  };
  return h("section", { className: `hero ${state.job ? "working" : ""} ${state.fresh ? "fresh" : ""}` }, scene(pressure(all.clean)), h("div", { className: "hero-words" }, words()));
}

function ways() {
  return h("dl", { className: "ways" },
    h("div", {}, h("dt", {}, t("room.name")), h("dd", {}, t("room.before"))),
    ["quick", "full"].map((way) => h("div", {}, h("dt", {}, t(`app.${way}`)), h("dd", {}, rich(`app.${way}Text`)))));
}

function tiles(all) {
  const biggest = (items, empty) => {
    const [first] = [...items].sort((a, b) => b.size - a.size);
    return first ? t("home.biggest", { name: first.name, size: size(first.size) }) : t(empty);
  };
  const words = {
    check: () => t("home.check"),
    games: () => biggest(all.games, "tabs.games.empty"),
    apps: () => biggest(all.apps, "tabs.apps.empty"),
    keep: () => t("home.keep"),
  };
  return h("div", { className: "tiles" }, ["check", "games", "apps", "keep"].map((page) =>
    h("button", { type: "button", className: "tile", id: `tile-${page}`, onclick: () => app.go(page) },
      h("span", { className: "tile-name" }, icon(page), t(`tabs.${page}.name`)),
      state.full && h("strong", {}, size(total(all[page]))),
      h("span", { className: "muted" }, state.full ? words[page]() : t(`before.${page}`)))));
}

/** Said once, the next time the app opens. */
function crashNote() {
  if (!state.crashed) return null;
  const away = () => { state.crashed = false; app.go("overview"); };
  return h("section", { className: "news", "aria-label": t("report.title") }, h("p", {}, t("report.crashed")),
    h("div", { className: "buttons" }, button(t("report.button"), showReport, { id: "crash-report" }), button(t("app.close"), away)));
}

export function overview() {
  const all = lists();
  const r = state.report;
  return [
    hero(all),
    h("div", { className: `sheet ${state.fresh ? "fresh" : ""}` },
      crashNote(),
      leftNote(),
      updateNote(),
      libraryCard("home"),
      problemLine(state.problem),
      state.drives.length === 0 ? state.problem === null && h("p", { className: "problem", role: "alert" }, t("problems.noDrives"))
        : state.full ? splitDrives(r) : plainDrives(state.drives),
      fullSoon(),
      !r && !state.job && ways(),
      tiles(all),
      grewShort(),
      freedShort(),
      state.full && h("p", { className: "muted" }, t("app.footnote", { files: count(r.scannedFiles), time: seconds(r.seconds) }),
        r.unreadable > 0 && ` ${t("app.unreadable", { folders: count(r.unreadable) })}`)),
  ];
}
