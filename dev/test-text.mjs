// Checks that every language says the same things as English: node dev/test-text.mjs

import assert from "node:assert/strict";
import { readdirSync } from "node:fs";

const folder = new URL("../ui/text/", import.meta.url);
const load = async (file) => (await import(new URL(file, folder))).default;
const flat = (value, key = "") =>
  typeof value === "string" ? [[key, value]] : Object.entries(value).flatMap(([k, v]) => flat(v, key ? `${key}.${k}` : k));
const parts = (text) => [...text.matchAll(/\{\w+\}|\|\w+\]/g)].map(([part]) => part).sort();

const english = flat(await load("en.js"));
const explained = Object.fromEntries(english);
for (const file of readdirSync(folder)) {
  const entries = flat(await load(file));
  assert.deepEqual(entries.map(([k]) => k), english.map(([k]) => k), `${file}: same entries`);
  for (const [i, [key, text]] of entries.entries()) {
    assert(text.trim(), `${file} ${key}: empty`);
    assert.deepEqual(parts(text), parts(english[i][1]), `${file} ${key}: same placeholders and explanations`);
    for (const [, id] of text.matchAll(/\|(\w+)\]/g)) assert(explained[`explain.${id}`], `${file} ${key}: nothing explains ${id}`);
  }
  console.log("ok  ", file, entries.length, "entries");
}
