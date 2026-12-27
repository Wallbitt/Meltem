// Uninstalling a game or app happens in its launcher or Windows. This notices when it's gone, so nobody has to check again.

import * as api from "./api.js";
import { act } from "./details.js";
import { h } from "./dom.js";
import { add } from "./freed.js";
import * as history from "./history.js";
import { size, t } from "./i18n.js";
import { app, setReport, state } from "./store.js";

/** How often to look after somebody comes back, and how long to wait in between. Uninstalling takes a while. */
const LOOKS = 6;
const PAUSE = 2500;

/** What somebody went to uninstall and how big it was then, by its path, and the check it's from. */
let waiting = { finishedAt: 0, items: new Map() };
/** What's gone since this page was opened. */
let gone = { page: null, items: [] };
let isLooking = false;

const isGame = (item) => "launcher" in item;
export const isSteam = (game) => game.launcher === "steam" && game.steamId !== null;

/** Says what the button does. Epic and itch may not put their games in Windows' list. */
export function whereItOpens(game) {
  if (!isGame(game)) return t("explain.uninstallApp");
  if (isSteam(game)) return t("explain.uninstallSteam");
  return ["epic", "itch"].includes(game.launcher) ? t("explain.uninstallLauncher", { launcher: t(`launchers.${game.launcher}`) }) : t("explain.uninstallWindows");
}

export function uninstallButton(game) {
  return act(t(isSteam(game) ? "games.uninstallSteam" : "games.uninstall"), async () => {
    await api.uninstall(game.path);
    const { finishedAt } = state.report;
    if (waiting.finishedAt !== finishedAt) waiting = { finishedAt, items: new Map() };
    if (!waiting.items.has(game.path)) waiting.items.set(game.path, game);
  }, t("games.uninstallNamed", { name: game.name }));
}

/** Says what came back, on the page where somebody is waiting for it. */
export function goneNote() {
  if (gone.page !== state.page) gone = { page: state.page, items: [] };
  return gone.items.length > 0 && h("div", { className: "gone", role: "status" }, gone.items.map((g) => h("p", {}, t("games.gone", { name: g.name, size: size(g.freed) }))));
}

/** Resolves to whether one of them is gone. */
async function look() {
  let found = false;
  await api.onTheSide(async (isStopped) => {
    for (const [path, item] of waiting.items) {
      const { report } = state;
      const [list, lookAgain] = isGame(item) ? ["games", api.lookAgainAtGame] : ["apps", api.lookAgainAtApp];
      const find = (r) => r[list].find((i) => i.path === path);
      const now = find(report);
      if (report.finishedAt !== waiting.finishedAt || !now) {
        waiting.items.delete(path);
        continue;
      }
      const again = await lookAgain(item.id, report).catch(() => null);
      // The engine keeps the new report either way, so the screens have to as well.
      if (again) setReport(again.report);
      if (again && !find(again.report)) {
        waiting.items.delete(path);
        history.remember(again.report, { cleared: true });
        goneNote();
        // It may have gone bit by bit, over several looks.
        const freed = item.size - (now.size - again.freed);
        add("uninstalled", freed);
        gone.items.push({ name: item.name, freed });
        found = true;
      }
      if (isStopped()) return;
    }
  });
  return found;
}

window.addEventListener("focus", async () => {
  if (isLooking) return;
  isLooking = true;
  try {
    for (let n = 0; n < LOOKS && waiting.items.size && document.hasFocus(); n += 1) {
      // Not while something is running or being asked: it would change under somebody's hands.
      if (!state.job && !document.querySelector("dialog[open]") && (await look())) app.redraw();
      if (waiting.items.size) await new Promise((r) => setTimeout(r, PAUSE));
    }
  } finally {
    isLooking = false;
  }
});
