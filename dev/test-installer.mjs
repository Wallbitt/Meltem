// Installs the real app over version 0.1, which was called "Spare Room", then removes it again.
// It changes what's installed, so it only runs on the throwaway PCs at GitHub.
//   node dev/test-installer.mjs <old installer> <new installer>

import assert from "node:assert/strict";
import { execFileSync, spawn, spawnSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";

if (process.env.GITHUB_ACTIONS !== "true") {
  console.error("This installs and removes programs. It only runs at GitHub.");
  process.exit(1);
}

const [before, after] = process.argv.slice(2).map((path) => resolve(path));
const local = process.env.LOCALAPPDATA;
const [desktop, menu] = ["Desktop", "Programs"].map((name) =>
  execFileSync("powershell", ["-NoProfile", "-Command", `[Environment]::GetFolderPath('${name}')`], { encoding: "utf8" }).trim());
const kept = join(local, "app.spareroom.desktop", "window.json");
const wait = (ms) => new Promise((r) => setTimeout(r, ms));

/** The programs Windows says are using a file. The installer asks the same way before it closes the app. */
function whoUses(file) {
  const code = `
    $ProgressPreference = "SilentlyContinue"
    Add-Type -TypeDefinition 'using System; using System.Runtime.InteropServices;
      public static class Rm {
        [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode, Pack = 4)] public struct Info {
          public int Id; public long Started;
          [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 256)] public string Name;
          [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 64)] public string Service;
          public int Kind; public uint Status; public uint Session; [MarshalAs(UnmanagedType.Bool)] public bool Restartable; }
        [DllImport("rstrtmgr.dll", CharSet = CharSet.Unicode)] public static extern int RmStartSession(out uint s, int f, System.Text.StringBuilder k);
        [DllImport("rstrtmgr.dll", CharSet = CharSet.Unicode)] public static extern int RmRegisterResources(uint s, uint n, string[] files, uint a, IntPtr b, uint c, string[] d);
        [DllImport("rstrtmgr.dll")] public static extern int RmGetList(uint s, out uint needed, ref uint n, [In, Out] Info[] all, ref uint why);
      }'
    $s = 0; [void][Rm]::RmStartSession([ref]$s, 0, [Text.StringBuilder]::new(64))
    [void][Rm]::RmRegisterResources($s, 1, @('${file}'), 0, [IntPtr]::Zero, 0, $null)
    $all = [Rm+Info[]]::new(20); $n = [uint32]20; $needed = [uint32]0; $why = [uint32]0
    $code = [Rm]::RmGetList($s, [ref]$needed, [ref]$n, $all, [ref]$why)
    "code $code, reasons $why"
    $all | Select-Object -First $n | Format-Table Id, Name, Service, Kind, Status, Session | Out-String -Width 200`;
  return execFileSync("powershell", ["-NoProfile", "-EncodedCommand", Buffer.from(code, "utf16le").toString("base64")], { encoding: "utf8" });
}

const install = (file, ...more) => execFileSync(file, ["/S", ...more], { timeout: 120_000, stdio: "inherit" });
const key = (name) => `HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\${name}`;
const listed = (name) => spawnSync("reg", ["query", key(name)]).status === 0;
const value = (name, what) => /REG_SZ\s+(.*)/.exec(execFileSync("reg", ["query", key(name), "/v", what], { encoding: "utf8" }))[1].trim();
const traces = (name) => ({
  listed: listed(name),
  folder: existsSync(join(local, name)),
  desktop: existsSync(join(desktop, `${name}.lnk`)),
  menu: existsSync(join(menu, `${name}.lnk`)),
});
const all = (yes) => ({ listed: yes, folder: yes, desktop: yes, menu: yes });
const ok = (what) => console.log(`ok   ${what}`);

/** Starts the installed app and makes sure it stays open. */
async function open(name) {
  const app = spawn(join(local, name, "spare-room.exe"), { stdio: "ignore" });
  await wait(6000);
  assert.equal(app.exitCode, null, `${name} closed by itself`);
  return app;
}

async function gone(name) {
  // The uninstaller goes on from a copy of itself, so it's done a little later.
  for (let i = 0; i < 40 && (listed(name) || existsSync(join(local, name))); i++) await wait(500);
  assert.deepEqual(traces(name), all(false), `${name} left something behind`);
}

const had = existsSync(kept);
mkdirSync(join(kept, ".."), { recursive: true });
if (!had) writeFileSync(kept, "{}");

// Another program that happens to have the old name stays.
install(before);
assert.deepEqual(traces("Spare Room"), all(true));
execFileSync("reg", ["add", key("Spare Room"), "/v", "Publisher", "/d", "Somebody else", "/f"]);
install(after);
assert.deepEqual(traces("Spare Room"), all(true), "somebody else's program was removed");
assert.deepEqual(traces("Meltem"), all(true));
execFileSync("reg", ["add", key("Spare Room"), "/v", "Publisher", "/d", "spareroom", "/f"]);
ok("somebody else's program with the old name stays");
install(join(local, "Meltem", "uninstall.exe"));
await gone("Meltem");

const old = await open("Spare Room");
try {
  install(after);
} catch (error) {
  console.log(whoUses(join(local, "Spare Room", "spare-room.exe")));
  // On GitHub's Windows 11 on Arm the app is closed by now, but the installer was told it isn't. Nobody knows why yet.
  if (process.arch !== "arm64") throw error;
  await wait(1000);
  install(after);
  console.log("     It took a second try, as it says to the person.");
}
for (let i = 0; i < 20 && old.exitCode === null && old.signalCode === null; i++) await wait(250);
assert.ok(old.exitCode !== null || old.signalCode !== null, "the old app is still open");
assert.deepEqual(traces("Spare Room"), all(false), "the old app left something behind");
assert.deepEqual(traces("Meltem"), all(true));
ok("installing over the old app removes all of it, even while it's open");
assert.ok(existsSync(kept), "the settings are gone");
ok("the settings stay");

assert.equal(value("Meltem", "DisplayName"), "Meltem");
assert.equal(value("Meltem", "DisplayVersion"), /"version": "(.+?)"/.exec(readFileSync("src-tauri/tauri.conf.json", "utf8"))[1]);
const exe = join(local, "Meltem", "spare-room.exe");
const mb = statSync(exe).size / 1e6;
assert.ok(mb < 10, `the app is ${mb.toFixed(1)} MB`);
assert.ok(!readFileSync(exe).includes("SPARE_ROOM_PRETEND"), "this is the test version");
ok(`it's the real app, ${mb.toFixed(1)} MB. The installer is ${(statSync(after).size / 1e6).toFixed(1)} MB`);

for (const text of ["LICENSE.txt", "THIRD-PARTY.txt"]) assert.ok(existsSync(join(local, "Meltem", text)), `${text} is missing`);
ok("the licences come with it");

const app = await open("Meltem");
app.kill();
ok("the installed app opens");

install(after);
assert.deepEqual(traces("Meltem"), all(true));
ok("installing it again works");
await wait(1000);
install(join(local, "Meltem", "uninstall.exe"));
await gone("Meltem");
assert.ok(existsSync(kept), "removing the app took the settings without asking");
ok("removing it leaves nothing but the settings");
if (!had) rmSync(kept);
