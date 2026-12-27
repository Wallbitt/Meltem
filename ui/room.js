// "Make room": you say how much space you need, and see what could go for it, least missed first.

import { fullCheck } from "./checking.js";
import { clearThem, nameOf } from "./clearing.js";
import { appDetails, details, gameDetails } from "./details.js";
import { button, h, s } from "./dom.js";
import { driveName } from "./drives.js";
import { estimates, findOut, isMissing } from "./estimates.js";
import { pair, size, t, when } from "./i18n.js";
import { picture } from "./icons.js";
import { firstFew, rowAction, row } from "./lists.js";
import { candidates, GROUPS, pick, tiles } from "./plan.js";
import { problemLine } from "./problems.js";
import * as settings from "./settings.js";
import { resizeButton } from "./shrinking.js";
import { app, drivesToShow, state, total } from "./store.js";
import { goneNote, isSteam, uninstallButton } from "./uninstalling.js";

const GB = 2 ** 30;
const EXAMPLES = { update: 20, videos: 64, game: 120 };
/** How much of the picture shows what stays, and at most how much shows the free space. */
const CLIFF = 0.16;
const MOST_SEA = 0.45;
const LEAST_SEA = 0.1;

/** What was asked for. It stays while the app is open. `isOwn` once somebody named an amount. */
const asked = { drive: null, need: null, isOwn: false, kept: new Set(), added: new Set() };

/** Some only make sense together with what they are, such as the Recycle Bin of "C:". */
const nameOfItem = ({ game, program, finding: f }) => (game ?? program)?.name ?? (["recycleBin", "tempFiles", "crashReports"].includes(f.kind) ? t(`kinds.${f.kind}.name`) : nameOf(f));

const exampleButtons = (choose) => h("div", { className: "examples" }, Object.entries(EXAMPLES).map(([name, gb]) =>
  button(`${t(`room.examples.${name}`)}, ${size(gb * GB)}`, () => choose(gb), { id: `example-${name}` })));

/** The question on the first page. It leads to the plan, and checks the PC on the way there if nobody did. */
export function askForRoom({ isMain }) {
  const input = h("input", { type: "number", id: "ask", min: 1, max: 99999, value: asked.isOwn ? asked.need : 100, inputMode: "numeric", "aria-label": t("room.need") });
  const start = (gb) => {
    Object.assign(asked, { drive: null, need: gb || null, isOwn: gb > 0 });
    app.go("room");
    if (!state.full) fullCheck();
  };
  return h("form", { className: "ask", noValidate: true, onsubmit: (event) => {
    event.preventDefault();
    start(amountIn(input));
  } },
  h("span", { className: "ask-amount" }, input, h("span", { "aria-hidden": "true" }, "GB")),
  button(t("room.name"), null, { type: "submit", id: "to-room", className: isMain ? "primary" : "", disabled: !state.drives.length }),
  exampleButtons(start));
}

const amountIn = (input) => Math.min(99999, Math.max(0, Math.round(input.valueAsNumber) || 0));

