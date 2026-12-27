// How much smaller games could get, tried on a small sample of each while the app has nothing else to do.

import * as api from "./api.js";
import { state } from "./store.js";

const A_YEAR = 365 * 24 * 60 * 60;
/** Below this part of a game's size it isn't worth the wait. */
export const WORTH_IT = 0.03;
/** The biggest ones are enough, or an old hard drive takes minutes. */
const MOST = 12;

/** What the samples gave, by game. A new check starts over. */
let known = { finishedAt: 0, could: new Map() };

/** Launchers whose games can get smaller. They check and repair files, and don't mind this. The engine decides in the end. */
const REPAIRERS = ["steam", "epic", "ea", "gog", "ubisoft", "rockstar"];
export const mayShrink = (game) => REPAIRERS.includes(game.launcher);

/** Games that are worth a sample: not smaller yet, and not better uninstalled. */
const toTry = ({ games, finishedAt }) => games
  .filter((g) => mayShrink(g) && !g.saved && !(g.lastPlayed > 0 && finishedAt - g.lastPlayed >= A_YEAR))
  .sort((a, b) => b.size - a.size)
  .slice(0, MOST)
  .filter((g) => !known.could.has(g.id));

/** How many bytes each game would give, by its number. Only the ones that are worth it. */
export function estimates(report) {
  if (known.finishedAt !== report.finishedAt) known = { finishedAt: report.finishedAt, could: new Map() };
  return new Map(report.games.filter((g) => !g.saved && known.could.get(g.id) >= g.size * WORTH_IT).map((g) => [g.id, known.could.get(g.id)]));
}

/** Whether some games haven't been tried yet. */
export function isMissing(report) {
  estimates(report);
  return toTry(report).length > 0;
}

let running = null;

/** Tries the missing ones. Resolves to whether all are done. Asking twice waits for the same. */
export const findOut = (report) => (running ??= tryAll(report).finally(() => (running = null)));

async function tryAll(report) {
  const { could } = known;
  await api.onTheSide(async (isStopped) => {
    for (const game of toTry(report)) {
      const look = await api.sampleGame(game.id, report).catch(() => ({ could: 0 }));
      if (isStopped() || state.report.finishedAt !== report.finishedAt) return;
      could.set(game.id, look.could);
    }
  });
  return state.report.finishedAt === report.finishedAt && !isMissing(report);
}
