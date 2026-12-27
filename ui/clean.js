// Everything Meltem can clear, to choose from: whole kinds of things, or one by one.

import * as api from "./api.js";
import { fullCheck, quickClean } from "./checking.js";
import { clearThem, fullNameOf, nameOf } from "./clearing.js";
import { about, act, details, inTheApp, whatIsPlain, whatItemIs, windowsOnly } from "./details.js";
import { button, h, icon } from "./dom.js";
import { add } from "./freed.js";
import * as history from "./history.js";
import { size, t, when } from "./i18n.js";
import { mayHaveOne, picture } from "./icons.js";
import { firstFew, row } from "./lists.js";
import { problemLine } from "./problems.js";
import * as settings from "./settings.js";
import { app, lists, say, setReport, state, total } from "./store.js";
import { close as closeTip, explain, explained } from "./tips.js";

/** A tick box, and its words that can be pointed at for an explanation. */
function tick(id, name, { label, what, onchange }) {
  const box = h("input", { type: "checkbox", id, "aria-label": t("list.tick", { name: label }), onchange: () => onchange(box.checked) });
  const words = h("label", { htmlFor: id }, what ? h("span", { className: "term" }, name) : name);
  // The box for the keyboard, the words for the mouse.
  if (what) [box, words].forEach((el) => explain(el, () => what));
  return { box, words };
}

/** What can be ticked inside one finding: things in the temporary folder, crash reports, or people in a browser. */
function pieces(f, name, changed) {
  const now = state.report.finishedAt;
  const all = f.pieces.map((piece) => {
    const words = piece.name || t(f.kind === "browserCache" ? "list.shared" : "list.small");
    const { box, words: label } = tick(`tick-${f.id}-${piece.id}`, words, {
      label: `${name}, ${words}, ${size(piece.size)}`,
      onchange: (on) => { settings.choosePiece(f, piece, on); changed(); },
    });
    const notes = f.kind === "browserCache" ? [] : [t("list.changed", { when: when(piece.touched, now) })];
    return { box, piece, el: row({ box, name: label, amount: piece.size, notes }) };
  });
  return {
    update: () => all.forEach(({ box, piece }) => (box.checked = settings.isChosen(f, piece))),
    el: h("li", { className: "pieces" }, firstFew(`pieces-${f.id}`, all.map((p) => p.el))),
  };
}

/** One kind of thing with its tick box, and what's in it. `changed` runs after every tick. */
function group({ kind, items }, changed) {
  const name = t(`kinds.${kind}.name`);
  const amount = h("strong", { className: "row-size" });
  const single = items.length === 1;
  const lines = items.map((f) => {
    const what = whatItemIs(f);
    const { box, words } = tick(`tick-${f.id}`, nameOf(f), {
      label: `${name}, ${nameOf(f)}, ${size(f.size)}`,
      what,
      onchange: (on) => { settings.choose([f], on); changed(); },
    });
    const more = f.pieces.length > 1 ? pieces(f, `${name}, ${nameOf(f)}`, changed) : null;
    const el = row({
      box: !single && box,
      picture: mayHaveOne(f) && picture({ finding: f }),
      name: !single ? words : what ? explained(nameOf(f), what) : nameOf(f),
      amount: f.size,
      notes: f.stays > 0 ? [t("list.stays", { size: size(f.stays) })] : [],
      details: details(f, nameOf(f), { short: true }),
    });
    return { f, box, more, el: [el, more?.el] };
  });
  const all = h("input", { type: "checkbox", id: `kind-${kind}`, className: "kind-box", "aria-label": t("list.tick", { name: `${name}, ${size(total(items))}` }), onchange: () => {
    settings.choose(items, all.checked);
    changed();
  } });

  const inside = h("div", { className: "inside-group", id: `in-${kind}`, hidden: !state.open.has(kind) },
    about(kind, "safe"),
    h("ul", { className: "rows" }, lines.map((line) => line.el)));
  const opener = h("button", { type: "button", id: `open-${kind}`, className: "opener", "aria-expanded": String(!inside.hidden), "aria-controls": inside.id, onclick: () => {
    inside.hidden = !inside.hidden;
    // Not when the page is only drawn again.
    inside.classList.add("unfolds");
    opener.setAttribute("aria-expanded", String(!inside.hidden));
    closeTip();
    if (inside.hidden) state.open.delete(kind);
    else state.open.add(kind);
  } }, h("span", { className: "row-name" }, name), amount, icon("open"));
  // Once it's open, the same words are right below.
  explain(opener, () => inside.hidden && whatIsPlain(kind));

  /** Shows whether all, some or none of `whole` is chosen. */
  const show = (box, chosen, whole) => {
    box.checked = chosen === whole;
    box.indeterminate = chosen > 0 && chosen < whole;
  };
  const update = () => {
    const whole = total(items);
    const chosen = total(settings.picked(items));
    for (const { f, box, more } of lines) {
      show(box, total(settings.picked([f])), f.size);
      more?.update();
    }
    show(all, chosen, whole);
    amount.replaceChildren(size(chosen || whole), all.indeterminate ? h("span", { className: "of" }, ` ${t("clean.of", { size: size(whole) })}`) : "");
  };
  return { update, el: h("li", { className: "kind" }, h("div", { className: "kind-head" }, all, icon(kind), opener), inside) };
}

