// The drives, and where the space on each one went.

import { h } from "./dom.js";
import { percent, size, t } from "./i18n.js";
import { isSkipped } from "./settings.js";
import { explain, explained } from "./tips.js";

const PARTS = ["programs", "games", "check", "safe", "other", "free"];
const NEARLY_FULL = 0.12;

export const driveName = (d) => d.path.replace(/[\\/]+$/, "").replace(/^.*[\\/]/, "");
const fullName = (d) => [driveName(d), d.label].filter(Boolean).join(" ");
export const isFull = (d) => d.free / d.total < NEARLY_FULL;
export const isOn = (drive, path) => path.toLowerCase().startsWith(drive.path.toLowerCase());

/** How much of a drive each kind of thing takes. Adds up to the whole drive. */
export function split(drive, report) {
  const parts = { programs: 0, games: 0, check: 0, safe: 0 };
  for (const f of report.findings) {
    if (isOn(drive, f.paths[0])) parts[f.verdict === "keep" ? "programs" : f.verdict] += f.size;
  }
  for (const g of report.games) if (isOn(drive, g.path)) parts.games += g.size;

  const used = drive.total - drive.free;
  const others = parts.games + parts.check + parts.safe;
  // Windows lists some of its files twice, so its folder looks bigger than it is.
  parts.programs = Math.min(parts.programs, Math.max(0, used - others));
  parts.other = Math.max(0, used - others - parts.programs);
  parts.free = drive.free;
  return parts;
}

function head(d) {
  return h("div", { className: "drive-name" },
    h("strong", {}, fullName(d)),
    isFull(d) && explained(t("drives.full"), t("explain.nearlyFull"), "tag"));
}

const freeText = (d) =>
  h("p", { className: "muted" }, t("drives.free", { free: size(d.free), total: size(d.total) }));

/** Before a check: just how full each drive is. */
export function plainDrives(drives) {
  return h("ul", { className: "drives" }, drives.map((d) => {
    const used = h("span", { className: `part ${isFull(d) ? "full" : "used"}` });
    used.style.flexGrow = d.total - d.free;
    const free = h("span", { className: "part free" });
    free.style.flexGrow = d.free;
    return h("li", {}, h("div", {}, head(d), freeText(d)), h("div", { className: "bar", "aria-hidden": "true" }, used, free));
  }));
}

export function splitDrives(report) {
  const rows = report.drives.filter((d) => !isSkipped(d)).map((drive) => ({ drive, parts: split(drive, report) }));
  const share = (row, part) =>
    t("drives.share", { size: size(row.parts[part]), percent: percent(row.parts[part] / row.drive.total) });

  const bars = rows.map((row) => h("li", {}, h("div", {}, head(row.drive), freeText(row.drive)),
    h("div", { className: "bar", role: "group", "aria-label": fullName(row.drive) },
      PARTS.filter((p) => row.parts[p] > 0).map((part) => {
        const name = t(`drives.parts.${part}`);
        const block = h("span", { className: `part ${part}`, tabIndex: 0, role: "img", "aria-label": `${name}: ${share(row, part)}` });
        block.style.flexGrow = row.parts[part];
        return explain(block, () => [h("strong", {}, share(row, part)), h("br"), h("span", { className: `key ${part}` }), ` ${name}`]);
      }))));

  const legend = h("ul", { className: "legend" }, PARTS.map((p) => h("li", {},
    h("span", { className: `key ${p}` }),
    p === "other" ? explained(t("drives.parts.other"), t("explain.other")) : t(`drives.parts.${p}`))));

  const table = h("details", { className: "as-table" },
    h("summary", {}, t("drives.table")),
    h("div", { className: "scroll" }, h("table", {},
      h("thead", {}, h("tr", {}, h("th", { scope: "col" }, t("drives.drive")), PARTS.map((p) => h("th", { scope: "col" }, t(`drives.parts.${p}`))))),
      h("tbody", {}, rows.map((row) => h("tr", {}, h("th", { scope: "row" }, fullName(row.drive)), PARTS.map((p) => h("td", {}, size(row.parts[p])))))))));

  return h("section", { className: "space", "aria-label": t("drives.title") }, h("ul", { className: "drives" }, bars), legend, table);
}

