// Free space over time: a line for each drive, and a word of warning when one fills up steadily.

import { button, h, s } from "./dom.js";
import { driveName } from "./drives.js";
import { spacePoints } from "./history.js";
import { ahead, date, shortDate, size, t } from "./i18n.js";
import { isSkipped } from "./settings.js";
import { app, state } from "./store.js";
import { forecast, lineOf } from "./trend.js";

const now = () => Date.now() / 1000;

const known = () => {
  const points = spacePoints();
  return state.drives.filter((d) => !isSkipped(d)).map((drive) => ({ drive, line: lineOf(points, drive, now()) }));
};

const warning = (drive, { since, weekly, days }) =>
  t("overTime.losing", { drive: driveName(drive), size: size(weekly), date: date(since), when: ahead(days) });

/** For the overview: the drives that will be full before long. */
export function fullSoon() {
  const soon = known().flatMap(({ drive, line }) => (line.length ? [{ drive, found: forecast(line) }] : [])).filter((d) => d.found);
  return soon.length > 0 && h("section", { className: "full-soon" },
    h("h2", {}, t("overTime.soon")),
    soon.sort((a, b) => a.found.days - b.found.days).map(({ drive, found }) => h("p", {}, warning(drive, found))),
    button(t("room.name"), () => app.go("room"), { id: "soon-room" }));
}

/** The line itself. Pointing at it or using the arrow keys goes from day to day. */
function chart(drive, line) {
  const [first, last] = [line[0].at, line.at(-1).at];
  const top = Math.max(...line.map((p) => p.free)) * 1.1 || 1;
  const x = (p) => ((p.at - first) / (last - first)) * 100;
  const y = (p) => 100 - (p.free / top) * 100;
  const path = line.map((p, i) => `${i ? "L" : "M"}${x(p).toFixed(2)} ${y(p).toFixed(2)}`).join("");
  const words = (p) => t("overTime.at", { date: date(p.at), size: size(p.free) });
  const dot = h("span", { className: "dot" });
  const said = h("p", { className: "muted picked", "aria-hidden": "true" });
  let picked = line.length - 1;

  const plot = h("div", { className: "timeline", tabIndex: 0, role: "slider", "aria-label": t("overTime.label", { drive: driveName(drive) }), "aria-valuemin": "0", "aria-valuemax": String(line.length - 1) },
    s("svg", { viewBox: "0 0 100 100", preserveAspectRatio: "none", "aria-hidden": "true" },
      s("path", { class: "area", d: `${path}L100 100L0 100Z` }), s("path", { class: "line", d: path })), dot);
  const pick = (i) => {
    picked = Math.max(0, Math.min(line.length - 1, i));
    const p = line[picked];
    dot.style.left = `${x(p)}%`;
    dot.style.top = `${y(p)}%`;
    said.textContent = words(p);
    plot.setAttribute("aria-valuenow", String(picked));
    plot.setAttribute("aria-valuetext", words(p));
  };
  plot.addEventListener("pointermove", (event) => {
    const { left, width } = plot.getBoundingClientRect();
    const at = first + ((event.clientX - left) / width) * (last - first);
    pick(line.reduce((best, p, i) => (Math.abs(p.at - at) < Math.abs(line[best].at - at) ? i : best), 0));
  });
  plot.addEventListener("pointerleave", () => pick(line.length - 1));
  plot.addEventListener("keydown", (event) => {
    const to = { ArrowLeft: picked - 1, ArrowDown: picked - 1, ArrowRight: picked + 1, ArrowUp: picked + 1, Home: 0, End: line.length - 1 }[event.key];
    if (to === undefined) return;
    event.preventDefault();
    pick(to);
  });
  pick(picked);

  const found = forecast(line);
  return h("li", {},
    h("div", { className: "chart-head" }, h("strong", {}, driveName(drive)), said),
    plot,
    h("div", { className: "ends muted", "aria-hidden": "true" }, h("span", {}, shortDate(first)), h("span", {}, shortDate(last))),
    found && h("p", {}, warning(drive, found)));
}

function table(lines) {
  const days = [...new Set(lines.flatMap(({ line }) => line.map((p) => p.at)))].sort((a, b) => b - a);
  const free = (line, at) => {
    const point = line.find((p) => p.at === at);
    return point ? size(point.free) : "–";
  };
  return h("details", { className: "as-table" }, h("summary", {}, t("drives.table")),
    h("div", { className: "scroll" }, h("table", {},
      h("thead", {}, h("tr", {}, h("th", { scope: "col" }, t("overTime.day")), lines.map(({ drive }) => h("th", { scope: "col" }, driveName(drive))))),
      h("tbody", {}, days.map((at) => h("tr", {}, h("th", { scope: "row" }, date(at)), lines.map(({ line }) => h("td", {}, free(line, at)))))))));
}

/** For the page that says what grew. */
export function freeSpace() {
  const lines = known().filter(({ line }) => line.length > 1);
  return h("section", { className: "free-space" }, h("h2", {}, t("overTime.title")),
    lines.length ? [h("ul", { className: "charts" }, lines.map(({ drive, line }) => chart(drive, line))), table(lines)] : h("p", { className: "muted" }, t("overTime.first")));
}
