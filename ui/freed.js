// How much space came back so far, all together. Only totals are kept, never names, and only on this PC.

import { h } from "./dom.js";
import { date, size, t } from "./i18n.js";
import { read, write } from "./settings.js";

const WAYS = ["cleared", "uninstalled", "smaller"];
const WORTH_SAYING = 100 * 2 ** 20;

/** Whatever isn't a number counts as nothing: a broken memory mustn't stop anything. */
function saved() {
  const kept = read("freed", null);
  const number = (value) => (Number.isFinite(value) && value > 0 ? value : 0);
  return { since: number(kept?.since) || Math.floor(Date.now() / 1000), ...Object.fromEntries(WAYS.map((way) => [way, number(kept?.[way])])) };
}

/** Adds what came back in one of the `WAYS`. Making a game big again takes something away. */
export function add(way, bytes) {
  const sum = saved();
  write("freed", { ...sum, [way]: Math.max(0, sum[way] + bytes) });
}

/** For the overview. */
export function freedShort() {
  const sum = saved();
  const all = WAYS.reduce((n, way) => n + sum[way], 0);
  if (all < WORTH_SAYING) return null;
  return h("section", { className: "freed" },
    h("h2", {}, t("freed.title", { size: size(all) })),
    h("p", {}, WAYS.filter((way) => sum[way] >= WORTH_SAYING).map((way) => t(`freed.${way}`, { size: size(sum[way]) })).join(", ")),
    h("p", { className: "muted" }, t("freed.since", { date: date(sum.since) }), sum.cleared > 0 && ` ${t("freed.back")}`));
}
