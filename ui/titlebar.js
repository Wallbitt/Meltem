// The top of the window: drag it to move, and minimise, maximise and close.
// It stays usable while a question is open, like the top of any other window.

import * as api from "./api.js";
import { h, s } from "./dom.js";
import { t } from "./i18n.js";

const shapes = {
  minimise: "M1 5.5h9",
  maximise: "M1.5 1.500h8v8h-8z",
  restore: "M3.5 3.500V1.500h6v6h-2M1.5 3.500h6v6h-6z",
  close: "M1.5 1.500l8 8M9.5 1.500l-8 8",
};
const bar = h("div", { className: "titlebar", "data-tauri-drag-region": "" });
let maximised = false;

function control(name, label, action) {
  return h("button", { type: "button", id: `window-${name}`, className: `control ${name}`, "aria-label": label, title: label, onclick: action },
    s("svg", { viewBox: "0 0 11 11", "aria-hidden": "true" }, s("path", { d: shapes[name === "maximise" && maximised ? "restore" : name] })));
}

/** Draws the buttons again, in the current language. */
export function drawTitlebar() {
  const focused = bar.contains(document.activeElement) && document.activeElement.id;
  bar.replaceChildren(
    control("minimise", t("window.minimise"), api.minimise),
    control("maximise", t(maximised ? "window.restore" : "window.maximise"), api.toggleMaximise),
    control("close", t("app.close"), api.closeWindow));
  if (focused) document.getElementById(focused)?.focus();
}

async function look() {
  const now = await api.isMaximised().catch(() => maximised);
  if (now === maximised) return;
  maximised = now;
  drawTitlebar();
}

/** Puts the bar above `page`, next to the list of pages. */
export function setUpTitlebar(page) {
  document.body.append(bar);
  new ResizeObserver(() => (bar.style.left = `${page.getBoundingClientRect().left}px`)).observe(page);
  drawTitlebar();
  look();
  window.addEventListener("resize", look);
  const away = () => bar.classList.toggle("away", !document.hasFocus());
  window.addEventListener("focus", away);
  window.addEventListener("blur", away);
}

/** Whether the bar lies over the picture, so it can be see-through. */
export const overPicture = (yes) => bar.classList.toggle("over", yes);
