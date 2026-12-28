# Meltem: platform support and porting notes

Written 27 December 2026, while the app was still being changed. Check names and paths against the code before relying on them.

"Untested" and "to confirm" mean exactly that. Nothing here has been run on Windows 10 or Linux.

## Read this first: never test clearing on real files

**If you're an AI or a script working on this project, this rule comes before everything else in this file.**

Clearing is permanent. It skips the Recycle Bin and can't be undone.

- **Never** press Clear or Quick clean in the normal app, and never call the `clear` command or the `clear` functions on a real PC's folders. Only the person who owns the PC does that.
- **Never** loosen a safety check, or skip or delete a safety test, to make something pass.
- **Do** test clearing on a made-up PC in a temporary folder:

```powershell
cargo test -p cleanup-core --features pretend
```

- To try the real window, use a build with the `pretend` feature and point `SPARE_ROOM_PRETEND` at a made-up folder. Before clearing anything, make sure the drives and files shown are the made-up ones.
- Checking only reads, so a full check on a real PC is fine.
- If you're not sure whether something touches real files, stop and ask.

## What the app is

A desktop app, not a website. It finds what fills up a PC's drives, explains it in plain words, and clears only what comes back by itself. It's for people who don't know their way around a PC.

- **Engine:** Rust, in `crates/core`
- **Window:** Tauri 2, in `src-tauri`
- **Screens:** plain HTML, CSS and JavaScript in `ui`, with no bundler or npm packages. They're built into the .exe and shown through WebView2.

## Current support

| System | Status |
|---|---|
| Windows 11, 64-bit | Works. The only system it has been used on. The tests also run on Windows Server 2022 and 2025 |
| Windows 10, 64-bit | Should work, untested |
| Windows 7, 8, 8.1 | No. Normal Rust builds and current WebView2 don't support them |
| Windows 11 on Arm | The normal version runs there: the engine's tests, the window and the installer were tried at GitHub. No separate build |
| 32-bit Windows | No separate build made, untested |
| Linux | No. The engine depends on Windows |

## Which PCs the tests cover

All of it on made-up PCs, on Windows Server 2022 and 2025 and on Windows 11 on Arm, which is the only one of the three
that people have at home. `crates/core/tests/setups.rs` has the unusual ones.

**Covered**

- Records of all 12 launchers, both of Epic's, several Steam libraries, one of them on a missing drive, and games moved with a link
- Windows on another drive than C, account names in Greek, paths over 400 letters, a new PC with nothing on it
- Another person's files on the same PC, personal folders on another drive or in OneDrive
- Chrome, Edge, Brave, Vivaldi, Opera, Opera GX, Yandex, Chromium and Firefox, also with several people
- A locked browser folder, as some antivirus programs do it, and files or folders without the right to change them
- Programs from Windows' list of apps, also without a folder written down, several in one folder, and one inside another
- OneDrive files that are only online, files with a second name in another folder, and a drive that goes away after a check
- Drives in exFAT and FAT32, the formats of many external drives. Clearing has to work there
- Drives in ReFS, the format of a "Dev Drive". Caches can be cleared there. Nothing in a temporary folder counts as old,
  because older versions don't write down when something was moved there. The same goes for exFAT and FAT32
- A drive locked by BitLocker, and a drive unplugged in the middle of a check
- A drive without a single free byte while clearing
- An account without administrator rights
- Real Chrome, Edge and Firefox on a made-up PC (`crates/core/tests/real_programs.rs`). Somebody signs in on a page, the cache
  is cleared, and they come back: still signed in, everything the page saved is there, and no other file changed. While the
  browser is open, nothing goes
- A real program made smaller like a game (a copy of Firefox). It starts as fast as before, and its files stay the same
- Games moved to another drive, on from there and back, with a mistake and with the PC going off at every step
  (`crates/core/tests/moving.rs`), with and without a launcher. There's always a whole game in its old place or at the link. Run on a Windows 11 PC and on
  Linux, not yet on the other systems above
- Programs that came with Windows' own installer (.msi), which doesn't write down where they are
- PCs made up at random, with cache folders in the wrong places, documents and links hidden in caches, and changes between the check and clearing (`crates/core/tests/anything.rs`). Afterwards only what may go is gone

**Not covered yet, most important first**

1. **Windows 10.** GitHub doesn't have it. Windows Server 2022 is close, but not the same
2. **Real launchers.** The records of the six newest ones and of Epic's new launcher are made up after what other
   programs read. None of them has been seen on a real PC
3. **Real antivirus programs.** The locked folder only imitates one. Windows' own Defender answers the same when it protects
   a folder ("Controlled folder access", tried on Windows 11 with a small program, not with Meltem): deleting is refused
