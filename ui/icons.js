// The icons of games, apps and other programs, read by the Rust side from their own files. They come after the
// report, so every place for one starts with a drawing and gets the icon once it's there.

import * as api from "./api.js";
import { h, icon } from "./dom.js";

/** Kinds of findings that can be a program's. */
const HAVE_ONE = ["browserCache", "appCache", "appStorage", "installer"];
export const mayHaveOne = (finding) => HAVE_ONE.includes(finding.kind);

let found = new Map();
/** Places on screen that still wait for their icon: [key, element]. Null once all icons there are have come. */
let waiting = [];

const keyOf = ({ game, program, finding }) => (game ? `game ${game.id}` : program ? `app ${program.id}` : `finding ${finding?.id}`);

function show(place, data) {
  const image = h("img", { alt: "", src: `data:image/x-icon;base64,${data}` });
  // Windows can show a few that the screens can't. Those keep the drawing.
  image.decode().then(() => place.replaceChildren(image), () => {});
}

/** The icon of a game, program or finding. */
export function picture(item) {
  const place = h("span", { className: "picture", "aria-hidden": "true" }, icon(item.game ? "games" : item.program ? "apps" : item.finding?.kind ?? "unknown"));
  const data = found.get(keyOf(item));
  if (data) show(place, data);
  else waiting?.push([keyOf(item), place]);
  return place;
}

/** Gets the icons for a new report. Without them everything still works. */
export async function load(report) {
  found = new Map();
  waiting = [];
  const mine = found;
  const { games, findings, apps } = await api.icons(report).catch(() => ({ games: [], findings: [], apps: [] }));
  // Another check came in between.
  if (found !== mine) return;
  for (const [id, data] of games) found.set(keyOf({ game: { id } }), data);
  for (const [id, data] of findings) found.set(keyOf({ finding: { id } }), data);
  for (const [id, data] of apps) found.set(keyOf({ program: { id } }), data);
  for (const [key, place] of waiting) if (found.has(key)) show(place, found.get(key));
  waiting = null;
}
