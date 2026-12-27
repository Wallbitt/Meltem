// Looks for a newer version, and installs it when the person says so.

import * as api from "./api.js";
import { button, h } from "./dom.js";
import { size, t } from "./i18n.js";
import { problemText, reportFor } from "./problems.js";
import * as settings from "./settings.js";
import { app, say, state } from "./store.js";
import { openWindow } from "./window.js";

/** What's known about newer versions. */
const news = {
  /** The site that's asked. Null when this version of the app has none, and then nothing about updates shows. */
  site: null,
  /** The newer version: { version, notes }. */
  found: null,
  later: false,
  looking: false,
  /** What came out of "Check now". */
  answer: "",
};

const inView = () => ["overview", "settings"].includes(state.page);

/** Looks once when the app opens, if that's switched on. Says nothing when it doesn't work. */
export async function setUpUpdates() {
  news.site = await api.updatesFrom().catch(() => null);
  if (!news.site) return;
  if (settings.get("updates") === "on") news.found = await api.lookForUpdate().catch(() => null);
  if (inView()) app.redraw();
  if (news.found) say(t("updates.available", { version: news.found.version }));
}

async function checkNow() {
  news.looking = true;
  news.answer = t("updates.looking");
  app.redraw("check-now");
  try {
    news.found = await api.lookForUpdate();
    news.later = false;
    news.answer = news.found ? "" : t("updates.newest");
  } catch (problem) {
    news.answer = problemText(problem);
  }
  news.looking = false;
  // Somebody may have gone to the first page in the meantime, where the note is.
  if (inView()) app.redraw(state.page === "settings" ? "check-now" : undefined);
  say(news.found ? t("updates.available", { version: news.found.version }) : news.answer);
}

/** The buttons belong to `place`, so the focus comes back to the right one. */
const updateButton = (place) => button(t("updates.update"), update, { id: `update-${place}`, className: "primary", disabled: state.job !== null });

const whatsNew = () => news.found.notes && h("p", { className: "notes", lang: "en" }, news.found.notes);

/** The note on the first page. */
export function updateNote() {
  if (!news.found || news.later) return null;
  return h("section", { className: "news", "aria-labelledby": "news-title" },
    h("div", {}, h("h2", { id: "news-title" }, t("updates.available", { version: news.found.version })), whatsNew()),
    h("div", { className: "buttons" }, updateButton("note"), button(t("updates.later"), () => { news.later = true; app.go("overview"); })));
}

/** The part in the settings. */
export function updateSettings() {
  if (!news.site) return null;
  const onchange = (event) => settings.set("updates", event.target.checked ? "on" : "off");
  return [
    h("label", { className: "option" }, h("input", { type: "checkbox", id: "updates", checked: settings.get("updates") === "on", onchange, "aria-describedby": "updates-text" }), h("span", {}, t("updates.auto"))),
    h("p", { className: "muted under", id: "updates-text" }, t("updates.text", { site: news.site })),
    news.found && h("div", {}, h("h3", {}, t("updates.available", { version: news.found.version })), whatsNew()),
    h("p", { className: "with-button" }, news.found && updateButton("settings"),
      button(t("updates.now"), checkNow, { id: "check-now", disabled: news.looking }), h("span", { className: "muted" }, news.answer)),
  ];
}

async function update() {
  let working = true;
  const { fill, title, close, closed } = openWindow({ mayClose: () => !working });
  const soFar = h("p", { className: "muted counter" }, t("updates.soFar", { size: size(0) }));
  let stopped = false;
  const stop = button(t("app.stop"), () => {
    stopped = stop.disabled = true;
    stop.textContent = t("app.stopping");
    api.cancel();
  });
  fill(title(t("updates.working")), h("p", {}, t("updates.restart")),
    h("div", { className: "progress unsure", role: "progressbar", "aria-label": t("updates.working") }, h("span", { className: "fill" })),
    soFar, h("div", { className: "buttons" }, stop));
  stop.focus();
  const timer = setInterval(async () => {
    const now = await api.progress().catch(() => null);
    if (now) soFar.textContent = t("updates.soFar", { size: size(now.bytes) });
  }, 150);
  const shut = button(t("app.close"), () => close());
  try {
    const isInstalling = await api.installUpdate();
    if (!isInstalling || stopped) close();
    else fill(title(t("updates.installing")), h("p", {}, t("updates.restart")), h("div", { className: "buttons" }, shut));
  } catch (problem) {
    fill(title(t("problems.title")), h("p", { role: "alert" }, problemText(problem)), h("div", { className: "buttons" }, reportFor(problem, close), shut));
    shut.focus();
  } finally {
    clearInterval(timer);
    working = false;
  }
  return closed;
}
