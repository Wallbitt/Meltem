# Building and testing Meltem

## Build and run

All commands run in the main folder of the project.

Needs [Rust](https://rustup.rs) and the Visual Studio C++ build tools.

```powershell
cargo build --release -p spare-room
```

The app is then at `target\release\spare-room.exe`.

The installer is made with [Tauri's command-line tool](https://v2.tauri.app/distribute/windows-installer/), run in the main
folder: `tauri build`. It ends up in `target\release\bundle\nsis`. It isn't signed, so Windows warns about it.
[Making a release](releasing.md) has the rest.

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
| `crates/core/src/moving.rs` | Moves games to another drive, and puts them back if that was cut off |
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
| `ui/library.js` | All games smaller at once: the card, the page and what runs in the background |
| `ui/moving.js` | The window for moving a game, and the note about a move that was cut off |
| `ui/uninstalling.js` | Notices when a game or app was uninstalled |
| `ui/clearing.js` | The window that asks, clears and says what happened |
| `ui/problems.js`, `ui/updates.js` | What went wrong with the error report, and new versions |
| `dev` | Design preview, tests for the screens, sample data and the icon script |
| `src-tauri/installer` | What the installer adds: its picture, Greek, and removing version 0.1 |
| `THIRD-PARTY.txt`, `dev/third-party.mjs` | What Meltem is built from, with everyone's licence, and the script that writes it. Run it after changing `Cargo.lock` |
| `docs/platform-support.md` | Other versions of Windows, Linux, and measurements |

## Test

**Never test clearing on real files.** The tests make up a PC in a temporary folder.

```powershell
cargo test --workspace --features cleanup-core/pretend
```

One of them, `crates/core/tests/anything.rs`, makes up PCs at random, clears them, and goes by its own list of what may be
gone afterwards. It tries 60. To try more:

```powershell
$env:PCS = 1000; cargo test -p cleanup-core --features pretend --test anything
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

GitHub can run all of this on clean Windows PCs, but only when somebody starts it: it uses up a lot of the account's minutes.
The button for it (Actions, Tests, Run workflow) shows up once `test.yml` is in `main`. It also installs the real app over version 0.1 and removes it
again (`dev/test-installer.mjs`). That changes what's installed, so it refuses to run anywhere else.

These two only read, so they're fine on a real PC. The first lists what the app finds, the second times it:

```powershell
cargo run --release -p cleanup-core --example report
```

```powershell
cargo run --release -p cleanup-core --example speed
```
