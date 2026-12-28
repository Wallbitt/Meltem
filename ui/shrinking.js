// The window that makes a game smaller without deleting it, or big again.

import * as api from "./api.js";
import { button, h } from "./dom.js";
import { mayShrink, noteResized, WORTH_IT, whyNot } from "./estimates.js";
import { add } from "./freed.js";
import * as history from "./history.js";
import { size, t } from "./i18n.js";
import { problemText, reportFor } from "./problems.js";
import { app, setReport, state } from "./store.js";
import { openWindow } from "./window.js";

const REPORT_FROM = 2 ** 20;

/** The button for a game, or null if it should stay as it is. Whatever made one smaller, it can go back. */
export function resizeButton(game) {
  // When it was tried, it said why it stays.
  if (!game.saved && state.report && ![null, "tight", "open", "changed"].includes(whyNot(game, state.report))) return null;
  if (!mayShrink(game) && (game.launcher === "folder" || !game.saved)) return null;
  const number = game.id;
  const id = `resize-${number}`;
  const [words, longer] = game.saved > 0 ? ["change", "changeNamed"] : ["button", "named"];
  return button(t(`smaller.${words}`), async () => {
    await askAndResize(game, number);
    app.redraw(id);
  }, { id, "aria-label": t(`smaller.${longer}`, { name: game.name }) });
}

export const savedNote = (game) => game.saved > 0 && t("smaller.saved", { size: size(game.saved) });

function askAndResize(game, number) {
  const { name } = game;
  const { report } = state;
  let look = null;
  let isLooking = false;
  let isWorking = false;
  let isClosed = false;
  const { fill, title, close, closed } = openWindow({ mayClose: () => !isWorking });
  const closeButton = (words = "app.close", props = {}) => button(t(words), () => close(), props);

  async function start() {
    const stop = closeButton("app.stop");
    fill(title(t("smaller.looking", { name })), h("p", {}, t("smaller.lookingText")),
      h("div", { className: "progress unsure", role: "progressbar", "aria-label": t("smaller.looking", { name }) }, h("span", { className: "fill" })),
      h("div", { className: "buttons" }, stop));
    stop.focus();
    isLooking = true;
    try {
      look = await api.lookAtGame(number, report);
      if (!isClosed) ask();
    } catch (problem) {
      if (!isClosed) failed(problem);
    } finally {
      isLooking = false;
    }
  }

  function ask() {
    const { could, saved, refused } = look;
    const isWorth = !refused && could >= look.size * WORTH_IT;
    const again = saved > 0 && button(t("smaller.big"), () => run(false));
    const leave = closeButton(isWorth ? "smaller.no" : "app.close", { className: isWorth ? "" : "primary" });
    const heading = title(t(isWorth ? "smaller.title" : saved > 0 ? "smaller.done" : refused ? "smaller.stays" : "smaller.tight", { name, size: size(saved) }));
    fill(
      heading,
      isWorth && [
        h("p", { className: "gain" }, t("smaller.could", { size: size(could) })),
        h("p", {}, t("smaller.how")),
        h("p", { className: "muted" }, t("smaller.careful")),
      ],
      !isWorth && !refused && h("p", {}, t(saved > 0 ? "smaller.trouble" : "smaller.tightText")),
      refused && h("p", {}, t(`smaller.why.${refused}`)),
      h("div", { className: "buttons" }, leave, again, isWorth && button(t("smaller.yes"), () => run(true), { className: "primary" })),
    );
    heading.focus();
  }

  async function run(smaller) {
    isWorking = true;
    const words = t(smaller ? "smaller.working" : "smaller.workingBig", { name });
    const done = h("span", { className: "fill" });
    const soFar = h("p", { className: "muted counter" }, "\u00a0");
    const bar = h("div", { className: "progress", role: "progressbar", "aria-label": words, "aria-valuemin": "0", "aria-valuemax": "100", "aria-valuenow": "0" }, done);
    let isStopped = false;
    const stop = button(t("app.stop"), () => {
      isStopped = stop.disabled = true;
      stop.textContent = t("app.stopping");
      note.textContent = t("smaller.stopping");
      api.cancel();
    });
    const note = h("p", { className: "muted", role: "status" }, t("smaller.keepClosed"));
    fill(title(words), bar, soFar, note, h("div", { className: "buttons" }, stop));
    stop.focus();
    const timer = setInterval(async () => {
      const now = await api.progress().catch(() => null);
      if (!now?.total) return;
      const part = Math.min(100, Math.round((now.bytes / now.total) * 100));
      done.style.width = `${part}%`;
      bar.setAttribute("aria-valuenow", String(part));
      soFar.textContent = t("smaller.soFar", { done: size(now.bytes), all: size(now.total) });
    }, 200);
    try {
      const outcome = await api.resizeGame(number, smaller, report);
      setReport(outcome.report);
      history.remember(outcome.report, { cleared: true });
      add("smaller", outcome.result.saved - outcome.result.before);
      noteResized(game, outcome.result, outcome.report, { smaller, isStopped });
      finished(outcome.result, smaller);
    } catch (problem) {
      failed(problem);
    } finally {
      clearInterval(timer);
      isWorking = false;
    }
  }

  function finished(result, smaller) {
    const { saved, before, refused } = result;
    const isDone = smaller ? saved > before : saved < before;
    const words = saved >= REPORT_FROM ? (isDone || !refused ? "smaller.done" : "smaller.stays") : smaller ? "smaller.stays" : "smaller.doneBig";
    const heading = title(t(words, { name, size: size(saved) }));
    const skipped = ["inUse", "denied", "noRoom", "failed"].filter((why) => result[why] >= REPORT_FROM);
    fill(
      heading,
      refused && h("p", {}, t(`smaller.why.${refused}`)),
      skipped.length > 0 && h("div", {}, h("h3", {}, t("smaller.skipped")), h("ul", { className: "stayed" }, skipped.map((why) => h("li", {}, t(`smaller.${why}`, { size: size(result[why]) }))))),
      smaller && isDone && h("p", {}, t("smaller.trouble")),
      h("div", { className: "buttons" }, closeButton("app.close", { className: "primary" })),
    );
    heading.focus();
  }

  function failed(problem) {
    fill(title(t("problems.title")), h("p", {}, problemText(problem)), h("div", { className: "buttons" }, reportFor(problem, close), closeButton()));
  }

  start();
  return closed.then(() => {
    isClosed = true;
    if (isLooking) api.cancel();
  });
}
