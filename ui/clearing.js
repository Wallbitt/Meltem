// The window that asks before clearing, shows progress, and says honestly what happened.

import { amount } from "./amount.js";
import * as api from "./api.js";
import { button, h, icon } from "./dom.js";
import { has, size, t } from "./i18n.js";
import { driveName } from "./drives.js";
import { logo } from "./scene.js";
import { total } from "./store.js";

const REPORT_FROM = 2 ** 20;

/** Some names are the same on every PC and get translated. The rest are the folder's own. */
export const nameOf = (f) =>
  ["personal", "tempFiles", "crashReports", "programs"].includes(f.kind) && has(`names.${f.name}`) ? t(`names.${f.name}`) : f.name;
const fullNameOf = (f) =>
  ["tempFiles", "crashReports"].includes(f.kind) ? t(`kinds.${f.kind}.name`) : `${nameOf(f)} (${t(`kinds.${f.kind}.name`)})`;

/** What's chosen of one kind. Names what goes if that's only a part of it. */
const namesOf = (items, most = 4) => {
  const names = items.flatMap((f) => {
    const isPart = f.pieces.length < f.whole;
    if (isPart) return f.pieces.map((p) => p.name).filter(Boolean);
    return nameOf(f) === t("names.you") ? [] : [nameOf(f)];
  });
  return [...names.slice(0, most), names.length > most && "…"].filter(Boolean).join(", ");
};

/** Asks about `findings` from `report`. Resolves to the new report, or null if nothing was cleared. */
export function askAndClear(report, findings) {
  const dialog = h("dialog", { className: "window", "aria-labelledby": "window-title", "aria-modal": "true" });
  const shade = h("div", { className: "shade" });
  const behind = document.getElementById("app");
  let result = null;
  let working = false;
  let finish;
  const closed = new Promise((resolve) => (finish = resolve));

  // Not showModal(): that would also switch off the buttons that minimise and close the app.
  const onEscape = (event) => event.key === "Escape" && !working && close();
  const close = () => {
    window.removeEventListener("keydown", onEscape);
    behind.inert = false;
    shade.remove();
    dialog.remove();
    finish(result);
  };
  const fill = (...content) => dialog.replaceChildren(...h("div", {}, ...content).childNodes);
  const title = (...text) => h("h2", { id: "window-title", tabIndex: -1 }, ...text);

  function ask() {
    const kinds = [...Map.groupBy(findings, (f) => f.kind)].sort(([, a], [, b]) => total(b) - total(a));
    const amount = size(total(findings));
    const no = button(t("clear.no"), close);
    fill(
      title(t("clear.title", { size: amount })),
      h("ul", { className: "choices" }, kinds.map(([kind, items]) => h("li", {},
        icon(kind),
        h("div", {}, h("strong", {}, t(`kinds.${kind}.name`)),
          h("p", { className: "muted" }, namesOf(items))),
        h("strong", { className: "row-size" }, size(total(items)))))),
      h("p", {}, t("clear.yours"), " ", t("clear.forever")),
      h("div", { className: "buttons" }, no, button(t("clear.yes", { size: amount }), () => run(findings), { className: "primary" })),
    );
    no.focus();
  }

  async function run(chosen) {
    working = true;
    const all = total(chosen);
    const done = h("span", { className: "fill" });
    const soFar = h("p", { className: "muted counter" }, t("clear.soFar", { size: size(0) }));
    const bar = h("div", { className: "progress", role: "progressbar", "aria-label": t("clear.working"), "aria-valuemin": "0", "aria-valuemax": "100", "aria-valuenow": "0" }, done);
    let stopped = false;
    const stop = button(t("app.stop"), () => {
      stopped = stop.disabled = true;
      stop.textContent = t("app.stopping");
      api.cancel();
    });
    fill(title(t("clear.working")), bar, soFar, h("div", { className: "buttons" }, stop));
    stop.focus();
    const timer = setInterval(async () => {
      const now = await api.progress().catch(() => null);
      if (!now) return;
      const part = Math.min(100, Math.round((now.bytes / all) * 100));
      done.style.width = `${part}%`;
      bar.setAttribute("aria-valuenow", String(part));
      soFar.textContent = t("clear.soFar", { size: size(now.bytes) });
    }, 150);

    try {
      const outcome = await api.clear(chosen, report);
      result = outcome.report;
      finished(outcome, chosen, stopped);
    } catch (problem) {
      failed(problem);
    } finally {
      clearInterval(timer);
      working = false;
    }
  }

  function finished({ results, report: after }, chosen, stopped) {
    const freed = results.reduce((sum, r) => sum + r.freed, 0);
    const stayed = results.flatMap((r) => {
      const f = chosen.find((c) => c.id === r.id);
      const name = fullNameOf(f);
      if (r.refused) return [t(`clear.${r.refused}`, { name })];
      return ["inUse", "denied"].filter((why) => r[why] >= REPORT_FROM).map((why) => t(`clear.${why}`, { name, size: size(r[why]) }));
    });
    const drives = after.drives.filter((d) => chosen.some((f) => f.paths[0].startsWith(d.path)));
    const words = freed < REPORT_FROM ? "clear.doneNone" : stopped ? "clear.stopped" : "clear.done";
    // The size counts up inside the sentence, wherever the language puts it.
    const [before, rest] = t(words, { size: "\n" }).split("\n");
    const heading = rest === undefined ? title(before) : title(before, amount(freed, { grow: true }), rest);
    if (rest !== undefined) heading.setAttribute("aria-label", t(words, { size: size(freed) }));
    fill(
      freed >= REPORT_FROM && h("div", { className: "well-done" }, logo()),
      heading,
      freed >= REPORT_FROM && drives.map((d) => h("p", {}, t("clear.freeNow", { drive: driveName(d), free: size(d.free) }))),
      stayed.length > 0 && h("div", {}, h("h3", {}, t("clear.stayed")), h("ul", { className: "stayed" }, stayed.map((s) => h("li", {}, s)))),
      freed >= REPORT_FROM && h("p", { className: "muted" }, t("clear.comesBack")),
      h("div", { className: "buttons" }, button(t("app.close"), close, { className: "primary" })),
    );
    heading.focus();
  }

  function failed(problem) {
    fill(title(t("problems.title")), h("p", {}, problemText(problem)), h("div", { className: "buttons" }, button(t("app.close"), close)));
  }

  behind.inert = true;
  document.body.append(shade, dialog);
  dialog.show();
  window.addEventListener("keydown", onEscape);
  ask();
  return closed;
}

export const problemText = (problem) =>
  t(["busy", "failed", "notListed", "gone"].includes(problem) ? `problems.${problem}` : "problems.failed");

/** Says what went wrong, if anything did. */
export const problemLine = (problem) => problem !== null && h("p", { className: "problem", role: "alert" }, problemText(problem));
