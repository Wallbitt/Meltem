// Moves a game to another drive. Steam does that itself. For the others Meltem copies the game, compares the copy and
// only then removes the old one.

import * as api from "./api.js";
import { fullCheck } from "./checking.js";
import { button, h } from "./dom.js";
import { driveName } from "./drives.js";
import { forgetResized, mayShrink, whyNot } from "./estimates.js";
import * as history from "./history.js";
import { size, t } from "./i18n.js";
import { isOn } from "./plan.js";
import { problemText, reportFor } from "./problems.js";
import { app, setReport, state } from "./store.js";
import { openWindow } from "./window.js";

/** What has to stay free on the other drive, or that's the next one that's full. */
const KEEP_FREE = 10 * 2 ** 30;
const REPORT_FROM = 2 ** 20;
/** Reasons that are the same as for making a game smaller. */
const SAME_WHY = ["open", "changed", "rights"];

const label = (d) => (d.label ? `${driveName(d)} (${d.label})` : driveName(d));
const driveOf = (game) => state.report.drives.find((d) => isOn(d, game.path));
/** A copy is at its full size. */
const fullSize = (game) => game.size + game.saved;
const drivesFor = (game) => state.report.drives.filter((d) => !isOn(d, game.path) && d.free - fullSize(game) >= KEEP_FREE);

/** No launcher knows it. Nothing could repair it, so the window warns about that. */
const isLoose = (game) => game.launcher === "folder";

/** The button for a game, or null if there's no other drive. If the game has to stay, the window says why. */
export function moveButton(game) {
  if (state.report.drives.every((d) => isOn(d, game.path)) || !driveOf(game)) return null;
  const id = `move-${game.id}`;
  return button(t("moving.button"), async () => {
    await (staysFor(game) ? sayWhy(game) : askAndMove(game));
    app.redraw(id);
  }, { id, "aria-label": t("moving.named", { name: game.name }) });
}

/** Why it can't even start, or null. The engine looks again more closely. */
function staysFor(game) {
  // Steam moves its own games, so only the room matters.
  if (game.launcher !== "steam") {
    if (state.leftByMove) return "unfinished";
    // The launchers whose games may get smaller are the ones that don't mind this either.
    if (whyNot(game, state.report) === "antiCheat") return "antiCheat";
    if (!isLoose(game) && !mayShrink(game)) return "notThis";
  }
  return drivesFor(game).length ? null : "noRoom";
}

function sayWhy(game) {
  const { fill, title, close, closed } = openWindow();
  const why = staysFor(game);
  const missing = (d) => t("moving.missing", { drive: label(d), free: size(d.free), missing: size(fullSize(game) + KEEP_FREE - d.free) });
  const heading = title(t("moving.stays", { name: game.name }));
  fill(heading,
    why === "noRoom"
      ? [h("p", {}, t("moving.tight", { size: size(fullSize(game)), keep: size(KEEP_FREE) })), h("ul", { className: "stayed" }, state.report.drives.filter((d) => !isOn(d, game.path)).map((d) => h("li", {}, missing(d))))]
      : h("p", {}, t(`moving.why.${why}`)),
    h("div", { className: "buttons" }, button(t("app.close"), () => close(), { className: "primary" })));
  heading.focus();
  return closed;
}

