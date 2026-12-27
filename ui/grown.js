// Compares two checks and names what grew in between. It knows nothing about the screens,
// so dev/test-grown.mjs can try it alone.

const MB = 2 ** 20;
const GB = 2 ** 30;
export const WORTH_SHOWING = 500 * MB;
const WORTH_NAMING = 100 * MB;
/** Kinds that are only listed from this size on. Smaller ones may have been there unseen. */
const LISTED_FROM = { unknown: 5 * GB, personal: 5 * GB, leftover: 0.5 * GB, app: 0.1 * GB };

/** Listed only while they look forgotten or needless, so they can come and go without a byte changing. */
const JUDGED = ["installer", "forgotten", "archive", "extractedArchive", "copies", "leftover", "buildOutput"];
/** Windows moves the old files here, and they keep their old dates. */
const MOVED_IN = ["oldWindows", "recycleBin"];

const isInside = (path, folder) => path.startsWith(`${folder.replace(/\\+$/, "")}\\`);

/** What's worth remembering about a check: how big everything was, and how much was free. */
export function snapshot(report, skipped = "") {
  const items = {};
  for (const f of report.findings) {
    items[f.paths[0].toLowerCase()] = { kind: f.kind, name: f.name, size: f.size + f.stays, touched: f.touched, inside: Object.fromEntries(f.inside.map((p) => [p.name, p.size])) };
  }
  for (const g of report.games) items[g.path.toLowerCase()] = { kind: "game", name: g.name, size: g.size, touched: 0, inside: {} };
  // Apps are a part of folders such as "Program Files", so it's noted which one.
  const apps = Object.fromEntries(report.apps.map((a) => {
    const path = a.path.toLowerCase();
    const [within] = Object.keys(items).filter((folder) => isInside(path, folder)).sort((x, y) => y.length - x.length);
    return [path, { name: a.name, size: a.size, within }];
  }));
  return { at: report.finishedAt, skipped, free: Object.fromEntries(report.drives.map((d) => [d.path, d.free])), items, apps };
}

/** Everything in a snapshot, with the apps taken out of the folders they're in, so amounts still add up. */
function apart({ items, apps }) {
  const all = structuredClone(items);
  for (const [path, { name, size, within }] of Object.entries(apps)) {
    all[path] ??= { kind: "app", name, size, touched: 0, inside: {} };
    const folder = all[within];
    if (!folder) continue;
    folder.size = Math.max(0, folder.size - size);
    // The app speaks for itself now.
    const [part] = path.slice(within.replace(/\\+$/, "").length + 1).split("\\");
    for (const inside of Object.keys(folder.inside)) if (inside.toLowerCase() === part) delete folder.inside[inside];
  }
  return all;
}

/** A snapshot without the drives that `other` doesn't have. One that was unplugged, or is new, says nothing about what grew. */
function onSharedDrives(snapshot, other) {
  const alone = [snapshot, other].flatMap((one, i, both) => Object.keys(one.free).filter((d) => !(d in both[1 - i].free))).map((d) => d.toLowerCase());
  const keep = (all) => all && Object.fromEntries(Object.entries(all).filter(([path]) => !alone.some((drive) => path.startsWith(drive))));
  return { ...snapshot, items: keep(snapshot.items), apps: keep(snapshot.apps) };
}

/** What's different in `now`, a later snapshot. Everything listed is apart from the rest, so amounts add up. */
export function compare(before, now) {
  return compareAll(onSharedDrives(before, now), onSharedDrives(now, before));
}

function compareAll(before, now) {
  // Older versions didn't note the apps.
  if (before.apps && now.apps) {
    const [one, two] = [before, now].map((s) => ({ ...s, items: apart(s), apps: null }));
    return compareAll(one, two);
  }
  const gone = new Map(Object.entries(before.items).filter(([path]) => !now.items[path]));
  const take = (fits) => {
    const [path, item] = [...gone].find(([p, i]) => fits(p, i)) ?? [];
    gone.delete(path);
    return item;
  };
  /** Things that are listed now but were there before, by path. */
  const wereThere = {};
  const changes = Object.entries(now.items).flatMap(([path, item]) => {
    // The same things can be listed one folder deeper or higher than last time, or have moved.
    const old = before.items[path]
      ?? take((p, i) => i.kind === item.kind && (isInside(p, path) || isInside(path, p)))
      ?? take((_, i) => i.kind === item.kind && i.name === item.name && Math.abs(i.size - item.size) <= item.size / 100);
    if (!old && item.touched > 0 && item.touched <= before.at && !MOVED_IN.includes(item.kind)) {
      wereThere[path] = item.size;
      return [];
    }
    const unseen = old ? 0 : (LISTED_FROM[item.kind] ?? 0);
    const by = item.size - (old?.size ?? unseen);
    const grewBy = ([name, size]) => size - (old?.inside[name] ?? 0);
    const inside = Object.entries(item.inside).filter((part) => grewBy(part) >= WORTH_NAMING).sort((a, b) => grewBy(b) - grewBy(a)).slice(0, 3).map(([name]) => name);
    return [{ path, kind: item.kind, name: item.name, size: item.size, by, isNew: !old, isAtLeast: unseen > 0, inside }];
  });
  // Until now they counted as part of the folder they're in.
  for (const [path, size] of Object.entries(wereThere)) {
    const folder = changes.find((c) => isInside(path, c.path));
    if (folder) folder.by += size;
  }
  for (const [path, { kind, name, size }] of gone) {
    const by = (LISTED_FROM[kind] ?? 0) - size;
    changes.push({ path, kind, name, size: 0, by, isNew: false, isAtLeast: kind in LISTED_FROM, inside: [] });
  }

  const drives = Object.keys(now.free).filter((d) => d in before.free).map((path) => ({ path, by: now.free[path] - before.free[path] }));
  const lost = -drives.reduce((sum, d) => sum + d.by, 0);
  const named = changes.filter((c) => c.size > 0 || !JUDGED.includes(c.kind)).reduce((sum, c) => sum + c.by, 0);
  return {
    since: before.at,
    drives: drives.filter((d) => Math.abs(d.by) >= WORTH_SHOWING),
    grew: changes.filter((c) => c.by >= WORTH_SHOWING).sort((a, b) => b.by - a.by),
    shrank: changes.filter((c) => c.by <= -WORTH_SHOWING).sort((a, b) => a.by - b.by),
    /** Space that went somewhere this can't name. */
    unnamed: lost - named >= WORTH_SHOWING ? lost - named : 0,
  };
}

/** Adds a snapshot to the earlier ones, oldest first, at most one for each `day`. An earlier one from the
 *  same day stays, so checking twice doesn't hide what changed, unless it has to be replaced. */
export function add(snapshots, next, { day, most, replace = false }) {
  const last = snapshots.at(-1);
  const isSameDay = last && next.at - last.at < day;
  if (isSameDay && !replace && last.skipped === next.skipped) return snapshots;
  return thin([...(isSameDay ? snapshots.slice(0, -1) : snapshots), next], most);
}

/** Drops what's missed least until there are at most `most`: where the neighbours are closest together. The oldest stays. */
export function thin(list, most) {
  const all = [...list];
  while (all.length > most) {
    const gaps = all.slice(1, -1).map((_, i) => all[i + 2].at - all[i].at);
    all.splice(gaps.indexOf(Math.min(...gaps)) + 1, 1);
  }
  return all;
}
