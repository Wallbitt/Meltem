import { h } from "./dom.js";
import { size } from "./i18n.js";
import { mayMove } from "./settings.js";

const MOMENT = 450;

/** Shows a size, counting up to it when it's new. */
export function amount(bytes, { grow = false } = {}) {
  const el = h("span", { className: "amount" }, size(bytes));
  if (!grow || !mayMove()) return el;
  const started = performance.now();
  const step = (now) => {
    const part = Math.min(1, Math.max(0, now - started) / MOMENT);
    el.textContent = size(bytes * (1 - (1 - part) ** 3));
    if (part < 1 && el.isConnected) requestAnimationFrame(step);
    else el.textContent = size(bytes);
  };
  requestAnimationFrame(step);
  return el;
}
