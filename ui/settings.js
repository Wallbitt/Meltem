// Remembers how someone likes the app to look, and which things they want to keep.

import { languages, preferredLanguage, setLanguage } from "./i18n.js";

const choices = {
  theme: ["system", "light", "dark", "contrast"],
  colors: ["standard", "redGreen", "blueYellow", "none"],
  size: ["normal", "large", "largest"],
  motion: ["on", "off"],
  tempDays: ["7", "14", "30"],
  updates: ["on", "off"],
};
/** Clearing these has a cost most people would notice, so they start unticked. */
const UNTICKED = ["shaderCache", "packageCache"];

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

let changed = () => {};
/** Calls `action` after a choice about how the app looks. */
export const onChange = (action) => (changed = action);

export function set(name, value) {
  write(name, value);
  apply();
  changed();
}

/** Whether things on screen may move: not when Windows or the person asks for less of that. */
export const mayMove = () => get("motion") === "on" && !matchMedia("(prefers-reduced-motion: reduce)").matches;

export function apply() {
  setLanguage(get("language"));
  for (const name of Object.keys(choices)) document.documentElement.dataset[name] = get(name);
  // Chromium keeps the old breakpoints after the text size changes, until the container is made again.
  const app = document.getElementById("app");
  app.style.containerType = "normal";
  app.getBoundingClientRect();
  app.style.containerType = "";
}

const keptPaths = () => new Set(read("kept", []));
export const isKept = (finding) => keptPaths().has(finding.paths[0]);
export const kept = () => [...keptPaths()];

/** Hides something from the lists, or shows it again. */
export function keep(path, on) {
  const paths = keptPaths();
  if (on) paths.add(path);
  else paths.delete(path);
  write("kept", [...paths]);
}

// ---- What to clear

const keyOf = (finding) => `${finding.kind}/${finding.name}`;
const unticked = () => new Set(read("unticked", UNTICKED));

/** Whether a kind of thing starts ticked. */
export const startsTicked = (kind) => !unticked().has(kind);

export function setStartsTicked(kind, on) {
  const kinds = unticked();
  if (on) kinds.delete(kind);
  else kinds.add(kind);
  write("unticked", [...kinds]);
  // The new choice counts for everything of this kind, also what was ticked one by one before.
  write("chosen", Object.fromEntries(Object.entries(read("chosen", {})).filter(([key]) => !key.startsWith(`${kind}/`))));
}

/** One program can crash more than once, so its reports are told apart by when that was. */
const pieceKey = (finding, piece) =>
  [keyOf(finding), piece.name, finding.kind === "crashReports" && piece.touched].filter((part) => part !== false).join("/");

/** Choices are remembered by kind and name, for the next time. A piece goes along with the rest until it's chosen itself. */
export function isChosen(finding, piece = null) {
  const saved = read("chosen", {});
  return (piece && saved[pieceKey(finding, piece)]) ?? saved[keyOf(finding)] ?? startsTicked(finding.kind);
}

/** Ticks or unticks whole findings, with every piece in them. */
export function choose(findings, on) {
  const keys = findings.map(keyOf);
  const others = Object.entries(read("chosen", {})).filter(([key]) => !keys.some((k) => key.startsWith(`${k}/`)));
  write("chosen", { ...Object.fromEntries(others), ...Object.fromEntries(keys.map((key) => [key, on])) });
}

export const choosePiece = (finding, piece, on) => write("chosen", { ...read("chosen", {}), [pieceKey(finding, piece)]: on });

/** The findings that are ticked, with only the ticked pieces and their size. */
export const picked = (findings) => findings.flatMap((f) => {
  if (!f.pieces.length) return isChosen(f) ? [f] : [];
  const pieces = f.pieces.filter((piece) => isChosen(f, piece));
  return pieces.length ? [{ ...f, pieces, whole: f.pieces.length, size: pieces.reduce((sum, p) => sum + p.size, 0) }] : [];
});

export const chooseRecommended = () => write("chosen", {});

// ---- Which drives to check

const skipped = () => new Set(read("skippedDrives", []));
export const isSkipped = (drive) => skipped().has(drive.path);
export const skippedDrives = () => [...skipped()];

export function skipDrive(drive, on) {
  const paths = skipped();
  if (on) paths.add(drive.path);
  else paths.delete(drive.path);
  write("skippedDrives", [...paths]);
}
