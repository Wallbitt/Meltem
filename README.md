# Meltem

Shows what's filling up your Windows PC, says in plain words whether you need it, and clears what comes back by itself.
It's made for people who don't know their way around a PC.

![Meltem's first page: 23 GB is safe to clear, and the drives with what takes up their space](docs/pictures/first-page.webp)

*The pictures are from a real PC.*

## Download

**[Download Meltem from the releases page](../../releases/latest).** It's the file that ends in `setup.exe`.

- **Windows 11, 64-bit.** Windows 10 should work too, but nobody has tried it yet.
- It's small, needs no administrator rights, and never runs in the background.
- **Windows will warn about it**, because it isn't signed yet. The [code signing policy](docs/code-signing.md) says how to
  check your download.
- It speaks English, Greek, Spanish, Italian, German and French.

## What makes it different

### Say how much room you need

You name an amount, and Meltem shows what could go for it, starting with what you'd miss least: leftovers first, then games
that can get smaller and stay installed, then games you haven't played for a year. Things only you can judge are never
picked for you.

![Make room: the things on a drive as white houses by the sea, such as Discord and NVIDIA's files, and a handle to choose how much should be free](docs/pictures/make-room.webp)

### Make all your games smaller without deleting any

Meltem tries a small sample of each and says how much it would give. One button does all of them, and you can pause or stop
whenever you like. You can go on playing them, and make each one big again at any time. If updates make games grow back,
Meltem says so and only does the new files.

How much that gives depends on the game: many are packed tightly already.

![Counter-Strike 2 as a white house that gets lower: 70 GB now, about 65 GB after](docs/pictures/all-games.webp)

![The list of games, with Total War: WARHAMMER III, EA SPORTS FC 27, Counter-Strike 2 and Path of Exile](docs/pictures/games.webp)

### Move a game to another drive

Meltem copies the game, compares every file, and only then removes the old copy. A link stays in the old place, so the
launcher and your shortcuts still find it. Steam moves its own games, and Meltem shows how. Games that no launcher knows
can move too, after a warning that nothing can repair them.

<img src="docs/pictures/move-game.webp" width="540" alt="Moving Euro Truck Simulator 2: how much is free on both drives now and afterwards, and the three steps in Steam">

### See what ate your space

Meltem names the games, apps, folders and files that grew since an earlier check, and by how much. If a drive fills up
steadily, it says when it will be full.

### Look around

The space map shows everything on a drive as blocks, true to size. The colours show what Meltem knows about each thing: safe
to clear, worth a look, a game, or better left alone. Ctrl+F finds big folders and files by name.

![The space map of a drive, with coloured blocks for its folders](docs/pictures/space-map.webp)

## What else it does

- **Quick clean** finds temporary files, crash reports and caches in a moment. You choose what goes, and it asks once more
  before clearing. Graphics caches and programming downloads are on the list too, but not ticked.
- **Check my PC** looks through every drive and sorts what it finds:
  - **Clean:** files that come back by themselves.
  - **Worth a look:** things only you can decide about, such as unpacked archives, copies, old phone backups and data from
    old programs. It warns you about game saves or documents inside. Meltem never deletes these.
  - **Games:** from Steam, Epic, Riot, EA, GOG, Ubisoft Connect, Battle.net, Rockstar, Xbox, Amazon Games, itch.io and
    folders called "Games", with a button to uninstall.
  - **Apps:** your biggest programs, with the space each one really takes and a button that leads to uninstalling it in
    Windows. Apps from the Microsoft Store aren't listed, because Windows keeps their folders closed.
  - **What must stay:** Windows and your installed programs.
- **Easy to read:** bigger text, light, dark and high contrast backgrounds, colours for red-green and blue-yellow colour
  blindness or patterns without colours, and animations on or off. It's made to work with the keyboard and screen readers.
- Point at any underlined word for a short explanation. Tab and Esc work too.

**What it doesn't do:** it doesn't clean the registry, promise more speed, or delete things without asking.

## How clearing stays safe

- If the app isn't sure, it says "Worth a look", never "Safe".
- Only the folders written down in [`known.rs`](crates/core/src/known.rs) can be cleared. The screens send numbers, never paths.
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

## If a browser's cache can't be cleared

Some antivirus programs, ESET for example, let only the browser itself touch its files, even while it's closed. Meltem
then says so and clears nothing there. That lock also helps keep harmful programs away from your passwords, so leave it
on. Meltem never tries to get around it.

Press "Clear it in Firefox" (or whichever browser it is) instead. Meltem opens the browser, shows what to press, and says
how much space came back.

## How making games smaller stays safe

It uses the file compression that's built into Windows 10 and 11. Every file keeps its name, date and contents, and Windows
unpacks it whenever the game reads it.

- Only games that Steam, Epic, EA, GOG, Ubisoft Connect or Rockstar know about, because those can check and repair their files.
- Games with protection against cheating stay as they are, and so do all games from Riot and Battle.net. Meltem goes by the
  names of the files, so it can miss a protection it doesn't know.
- Games that load with DirectStorage stay as they are: that needs files at full size.
- Programs, saves and small files inside a game aren't touched, and links are never followed.
- It doesn't start while the game is running, and stops if you open it. When it does all of them, it waits instead until you
  close the game. Files a program is writing to are skipped.
- It keeps 1 GB free, and never asks for administrator rights. A game in a folder that needs them stays as it is.

## How moving games stays safe

This has been tried a lot with made-up games, but hardly at all with real ones. Start with a small game. See [platform support](docs/platform-support.md).

- Only for games from Epic, EA, GOG, Ubisoft Connect and Rockstar, and for games in a folder called "Games" that no launcher
  knows. Nothing can repair or download those again, so Meltem says that first. Games with protection against cheating stay
  where they are.
- Every byte of the copy is read back from the drive and compared before anything else happens. You can stop until then.
- The old copy goes file by file, and only what was copied. Anything that turned up since stays.
- At every moment there's one whole copy. If the PC goes off halfway, Meltem puts the game back in its place the next time it
  opens, and asks before it removes a leftover copy.
- It doesn't start while the game is running or a program has one of its files open. It keeps 10 GB free on the other drive, and
  both drives need Windows' own format, NTFS.
- From then on the game needs that drive. On a slower one it takes longer to load.

## What leaves your PC

- Meltem never sends anything about your files or your PC.
- **What grew:** to compare checks, Meltem remembers up to eight of them on your PC: names, places and sizes of the big things it
  listed. It also writes down how much was free on each day you opened it. That never leaves your PC, and goes away if you
  remove Meltem together with its data.
- **Error report:** if something goes wrong, Meltem writes it down in a small file on your PC, without file names, folders or
  account names. You can read, copy or delete it under Settings, About. It never goes anywhere by itself.
- **Updates:** when it opens, Meltem asks its [releases page](../../releases) on GitHub for the newest version number. Like any
  website, GitHub sees your internet address. You can switch it off in Settings. Nothing is installed until you press Update,
  and only if it's signed with Meltem's own key.

## For developers

Meltem is written in Rust with [Tauri](https://tauri.app), and plain HTML, CSS and JavaScript for the screens.
[How to build and test it](docs/building.md) also says where things are.
[Platform support](docs/platform-support.md) lists which PCs the tests cover and which they don't.

## Licence

Copyright © 2026 Wallbitt. You may use, change and share Meltem under the [GNU General Public License, version 3](LICENSE).
Whoever passes on a changed version has to share its code under the same licence. It comes without any warranty.
[THIRD-PARTY.txt](THIRD-PARTY.txt) lists what Meltem is built from, with their licences.
