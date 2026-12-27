// A made-up map for the design preview, built from what the saved report lists. The app itself asks the engine.

const GB = 2 ** 30;
/** Some of what no page lists, so there's something to look around in. */
const MORE = { "C:\\Users\\Sam\\Pictures\\2025": 3.1, "C:\\Users\\Sam\\Pictures\\Phone": 1.4, "C:\\Users\\Sam\\AppData\\Roaming\\Obs": 0.7, "D:\\Projects\\my-game\\Assets": 4.2, "D:\\Projects\\thesis": 0.8, "D:\\Recordings\\2024": 96, "D:\\Recordings\\2025": 131, "D:\\Backup laptop": 62 };

const node = (name) => ({ name, size: 0, own: 0, dirs: new Map() });

function treeOf(report, drive) {
  const root = node(drive.path);
  const add = (path, size) => {
    if (!path.startsWith(drive.path)) return;
    let at = root;
    for (const part of path.slice(drive.path.length).split("\\").filter(Boolean)) {
      if (!at.dirs.has(part)) at.dirs.set(part, node(part));
      at = at.dirs.get(part);
    }
    at.own += size;
  };
  for (const f of report.findings) for (const path of f.paths) {
    const inside = f.inside.map((p) => [`${path}\\${p.name}`, p.size / f.paths.length]);
    for (const [p, size] of inside) add(p, size);
    add(path, f.size / f.paths.length - inside.reduce((n, [, size]) => n + size, 0));
  }
  for (const g of report.games) {
    for (const [name, part] of [["Content", 0.62], ["Movies", 0.2], ["Sound", 0.1]]) add(`${g.path}\\${name}`, g.size * part);
    add(g.path, g.size * 0.08);
  }
  for (const [path, size] of Object.entries(MORE)) add(path, size * GB);
  const sum = (n) => (n.size = n.own + [...n.dirs.values()].reduce((all, d) => all + sum(d), 0));
  sum(root);
  return root;
}

function known(report, path) {
  const all = [...report.findings.flatMap((f) => f.paths.map((p) => ({ p, finding: f.id, game: null }))), ...report.games.map((g) => ({ p: g.path, finding: null, game: g.id }))];
  const { p, finding = null, game = null } = all.filter((x) => path === x.p || path.startsWith(`${x.p}\\`)).sort((a, b) => b.p.length - a.p.length)[0] ?? {};
  return { finding, game, isAll: p === path };
}

const NAMED = /\.\w{2,4}$/;
const isFile = (d) => !d.dirs.size && NAMED.test(d.name);

const itemOf = (report, d, path) => ({ what: isFile(d) ? "file" : "folder", name: d.name, size: d.size, files: isFile(d) ? 1 : Math.ceil(d.size / 9e6), step: null, opens: false, inside: [], ...known(report, path) });
const rest = (report, path, size) => (size > 1 ? [{ what: "rest", name: "", size, files: 0, step: null, opens: false, inside: [], ...known(report, path), isAll: false }] : []);
const at = (path, name) => `${path.replace(/\\$/, "")}\\${name}`;

function below(report, dir, path) {
  const shown = [...dir.dirs.values()].map((d) => ({ d, path: at(path, d.name) }));
  for (;;) {
    const next = shown.map((s, n) => ({ ...s, n })).filter((s) => s.d.dirs.size && known(report, s.path).finding === null && known(report, s.path).game === null).sort((a, b) => b.d.size - a.d.size)[0];
    if (!next || shown.length > 14) break;
    shown.splice(next.n, 1, ...[...next.d.dirs.values()].map((d) => ({ d, path: at(next.path, d.name) })));
  }
  const items = shown.map((s) => itemOf(report, s.d, s.path)).filter((i) => i.size > dir.size / 50).sort((a, b) => b.size - a.size);
  return items.length ? [...items, ...rest(report, path, dir.size - items.reduce((n, i) => n + i.size, 0))] : [];
}

export function lookInside(report, [first, ...steps]) {
  const drive = report.drives[first];
  let [dir, path] = [treeOf(report, drive), drive.path];
  for (const step of steps) {
    dir = [...dir.dirs.values()][step];
    path = at(path, dir.name);
  }
  const items = [...dir.dirs.values()].map((d, step) => ({ ...itemOf(report, d, at(path, d.name)), step, opens: d.dirs.size > 0, inside: below(report, d, at(path, d.name)) })).sort((a, b) => b.size - a.size);
  items.push(...rest(report, path, dir.own));
  const unseen = drive.total - drive.free - dir.size;
  if (!steps.length && unseen > 0) items.push({ what: "unseen", name: "", size: unseen, files: 0, step: null, finding: null, game: null, isAll: false, opens: false, inside: [] });
  const windows = items.find((i) => i.name === "Windows");
  if (!steps.length && unseen < 0 && windows) windows.size += unseen;
  return { name: dir.name, size: items.reduce((n, i) => n + i.size, 0), items };
}

/** What the preview says turned up lately. */
const FRESH = ["C:\\Users\\Sam\\Pictures", "C:\\Users\\Sam\\Videos\\clip0001.mp4"];

export function newSince(report) {
  const found = [];
  const look = (dir, path, steps, trail) => [...dir.dirs.values()].forEach((d, step) => {
    const here = at(path, d.name);
    if (FRESH.includes(here)) found.push({ steps: [...steps, step], trail, item: { ...itemOf(report, d, here), step, opens: d.dirs.size > 0 } });
    look(d, here, [...steps, step], [...trail, d.name]);
  });
  report.drives.forEach((drive, n) => look(treeOf(report, drive), drive.path, [n], []));
  return { found: found.sort((a, b) => b.item.size - a.item.size), all: found.length };
}

const bare = (name) => name.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();

export function find(report, words, findings, games) {
  const found = [];
  const look = (dir, path, steps, trail) => [...dir.dirs.values()].forEach((d, step) => {
    const here = at(path, d.name);
    const item = { ...itemOf(report, d, here), step, opens: d.dirs.size > 0 };
    const isAsked = item.isAll && (findings.includes(item.finding) || games.includes(item.game));
    if (isAsked || bare(words).split(/\s+/).filter(Boolean).every((w) => bare(d.name).includes(w))) found.push({ steps: [...steps, step], trail, item });
    look(d, here, [...steps, step], [...trail, d.name]);
  });
  report.drives.forEach((drive, n) => look(treeOf(report, drive), drive.path, [n], []));
  found.sort((a, b) => b.item.size - a.item.size);
  return { found: found.slice(0, 50), all: found.length };
}
