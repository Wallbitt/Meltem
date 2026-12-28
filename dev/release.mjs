// Checks a signed installer and writes latest.json next to it, which installed apps ask for updates.
//   node dev/release.mjs <installer> [file with notes]
// The signature has to fit the key in the app, or installed apps would refuse the update. Nothing is uploaded.

import assert from "node:assert/strict";
import { createHash, createPublicKey, verify } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { basename, dirname, join } from "node:path";

const [installer, notesFile] = process.argv.slice(2);
assert(installer, "usage: node dev/release.mjs <installer> [file with notes]");
const [, version] = readFileSync(new URL("../Cargo.toml", import.meta.url), "utf8").match(/^version = "(.+)"$/m);
const name = `Meltem_${version}_x64-setup.exe`;
assert.equal(basename(installer), name, "the name of the installer for this version");

const lines = (text) => Buffer.from(text.trim(), "base64").toString().split("\n");
const signature = readFileSync(`${installer}.sig`, "utf8").trim();
const file = readFileSync(installer);
const [, inApp] = readFileSync(new URL("../src-tauri/src/update.rs", import.meta.url), "utf8").match(/latest\.json",\s*"([^"]+)"/);
const key = Buffer.from(lines(inApp)[1], "base64");
const [, signed, comment, all] = lines(signature);
const parts = Buffer.from(signed, "base64");
assert(key.subarray(2, 10).equals(parts.subarray(2, 10)), "signed with another key than the one in the app");
// The header is what every key of this kind starts with.
const publicKey = createPublicKey({ key: Buffer.concat([Buffer.from("302a300506032b6570032100", "hex"), key.subarray(10)]), format: "der", type: "spki" });
assert(verify(null, createHash("blake2b512").update(file).digest(), publicKey, parts.subarray(10)), "the signature doesn't fit the installer");
const trusted = comment.replace("trusted comment: ", "");
assert(verify(null, Buffer.concat([parts.subarray(10), Buffer.from(trusted)]), publicKey, Buffer.from(all, "base64")), "the signature was changed");
assert(trusted.split("\t").includes(`version:${version}`), "signed for another version. Sign it with --app-version");

const url = `https://github.com/Wallbitt/Meltem/releases/download/v${version}/${name}`;
const notes = notesFile ? readFileSync(notesFile, "utf8").trim() : undefined;
const latest = { version, notes, pub_date: new Date().toISOString(), platforms: { "windows-x86_64": { signature, url } } };
writeFileSync(join(dirname(installer), "latest.json"), `${JSON.stringify(latest, null, 2)}\n`);
console.log(`ok   signed for ${version}, and latest.json is next to it`);
console.log(`SHA-256: ${createHash("sha256").update(file).digest("hex")}`);
