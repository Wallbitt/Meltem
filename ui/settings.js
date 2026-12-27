// Remembers how someone likes the app to look, and which things they want to keep.

import { languages, preferredLanguage, setLanguage } from "./i18n.js";

const choices = {
  theme: ["system", "light", "dark", "contrast"],
  colors: ["standard", "redGreen", "blueYellow", "none"],
  size: ["normal", "large", "largest"],
};

export function read(name, fallback) {
  try {
    return JSON.parse(localStorage.getItem(name)) ?? fallback;
  } catch {
    return fallback;
  }
}

export function write(name, value) {
  try {
    localStorage.setItem(name, JSON.stringify(value));
  } catch {
    // Without storage the app still works, it just forgets.
  }
}

export const options = (name) => choices[name];

export function get(name) {
  const saved = read(name);
  if (name === "language") return languages[saved] ? saved : preferredLanguage();
  return choices[name].includes(saved) ? saved : choices[name][0];
}

export function set(name, value) {
  write(name, value);
  apply();
}

export function apply() {
  setLanguage(get("language"));
  for (const name of Object.keys(choices)) document.documentElement.dataset[name] = get(name);
}

const keptPaths = () => new Set(read("kept", []));
export const isKept = (finding) => keptPaths().has(finding.paths[0]);

export function keep(finding, on) {
  const paths = keptPaths();
  if (on) paths.add(finding.paths[0]);
  else paths.delete(finding.paths[0]);
  write("kept", [...paths]);
}
