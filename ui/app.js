// The window: the pages at the side and what's on them.

import * as api from "./api.js";
import { progress } from "./checking.js";
import { clean } from "./clean.js";
import { h, icon } from "./dom.js";
import { grew } from "./grew.js";
import { noteSpace } from "./history.js";
import { size, t } from "./i18n.js";
import { smaller } from "./library.js";
import { lookForLeft } from "./moving.js";
import { list } from "./lists.js";
import { map } from "./map.js";
import { overview } from "./overview.js";
import { setUpProblems } from "./problems.js";
import { room } from "./room.js";
import { logo } from "./scene.js";
import * as settings from "./settings.js";
import { settingsPage } from "./settings-page.js";
import { app, lists, state, total } from "./store.js";
import { close as closeTip, setUpTips } from "./tips.js";
import { drawTitlebar, overPicture, setUpTitlebar } from "./titlebar.js";
import { setUpUpdates } from "./updates.js";

const PAGES = { overview, room, grew, map, clean, check: () => list("check"), games: () => list("games"), smaller, apps: () => list("apps"), keep: () => list("keep"), settings: settingsPage };
/** Pages without a place at the side, and the one they belong to. */
const PART_OF = { smaller: "games" };
const root = document.getElementById("app");
const side = h("nav", { className: "side", "data-tauri-drag-region": "" });
const main = h("main", { id: "page" });

const sidePage = (page) => PART_OF[page] ?? page;
const pageName = (page) => t({ overview: "pages.overview", clean: "pages.clean", room: "room.name", grew: "grew.name", map: "map.name", settings: "settings.title" }[page] ?? `tabs.${sidePage(page)}.name`);

function drawSide() {
  const all = lists();
  const amount = { clean: state.report && total(all.clean), check: state.full && total(all.check) };
  const link = (page) => {
    const name = h("span", { className: "name" }, pageName(page));
    return h("button", { type: "button", id: `nav-${page}`, className: "nav", "aria-current": page === sidePage(state.page) ? "page" : null, onclick: () => app.go(page),
      // With only the icons showing, pointing at one says its name.
      onpointerenter: (event) => (event.currentTarget.title = name.offsetWidth > 1 ? "" : pageName(page)) },
      icon(page), name, amount[page] > 0 && h("span", { className: "amount" }, size(amount[page])));
  };
  side.setAttribute("aria-label", t("pages.label"));
  side.classList.toggle("working", state.job !== null);
  side.replaceChildren(
    h("button", { type: "button", className: "brand", "aria-label": `${t("app.name")}, ${t("pages.overview")}`, onclick: () => app.go("overview") }, logo(), h("span", { className: "name" }, t("app.name"))),
    ...Object.keys(PAGES).filter((page) => !(page in PART_OF)).map(link));
}

function barOverPicture() {
  const picture = main.querySelector(".hero");
  overPicture(picture !== null && main.scrollTop < picture.offsetHeight - 40);
}

function draw() {
  closeTip();
  drawSide();
  const working = state.job && !["overview", "settings"].includes(state.page);
  main.className = `page ${state.page}`;
  main.replaceChildren(...[working ? h("div", { className: "sheet" }, h("h1", { tabIndex: -1 }, pageName(state.page)), progress()) : PAGES[state.page]()].flat().filter(Boolean));
  barOverPicture();
}

app.redraw = (focusId) => {
  const y = main.scrollTop;
  const before = document.activeElement?.id;
  draw();
  main.scrollTop = y;
  // Somebody may be on another page by now, without the thing that was meant.
  [focusId, before].map((id) => id && document.getElementById(id)).find(Boolean)?.focus();
};

/** Shows a page from its top. */
app.go = (page) => {
  const isNew = page !== state.page;
  if (isNew) state.problem = null;
  state.page = page;
  draw();
  main.classList.toggle("turned", isNew);
  main.scrollTop = 0;
  [...main.querySelectorAll("h1")].find((title) => title.offsetParent)?.focus();
};

// ---- Start

setUpProblems();
settings.onChange(() => {
  drawTitlebar();
  app.redraw();
});
settings.apply();
root.append(side, main);
setUpTips();
setUpTitlebar(main);
main.addEventListener("scroll", barOverPicture, { passive: true });
try {
  state.drives = await api.drives();
  noteSpace(state.drives);
} catch (problem) {
  state.problem = problem;
}
await lookForLeft();
state.crashed = await api.crashed().catch(() => false);
draw();
setUpUpdates();