4. **Playing a game that was made smaller**, and how much slower it loads, above all from a hard disk
5. **Launchers and moved games.** Whether each launcher starts, updates, repairs and uninstalls a game through a link, and
   whether an update keeps the link
6. **Slow PCs:** hard disks and 4 GB of memory. GitHub's PCs have very slow disks: the first full check there took 5 to 11 minutes
   for 1.2 to 1.5 million files, and 8 to 15 s once the disk's contents were in memory. So it's the disk that takes the time, and
   more threads don't help. After 20 s the screen says that this is normal
7. **Two screens with different scaling.** The window is tried at the size a small laptop has left at 150 percent
8. **Windows in another language.** Folders are asked from Windows itself, so it should work

**Fixed, but not tried on a real PC yet**

- On Windows 11 on Arm, installing over the app while it was open closed it, but said it didn't. Windows' own service
  "XtaCache", which translates new programs for the Arm processor, was reading the same file, and Windows can't close that.
  The installer now closes the app itself and waits up to 15 s for whoever is left (`src-tauri/installer/hooks.nsh`).
  Tried in Wine with an imitation of what Windows had answered. Run `dev/test-installer.mjs` on Arm before updates are
  turned on, because they're installed the same way

**Known and not solved**

- On a drive in ReFS on Windows Server 2022, a cache file goes even if a program only has it in memory. In NTFS, and in
  ReFS on newer versions, it stays. Browsers and apps that are open are skipped either way

Games from other launchers, such as Wargaming or Minecraft, and itch games outside of its usual folder, count as programs or
folders. They're never cleared, but Meltem doesn't call them games.

## Rules any port must keep

1. When unsure, call something "Worth a look", never "Safe".
2. Clear only folders listed in `known.rs`. The screens send finding numbers, never paths.
3. Look each folder up again right before clearing.
4. Never follow links out of a folder.
5. Never delete a file that a program is using.
6. Don't ask for administrator or root rights.
7. Leave saves, documents, photos and videos alone in temporary folders.
8. Report freed space as measured, and say what was skipped.
9. Test clearing on a made-up PC in a temporary folder, never on real files.

## Windows 10

Recommended. It's a small job.