function askAndMove(game) {
  const { name } = game;
  const { report } = state;
  const from = driveOf(game);
  const drives = drivesFor(game);
  const launcher = t(`launchers.${game.launcher}`);
  let to = drives.reduce((most, d) => (d.free > most.free ? d : most));
  let isWorking = false;
  const { fill, title, close, closed } = openWindow({ mayClose: () => !isWorking });
  const closeButton = () => button(t("app.close"), () => close(), { className: "primary" });

  /** How full both drives are now and would be then. */
  const after = h("ul", { className: "after" });
  const where = () => driveName(to);
  const careful = h("p", { className: "muted" });
  const steamTo = h("li", {});
  function show() {
    const free = (bytes) => t("moving.free", { size: size(bytes) });
    after.replaceChildren(...[[from, game.size], [to, -fullSize(game)]].map(([d, change]) => h("li", {},
      h("span", {}, label(d)), h("span", {}, free(d.free)), h("span", { role: "img", "aria-label": t("moving.after") }, "→"), h("strong", {}, free(d.free + change)))));
    careful.replaceChildren(t("moving.careful", { drive: where() }), game.saved >= REPORT_FROM ? ` ${t("moving.full", { drive: where(), size: size(fullSize(game)) })}` : "");
    steamTo.textContent = t("moving.steamThree", { drive: where() });
  }

  function ask() {
    const isSteam = game.launcher === "steam";
    const heading = title(t("moving.title", { name }));
    const step = (key, values) => h("li", {}, t(`moving.${key}`, values));
    show();
    fill(
      heading,
      drives.length > 1 && h("fieldset", { className: "segments" }, h("legend", {}, t("moving.where")), h("div", { className: "options" },
        drives.map((d) => h("label", {}, h("input", { type: "radio", name: "to", checked: d === to, onchange: () => { to = d; show(); } }), h("span", {}, label(d)))))),
      after,
      isSteam && h("p", {}, t("moving.steam")),
      h("ol", {}, isSteam
        ? [step("steamOne"), step("steamTwo", { drive: driveName(from), name }), steamTo]
        : [step("one"), step("two"), isLoose(game) ? step("threeLoose") : step("three", { launcher })]),
      !isSteam && careful,
      isLoose(game) && h("p", {}, h("strong", {}, t("moving.loose")), " ", t("moving.looseText")),
      h("div", { className: "buttons" }, button(t("moving.no"), () => close()),
        isSteam ? button(t("moving.steamGo"), openSteam, { className: "primary" }) : button(t("moving.yes"), run, { className: "primary" })),
    );
    heading.focus();
  }

  async function openSteam() {
    try {
      await api.open("steam");
    } catch (problem) {
      return failed(problem);
    }
    const heading = title(t("moving.steamDone"));
    const again = button(t("app.again"), () => { close(); fullCheck(); }, { className: "primary" });
    fill(heading, h("p", {}, t("moving.steamDoneText")), h("div", { className: "buttons" }, button(t("app.close"), () => close()), again));
    heading.focus();
  }

  async function run() {
    isWorking = true;
    const words = t("moving.working", { name });
    const done = h("span", { className: "fill" });
    const bar = h("div", { className: "progress", role: "progressbar", "aria-label": words, "aria-valuemin": "0", "aria-valuemax": "100", "aria-valuenow": "0" }, done);
    const soFar = h("p", { className: "muted counter" }, "\u00a0");
    const note = h("p", { className: "muted", role: "status" }, t("smaller.keepClosed"));
    const stop = button(t("app.stop"), () => {
      stop.disabled = true;
      stop.textContent = t("app.stopping");
      note.textContent = t("moving.stopping");
      api.cancel();
    });
    fill(title(words), bar, soFar, note, h("div", { className: "buttons" }, stop));
    stop.focus();
    const timer = setInterval(async () => {
      const now = await api.progress().catch(() => null);
      if (!now?.total || !isWorking) return;
      // Every byte counts twice: once for copying it and once for comparing it.
      const all = now.total / 2;
      const part = Math.min(100, Math.round((now.bytes / now.total) * 100));
      done.style.width = `${part}%`;
      bar.setAttribute("aria-valuenow", String(part));
      const isCopying = now.bytes < all;
      const isCompared = now.bytes >= now.total;
      soFar.textContent = isCompared ? t("moving.switching") : t(isCopying ? "moving.copying" : "moving.comparing", { done: size(isCopying ? now.bytes : now.bytes - all), all: size(all) });
      // From here on it only takes a moment, and stopping would undo everything.
      if (isCompared) stop.disabled = true;
    }, 200);
    try {
      const { result, report: next } = await api.moveGame(game.id, report.drives.indexOf(to), report);
      setReport(next);
      if (result.refused || result.isStopped) {
        if (result.refused === "astray") await lookForLeft();
        stays(result);
      } else {
        forgetResized(game);
        history.remember(next, { cleared: true });
        if (result.left > 0) await lookForLeft();
        moved(result, next);
      }
    } catch (problem) {
      failed(problem);
    } finally {
      clearInterval(timer);
      isWorking = false;
    }
  }

  function stays({ refused }) {
    const heading = title(refused === "astray" ? t("problems.title") : t("moving.stays", { name }));
    const why = SAME_WHY.includes(refused) ? `smaller.why.${refused}` : `moving.why.${refused}`;
    // What went wrong is in the error report then.
    const isWrong = ["failed", "astray"].includes(refused);
    fill(heading, h("p", {}, t(refused ? why : "moving.staysText")), h("div", { className: "buttons" }, isWrong && reportFor("failed", close), closeButton()));
    heading.focus();
  }

  function moved({ left }, next) {
    const { free } = next.drives.find((d) => d.path === from.path);
    const heading = title(t("moving.done", { name, drive: where() }));
    fill(
      heading,
      free > from.free && h("p", { className: "gain" }, t("moving.gain", { drive: driveName(from), size: size(free), more: size(free - from.free) })),
      left > 0 && h("p", {}, t("moving.left", { size: size(left) })),
      h("p", {}, isLoose(game) ? t("moving.startLoose") : t("moving.start", { launcher })),
      h("div", { className: "buttons" }, closeButton()),
    );
    heading.focus();
  }

  function failed(problem) {
    fill(title(t("problems.title")), h("p", {}, problemText(problem)), h("div", { className: "buttons" }, reportFor(problem, close), closeButton()));
  }

  ask();
  return closed;
}

// ---- What a move left behind, on the first page

/** Asks whether there's something. It also puts back a game that couldn't be put back before. */
export async function lookForLeft() {
  state.leftByMove = await api.leftByMove().catch(() => state.leftByMove);
}

export function leftNote() {
  const left = state.leftByMove;
  if (!left) return null;
  const words = left.isAstray ? "astray" : left.isMoved ? "old" : "unfinished";
  const go = button(t(left.isAstray ? "moving.again" : "moving.tidy"), async () => {
    go.disabled = true;
    try {
      if (left.isAstray) await lookForLeft();
      else {
        const { left: rest, report } = await api.tidyMove();
        if (report) setReport(report);
        await lookForLeft();
        if (state.leftByMove) state.leftByMove.rest = rest;
      }
      state.problem = null;
    } catch (problem) {
      state.problem = problem;
    }
    app.redraw("move-left");
  }, { id: "move-left" });
  return h("section", { className: "news", "aria-label": t("moving.button") },
    h("div", {}, h("p", { role: "status" }, t(`moving.${words}`, { name: left.name, size: size(left.size) })), left.rest > 0 && h("p", {}, t("moving.notYet", { size: size(left.rest) }))),
    h("div", { className: "buttons" }, go));
}
