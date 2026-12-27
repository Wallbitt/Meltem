// Works out what could go to make room on a drive, starting with what you'd miss least.
// It only makes a plan. It knows nothing about the screens, so dev/test-plan.mjs can try it alone.

const A_YEAR = 365 * 24 * 60 * 60;
/** Most programs are small, and there are many of them. */
const APP_WORTH_LISTING = 2 ** 30;
/** Smaller things would only make the plan longer. */
const WORTH_LISTING = 50 * 2 ** 20;

/** From what's missed least to what only its owner can judge. */
export const GROUPS = ["leftovers", "smaller", "unplayed", "yours"];

export const isOn = (drive, path) => path.toLowerCase().startsWith(drive.path.toLowerCase());

/** Where a finding is on a drive, with how much is in each place. One finding can have folders on two drives. */
const placesOn = (drive, { paths, size, sizes }) =>
  paths.map((path, n) => ({ path, size: paths.length > 1 ? sizes[n] : size })).filter((p) => p.size > 0 && isOn(drive, p.path));
export const shareOn = (drive, finding) => placesOn(drive, finding).reduce((sum, p) => sum + p.size, 0);

/** Everything on a drive that could go. `by` is who does it: Meltem itself, or the person with Windows or Steam.
 *  `later` things are safe too, but making them again costs time, or somebody unticked them. `could` says how many bytes games would
 *  give if they were made smaller, by their number. */
export function candidates(report, drive, { isKept = () => false, isFirst = () => true, could = new Map() } = {}) {
  const findings = report.findings.flatMap((f) => {
    // Your own folders are listed to explain the space, not to be cleared.
    const places = placesOn(drive, f);
    if (!places.length || f.verdict === "keep" || f.kind === "personal" || isKept(f)) return [];
    const byMeltem = f.verdict === "safe" && ["everything", "oldThings"].includes(f.how);
    const group = f.verdict === "safe" ? "leftovers" : "yours";
    return [{ key: `${f.kind}/${f.paths[0]}`, group, by: byMeltem ? "meltem" : "you", later: group === "leftovers" && (!byMeltem || !isFirst(f)), size: shareOn(drive, f), finding: f, path: places[0].path }];
  });
  const games = report.games.flatMap((g) => {
    if (!isOn(drive, g.path)) return [];
    const isKnown = g.lastPlayed > 0;
    const isUnplayed = isKnown && report.finishedAt - g.lastPlayed >= A_YEAR;
    // Each game is in the plan once, for what's missed least.
    if (!isUnplayed && could.get(g.id) > 0) return [{ key: `smaller/${g.path}`, group: "smaller", by: "you", later: false, size: could.get(g.id), game: g }];
    // One that was played lately is in use, like a program.
    if (isKnown && !isUnplayed) return [];
    return [{ key: `game/${g.path}`, group: isKnown ? "unplayed" : "yours", by: "you", later: false, size: g.size, game: g }];
  });
  // Nobody can tell from here which programs are used.
  const apps = report.apps.filter((a) => isOn(drive, a.path) && a.size >= APP_WORTH_LISTING)
    .map((a) => ({ key: `app/${a.path}`, group: "yours", by: "you", later: false, size: a.size, program: a }));
  const rank = (i) => GROUPS.indexOf(i.group) * 2 + i.later;
  return [...findings, ...games, ...apps].filter((i) => i.size >= WORTH_LISTING).sort((a, b) => rank(a) - rank(b) || b.size - a.size);
}

/** Picks from `items` until `missing` bytes are covered. Things only the owner can judge are never picked,
 *  except the ones in `added`. Nothing in `kept` is. */
export function pick(items, missing, { kept = new Set(), added = new Set() } = {}) {
  const chosen = new Set(items.filter((i) => i.group === "yours" && added.has(i.key)));
  let got = [...chosen].reduce((sum, i) => sum + i.size, 0);
  const open = items.filter((i) => i.group !== "yours" && !kept.has(i.key));
  for (const step of Map.groupBy(open, (i) => `${i.group} ${i.later}`).values()) {
    const left = [...step].sort((a, b) => a.size - b.size);
    while (got < missing && left.length) {
      // The smallest one that's enough by itself, or else the biggest.
      const at = left.findIndex((i) => got + i.size >= missing);
      const [next] = left.splice(at, 1);
      chosen.add(next);
      got += next.size;
    }
  }
  return items.filter((i) => chosen.has(i));
}

/** Fills a box with one tile for each item, true to size and as close to squares as they get. Gives back [item, x, y, width, height]. */
export function tiles(items, x, y, width, height) {
  const out = [];
  let rest = [...items].sort((a, b) => b.size - a.size);
  let left = rest.reduce((sum, i) => sum + i.size, 0);
  while (rest.length && width > 0 && height > 0) {
    const short = Math.min(width, height);
    const scale = (width * height) / left;
    let row = [];
    let worst = Infinity;
    for (const item of rest) {
      const next = [...row, item];
      const thick = (next.reduce((sum, i) => sum + i.size, 0) * scale) / short;
      const ratio = Math.max(...next.map((i) => Math.max((i.size * scale) / thick ** 2, thick ** 2 / (i.size * scale))));
      if (ratio > worst) break;
      [row, worst] = [next, ratio];
    }
    const sum = row.reduce((total, i) => total + i.size, 0);
    const thick = (sum * scale) / short;
    let at = 0;
    for (const item of row) {
      const long = (item.size / sum) * short;
      out.push(width >= height ? [item, x, y + at, thick, long] : [item, x + at, y, long, thick]);
      at += long;
    }
    if (width >= height) [x, width] = [x + thick, width - thick];
    else [y, height] = [y + thick, height - thick];
    rest = rest.slice(row.length);
    left -= sum;
  }
  return out;
}