export function room() {
  const head = (...rest) => h("header", { className: "page-head" }, h("div", {}, ...rest));
  if (!state.full) {
    return h("div", { className: "sheet" }, head(h("h1", { tabIndex: -1 }, t("room.name")), h("p", { className: "lead" }, t("room.before"))),
      problemLine(state.problem),
      button(t("app.full"), fullCheck, { className: "primary", id: "full" }));
  }

  const { report } = state;
  const drives = drivesToShow();
  // The fullest one is where it hurts.
  const drive = drives.find((d) => d.path === asked.drive) ?? [...drives].sort((a, b) => a.free / a.total - b.free / b.total)[0];
  const items = candidates(report, drive, { isKept: settings.isKept, isFirst: (f) => settings.isChosen(f), could: estimates(report) });
  const all = total(items);
  const free = Math.floor(drive.free / GB);
  const most = Math.max(1, Math.floor((drive.free + all) / GB));
  // To begin with, whatever Meltem can clear by itself.
  asked.need ??= Math.max(1, Math.min(most, Math.floor((drive.free + total(items.filter((i) => i.by === "meltem"))) / GB)));

  const [before, after] = t("room.title", { amount: "\n" }).split("\n");
  const input = h("input", { type: "number", id: "need", min: 1, max: 99999, value: asked.need, inputMode: "numeric", "aria-label": t("room.need"),
    oninput: () => { Object.assign(asked, { need: amountIn(input), isOwn: true }); update(); } });
  const setNeed = (gb) => {
    Object.assign(asked, { need: gb, isOwn: true });
    input.value = gb;
    update();
  };
  const outcome = h("p", { className: "room-outcome", role: "status" });
  const elsewhere = h("p", { className: "muted" });
  const go = button("", async () => {
    await clearThem(plan().filter((i) => i.by === "meltem").map((i) => ({ ...i.finding, whole: i.finding.pieces.length })));
    app.redraw("clear");
    if (!document.getElementById("clear")) document.querySelector("#page h1").focus();
  }, { className: "primary", id: "clear" });
  const plan = () => pick(items, asked.need * GB - drive.free, asked);
  const picture = coast({ drive, items, free, most, setNeed });
  const lists = h("div", { className: "room-plan" });

  function update() {
    const chosen = plan();
    const then = drive.free + total(chosen);
    const missing = asked.need * GB - then;
    const [name, freeThen] = [driveName(drive), size(then)];
    outcome.textContent = !chosen.length && missing <= 0 ? t("room.fits", { drive: name, free: size(drive.free) })
      : missing > 0 ? t("room.short", { drive: name, free: freeThen, missing: size(missing) })
        : t("room.reaches", { drive: name, free: freeThen });
    const other = missing > 0 || chosen.length ? drives.filter((d) => d !== drive && d.free >= asked.need * GB).sort((a, b) => b.free - a.free)[0] : null;
    elsewhere.textContent = asked.isOwn && other ? t("room.elsewhere", { drive: driveName(other), free: size(other.free) }) : "";
    elsewhere.hidden = !elsewhere.textContent;
    // All of them, also what's on another drive: that goes along.
    const own = total(chosen.filter((i) => i.by === "meltem").map((i) => i.finding));
    go.textContent = t("clear.yes", { size: size(own) });
    go.hidden = !own;
    picture.show(chosen);
    lists.replaceChildren(...GROUPS.map((group) => groupOf(group, items, chosen, update)).filter(Boolean));
  }

  const page = h("div", { className: "sheet room" },
    h("header", { className: "page-head" },
      h("div", {},
        h("h1", { tabIndex: -1 }, before, input, after),
        exampleButtons(setNeed)),
      h("div", { className: "room-go" }, outcome, elsewhere, go)),
    drives.length > 1 && h("fieldset", { className: "segments" }, h("legend", {}, t("drives.drive")), drives.map((d) =>
      h("label", {}, h("input", { type: "radio", name: "room-drive", id: `room-${driveName(d)}`, checked: d === drive, onchange: () => {
        Object.assign(asked, { drive: d.path, need: asked.isOwn ? asked.need : null });
        app.redraw(`room-${driveName(d)}`);
      } }), h("span", {}, driveName(d))))),
    problemLine(state.problem),
    goneNote(),
    picture.el,
    h("p", { className: "muted coast-words" }, `${size(Math.max(0, drive.total - drive.free - all))} ${t("room.stays")}, ${size(drive.free)} ${t("room.free")}`),
    items.length > 0 && h("h2", {}, t("room.plan")),
    sampling(report),
    lists,
    h("div", { className: "again" }, h("p", { className: "muted" }, t("room.again")), button(t("app.again"), fullCheck, { id: "full" })));
  update();
  return page;
}

/** Says that games are being tried, and shows the plan with them once all are done. */
function sampling(report) {
  if (!isMissing(report)) return null;
  const line = h("p", { className: "muted", role: "status" }, t("room.sampling"));
  findOut(report).then((isDone) => line.isConnected && (isDone ? app.redraw() : line.remove()));
  return line;
}

// ---- The list

/** Rows that were made before, by what they show, so a change elsewhere leaves them alone. */
const rows = new WeakMap();

const openId = (group) => `room-${group}`;

function groupOf(group, items, chosen, update) {
  const isYours = group === "yours";
  const listed = items.filter((i) => i.group === group && (isYours || chosen.includes(i) || asked.kept.has(i.key)));
  if (!listed.length) return null;
  const amount = total(listed.filter((i) => chosen.includes(i)));
  return h("section", { className: "group" },
    h("div", { className: "group-head" }, h("h2", {}, t(`room.${group}.name`)), h("strong", {}, amount || !isYours ? size(amount) : t("room.notIn"))),
    h("p", { className: "about" }, t(`room.${group}.why`)),
    firstFew(openId(group), listed, (i) => itemRow(i, update), 10));
}

function itemRow(item, update) {
  const old = rows.get(item);
  if (old) return old.show();
  const { finding: f, game: g, program } = item;
  const name = nameOfItem(item);
  const now = state.report.finishedAt;
  const isYours = item.group === "yours";
  const set = isYours ? asked.added : asked.kept;
  const isSmaller = item.group === "smaller";
  const notes = g ? [isSmaller && t("room.staysInstalled", { size: size(g.size) }), g.lastPlayed ? t("games.played", { when: when(g.lastPlayed, now) }) : t("games.notKnown")]
    : program ? [t("apps.one"), program.publisher] : [t(`kinds.${f.kind}.name`), isYours && f.touched > 0 && t("list.changed", { when: when(f.touched, now) })];
  const change = button("", () => {
    if (!set.delete(item.key)) set.add(item.key);
    update();
    if (!change.isConnected) {
      // Others took its place among the first few.
      state.open.add(openId(item.group));
      update();
    }
    change.focus();
  }, { id: `change-${item.key}` });
  const el = row({
    picture: picture(item), name, amount: item.size, notes: notes.filter((n) => n && n !== name), tags: f?.cautions.map((c) => pair(`cautions.${c}`)),
    action: [isSmaller && resizeButton(g), g || program ? uninstallButton(g ?? program) : rowAction(f, name, item.path), change].filter(Boolean),
    details: g ? gameDetails(g, isSteam(g)) : program ? appDetails(program) : details(f, name),
  });
  const made = { show() {
    const word = t(`room.${isYours ? (set.has(item.key) ? "leaveOut" : "add") : set.has(item.key) ? "putBack" : "keep"}`);
    change.textContent = word;
    change.setAttribute("aria-label", `${word}: ${name}`);
    el.classList.toggle("stays", !isYours && set.has(item.key));
    return el;
  } };
  rows.set(item, made);
  return made.show();
}

