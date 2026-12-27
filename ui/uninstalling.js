// Uninstalling a game happens in its launcher or Windows. This notices when it's gone, so nobody has to check again.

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

/** The numbers of games somebody went to uninstall, and the check they're from. */
let waiting = { finishedAt: 0, games: new Set() };
/** What's gone since this page was opened. */
let gone = { page: null, games: [] };
let isLooking = false;

export const isSteam = (game) => game.launcher === "steam" && game.steamId !== null;

/** Says what the button does. Epic and itch may not put their games in Windows' list. */
export function whereItOpens(game) {
  if (isSteam(game)) return t("explain.uninstallSteam");
  return ["epic", "itch"].includes(game.launcher) ? t("explain.uninstallLauncher", { launcher: t(`launchers.${game.launcher}`) }) : t("explain.uninstallWindows");
}

export function uninstallButton(game) {
  return act(t(isSteam(game) ? "games.uninstallSteam" : "games.uninstall"), async () => {
    await api.uninstall(game.path);
    const { finishedAt } = state.report;
    if (waiting.finishedAt !== finishedAt) waiting = { finishedAt, games: new Set() };
    waiting.games.add(game.id);
  }, t("games.uninstallNamed", { name: game.name }));
}

/** Says what came back, on the page where somebody is waiting for it. */
export function goneNote() {
  if (gone.page !== state.page) gone = { page: state.page, games: [] };
  return gone.games.length > 0 && h("div", { className: "gone", role: "status" }, gone.games.map((g) => h("p", {}, t("games.gone", { name: g.name, size: size(g.freed) }))));
}

/** Resolves to whether one of them is gone. */
async function look() {
  let found = false;
  await api.onTheSide(async (isStopped) => {
    for (const id of waiting.games) {
      const { report } = state;
      const game = report.games.find((g) => g.id === id);
      if (report.finishedAt !== waiting.finishedAt || !game) {
        waiting.games.delete(id);
        continue;
      }
      const again = await api.lookAgainAtGame(id, report).catch(() => null);
      // The engine keeps the new report either way, so the screens have to as well.
      if (again) setReport(again.report);
      if (again && !again.report.games.some((g) => g.id === id)) {
        waiting.games.delete(id);
        history.remember(again.report, { cleared: true });
        goneNote();
        add("uninstalled", again.freed);
        gone.games.push({ name: game.name, freed: again.freed });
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
    for (let n = 0; n < LOOKS && waiting.games.size && document.hasFocus(); n += 1) {
      // Not while something is running or being asked: it would change under somebody's hands.
      if (!state.job && !document.querySelector("dialog[open]") && (await look())) app.redraw();
      if (waiting.games.size) await new Promise((r) => setTimeout(r, PAUSE));
    }
  } finally {
    isLooking = false;
  }
});
