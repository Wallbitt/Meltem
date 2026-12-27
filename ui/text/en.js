// The words on screen. Every language file has exactly the same entries as this one.
//
// {name} is filled in by the app. [words|cpu] shows an explanation from `explain` when
// someone points at the words. Entries with "one" and "other" change with the number.

export default {
  language: "English",

  app: {
    name: "Meltem",
    title: "See what's filling up your PC",
    quick: "Quick clean",
    quickText: "Clears [temporary files|temp] and [caches|cache]. Programs make them again when they need them.",
    full: "Check my PC",
    fullText: "Looks through your drives and says, in plain words, what's big and whether you need it.",
    promise: "Nothing is cleared until you say so.",
    again: "Check again",
    stop: "Stop",
    stopping: "Stopping",
    close: "Close",
    looking: "Looking through your drives",
    lookingQuick: "Looking for things to clear",
    counter: "{files} files, {size}",
    footnote: "Checked {files} files in {time}.",
    unreadable: "Windows kept {folders} protected folders closed, so their sizes aren't included.",
  },

  window: {
    minimise: "Minimise",
    maximise: "Maximise",
    restore: "Restore the window size",
  },

  pages: {
    label: "Pages",
    overview: "Overview",
    clean: "Clean",
  },

  home: {
    safe: "is safe to clear",
    check: "Only you can decide about these",
    biggest: "Biggest: {name}, {size}",
    keep: "Windows and your programs",
  },

  /** What a page will show, before the first check. */
  before: {
    clean: "Caches, temporary files and crash reports that come back by themselves show up here.",
    check: "Big things you may have forgotten show up here, for you to decide.",
    games: "Your games show up here, with their size and when you last played.",
    keep: "The big things your PC needs show up here, so you know where the space went.",
  },

  clean: {
    title: "Choose what to clear",
    recommended: "Recommended",
    all: "Select all",
    none: "Select none",
    chosen: "{size} chosen",
    nothing: "Nothing chosen",
    once: "This can't be undone. You'll be asked once more first.",
    of: "of {size}",
    what: "What it is",
    can: "Can I delete it?",
    yes: "Yes, safe",
    after: "What happens afterwards",
  },

  settings: {
    title: "Settings",
    look: "Look",
    language: "Language",
    theme: "Background",
    themes: { system: "Same as Windows", light: "Light", dark: "Dark", contrast: "High contrast" },
    colors: "Colours",
    colorSets: {
      standard: "Standard",
      redGreen: "For red-green colour blindness",
      blueYellow: "For blue-yellow colour blindness",
      none: "No colours, patterns instead",
    },
    size: "Text size",
    sizes: { normal: "Normal", large: "Large", largest: "Largest" },
    example: "This is how text looks at this size.",
    motion: "Animations",
    motions: { on: "On", off: "Off" },
    cleaning: "Cleaning",
    ticked: "Ticked by default",
    tickedText: "Quick clean starts with these ticked. You can still change your mind every time.",
    ask: "Ask before clearing",
    askText: "Always on. Nothing is ever cleared without your yes.",
    checking: "Checking",
    drives: "Drives to check",
    drivesText: "This is for the full check. Quick clean always looks in the usual places.",
    hidden: "Things you chose not to see",
    hiddenNone: "You haven't hidden anything.",
    about: "About",
    version: "Version {version}",
    never: "Meltem never touches your documents, photos, videos, games or passwords, and it never runs in the background.",
    summaryLater: "Check your PC first, then you can copy a summary.",
  },

  drives: {
    free: "{free} free of {total}",
    full: "Nearly full",
    title: "Where the space went",
    share: "{size}, {percent} of the drive",
    parts: {
      programs: "Windows and programs",
      games: "Games",
      check: "Worth a look",
      safe: "Safe to clear",
      other: "Everything else",
      free: "Free",
    },
    table: "Show as a table",
    drive: "Drive",
  },

  grew: {
    title: "Since {date}",
    less: "{drive} has {size} less free space.",
    more: "{drive} has {size} more free space.",
    most: "Grew most:",
    nothing: "Nothing grew by much.",
  },

  headline: {
    tidy: "Your PC looks tidy.",
    nothing: "Meltem didn't find anything big to clear.",
  },

  tabs: {
    safe: {
      name: "Safe to clear",
      text: "None of your own files are in here. Tick what you want to clear.",
      empty: "Nothing here. There are no large files that are certain to be safe.",
    },
    check: {
      name: "Worth a look",
      text: "You may not need these, but only you can tell. Meltem never deletes them. Open the folder and look before you decide.",
      empty: "Nothing here. Meltem didn't find anything big that looks forgotten.",
    },
    games: {
      name: "Games",
      text: "Every game Meltem found. Uninstall a game to remove it. Deleting its folder can leave things behind.",
      empty: "No games found.",
    },
    keep: {
      name: "What must stay",
      text: "These are big, but your PC needs them. They're here so you know where the space went.",
      empty: "Nothing here.",
    },
  },

  list: {
    tick: "Clear {name}",
    showInFolder: "Show in folder",
    showNamed: "Show {name} in its folder",
    showAll: "Show all {n}",
    details: "Details",
    where: "Where it is",
    inside: "Biggest things inside",
    ifGone: "Without it:",
    keep: "Stop showing this",
    kept: { one: "{n} thing you chose not to see", other: "{n} things you chose not to see" },
    unkeep: "Show it again",
    changed: "Last changed: {when}",
    unpackedTo: "Looks like the packed copy of {path}",
    copies: { one: "{n} identical file", other: "{n} identical files" },
    stays: "{size} is newer or may matter to you, so it stays.",
    byWindows: "Only Windows can clear this.",
    openCleanup: "Open Windows cleanup",
    openBin: "Open the Recycle Bin",
    openApps: "Open the list of apps",
  },

  games: {
    sort: "Order",
    biggest: "Biggest first",
    unplayed: "Not played for longest first",
    played: "Last played: {when}",
    notKnown: "Last played: not known",
    uninstall: "Uninstall",
    uninstallSteam: "Uninstall in Steam",
    uninstallNamed: "Uninstall {name}",
  },

  clear: {
    title: "Clear {size}?",
    yours: "Your documents, photos, games and passwords stay.",
    forever: "This skips the Recycle Bin, so it can't be undone.",
    no: "Keep everything",
    yes: "Clear {size}",
    working: "Clearing",
    soFar: "{size} cleared so far",
    nothing: "There's nothing worth clearing right now.",
    nothingText: "Come back when space is running low.",
    done: "You got back {size}",
    doneNone: "Nothing was cleared",
    stopped: "Stopped. You got back {size}",
    freeNow: "{drive} now has {free} free.",
    comesBack: "Some of this will come back as you use your PC. That's normal.",
    stayed: "What stayed",
    open: "{name}: close it first, then try again. It may still be running next to the clock.",
    changed: "{name}: something changed since the check. Check again first.",
    notAllowed: "{name}: Meltem can't clear this.",
    inUse: "{name}: {size} is being used by an open program.",
    denied: "{name}: Windows or your antivirus is protecting {size}.",
  },

  summary: {
    button: "Copy a summary",
    done: "Copied",
    title: "Meltem summary, {date}",
    hint: "Totals only, no file names. Handy to send to someone who's helping you.",
  },

  kinds: {
    shaderCache: {
      name: "Graphics caches",
      what: "Your [graphics card|gpu] keeps prepared [shaders|shader] here so games run smoothly.",
      after: "games may stutter a little the first time you play them again.",
    },
    tempFiles: {
      name: "Temporary files",
      what: "Files programs left behind while they worked. Only ones untouched for a week are included.",
      after: "you shouldn't notice anything.",
    },
    crashReports: {
      name: "Crash reports",
      what: "Notes Windows saved when a program crashed.",
      after: "nothing changes, unless someone helping you asked for them.",
    },
    browserCache: {
      name: "Browser caches",
      what: "Copies of pictures and pages your browser keeps from sites you've visited.",
      after: "sites load a little slower the first time. You stay signed in.",
    },
    appCache: {
      name: "App caches",
      what: "Copies of pictures and pages that apps such as Discord or Steam keep.",
      after: "the app opens a little slower the first time. Your messages and settings stay.",
    },
    windowsUpdate: {
      name: "Windows Update downloads",
      what: "Updates Windows has already downloaded.",
      after: "Windows downloads them again if it needs them.",
    },
    packageCache: {
      name: "Programming downloads",
      what: "Building blocks downloaded by tools for writing programs.",
      after: "the tools download them again, which needs internet.",
    },
    buildOutput: {
      name: "Project build files",
      what: "Made automatically while building a program or game. The project itself is stored separately.",
      after: "the next build takes longer. Copy out any finished program first.",
    },
    recycleBin: {
      name: "Recycle Bin",
      what: "Things you've already deleted. They take up space until you empty the bin.",
      after: "they're gone for good, so check for anything you want back.",
    },
    oldWindows: {
      name: "Your previous Windows",
      what: "Windows keeps the old version for a while after a big update.",
      after: "you can't go back to the old version.",
    },
    phoneBackup: {
      name: "Phone backups",
      what: "Backups of an iPhone or iPad, made on this PC.",
      after: "the backup is gone for good. It may be the only copy of old photos or messages.",
    },
    driverFiles: {
      name: "Driver downloads",
      what: "Downloaded installers for graphics [drivers|driver].",
      after: "the drivers keep working. The app that downloaded them may fetch them again.",
    },
    appStorage: {
      name: "Apps that keep a lot",
      what: "These apps save a lot of data without saying so.",
      after: "you could lose things you want. Make room in the app's own settings instead.",
    },
    extractedArchive: {
      name: "Packed files you've probably opened",
      what: "[Packed files|archive] that match a folder you already have.",
      after: "nothing is lost if the folder works.",
    },
    archive: {
      name: "Packed files",
      what: "Large [packed files|archive] or [disc images|discImage].",
      after: "you lose what's packed inside, so open it first if you're not sure.",
    },
    installer: {
      name: "Old installers",
      what: "Installers in your Downloads, more than a month old.",
      after: "the installed program keeps working.",
    },
    copies: {
      name: "Files you seem to have twice",
      what: "Files that look exactly the same. The size is what you'd get back if you keep one.",
      after: "nothing is lost as long as one copy stays.",
    },
    forgotten: {
      name: "Possibly forgotten",
      what: "Large things in download folders or folders called \"New folder\" that haven't changed for a month.",
      after: "you lose what's inside, so look first.",
    },
    leftover: {
      name: "Possibly left behind by old programs",
      what: "[Program data|programData] that doesn't match anything installed.",
      after: "nothing changes if the program is gone. If you still use it, you could lose its settings or anything saved in it.",
    },
    personal: {
      name: "Your own folders",
      what: "Your documents, photos, videos and downloads. The biggest things are under Details.",
      after: "your own files would be lost. Only remove what you know.",
    },
    unknown: {
      name: "Big folders Meltem doesn't recognise",
      what: "These take up a lot of room, but nothing says what they're for.",
      after: "that depends on what's inside, so look first.",
    },
    systemFile: {
      name: "Windows memory files",
      what: "Windows uses these when [memory|ram] runs low or the PC sleeps.",
      after: "Windows would make them again. They can't be deleted like normal files.",
    },
    windows: {
      name: "Windows",
      what: "Windows itself.",
      after: "your PC stops working.",
    },
    programs: {
      name: "Installed programs",
      what: "The programs on your PC and the data they share.",
      after: "programs break. To remove one, uninstall it in Windows Settings, under Apps.",
    },
  },

  names: {
    you: "Your account",
    windows: "Windows",
    programData: "Shared program data",
    desktop: "Desktop",
    documents: "Documents",
    downloads: "Downloads",
    pictures: "Pictures",
    videos: "Videos",
    music: "Music",
    oneDrive: "OneDrive",
  },

  /** Short tags on a row, each with an explanation. */
  cautions: {
    gameSaves: ["Game saves inside", "Your progress in a game. Deleting it means starting over."],
    documents: ["Documents inside", "Files like letters, PDFs or spreadsheets. They could be yours."],
    profileData: ["Program measurements inside", "Measurements a programmer collected. They can take hours to make again."],
    sourceCode: ["Code project inside", "Someone's programming work."],
    recentlyUsed: ["Used in the last 2 weeks", "Someone is probably still working with this."],
    program: ["Program inside", "There's something in here you can run."],
    holdsOthers: ["Holds other things on this list", "Deleting this folder deletes those too. The size doesn't include them."],
    inOneDrive: ["Also in OneDrive", "Deleting it here also deletes it online and on your other devices."],
  },

  launchers: { steam: "Steam", epic: "Epic Games", riot: "Riot Games", ea: "EA", gog: "GOG", folder: "Games folder" },

  /** A few words each, only for things most people don't know. */
  explain: {
    archive: "Many files squeezed into one, such as a .zip or .rar.",
    cache: "Copies a program keeps so it opens faster. It makes new ones.",
    discImage: "A whole CD or DVD saved as one file.",
    driver: "Helps Windows talk to a part of your PC.",
    gpu: "The part of your PC that draws games and video.",
    programData: "Settings and files a program keeps for itself.",
    ram: "What your PC uses to keep open programs ready. It empties when you turn it off.",
    shader: "Small instructions that draw light, colour and shadows in games.",
    temp: "Files a program needs only while it's working.",
    nearlyFull: "Windows needs some free space to update and stay quick.",
    other: "Files too small to list, and folders Windows keeps closed.",
    uninstallSteam: "Steam opens and asks you there.",
    uninstallWindows: "Opens the list of apps in Windows. Find the game there.",
    byWindows: "Opens Windows Settings, where you choose what to remove.",
    keep: "Hides it from this list. The files stay where they are.",
  },

  problems: {
    title: "That didn't work",
    busy: "Meltem is still busy with something else. Wait a moment and try again.",
    failed: "Something went wrong and Meltem had to stop. Try again.",
    notListed: "That isn't in the latest check. Check again first.",
    gone: "It isn't there any more. It may have been moved or deleted since the check.",
    noDrives: "Windows didn't list any drives. Close Meltem and open it again.",
  },
};