// ---- The picture: white houses for what could go, the sea for free space

const door = () => s("svg", { viewBox: "0 0 62 44", class: "home-door" }, s("path", { d: "M40 44V20a9 9 0 0 1 18 0v24z" }), s("rect", { x: 6, y: 14, width: 13, height: 15, rx: 1.5 }));

function coast({ drive, items, free, most, setNeed }) {
  const all = total(items);
  const sea = Math.max(LEAST_SEA, Math.min(MOST_SEA, drive.free / (drive.free + all)));
  const shore = 1 - (all ? sea : 1 - CLIFF);
  const land = shore - CLIFF;
  /** Where the water would reach with this much free, as a part of the width. */
  const reach = (gb) => (all ? Math.max(CLIFF, shore - (Math.max(0, gb * GB - drive.free) / all) * land) : shore);
  const homes = new Map(items.map((i) => {
    const words = [nameOfItem(i), h("b", {}, size(i.size))];
    return [i, h("div", { className: "home", "aria-hidden": "true", title: `${nameOfItem(i)}, ${size(i.size)}` }, h("div", { className: "wall-side" }, door()), h("span", {}, words))];
  }));
  const handle = h("div", { className: "pull", role: "slider", tabIndex: 0, id: "pull", "aria-label": t("room.need"), "aria-valuemin": free, "aria-valuemax": most,
    onkeydown: (event) => {
      const by = { ArrowLeft: 5, ArrowUp: 5, PageUp: 25, ArrowRight: -5, ArrowDown: -5, PageDown: -25, Home: -Infinity, End: Infinity }[event.key];
      if (!by) return;
      event.preventDefault();
      setNeed(Math.max(free, Math.min(most, asked.need + by)));
    } }, h("span", {}, s("svg", { viewBox: "0 0 24 24", class: "icon" }, s("path", { d: "M9 7l-5 5 5 5M15 7l5 5-5 5" }))));

  const used = drive.total - drive.free;
  const el = h("div", { className: "coast" },
    h("div", { className: "cliff" }, h("b", {}, size(Math.max(0, used - all))), h("span", {}, t("room.stays"))),
    [...homes.values()],
    h("div", { className: "open-sea" }, h("b", {}, size(drive.free)), h("span", {}, t("room.free"))),
    items.length > 0 && handle);
  el.style.setProperty("--cliff", `${CLIFF * 100}%`);
  el.style.setProperty("--shore", `${shore * 100}%`);

  function build() {
    const { clientWidth: width, clientHeight: height } = el;
    let end = shore * width;
    for (const group of GROUPS) {
      const own = items.filter((i) => i.group === group);
      const wide = all ? (total(own) / all) * land * width : 0;
      end -= wide;
      for (const [item, x, y, w, tall] of tiles(own, end, 0, wide, height)) {
        const home = homes.get(item);
        Object.assign(home.style, { left: `${(x / width) * 100}%`, top: `${(y / height) * 100}%`, width: `${(w / width) * 100}%`, height: `${(tall / height) * 100}%` });
        home.classList.toggle("plain", w < 110 || tall < 130);
        home.classList.remove("nameless");
      }
    }
  }
  const place = () => {
    if (!el.isConnected) return watch.disconnect();
    build();
    // Half a name is worse than none. The list below has them all.
    const words = [...el.querySelectorAll(".home > span")];
    const cut = words.filter((w) => w.scrollWidth > w.clientWidth || w.scrollHeight > w.clientHeight);
    cut.forEach((w) => w.parentElement.classList.add("nameless"));
  };
  const watch = new ResizeObserver(place);
  // It can only be measured once it's on the page.
  requestAnimationFrame(() => el.isConnected && watch.observe(el));

  const pull = (event) => {
    const { left, width } = el.getBoundingClientRect();
    const at = shore - (event.clientX - left) / width;
    setNeed(Math.max(free, Math.min(most, Math.round((drive.free + (at / land) * all) / GB))));
  };
  handle.addEventListener("pointerdown", (event) => {
    handle.setPointerCapture(event.pointerId);
    el.classList.add("pulling");
  });
  handle.addEventListener("pointermove", (event) => el.classList.contains("pulling") && pull(event));
  for (const end of ["pointerup", "pointercancel"]) handle.addEventListener(end, () => el.classList.remove("pulling"));

  return { el, show(chosen) {
    for (const [item, home] of homes) home.classList.toggle("sunk", chosen.includes(item));
    handle.style.left = `${reach(asked.need) * 100}%`;
    handle.setAttribute("aria-valuenow", Math.max(free, Math.min(most, asked.need)));
    handle.setAttribute("aria-valuetext", size(asked.need * GB));
  } };
}
