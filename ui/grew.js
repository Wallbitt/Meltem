// "What grew": names what took up more space since an earlier check, with something to do about it.

import * as api from "./api.js";
import { fullCheck } from "./checking.js";
import { nameOf } from "./clearing.js";
import { act } from "./details.js";
import { button, h } from "./dom.js";
import { freeSpace } from "./free-space.js";
import { driveName } from "./drives.js";
import * as history from "./history.js";
import { date, size, t, when } from "./i18n.js";
import { picture } from "./icons.js";
import { firstFew, rowAction } from "./lists.js";
import { foundRow } from "./map.js";
import { problemLine } from "./problems.js";
import * as settings from "./settings.js";
import { resizeButton } from "./shrinking.js";
import { app, canClear, drivesToShow, state } from "./store.js";
import { goneNote, uninstallButton } from "./uninstalling.js";

/** The earlier check that was chosen to compare with, or null for the last one. */
let since = null;

const kindName = (kind) => t({ game: "tabs.games.name", app: "apps.one" }[kind] ?? `kinds.${kind}.name`);

/** What to call a finding or game when it isn't next to others of its kind. */
export function names(change) {
  const kind = kindName(change.kind);
  const name = change.kind === "recycleBin" ? kind : nameOf(change);
  return { name: name === t("names.you") ? kind : name, kind };
}

export const driveLines = ({ drives }) => drives.map((d) =>
  h("p", {}, t(d.by < 0 ? "grew.less" : "grew.more", { drive: driveName(d), size: size(Math.abs(d.by)) })));

/** The few that grew most, for the overview. */
export function grewShort() {
  const changes = state.full && history.compare(state.report);
  if (!changes) return null;
  const most = changes.grew.slice(0, 3).map((c) => `${names(c).name} +${size(c.by)}`);
  return h("section", { className: "grew" },
    h("h2", {}, t("grew.title", { date: date(changes.since) })),
    driveLines(changes),
    h("p", {}, most.length ? [t("grew.most"), " ", most.join(", ")] : t("grew.nothing")),
    (most.length > 0 || changes.unnamed > 0) && button(t("grew.see"), () => app.go("grew"), { id: "to-grew" }));
}

/** The button that fits a game, app or finding, if there is one. */
export function actionFor({ game, program, finding }, name) {
  if (program) return uninstallButton(program);
  if (game) return resizeButton(game) ?? act(t("list.showInFolder"), () => api.show(game.path), t("list.showNamed", { name }));
  if (!finding) return null;
  return canClear(finding) && !settings.isKept(finding) ? button(t("grew.toClean"), () => app.go("clean"), { "aria-label": `${t("grew.toClean")}: ${name}` }) : rowAction(finding, name);
}

function changeRow(change, biggest, since) {
  const { name, kind } = names(change);
  const game = state.report.games.find((g) => g.path.toLowerCase() === change.path);
  const wasUpdated = !change.isNew && game?.updated > since;
  const notes = [kind !== name && kind, t("grew.now", { size: size(change.size) }), change.isNew && !change.isAtLeast && t("grew.new"), wasUpdated && t("grew.updated", { when: when(game.updated, state.report.finishedAt) })].filter(Boolean);
  const was = h("span", { className: "was" });
  const more = h("span", { className: "extra" });
  was.style.flexGrow = Math.max(0, change.size - change.by);
  more.style.flexGrow = change.by;
  const bar = h("div", { className: "growth", "aria-hidden": "true" }, was, more);
  bar.style.width = `${(change.size / biggest) * 100}%`;
  const item = {
    game,
    program: state.report.apps.find((a) => a.path.toLowerCase() === change.path),
    finding: state.report.findings.find((f) => f.paths[0].toLowerCase() === change.path),
  };
  const action = actionFor(item, name);
  return h("li", {},
    h("div", { className: "row-main pictured" },
      picture(item),
      h("strong", { className: "row-name" }, name),
      h("span", { className: "muted" }, notes.map((n) => h("span", { className: "note" }, n))),
      change.inside.length > 0 && h("span", { className: "muted" }, t("grew.inside", { names: change.inside.join(", ") }))),
    h("strong", { className: "row-size" }, t(change.isAtLeast ? "grew.atLeast" : "grew.by", { size: size(change.by) })),
    action && h("div", { className: "row-action" }, action),
    bar);
}

/** The answer for one check and one date, so the page doesn't jump when it's drawn again. */
let fresh = {};

/** Big new folders and files no list has, such as a film in Downloads. They're looked up on the side. */
function turnedUp(since) {
  const { report } = state;
  const el = h("article", { className: "group turned-up", hidden: true });
  const fill = () => {
    const shown = fresh.found.filter(({ steps }) => drivesToShow(report).includes(report.drives[steps[0]]));
    if (!shown.length) return;
    el.append(h("h2", {}, t("grew.fresh")), h("p", { className: "about" }, t("grew.freshWhy")), ...[firstFew(`fresh-${since}`, shown.map(foundRow))].flat());
    el.hidden = false;
  };
  if (fresh.report === report && fresh.since === since) fill();
  // Without an answer the page is still right, only shorter.
  else api.newSince(since, report).then(({ found }) => {
    if (!el.isConnected) return;
    fresh = { report, since, found };
    fill();
  }, () => {});
  return el;
}

export function grew() {
  const head = (...rest) => h("header", { className: "page-head" }, h("div", {}, h("h1", { tabIndex: -1 }, t("grew.heading")), ...rest));
  if (!state.full) {
    return h("div", { className: "sheet" }, head(h("p", { className: "lead" }, t("grew.before"))), problemLine(state.problem),
      button(t("app.full"), fullCheck, { className: "primary", id: "full" }), freeSpace());
  }
  const dates = history.earlier(state.report);
  if (!dates.length) return h("div", { className: "sheet" }, head(h("p", { className: "lead" }, t("grew.first"))), freeSpace());
  if (!dates.includes(since)) since = null;
  const changes = history.compare(state.report, since ?? dates[0]);
  const choose = h("select", { id: "since", onchange: () => {
    since = Number(choose.value);
    app.redraw("since");
  } }, dates.map((d) => h("option", { value: String(d), selected: d === changes.since }, date(d))));
  const biggest = Math.max(...changes.grew.map((c) => c.size));
  return h("div", { className: "sheet" },
    head(h("div", { className: "lead", role: "status" }, h("p", {}, t("grew.title", { date: date(changes.since) })), driveLines(changes))),
    goneNote(),
    dates.length > 1 && h("p", { className: "compare" }, h("label", { htmlFor: "since" }, t("grew.with")), choose),
    h("article", { className: "group" },
      changes.grew.length ? firstFew(`grew-${changes.since}`, changes.grew.map((c) => changeRow(c, biggest, changes.since)), 10) : h("p", {}, t("grew.nothing")),
      changes.unnamed > 0 && h("p", { className: "muted" }, t("grew.unnamed", { size: size(changes.unnamed) }))),
    turnedUp(changes.since),
    changes.shrank.length > 0 && h("p", { className: "muted" }, t("grew.shrank"), " ",
      changes.shrank.slice(0, 5).map((c) => `${names(c).name} −${size(-c.by)}`).join(", ")),
    freeSpace());
}
