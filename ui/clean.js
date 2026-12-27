// Everything Meltem can clear, to choose from: whole kinds of things, or one by one.

import * as api from "./api.js";
import { fullCheck, quickClean } from "./checking.js";
import { askAndClear, nameOf, problemLine } from "./clearing.js";
import { button, h, icon } from "./dom.js";
import * as history from "./history.js";
import { rich, size, t } from "./i18n.js";
import { act, details, row } from "./lists.js";
import * as settings from "./settings.js";
import { app, lists, say, setReport, state, total } from "./store.js";

const upper = (text) => text.replace(/^./u, (c) => c.toLocaleUpperCase());

/** What it is, whether it can go, and what happens then. */
function about(kind) {
  const after = rich(`kinds.${kind}.after`);
  if (typeof after[0] === "string") after[0] = upper(after[0]);
  return h("div", { className: "answers" },
    h("div", {}, h("h3", {}, t("clean.what")), h("p", {}, rich(`kinds.${kind}.what`))),
    h("div", {}, h("h3", {}, t("clean.can")), h("p", { className: "yes" }, icon("yes"), t("clean.yes"))),
    h("div", {}, h("h3", {}, t("clean.after")), h("p", {}, after)));
}

/** One kind of thing with its tick box, and what's in it. `changed` runs after every tick. */
function group({ kind, items }, changed) {
  const name = t(`kinds.${kind}.name`);
  const amount = h("strong", { className: "row-size" });
  const single = items.length === 1;
  const boxes = items.map((f) => h("input", { type: "checkbox", id: `tick-${f.id}`, "aria-label": t("list.tick", { name: `${name}, ${nameOf(f)}, ${size(f.size)}` }), onchange: (event) => {
    settings.choose([f], event.target.checked);
    changed();
  } }));
  const all = h("input", { type: "checkbox", id: `kind-${kind}`, className: "kind-box", "aria-label": t("list.tick", { name: `${name}, ${size(total(items))}` }), onchange: () => {
    settings.choose(items, all.checked);
    changed();
  } });

  const inside = h("div", { className: "inside-group", id: `in-${kind}`, hidden: !state.open.has(kind) },
    about(kind),
    h("ul", { className: "rows" }, items.map((f, i) => row({
      box: !single && boxes[i],
      name: single ? nameOf(f) : h("label", { htmlFor: `tick-${f.id}` }, nameOf(f)),
      amount: f.size,
      notes: f.stays > 0 ? [t("list.stays", { size: size(f.stays) })] : [],
      details: details(f, nameOf(f)),
    }))));
  const opener = h("button", { type: "button", id: `open-${kind}`, className: "opener", "aria-expanded": String(!inside.hidden), "aria-controls": inside.id, onclick: () => {
    inside.hidden = !inside.hidden;
    opener.setAttribute("aria-expanded", String(!inside.hidden));
    if (inside.hidden) state.open.delete(kind);
    else state.open.add(kind);
  } }, h("span", { className: "row-name" }, name), amount, icon("open"));

  const update = () => {
    const chosen = items.filter(settings.isChosen);
    boxes.forEach((box, i) => (box.checked = settings.isChosen(items[i])));
    all.checked = chosen.length === items.length;
    all.indeterminate = chosen.length > 0 && !all.checked;
    amount.replaceChildren(size(total(all.indeterminate ? chosen : items)), all.indeterminate ? h("span", { className: "of" }, ` ${t("clean.of", { size: size(total(items)) })}`) : "");
  };
  return { update, el: h("li", { className: "kind" }, h("div", { className: "kind-head" }, all, icon(kind), opener), inside) };
}

/** What only Windows can clear, with a way there. */
const byWindows = (f) => h("li", { className: "kind" }, h("div", { className: "kind-head for-windows" }, icon(f.kind),
  h("div", {}, h("span", { className: "row-name" }, t(`kinds.${f.kind}.name`)), h("p", { className: "muted" }, `${size(f.size)}. ${t("list.byWindows")}`)),
  act(t("list.openCleanup"), () => api.open("cleanup"))));

export function clean() {
  const { clean: items, byWindows: others } = lists();
  if (!items.length) {
    return h("div", { className: "sheet" },
      h("h1", { tabIndex: -1 }, state.report ? t("clear.nothing") : t("pages.clean")),
      h("p", { className: "lead" }, t(state.report ? "clear.nothingText" : "before.clean")),
      problemLine(state.problem),
      h("ul", { className: "kinds" }, others.map(byWindows)),
      !state.full && h("div", { className: "buttons" },
        button(t("app.quick"), quickClean, { className: "primary", id: "quick" }),
        button(t("app.full"), fullCheck, { id: "full" })));
  }

  const chosen = () => items.filter(settings.isChosen);
  const kinds = [...Map.groupBy(items, (f) => f.kind)]
    .map(([kind, own]) => ({ kind, items: own }))
    .sort((a, b) => settings.startsTicked(b.kind) - settings.startsTicked(a.kind) || total(b.items) - total(a.items));
  const sum = h("strong", { className: "chosen" });
  const go = button("", async () => {
    const report = await askAndClear(state.report, chosen());
    if (report) {
      setReport(report);
      if (state.full) history.remember(report, { cleared: true });
    }
    app.redraw("clear");
    if (!document.getElementById("clear")) document.querySelector("#page h1").focus();
  }, { className: "primary", id: "clear" });

  const changed = () => {
    groups.forEach((g) => g.update());
    const amount = total(chosen());
    sum.textContent = amount ? t("clean.chosen", { size: size(amount) }) : t("clean.nothing");
    go.textContent = t("clear.yes", { size: size(amount) });
    go.disabled = !amount;
    say(sum.textContent);
  };
  const groups = kinds.map((k) => group(k, changed));
  changed();
  const pick = (name, action) => button(t(`clean.${name}`), () => { action(); changed(); }, { id: `pick-${name}` });

  return h("div", { className: "sheet" },
    h("header", { className: "page-head" },
      h("div", {}, h("h1", { tabIndex: -1 }, t("clean.title")), h("p", { className: "muted" }, t("tabs.safe.text"))),
      h("div", { className: "buttons" },
        pick("recommended", settings.chooseRecommended),
        pick("all", () => settings.choose(items, true)),
        pick("none", () => settings.choose(items, false)))),
    h("ul", { className: "kinds" }, groups.map((g) => g.el), others.map(byWindows)),
    h("div", { className: "clear-bar" }, h("div", {}, sum, h("p", { className: "muted" }, t("clean.once"))), go));
}
