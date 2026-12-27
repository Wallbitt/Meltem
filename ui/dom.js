/** Builds an element. Text always goes in as text, so odd file names can't become HTML. */
export function h(tag, props = {}, ...children) {
  const el = document.createElement(tag);
  for (const [key, value] of Object.entries(props)) {
    if (value === null || value === undefined) continue;
    if (key.startsWith("on")) el.addEventListener(key.slice(2), value);
    else if (key in el) el[key] = value;
    else el.setAttribute(key, value);
  }
  el.append(...children.flat(3).filter((c) => c !== null && c !== undefined && c !== false && c !== ""));
  return el;
}

export function button(label, onclick, props = {}) {
  return h("button", { type: "button", onclick, ...props }, label);
}

/** The same for drawings. */
export function s(tag, attributes = {}, ...children) {
  const el = document.createElementNS("http://www.w3.org/2000/svg", tag);
  for (const [key, value] of Object.entries(attributes)) el.setAttribute(key, value);
  el.append(...children.flat(3));
  return el;
}

const box = "M4 8l8-4 8 4v8.5l-8 4-8-4zM4 8l8 4 8-4M12 12v8.5";
const page = "M6 3.5h8l4 4v13H6zM9 12h6M9 15.5h4";
const folder = "M3.5 6h6l2 2.5h9V19h-17z";
const windows = "M4 5h7v6H4zM13 5h7v6h-7zM4 13h7v6H4zM13 13h7v6h-7z";

const shapes = {
  overview: "M4 11.5L12 5l8 6.5V20h-5.5v-5h-5v5H4z",
  room: "M3 16c3-3 6-3 9 0s6 3 9 0M3 20.5c3-3 6-3 9 0s6 3 9 0M7 11.5V4h10v7.5M11 11V8h2v3",
  grew: "M4 20.5h16M4.5 16l5-5 3.5 3L20 6M14.500 6H20v5.500",
  map: "M4 4h16v16H4zM13 4v16M13 10.500h7M4 14h9",
  clean: "M3 9h11a3 3 0 1 0-3-3M3 13h15.5a2.8 2.8 0 1 1-2.8 2.8M3 17h7.5a2.3 2.3 0 1 1-2.3 2.3",
  check: "M10.5 4a6.5 6.5 0 1 0 0 13 6.5 6.5 0 0 0 0-13M15.5 15.5L21 21",
  games: "M7 7h10a5 5 0 0 1 5 5v1a4 4 0 0 1-7.2 2.4H9.2A4 4 0 0 1 2 13v-1a5 5 0 0 1 5-5M7 10v4M5 12h4M16 11h.01M18 13h.01",
  apps: "M4 4h7v7H4zM13 4h7v7h-7zM4 13h7v7H4zM16.5 13v7M13 16.5h7",
  keep: "M6 11h12v9H6zM8.5 11V8a3.5 3.5 0 0 1 7 0v3",
  settings: "M12 8.8a3.2 3.2 0 1 0 0 6.4 3.2 3.2 0 0 0 0-6.4M12 3v2.6M12 18.400V21M3 12h2.6M18.4 12H21M5.6 5.6l1.9 1.9M16.5 16.5l1.9 1.9M18.4 5.6l-1.9 1.900M7.5 16.5l-1.9 1.9",
  yes: "M5 12.5l4.5 4.5L19 7.5",
  maybe: "M12 3.5a8.5 8.5 0 1 0 0 17 8.5 8.5 0 0 0 0-17M9.6 9.6a2.4 2.4 0 1 1 3.5 2.100c-.8.5-1.100.9-1.100 1.800M12 16.500h.01",
  no: "M6.500 6.500l11 11M17.500 6.500l-11 11",
  open: "M7 10l5 5 5-5",

  shaderCache: "M12 3l2.2 6.8L21 12l-6.8 2.2L12 21l-2.2-6.800L3 12l6.8-2.2z",
  tempFiles: "M12 4a8 8 0 1 0 0 16 8 8 0 0 0 0-16M12 8v4.5l3 1.8",
  crashReports: page,
  browserCache: "M12 3.5a8.5 8.5 0 1 0 0 17 8.5 8.5 0 0 0 0-17M3.5 12h17M12 3.5c-5 5-5 12 0 17M12 3.5c5 5 5 12 0 17",
  appCache: "M4 5h16v11h-9l-4 4v-4H4z",
  windowsUpdate: windows,
  packageCache: box,
  buildOutput: "M8 7l-5 5 5 5M16 7l5 5-5 5M13.5 5l-3 14",
  recycleBin: "M5 7h14M9.5 7V4.500h5V7M6.5 7l1 13h9l1-13M10 11v5M14 11v5",
  oldWindows: windows,
  phoneBackup: "M8 3h8v18H8zM11 18h2",
  driverFiles: "M7 7h10v10H7zM10 3v4M14 3v4M10 17v4M14 17v4M3 10h4M3 14h4M17 10h4M17 14h4",
  appStorage: "M4 5h16v11h-9l-4 4v-4H4z",
  extractedArchive: box,
  archive: box,
  installer: "M12 4v10M8 10.500l4 4 4-4M5 19h14",
  copies: "M8 8h12v12H8zM4 16V4h12",
  forgotten: folder,
  leftover: folder,
  personal: "M12 4.500a3.8 3.8 0 1 0 0 7.6 3.8 3.8 0 0 0 0-7.6M4.5 20c.7-4.3 3.6-6 7.5-6s6.8 1.7 7.5 6",
  unknown: folder,
  systemFile: page,
  windows,
  programs: "M4 4h7v7H4zM13 4h7v7h-7zM4 13h7v7H4zM13 13h7v7h-7z",
};

/** Every colour also has a shape, so nothing depends on colour alone. */
export const icon = (name) =>
  s("svg", { viewBox: "0 0 24 24", "aria-hidden": "true", class: `icon ${name === "open" ? "chevron" : ""}` }, s("path", { d: shapes[name] }));
