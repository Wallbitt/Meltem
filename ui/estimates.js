// How much smaller games could get, tried on a small sample of each while the app has nothing else to do.

import * as api from "./api.js";
import { read, write } from "./settings.js";
import { state } from "./store.js";

const A_YEAR = 365 * 24 * 60 * 60;
/** Below this part of a game's size it isn't worth the wait. */
export const WORTH_IT = 0.03;
/** Unasked, the biggest ones are enough, or an old hard drive takes minutes. */
const MOST = 12;
/** More games than most people ever have. */
const MOST_REMEMBERED = 500;

/** What the samples gave, by game. A new check starts over. */
let known = { finishedAt: 0, looks: new Map() };

/** Launchers whose games can get smaller. They check and repair files, and don't mind this. The engine decides in the end. */
const REPAIRERS = ["steam", "epic", "ea", "gog", "ubisoft", "rockstar"];
export const mayShrink = (game) => REPAIRERS.includes(game.launcher);

export const isUnplayed = (game, { finishedAt }) => game.lastPlayed > 0 && finishedAt - game.lastPlayed >= A_YEAR;

// ---- What Meltem made smaller. An update brings its files at full size, so that shows here.

/** The size of each game when it was done, by its path. */
const remembered = () => new Map(Object.entries(read("smaller", {})).filter(([, then]) => then?.size >= 0 && then.saved > 0));
const keyOf = (game) => game.path.toLowerCase();
const wasDone = (game) => remembered().has(keyOf(game));

/** Whether a game is about as it was then, so trying it again is a waste of time. */
function isAsLeft(game) {
  const then = remembered().get(keyOf(game));
  if (!then) return false;
  const little = (then.size + then.saved) * WORTH_IT;
  return Math.abs(game.saved - then.saved) < little && Math.abs(game.size - then.size) < little;
}

/** Notes how it went after `game` was made smaller, or big again. `report` is the new one. */
export function noteResized(game, { before, saved, refused }, report, { smaller, isStopped }) {
  const all = remembered();
  const now = report.games.find((g) => g.id === game.id);
  if (!smaller) all.delete(keyOf(game));
  else if (!isStopped && !refused && saved > 0) {
    all.delete(keyOf(game));
    all.set(keyOf(game), { size: now.size, saved: now.saved });
  }
  write("smaller", Object.fromEntries([...all].slice(-MOST_REMEMBERED)));

  const look = known.finishedAt === report.finishedAt && known.looks.get(game.id);
  if (!smaller || !look) known.looks.delete(game.id);
  else known.looks.set(game.id, { ...look, could: isStopped || refused ? Math.max(0, look.could - Math.max(0, saved - before)) : 0 });
}

/** A game that moved to another drive is at its full size there. */
export function forgetResized(game) {
  const all = remembered();
  all.delete(keyOf(game));
  write("smaller", Object.fromEntries(all));
  known.looks.delete(game.id);
}

// ---- Trying

function look(game, report) {
  if (known.finishedAt !== report.finishedAt) known = { finishedAt: report.finishedAt, looks: new Map() };
  return known.looks.get(game.id) ?? (isAsLeft(game) ? { could: 0, seconds: 0, refused: null } : null);
}

const toTry = (report, isAll) => {
  const games = report.games.filter(mayShrink).sort((a, b) => b.size - a.size);
  const first = isAll ? games : [
    ...games.filter((g) => !g.saved).slice(0, MOST),
    ...games.filter((g) => g.saved && wasDone(g))];
  return first.filter((g) => !look(g, report));
};

/** What a game would give now, in bytes. 0 if it isn't worth it, it can't get smaller, or nobody knows yet. */
export function gives(game, report) {
  const { could = 0, refused } = (mayShrink(game) && look(game, report)) || {};
  return !refused && could >= game.size * WORTH_IT ? could : 0;
}
/** Whether it was small once and an update made it bigger again. */
export const isGrown = (game, report) => gives(game, report) > 0 && wasDone(game);
/** About how many seconds that takes. */
export const takes = (game, report) => look(game, report)?.seconds ?? 0;

/** Why a game stays as it is, or null if it can get smaller, did already, or nobody knows yet. */
export function whyNot(game, report) {
  if (game.launcher === "folder") return "noLauncher";
  if (["riot", "battleNet"].includes(game.launcher)) return "antiCheat";
  if (!mayShrink(game)) return "notSure";
  const known = look(game, report);
  if (!known) return null;
  return known.refused ?? (!game.saved && !gives(game, report) ? "tight" : null);
}

/** How many bytes each game that isn't smaller yet would give, by its number. Only the ones that are worth it, and
 *  not better uninstalled. */
export const estimates = (report) => new Map(report.games.filter((g) => !g.saved && !isUnplayed(g, report) && gives(g, report)).map((g) => [g.id, gives(g, report)]));

/** Whether some games haven't been tried yet. Unless it `isAll`, only the ones that matter most count. */
export const isMissing = (report, isAll = false) => toTry(report, isAll).length > 0;

/** `{ isAll, done }` while games are being tried. */
let running = null;

/** Tries the missing ones. Resolves to whether all are done. Asking twice waits for the same.
 *  `tell` gets how many are left before each one. */
export async function findOut(report, isAll = false, tell = () => {}) {
  if (running && isAll && !running.isAll) await running.done;
  running ??= { isAll, done: tryAll(report, isAll, tell).finally(() => (running = null)) };
  return running.done;
}

async function tryAll(report, isAll, tell) {
  await api.onTheSide(async (isStopped) => {
    const games = toTry(report, isAll);
    for (const [i, game] of games.entries()) {
      tell(games.length - i);
      const found = await api.sampleGame(game.id, report).catch(() => ({ could: 0, seconds: 0, refused: null }));
      if (isStopped() || state.report.finishedAt !== report.finishedAt) return;
      known.looks.set(game.id, found);
    }
  });
  return state.report.finishedAt === report.finishedAt && !isMissing(report, isAll);
}
