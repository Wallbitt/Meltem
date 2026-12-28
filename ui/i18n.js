// Finds the words for the chosen language and writes numbers and dates its way.

import { explained } from "./tips.js";
import en from "./text/en.js";
import el from "./text/el.js";
import es from "./text/es.js";
import it from "./text/it.js";
import de from "./text/de.js";
import fr from "./text/fr.js";

export const languages = { en, el, es, it, de, fr };

let words = en;
let code = "en";
/** How numbers and dates are written. */
let format = "en-GB";

export function setLanguage(next) {
  code = languages[next] ? next : "en";
  words = languages[code];
  format = code === "en" ? "en-GB" : code;
  document.documentElement.lang = code;
}

/** The PC's own language if there's a translation, otherwise English. */
export function preferredLanguage() {
  return navigator.languages.map((l) => l.split("-")[0]).find((l) => languages[l]) ?? "en";
}

const find = (key) => key.split(".").reduce((at, part) => at?.[part], words);
export const has = (key) => find(key) !== undefined;

function plain(key, values) {
  let text = find(key);
  if (text === undefined) throw new Error(`No words for ${key}`);
  if (typeof text === "object") text = text[new Intl.PluralRules(code).select(values.n)] ?? text.other;
  return text.replace(/\{(\w+)\}/g, (_, name) => (name === "n" ? count(values.n) : values[name]));
}

/** Plain text, for labels and anywhere an explanation can't open. */
export const t = (key, values = {}) => plain(key, values).replace(/\[([^|\]]+)\|\w+\]/g, "$1");

/** Text where [words|id] can be pointed at for an explanation. */
export function rich(key, values = {}) {
  // Values go in after the split, so a file name with brackets can't be mistaken for a link.
  const template = find(key);
  if (typeof template !== "string") return [t(key, values)];
  return template.split(/(\[[^|\]]+\|\w+\])/).map((part) => {
    const term = part.match(/^\[([^|\]]+)\|(\w+)\]$/);
    if (term) return explained(term[1], t(`explain.${term[2]}`));
    return part.replace(/\{(\w+)\}/g, (_, name) => values[name]);
  });
}


export const pair = (key) => find(key);

export const count = (n) => new Intl.NumberFormat(format).format(n);
export const percent = (part) =>
  new Intl.NumberFormat(format, { style: "percent", maximumFractionDigits: part < 0.01 ? 1 : 0 }).format(part);

export function size(bytes) {
  const gb = bytes / 2 ** 30;
  const [value, unit, digits] = gb >= 1 ? [gb, "gigabyte", gb >= 10 ? 0 : 1] : [bytes / 2 ** 20, "megabyte", 0];
  return new Intl.NumberFormat(format, { style: "unit", unit, maximumFractionDigits: digits }).format(value);
}

export const shortDate = (seconds) => new Intl.DateTimeFormat(format, { day: "numeric", month: "short" }).format(seconds * 1000);
export const date = (seconds) => new Intl.DateTimeFormat(format, { dateStyle: "long" }).format(seconds * 1000);

export function when(seconds, now) {
  const days = Math.max(0, Math.floor((now - seconds) / 86400));
  if (days < 60) return new Intl.RelativeTimeFormat(format, { numeric: "auto" }).format(-days, "day");
  return new Intl.DateTimeFormat(format, { month: "long", year: "numeric" }).format(seconds * 1000);
}

/** "in 5 weeks", for a number of days from now. */
export function ahead(days) {
  const [n, unit] = days < 14 ? [days, "day"] : days < 60 ? [days / 7, "week"] : [days / 30.4, "month"];
  return new Intl.RelativeTimeFormat(format, { numeric: "always" }).format(Math.max(1, Math.round(n)), unit);
}

export const compare = (a, b) => a.localeCompare(b, format);

/** "6 seconds", in the right form for the number and language. */
export const seconds = (n) =>
  new Intl.NumberFormat(format, { style: "unit", unit: "second", unitDisplay: "long" }).format(Math.max(1, Math.round(n)));

/** "25 minutes" or "2 hours", rounded, because nobody can know it to the minute. */
export function duration(seconds) {
  const minutes = seconds / 60;
  const [n, unit] = minutes > 90 ? [Math.round(minutes / 30) / 2, "hour"] : [minutes > 8 ? Math.round(minutes / 5) * 5 : Math.max(1, Math.round(minutes)), "minute"];
  return new Intl.NumberFormat(format, { style: "unit", unit, unitDisplay: "long" }).format(n);
}
