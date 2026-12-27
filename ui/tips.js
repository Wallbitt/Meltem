// Short explanations that open when someone points at a word, reaches it with Tab, or taps it.
// They stay while the pointer is on them and close with Esc.

import { h } from "./dom.js";

const DELAY = 350;
const tip = h("div", { id: "tip", className: "tip", role: "tooltip", popover: "manual" });
let owner = null;
let timer = 0;

export function setUpTips() {
  document.body.append(tip);
  tip.addEventListener("pointerenter", () => clearTimeout(timer));
  tip.addEventListener("pointerleave", () => later(close, DELAY));
  // Runs before a dialog hears Esc, so the first press only closes the explanation.
  window.addEventListener("keydown", (event) => {
    if (event.key === "Escape" && owner) {
      event.preventDefault();
      event.stopPropagation();
      close();
    }
  }, true);
  // Tab scrolls to what it reaches, and its explanation goes along. Anything else that scrolls closes it.
  window.addEventListener("scroll", () => (owner?.matches(":focus-visible") && isInView(owner) ? place() : close()), true);
  window.addEventListener("resize", close);
  document.addEventListener("pointerdown", (event) => {
    if (owner && !owner.contains(event.target) && !tip.contains(event.target)) close();
  });
}

function later(action, delay) {
  clearTimeout(timer);
  timer = setTimeout(action, delay);
}

export function close() {
  clearTimeout(timer);
  owner?.removeAttribute("aria-describedby");
  owner = null;
  if (tip.matches(":popover-open")) tip.hidePopover();
}

function open(el, content) {
  clearTimeout(timer);
  if (owner === el) return;
  close();
  const words = content();
  if (!words) return;
  owner = el;
  tip.replaceChildren(...[words].flat());
  // Opened again each time, so it's above any dialog.
  tip.showPopover();
  el.setAttribute("aria-describedby", "tip");
  place();
}

function isInView(el) {
  const { top, bottom } = el.getBoundingClientRect();
  return bottom > 0 && top < window.innerHeight;
}

/** Puts it next to the word it's about. */
function place() {
  const at = owner.getClientRects()[0] ?? owner.getBoundingClientRect();
  const box = tip.getBoundingClientRect();
  const left = Math.min(at.left, document.documentElement.clientWidth - box.width - 8);
  const below = at.bottom + 6;
  const fits = below + box.height < window.innerHeight - 8;
  tip.style.left = `${Math.max(8, left)}px`;
  tip.style.top = `${fits ? below : Math.max(8, at.top - box.height - 6)}px`;
}

/** Gives an element an explanation. `content` returns text or elements, or nothing to stay closed. */
export function explain(el, content) {
  el.addEventListener("pointerenter", (e) => {
    if (e.pointerType !== "touch") later(() => el.isConnected && open(el, content), DELAY);
  });
  el.addEventListener("pointerleave", (e) => e.pointerType !== "touch" && later(close, DELAY));
  el.addEventListener("focus", () => el.matches(":focus-visible") && open(el, content));
  el.addEventListener("blur", close);
  return el;
}

/** Words with a dotted line under them that explain themselves. */
export function explained(text, explanation, className = "term") {
  const el = h("span", { className, tabIndex: 0, role: "button" }, text);
  const toggle = () => (owner === el ? close() : open(el, () => explanation));
  el.addEventListener("click", () => open(el, () => explanation));
  el.addEventListener("keydown", (event) => {
    if (event.key !== "Enter" && event.key !== " ") return;
    event.preventDefault();
    toggle();
  });
  return explain(el, () => explanation);
}
