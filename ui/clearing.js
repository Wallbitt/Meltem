// The window that asks before clearing, shows progress, and says honestly what happened.

import * as api from "./api.js";
import { button, h } from "./dom.js";
import { has, rich, size, t } from "./i18n.js";
import { driveName } from "./drives.js";

const total = (list) => list.reduce((sum, f) => sum + f.size, 0);

/** Clearing these has a cost most people would notice, so quick clean leaves them unticked. */
const UNTICKED = ["shaderCache", "packageCache"];
const REPORT_FROM = 2 ** 20;

/** Some names are the same on every PC and get translated. The rest are the folder's own. */
export const nameOf = (f) =>
  ["personal", "tempFiles", "crashReports", "programs"].includes(f.kind) && has(`names.${f.name}`) ? t(`names.${f.name}`) : f.name;
const fullNameOf = (f) =>
  ["tempFiles", "crashReports"].includes(f.kind) ? t(`kinds.${f.kind}.name`) : `${nameOf(f)} (${t(`kinds.${f.kind}.name`)})`;

/** Asks about `findings` from `report`. Resolves to the new report, or null if nothing was cleared. */
export function askAndClear(report, findings, { quick = false } = {}) {
  const dialog = h("dialog", { className: "window", "aria-labelledby": "window-title" });
  let result = null;
  let working = false;
  let finish;
  const closed = new Promise((resolve) => (finish = resolve));

  dialog.addEventListener("cancel", (event) => working && event.preventDefault());
  dialog.addEventListener("close", () => {
    dialog.remove();
    finish(result);
  });
  const close = () => dialog.close();
  const fill = (...content) => dialog.replaceChildren(...h("div", {}, ...content).childNodes);
  const title = (text) => h("h2", { id: "window-title", tabIndex: -1 }, text);

  function ask() {
    const kinds = [...Map.groupBy(findings, (f) => f.kind)]
      .map(([kind, items]) => ({ kind, items, ticked: !quick || !UNTICKED.includes(kind) }))
      .sort((a, b) => b.ticked - a.ticked || total(b.items) - total(a.items));
    const chosen = () => kinds.filter((k) => k.ticked).flatMap((k) => k.items);

    const heading = title("");
    const go = button("", () => run(chosen()), { className: "primary" });
    const update = () => {
      const amount = total(chosen());
      heading.textContent = amount ? t("clear.title", { size: size(amount) }) : t("clear.pick");
      go.textContent = t("clear.yes", { size: size(amount) });
      go.disabled = !amount;
    };
    update();

    const rows = kinds.map((k, i) => {
      const words = [
        h("span", { className: "choice-name" }, h("strong", {}, t(`kinds.${k.kind}.name`)), h("strong", {}, size(total(k.items)))),
        h("span", { className: "muted" }, t(`kinds.${k.kind}.after`).replace(/^./u, (c) => c.toLocaleUpperCase())),
      ];
      if (!quick) return h("li", { className: "choice" }, h("div", { className: "choice-text" }, words, h("span", { className: "muted" }, k.items.map(nameOf).filter((n) => n !== t("names.you")).join(", "))));
      const box = h("input", { type: "checkbox", id: `choice-${i}`, checked: k.ticked, onchange: () => { k.ticked = box.checked; update(); } });
      return h("li", { className: "choice" }, box, h("label", { className: "choice-text", htmlFor: box.id }, words));
    });
    const no = button(t("clear.no"), close);
    fill(
      heading,
      h("ul", { className: "choices" }, rows),
      h("p", {}, t("clear.yours"), " ", rich("clear.forever")),
      h("div", { className: "buttons" }, no, go),
    );
    no.focus();
  }

  async function run(chosen) {
    working = true;
    const amount = total(chosen);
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
      const part = Math.min(100, Math.round((now.bytes / amount) * 100));
      done.style.width = `${part}%`;
      bar.setAttribute("aria-valuenow", String(part));
      soFar.textContent = t("clear.soFar", { size: size(now.bytes) });
    }, 150);

    try {
      const outcome = await api.clear(chosen.map((f) => f.id), report);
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
    const heading = title(t(words, { size: size(freed) }));
    fill(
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

  document.body.append(dialog);
  dialog.showModal();
  if (findings.length) ask();
  else {
    fill(title(t("clear.nothing")), h("p", {}, t("clear.nothingText")), h("div", { className: "buttons" }, button(t("app.close"), close, { className: "primary" })));
  }
  return closed;
}

export const problemText = (problem) =>
  t(["busy", "failed", "notListed", "gone"].includes(problem) ? `problems.${problem}` : "problems.failed");
