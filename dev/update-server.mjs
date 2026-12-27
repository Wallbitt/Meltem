// A page with updates, for tests on this PC only. Every start makes a new key, so nothing
// signed here is accepted by a real build.

import { createHash, generateKeyPairSync, randomBytes, sign } from "node:crypto";
import { createServer } from "node:http";

const base64 = (...parts) => Buffer.concat(parts.map((p) => Buffer.from(p))).toString("base64");

/** Signs like minisign, which is what the updater expects. */
function makeKey() {
  const { publicKey, privateKey } = generateKeyPairSync("ed25519");
  const id = randomBytes(8);
  const raw = publicKey.export({ type: "spki", format: "der" }).subarray(-32);
  return {
    pub: base64(`untrusted comment: test key\n${base64("Ed", id, raw)}\n`),
    sign(file, version) {
      const signature = sign(null, createHash("blake2b512").update(file).digest(), privateKey);
      const comment = `timestamp:0\tfile:test-setup.exe\tversion:${version}`;
      const all = sign(null, Buffer.concat([signature, Buffer.from(comment)]), privateKey);
      return base64(`untrusted comment: test\n${base64("ED", id, signature)}\ntrusted comment: ${comment}\n${base64(all)}\n`);
    },
  };
}

/** Starts it. `offer` says what the page has: nothing new, a good update or a bad one. */
export async function startUpdates() {
  const key = makeKey();
  const stranger = makeKey();
  const installer = Buffer.concat([Buffer.from("MZ"), randomBytes(3 * 2 ** 20)]);
  const asked = [];
  let kind = "good";
  const kinds = {
    old: { version: "0.0.1" },
    good: { version: "99.0.0", notes: "Test notes" },
    // Signed with somebody else's key.
    stranger: { version: "99.0.0", signature: stranger.sign(installer, "99.0.0") },
    // An old installer that's passed off as a new one.
    renamed: { version: "99.0.0", signature: key.sign(installer, "0.0.1") },
    // Something changed on the way.
    changed: { version: "99.0.0" },
    // The connection breaks halfway.
    broken: { version: "99.0.0" },
    // Never gets to the end, so there's time to press Stop.
    slow: { version: "99.0.0" },
  };
  const server = createServer((request, response) => {
    asked.push({ url: request.url, headers: request.headers });
    if (kind === "gone") return request.socket.destroy();
    if (request.url === "/latest.json") {
      const { version, notes, signature = key.sign(installer, version) } = kinds[kind];
      const url = `http://127.0.0.1:${server.address().port}/setup.exe`;
      const platforms = Object.fromEntries(["windows-x86_64", "linux-x86_64"].map((p) => [p, { signature, url }]));
      return response.setHeader("Content-Type", "application/json").end(JSON.stringify({ version, notes, platforms }));
    }
    response.setHeader("Content-Length", installer.length);
    if (kind === "slow") return response.write(installer.subarray(0, 2 ** 20));
    if (kind === "broken") return response.write(installer.subarray(0, 2 ** 20), () => response.destroy());
    const file = Buffer.from(installer);
    if (kind === "changed") file[1000] ^= 1;
    response.end(file);
  });
  await new Promise((ready) => server.listen(0, "127.0.0.1", ready));
  return {
    page: `http://127.0.0.1:${server.address().port}/latest.json`,
    key: key.pub,
    asked,
    offer: (next) => (kind = next),
    stop: () => { server.close(); server.closeAllConnections(); },
  };
}