/** What only Windows can clear, with a way there. */
const byWindows = (f) => h("li", { className: "kind" }, h("div", { className: "kind-head for-windows" }, icon(f.kind),
  h("div", {}, h("span", { className: "row-name" }, t(`kinds.${f.kind}.name`)), h("p", { className: "muted" }, `${size(f.size)}. ${t("list.byWindows")}`)),
  act(t("list.openCleanup"), () => api.open("cleanup"))),
  h("details", {}, h("summary", { "aria-label": `${t("list.details")}: ${t(`kinds.${f.kind}.name`)}` }, t("list.details")),
    about(f.kind, "safe"), h("div", { className: "answers" }, windowsOnly(f.kind))));

/** What to press in the browser, and what that gave back. It also looks when somebody comes back from there. */
function inBrowser(f) {
  const outcome = h("p", { role: "status" });
  let looking = false;
  const look = async (asked) => {
    if (looking || state.job) return;
    looking = true;
    try {
      const { freed, report } = await api.lookAgain(f, state.report);
      setReport(report);
      add("cleared", freed);
      if (freed && state.full) history.remember(report, { cleared: true });
      if (freed) outcome.textContent = t("protected.gaveBack", { name: f.name, size: size(freed) });
      else if (asked) outcome.textContent = t("protected.nothingYet", { name: f.name });
      const isDone = !report.findings.some((other) => other.id === f.id);
      again.hidden = isDone;
      if (isDone) steps.closest("li").querySelector(".kind-head button").hidden = true;
    } finally {
      looking = false;
    }
  };
  const again = act(t("list.lookAgain"), () => look(true));
  const steps = h("div", { className: "steps", hidden: !state.open.has(`steps-${f.id}`) }, h("p", {}, t("protected.browser", { name: f.name })), outcome, h("div", {}, again));
  const back = () => {
    if (!steps.isConnected) window.removeEventListener("focus", back);
    // Coming back too early isn't worth a complaint.
    else if (!steps.hidden && !again.hidden) look(false).catch(() => {});
  };
  window.addEventListener("focus", back);
  return steps;
}

/** What Windows or an antivirus protects, and how to clear it in the program itself. */
const byItself = (f) => h("li", { className: "kind" }, h("div", { className: "kind-head for-windows" }, icon(f.kind),
  h("div", {}, h("span", { className: "row-name" }, fullNameOf(f)), h("p", { className: "muted" }, `${size(f.size)}. ${t("list.inTheApp", { name: f.name })}`)),
  f.kind === "browserCache" && act(t("list.clearIn", { name: f.name }), (el) => {
    state.open.add(`steps-${f.id}`);
    const steps = el.closest("li").querySelector(".steps");
    steps.hidden = false;
    say(steps.innerText);
    return api.openBrowser(f, state.report);
  })),
  f.kind === "browserCache" && inBrowser(f),
  h("details", {}, h("summary", { "aria-label": `${t("list.details")}: ${fullNameOf(f)}` }, t("list.details")),
    about(f.kind, "safe"), h("div", { className: "answers" }, inTheApp(f))));

const byOthers = (f) => (f.how === "inTheApp" ? byItself(f) : byWindows(f));

export function clean() {
  const { clean: items, byOthers: others } = lists();
  if (!items.length) {
    return h("div", { className: "sheet" },
      h("h1", { tabIndex: -1 }, state.report ? t("clear.nothing") : t("pages.clean")),
      h("p", { className: "lead" }, t(state.report ? "clear.nothingText" : "before.clean")),
      problemLine(state.problem),
      h("ul", { className: "kinds" }, others.map(byOthers)),
      !state.full && h("div", { className: "buttons" },
        button(t("app.quick"), quickClean, { className: "primary", id: "quick" }),
        button(t("app.full"), fullCheck, { id: "full" })));
  }

  const chosen = () => settings.picked(items);
  const kinds = [...Map.groupBy(items, (f) => f.kind)]
    .map(([kind, own]) => ({ kind, items: own }))
    .sort((a, b) => settings.startsTicked(b.kind) - settings.startsTicked(a.kind) || total(b.items) - total(a.items));
  const sum = h("strong", { className: "chosen" });
  const go = button("", async () => {
    await clearThem(chosen());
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
    problemLine(state.problem),
    h("ul", { className: "kinds" }, groups.map((g) => g.el), others.map(byOthers)),
    h("div", { className: "clear-bar" }, h("div", {}, sum, h("p", { className: "muted" }, t("clean.once"))), go));
}
