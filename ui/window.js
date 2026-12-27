// A small window over the page, for questions, progress and results.

import { h } from "./dom.js";

/** Opens it empty. `closed` resolves to what `close` was given. Esc calls `close()`, unless `mayClose` says no. */
export function openWindow({ mayClose = () => true } = {}) {
  const dialog = h("dialog", { className: "window", "aria-labelledby": "window-title", "aria-modal": "true" });
  const shade = h("div", { className: "shade" });
  const behind = document.getElementById("app");
  const focused = document.activeElement?.id;
  let finish;
  const closed = new Promise((resolve) => (finish = resolve));

  // Not showModal(): that would also switch off the buttons that minimise and close the app.
  const onEscape = (event) => event.key === "Escape" && mayClose() && close();
  function close(result = null) {
    window.removeEventListener("keydown", onEscape);
    behind.inert = false;
    shade.remove();
    dialog.remove();
    if (focused) document.getElementById(focused)?.focus();
    finish(result);
  }
  const fill = (...content) => dialog.replaceChildren(...h("div", {}, ...content).childNodes);
  const title = (...text) => h("h2", { id: "window-title", tabIndex: -1 }, ...text);

  behind.inert = true;
  document.body.append(shade, dialog);
  dialog.show();
  window.addEventListener("keydown", onEscape);
  return { fill, title, close, closed };
}
