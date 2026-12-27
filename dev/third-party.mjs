// Writes THIRD-PARTY.txt: what Meltem is built from, with everyone's licence. It goes along with the app,
// because those licences ask for that. With --check it only says whether the file is up to date.
import { execFileSync } from "node:child_process";
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const file = join(root, "THIRD-PARTY.txt");
const target = process.env.TARGET ?? "x86_64-pc-windows-msvc";
const cargo = (...args) => execFileSync("cargo", args, { cwd: root, encoding: "utf8", maxBuffer: 1 << 28 });

// Only what ends up in the app, not what's needed to build it.
const tree = cargo("tree", "--locked", "-p", "spare-room", "-e", "normal", "--target", target, "--prefix", "none", "--format", "{p}");
const inside = new Set(tree.split("\n").map((line) => line.split(" ").slice(0, 2).join(" ").replace(" v", " ")));
const { packages } = JSON.parse(cargo("metadata", "--locked", "--format-version", "1", "--filter-platform", target));
const parts = packages
  .filter((p) => p.source && inside.has(`${p.name} ${p.version}`))
  .sort((a, b) => a.name.localeCompare(b.name, "en") || a.version.localeCompare(b.version, "en"));

const names = parts.map((p) => `${p.name} ${p.version}: ${p.license ?? "see below"}${p.repository ? `, ${p.repository}` : ""}`);
const list = `Meltem is built from the parts below. Many thanks to everyone who made them.
Their source code is at the address next to each one, and at https://crates.io.

${names.join("\n")}
`;

if (process.argv.includes("--check")) {
  const now = readFileSync(file, "utf8").replaceAll("\r\n", "\n");
  if (!now.startsWith(list)) {
    console.error("THIRD-PARTY.txt is out of date. Run: node dev/third-party.mjs");
    process.exit(1);
  }
  console.log(`THIRD-PARTY.txt has all ${parts.length} parts`);
} else {
  // Most share the same few texts, so each one is there once, with the names it's for.
  const texts = new Map();
  const without = [];
  for (const p of parts) {
    const folder = dirname(p.manifest_path);
    const all = readdirSync(folder, { withFileTypes: true }).filter((f) => f.isFile() && /^(licen[cs]e|copying|copyright|notice|unlicense)/i.test(f.name));
    // Where there's a choice, Meltem goes by MIT, so the other text isn't needed.
    const mayChoose = !/ AND /.test(p.license) && all.some((f) => /mit/i.test(f.name));
    const files = all.map((f) => f.name).filter((name) => !mayChoose || !/apache|zlib|unlicense|0bsd|cc0/i.test(name));
    if (!files.length) without.push(`${p.name} ${p.version}: ${p.license}${p.authors.length ? `, by ${p.authors.join(", ")}` : ""}`);
    for (const name of files) {
      const text = readFileSync(join(folder, name), "utf8").replaceAll("\r\n", "\n").replace(/[ \t]+$/gm, "").trim();
      const key = text.replace(/\s+/g, " ");
      if (!texts.has(key)) texts.set(key, { text, of: [] });
      texts.get(key).of.push(`${p.name} ${p.version}`);
    }
  }
  const line = "=".repeat(80);
  const all = [...texts.values()].map(({ text, of }) => `${line}\n${[...new Set(of)].join(", ")}\n${line}\n\n${text}\n`);
  const bare = without.length ? `These came without a text of their own. Their licences are:\n\n${without.join("\n")}\n\n` : "";
  writeFileSync(file, `${list}\n${bare}${all.join("\n")}`);
  console.log(`${parts.length} parts, ${texts.size} texts. ${without.length} without a text of their own`);
}