- [ ] **WebView2:** (the installer does this, but it hasn't been tried on Windows 10) the app doesn't open without it. Most up-to-date Windows 10 PCs have it. Have the installer add it when it's missing, using Tauri's `webviewInstallMode` setting.
- [ ] **Cleanup page:** done in `cleanup_page` in `src-tauri/src/main.rs`, which opens `ms-settings:storagesense` on Windows 10. Still to confirm there.
- [x] **Wording:** the texts only name Windows Settings and Apps, which Windows 10 has too.
- [ ] **Font:** `style.css` asks for Segoe UI Variable, which comes with Windows 11, then falls back to Segoe UI. Check the layout with the fallback.
- [ ] **Clearing:** run the tests in `crates/core/tests/clearing.rs` on Windows 10, especially open files, read-only files and folder links.
- [ ] **Whole app:** try it on a real Windows 10 PC or a virtual machine.

## Linux

Not recommended for now: the audience is mostly on Windows, and BleachBit already covers Linux.

### Could mostly be reused

- The screens and their text, apart from Windows-specific wording
- `scan.rs`: adding up sizes. The Windows-only parts already have fallbacks
- `names.rs`: matching archives to unpacked folders
- `twins.rs`: finding files that look like copies
- The structure of `rules.rs`, but not its system folder names

### Would need new work

| File | What's Windows-only | What Linux needs |
|---|---|---|
| `places.rs` | Known Folders API; `detect()` returns nothing elsewhere | XDG folders: `~/.cache`, `~/.config`, `~/.local/share` |
| `known.rs` | Every cache path and `.exe` name | A new table, with each entry researched. Not everything in `~/.cache` is certain to be disposable |
| `apps.rs` | Folders from Windows' list of apps | The package manager's own list and sizes |
| `icons.rs` | Reads .exe and .ico files, and where Windows' list of apps says an icon is | `.desktop` files and the icon folders they name; games keep their .exe under Proton |
| `launchers.rs` | Registry; the records of all launchers | Steam's Linux folders and Proton prefixes, Flatpak Steam, Heroic, Lutris. Proton prefixes can hold the only copy of game saves |
| `pc.rs` | Drive letters, installed programs from the registry | Mount points without virtual or network drives; apt, dnf, pacman, Flatpak and Snap |
| `running.rs` | Exclusive opening, `.exe` names | See "Safe deleting" |
| `clear.rs` | Refusing to delete open files | See "Safe deleting" |
| `rules.rs` | Program Files, pagefile.sys, AppData, Recycle Bin | Linux system folders, swap files, `~/.local/share/Trash` |
| `main.rs` | explorer.exe, `ms-settings:`, `shell:` | `xdg-open` and the desktop's file manager; settings pages differ by desktop |
| `tests/clearing.rs` | Runs on Windows only | Its own version of every safety test |
| `tauri.conf.json` | NSIS installer, `.ico` icon | AppImage, .deb, .rpm or Flatpak, and PNG icons. Tauri uses WebKitGTK on Linux instead of WebView2 |

### Safe deleting: solve this first

On Windows, one call both checks that nobody has the file open and deletes it. Linux lets you delete a file while a program uses it, so **the fallback in `clear.rs` (`fs::remove_file`) isn't safe enough to ship**.

- Check whether files are open through `/proc/*/fd` and `/proc/*/maps`. This misses programs owned by other users and leaves a short gap between checking and deleting.
- Refuse the whole folder if its program is running.
- Chromium-based browsers use a `SingletonLock` link on Linux, not `lockfile`. To confirm.
- If a check can't give an answer, skip the folder.

### Suggested order

1. Make the scanner and rules work read-only, with clearing switched off.
2. Research and write the Linux table of known folders.
3. Design safe deleting and port every safety test.
4. Turn clearing on.
5. Adapt the wording, then package it.

## Keeping it lightweight

Decision: stay with Tauri. The heavy work is already in Rust, so a native window (Slint, egui) would mainly save memory while the app is open, and cost simplicity and accessibility.

### Rules

1. Never run in the background: no startup entry, tray icon or service.
2. Keep the screens plain, with no large frameworks.
3. Free the scan data once the results are ready. Keep only the report and the big folders for the space map.
4. Think twice before adding a dependency, and compare the .exe size before and after.

### What to measure

Use a release build, and write down the PC, the date and the number of files. Close other heavy programs first.

| What | How | Known so far | Target |
|---|---|---|---|
| .exe size | Size of `target/release/spare-room.exe` | 9.1 MB (version 1), 9.2 MB (version 2), 8.8 MB (0.3.0) | Under 10 MB |
| Full check | 5 runs in a row; note the first separately and take the median of the rest | 4.5 to 5 s (version 1), 4.7 s (version 2; first run 7.3 s), 2.76 million files | No slower than version 1 without a good reason |
| Quick check | Same as above | 1.6 s (first run 1.8 s), 224,000 files | About 1 s |
| Memory when idle | `spare-room.exe` plus its own `msedgewebview2.exe` child processes, 1 minute after opening | 187 MB in 7 processes, measured after 30 s | 200 MB or less |
| Memory during a check | Highest total during a full check | 231 MB | 250 MB or less |
| Memory after a check | Same total, 1 minute after the results appear | 203 MB, measured after 20 s | Close to idle |
| Processor use when idle | Average over 1 minute | 0.1% of one core over 15 s | About 0% |
| After closing | Look for processes left behind | None | None |

- Version 2 was measured on 27 December 2026 on the development PC (Windows 11 Pro, build 26300) with other programs open. Repeat with `node dev/measure.mjs` and the `speed` example. Both only read.
- Count only the WebView2 processes that belong to Meltem. Other apps use the same program name.
- The 8.4 s seen once didn't hold up, but version 2 is still about 1.5 s slower than version 1. Nobody has measured 0.3 on that PC yet.
- To make it faster, time the scan and the rules separately. The rules used to compare every folder with everything found before it. On a made-up PC with 174,000 files, 350 programs, 300 games and 1,445 things found, a full check took 44 s because of that. `within.rs` looks folders up instead, and the same check takes about 0.6 s with the same results. Next would be `old_things`, `measure` and the file samples in `twins.rs`.
- The space map keeps only folders from 32 MB and files from 20 MB. On that made-up PC the whole engine needed 29 MB of memory.
- A full check only reads, so it's fine on a real PC. **Never test clearing on real files.** Use the tests, or a build with the `pretend` feature:

```powershell
cargo test -p cleanup-core --features pretend
```

```powershell
cargo run --release -p cleanup-core --example report
```

## Game launcher

A separate project that hasn't been planned yet. Linux and the Steam Deck suit it better than they suit Meltem, so decide on Linux before starting. If the answer is yes, keep finding games, starting games and system paths behind one interface per system from the first day.

It may stay open while someone plays, so memory matters much more than in Meltem. Compare Tauri with a native window before starting, and close the window or shrink to almost nothing when a game starts.

## Before giving it to other people

- [x] **Back up the project.** It's on GitHub, with its history.
- [ ] **Never ship a build with the `pretend` feature.** It's only for tests.
- [ ] **Keep `target/report.json` private.** It lists real file and folder names from the PC it was made on.
- [ ] **Sign the app, or expect a warning.** Windows SmartScreen usually warns about unsigned apps from unknown makers. Don't tell people to turn off their antivirus.
- [ ] **Try it on a second PC** with different programs, another graphics card and a slower drive.
