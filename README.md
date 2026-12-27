# Meltem

A Windows app that shows what's filling up your drives, says in plain words whether you need it, and clears what comes back by itself. It's made for people who don't know their way around a PC.

## What it does

- **Quick clean** finds temporary files, crash reports and caches in a moment. Choose whole kinds of things or single programs, and it asks once more before clearing. Graphics caches and programming downloads are on the list too, but not ticked.
- **Check my PC** looks through every drive and sorts what it finds:
  - **Clean:** files that come back by themselves, ready to choose from.
  - **Worth a look:** things only you can decide about, such as unpacked archives, copies, old phone backups and data from old programs. It warns you about game saves or documents inside. Meltem never deletes these.
  - **Games:** from Steam, Epic, Riot, EA, GOG, Ubisoft Connect, Battle.net, Rockstar, Xbox, Amazon Games, itch.io and
    folders called "Games", with a button to uninstall.
  - **Apps:** your biggest programs, with the space each one really takes and a button that leads to uninstalling it in
    Windows. Apps from the Microsoft Store aren't listed, because Windows keeps their folders closed.
  - **What must stay:** Windows and your installed programs.
- **Make room:** the first page asks how much space you need. Name an amount, and it shows what could go for it, starting with what you'd miss least:
  leftovers first, then games that could get smaller and stay installed, then games you haven't played for a year. What only
  you can judge, big programs for example, is never picked for you. Once you've uninstalled a game or app, it notices without a new check.
- **Smaller games:** makes a game take up less space without deleting it, after trying a small sample to see what it would
  give. You can go on playing it, and make it big again at any time.
- **Space map:** everything on a drive as blocks, true to size, to look into. The colours show what Meltem knows about each
  thing: safe to clear, worth a look, a game, or better left alone. Ctrl+F finds big folders and files by name, on all drives.
- **What grew:** names the games, apps, folders and files that took up more space since an earlier check, by how much, and gives you
  a button for each. It also names big new things no list has, such as a film in Downloads, says when a Steam game that grew
  was updated, and how much it can't name.
- **Free space over time:** a line for each drive. If one fills up steadily, Meltem says when it will be full, months or weeks
  before. One big game doesn't count as steadily.
- Games, browsers and apps show their own icons, read from their own files. Nothing is run or downloaded for that.
- Point at any underlined word for a short explanation. Tab and Esc work too.
- It speaks English, Greek, Spanish, Italian, German and French.
- **Settings** has bigger text, light, dark and high contrast backgrounds, colours for red-green and blue-yellow colour
  blindness or patterns without colours, animations on or off, what starts ticked, and which drives to check.
- It opens where you closed it: same place, same size.

## What leaves your PC

- Meltem never sends anything about your files or your PC.
- **What grew:** to compare checks, Meltem remembers up to eight of them on your PC: names, places and sizes of the big things it
  listed. It also writes down how much was free on each day you opened it. That never leaves your PC, and goes away if you
  remove Meltem together with its data.
- **Error report:** if something goes wrong, Meltem writes it down in a small file on your PC, without file names, folders or
  account names. You can read, copy or delete it under Settings, About. It never goes anywhere by itself.
- **Updates:** this isn't switched on yet. Once it is, Meltem asks its download page for the newest version number when it
  opens. Like any website, that page sees your internet address. You can switch it off in Settings, and nothing is
  installed until you press Update.

## If a browser's cache can't be cleared

Some antivirus programs, ESET for example, let only the browser itself touch its files, even while it's closed. Meltem
then says so and clears nothing there. That lock also helps keep harmful programs away from your passwords, so leave it
on. Meltem never tries to get around it.

Press "Clear it in Firefox" (or whichever browser it is) instead. Meltem opens the browser, shows what to press, and says
how much space came back.

## How clearing stays safe

- If the app isn't sure, it says "Worth a look", never "Safe".
- Only the folders written down in `crates/core/src/known.rs` can be cleared. The screens send numbers, never paths.
- Each folder is looked up again right before clearing, and links are never followed.
- Files a program is using stay. If the program itself has to be closed first, the app says so.
- In the temporary folder, only things untouched for a week go, or for 14 or 30 days if you choose that. Anything a person could have made stays: documents,
  pictures, videos, music, saves, code and zip files, whatever was opened from an archive, and installed programs.
- Each temporary thing gets a second look right before it goes, and folders are held in place while they're emptied.
- Some files have a second name in another folder (a hard link) and stay there. What came back is counted without them, and
  Meltem says so. The size shown before clearing still includes them. Two names for one file are never called copies.
- It never asks for administrator rights. What needs them is left to Windows' own cleanup page.
- The first page adds up how much you got back so far. Only totals are kept, never names, and they stay on your PC.
- Cleared files skip the Recycle Bin, so this can't be undone. The app says that before you confirm.

## How making games smaller stays safe

