// Says what went wrong, and shows the error report. It's only ever copied by the person.

import * as api from "./api.js";
import { button, h } from "./dom.js";
import { t } from "./i18n.js";
import { say, state } from "./store.js";
import { openWindow } from "./window.js";

const KNOWN = ["busy", "failed", "notListed", "gone", "noProgram", "offline", "badUpdate"];
/** These end up in the error report. */
const WRITTEN_DOWN = ["failed", "badUpdate"];
/** One mistake can come back with every movement of the mouse. */
const MOST = 20;

const nameOf = (problem) => (KNOWN.includes(problem) ? problem : "failed");
export const problemText = (problem) => t(`problems.${nameOf(problem)}`);

/** The button for the error report, for problems that are in it. `before` runs first. */
export const reportFor = (problem, before = () => {}) =>
  WRITTEN_DOWN.includes(nameOf(problem)) && button(t("report.button"), () => { before(); showReport(); });

/** Says what went wrong, if anything did. */
export const problemLine = (problem) => problem !== null && h("div", { className: "problem with-button" },
  h("p", { role: "alert" }, problemText(problem)), reportFor(problem));

/** Shows everything in the report, to copy or delete. Resolves when it's closed again. */
export async function showReport() {
  const { fill, title, close, closed } = openWindow();
  const heading = title(t("report.title"));
  const shut = button(t("app.close"), () => close());
  const text = (await api.errorReport().catch(() => "")).trim();
  if (!text) {
    fill(heading, h("p", {}, t("report.none")), h("div", { className: "buttons" }, shut));
    heading.focus();
    return closed;
  }
  const box = h("pre", { className: "report scroll", tabIndex: 0, lang: "en", "aria-label": t("report.title") }, text);
  const copy = button(t("report.copy"), async () => {
    try {
      await navigator.clipboard.writeText(text);
      copy.textContent = t("summary.done");
      say(t("summary.done"));
    } catch {
      // Selected, so Ctrl+C does the rest.
      getSelection().selectAllChildren(box);
      box.focus();
    }
  }, { className: "primary" });
  const remove = button(t("report.delete"), async () => {
    try {
      await api.deleteErrorReport();
      fill(title(t("report.deleted")), h("div", { className: "buttons" }, shut));
      shut.focus();
    } catch (problem) {
      remove.replaceWith(h("p", { className: "problem", role: "alert" }, problemText(problem)));
    }
  });
  fill(heading, h("p", {}, t("report.text")), box, h("div", { className: "buttons" }, remove, shut, copy));
  // The newest is at the end.
  box.scrollTop = box.scrollHeight;
  heading.focus();
  return closed;
}

/** Writes down errors in the screens. The Rust side takes names and folders out. */
export function setUpProblems() {
  let left = MOST;
  const note = (error) => {
    // Problems from the Rust side are plain words, and it wrote them down itself.
    if (typeof error === "string" || left-- <= 0) return;
    const words = `${error?.name ?? "Error"}: ${error?.message ?? ""}`;
    const stack = error?.stack ?? "";
    api.noteError(`${stack.startsWith(words) ? stack : `${words}\n${stack}`}\nPage: ${state.page}`).catch(() => {});
  };
  // A box that changes size while being measured isn't a mistake, but browsers report it like one.
  window.addEventListener("error", (event) => event.error && note(event.error));
  window.addEventListener("unhandledrejection", (event) => note(event.reason));
}
