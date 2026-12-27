// The first page: how full the drives are, how much can go, and where to look next.

import { amount } from "./amount.js";
import { fullCheck, progress, quickClean } from "./checking.js";
import { button, h, icon } from "./dom.js";
import { plainDrives, splitDrives } from "./drives.js";
import { count, date, rich, seconds, size, t } from "./i18n.js";
import { problemLine, showReport } from "./problems.js";
import { scene } from "./scene.js";
import { app, lists, state, total } from "./store.js";
import { updateNote } from "./updates.js";

function hero(all) {
  const ready = state.drives.length > 0;
  const buttons = h("div", { className: "hero-buttons" },
    button(t("app.quick"), quickClean, { className: "primary", id: "quick", disabled: !ready }),
    button(t(state.full ? "app.again" : "app.full"), fullCheck, { id: "full", disabled: !ready }),
    state.full && button(t("room.name"), () => app.go("room"), { id: "to-room" }));
  const safe = total(all.clean);
  const words = () => {
    if (state.job) return [h("h1", { tabIndex: -1 }, t(state.job.quick ? "app.lookingQuick" : "app.looking")), progress()];
    if (safe) {
      return [
        h("h1", { tabIndex: -1, "aria-label": `${size(safe)} ${t("home.safe")}` }, amount(safe, { grow: state.fresh }), " ", h("span", { className: "safe-words" }, t("home.safe"))),
        h("p", {}, t("app.promise")), buttons];
    }
    if (state.full) {
      const looksTidy = all.check.length === 0;
      return [h("h1", { tabIndex: -1 }, t(looksTidy ? "headline.tidy" : "headline.nothing")), looksTidy && h("p", {}, t("headline.nothing")), buttons];
    }
    return [h("h1", { tabIndex: -1 }, t("app.title")), h("p", {}, t("app.promise")), buttons];
  };
  return h("section", { className: `hero ${state.job ? "working" : ""}` }, scene(), h("div", { className: "hero-words" }, words()));
}

function ways() {
  return h("dl", { className: "ways" },
    ["quick", "full"].map((way) => h("div", {}, h("dt", {}, t(`app.${way}`)), h("dd", {}, rich(`app.${way}Text`)))));
}

function tiles(all) {
  const biggest = [...all.games].sort((a, b) => b.size - a.size)[0];
  const words = {
    check: () => t("home.check"),
    games: () => (biggest ? t("home.biggest", { name: biggest.name, size: size(biggest.size) }) : t("tabs.games.empty")),
    keep: () => t("home.keep"),
  };
  return h("div", { className: "tiles" }, ["check", "games", "keep"].map((page) =>
    h("button", { type: "button", className: "tile", id: `tile-${page}`, onclick: () => app.go(page) },
      h("span", { className: "tile-name" }, icon(page), t(`tabs.${page}.name`)),
      state.full && h("strong", {}, size(total(all[page]))),
      h("span", { className: "muted" }, state.full ? words[page]() : t(`before.${page}`)))));
}

const groupName = (kind) => t(kind === "games" ? "tabs.games.name" : `kinds.${kind}.name`);

function grew() {
  if (!state.grew) return null;
  const { since, drives, grew: groups } = state.grew;
  return h("section", { className: "grew" },
    h("h2", {}, t("grew.title", { date: date(since) })),
    drives.map((d) => h("p", {}, t(d.by < 0 ? "grew.less" : "grew.more", { drive: d.name, size: size(Math.abs(d.by)) }))),
    h("p", {}, groups.length ? [t("grew.most"), " ", groups.map((g) => `${groupName(g.name)} +${size(g.by)}`).join(", ")] : t("grew.nothing")));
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
      updateNote(),
      problemLine(state.problem),
      state.drives.length === 0 ? state.problem === null && h("p", { className: "problem", role: "alert" }, t("problems.noDrives"))
        : state.full ? splitDrives(r) : plainDrives(state.drives),
      !r && !state.job && ways(),
      tiles(all),
      grew(),
      state.full && h("p", { className: "muted" }, t("app.footnote", { files: count(r.scannedFiles), time: seconds(r.seconds) }),
        r.unreadable > 0 && ` ${t("app.unreadable", { folders: count(r.unreadable) })}`)),
  ];
}