It uses the file compression that's built into Windows 10 and 11. Every file keeps its name, date and contents, and Windows
unpacks it whenever the game reads it.

- Only games that Steam, Epic, EA, GOG, Ubisoft Connect or Rockstar know about, because those can check and repair their files.
- Games with protection against cheating stay as they are, and so do all games from Riot and Battle.net. Meltem goes by the
  names of the files, so it can miss a protection it doesn't know.
- Games that load with DirectStorage stay as they are: that needs files at full size.
- Programs, saves and small files inside a game aren't touched, and links are never followed.
- It doesn't start while the game is running, and stops if you open it. Files a program is writing to are skipped.
- It keeps 1 GB free, and never asks for administrator rights. A game in a folder that needs them stays as it is.

## Build and run

Needs [Rust](https://rustup.rs) and the Visual Studio C++ build tools.

```powershell
cargo build --release -p spare-room
```

The app is then at `target\release\spare-room.exe`.

The installer is made with [Tauri's command-line tool](https://v2.tauri.app/distribute/windows-installer/), run in this
folder: `tauri build`. It ends up in `target\release\bundle\nsis`. It isn't signed, so Windows warns about it.

Version 0.1 was called "Spare Room". The installer removes it and keeps its settings (`src-tauri/installer/hooks.nsh`).

## Where things are

| Path | What it does |
|---|---|
| `crates/core/src/scan.rs` | Reads the drives and adds up sizes |
| `crates/core/src/rules.rs` | Decides what each thing is and how careful to be |
| `crates/core/src/known.rs` | The only folders that can be cleared, and how |
| `crates/core/src/clear.rs` | Clears them |
| `crates/core/src/map.rs` | What a check saw, folder by folder, for the space map |
| `crates/core/src/shrink.rs` | Makes games smaller and big again |
| `crates/core/src/icons.rs`, `ui/icons.js` | Reads the icons of games and programs from their own files, and shows them |
| `crates/core/src/launchers.rs` | Reads the launchers' own records of what they installed |
| `crates/core/src/games.rs` | Finds the games those name, and the ones in folders called "Games" |
| `crates/core/src/apps.rs` | Finds the other programs, and how much space each one takes by itself |
| `src-tauri` | The desktop window |
| `src-tauri/src/errors.rs` | The error report, and what's taken out of it |
| `src-tauri/src/place.rs` | Remembers where the window was |
| `src-tauri/src/update.rs` | Looks for updates and installs them |
| `ui` | The screens. `ui/text` has every word, one file per language |
| `ui/app.js` | The list of pages and switching between them. Each page has its own file: `overview.js`, `clean.js`, `lists.js`, `settings-page.js` |
| `ui/room.js`, `ui/plan.js` | "Make room": the page, and what it picks |
| `ui/grew.js`, `ui/grown.js`, `ui/history.js` | "What grew": the page, how two checks are compared, and what's remembered about them |
| `ui/free-space.js`, `ui/trend.js` | Free space over time: the chart, and how it's worked out when a drive is full |
| `ui/freed.js` | Adds up what came back so far |
| `ui/map.js` | "Space map": the page, its picture, and finding things by name |
| `ui/shrinking.js`, `ui/estimates.js` | The window for making a game smaller, and samples of how much that would give |
| `ui/uninstalling.js` | Notices when a game or app was uninstalled |
| `ui/clearing.js` | The window that asks, clears and says what happened |
| `ui/problems.js`, `ui/updates.js` | What went wrong with the error report, and new versions |
| `dev` | Design preview, tests for the screens, sample data and the icon script |
| `src-tauri/installer` | What the installer adds: its picture, Greek, and removing version 0.1 |
| `docs/platform-support.md` | Other versions of Windows, Linux, and measurements |

## Test

**Never test clearing on real files.** The tests make up a PC in a temporary folder.

```powershell
cargo test --workspace --features cleanup-core/pretend
```

Check that every language has the same entries (needs [Node.js](https://nodejs.org)):

```powershell
node dev/test-text.mjs
```

Try the plan behind "Make room" on made-up lists:

```powershell
node dev/test-plan.mjs
```

Try "What grew" on made-up checks:

```powershell
node dev/test-grown.mjs
```

Try free space over time on made-up days:

```powershell
node dev/test-trend.mjs
```

Try the real window on a made-up PC, in every language and three sizes:

```powershell
cargo build -p spare-room --features pretend
```

```powershell
node dev/test-app.mjs
```

GitHub runs all of this on every push, on clean Windows PCs. It also installs the real app over version 0.1 and removes it
again (`dev/test-installer.mjs`). That changes what's installed, so it refuses to run anywhere else.

These two only read, so they're fine on a real PC. The first lists what the app finds, the second times it:

```powershell
cargo run --release -p cleanup-core --example report
```

```powershell
cargo run --release -p cleanup-core --example speed
```
