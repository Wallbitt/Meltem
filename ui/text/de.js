// The words on screen in German. Same entries as en.js, which explains how they work.

export default {
  language: "Deutsch",

  app: {
    name: "Meltem",
    title: "Sehen Sie, was Ihren PC füllt",
    quick: "Schnell aufräumen",
    quickText: "Löscht [temporäre Dateien|temp] und [Caches|cache]. Programme legen sie bei Bedarf neu an.",
    full: "Meinen PC prüfen",
    fullText: "Sieht Ihre Laufwerke durch und sagt Ihnen verständlich, was viel Platz braucht und ob Sie es noch brauchen.",
    promise: "Gelöscht wird erst, wenn Sie zustimmen.",
    again: "Erneut prüfen",
    stop: "Abbrechen",
    stopping: "Wird abgebrochen",
    close: "Schließen",
    looking: "Ihre Laufwerke werden durchsucht",
    lookingQuick: "Suche nach Dingen, die gelöscht werden können",
    counter: "{files} Dateien, {size}",
    footnote: "{files} Dateien in {time} geprüft.",
    unreadable: "Geschützte Ordner, die Windows nicht geöffnet hat: {folders}. Ihre Größe ist nicht mitgezählt.",
  },

  window: {
    minimise: "Minimieren",
    maximise: "Maximieren",
    restore: "Fenstergröße wiederherstellen",
  },

  pages: {
    label: "Seiten",
    overview: "Übersicht",
    clean: "Aufräumen",
  },

  home: {
    safe: "können gefahrlos gelöscht werden",
    check: "Das können nur Sie entscheiden",
    biggest: "Am größten: {name}, {size}",
    keep: "Windows und Ihre Programme",
  },

  /** What a page will show, before the first check. */
  before: {
    clean: "Hier erscheinen Caches, temporäre Dateien und Absturzberichte, die von selbst wiederkommen.",
    check: "Hier erscheinen große Dinge, die Sie vielleicht vergessen haben. Sie entscheiden.",
    games: "Hier erscheinen Ihre Spiele, ihre Größe und wann Sie zuletzt gespielt haben.",
    keep: "Hier erscheinen die großen Dinge, die Ihr PC braucht. So sehen Sie, wo der Platz geblieben ist.",
  },

  clean: {
    title: "Wählen Sie aus, was gelöscht wird",
    recommended: "Empfohlen",
    all: "Alle auswählen",
    none: "Nichts auswählen",
    chosen: "{size} ausgewählt",
    nothing: "Nichts ausgewählt",
    once: "Das lässt sich nicht rückgängig machen. Sie werden vorher noch einmal gefragt.",
    of: "von {size}",
    what: "Was ist das?",
    can: "Kann ich es löschen?",
    yes: "Ja, gefahrlos",
    after: "Was danach passiert",
  },

  settings: {
    title: "Einstellungen",
    look: "Aussehen",
    language: "Sprache",
    theme: "Hintergrund",
    themes: { system: "Wie in Windows", light: "Hell", dark: "Dunkel", contrast: "Hoher Kontrast" },
    colors: "Farben",
    colorSets: {
      standard: "Standard",
      redGreen: "Bei Rot-Grün-Sehschwäche",
      blueYellow: "Bei Blau-Gelb-Sehschwäche",
      none: "Muster statt Farben",
    },
    size: "Textgröße",
    sizes: { normal: "Normal", large: "Groß", largest: "Sehr groß" },
    example: "So sieht Text in dieser Größe aus.",
    motion: "Animationen",
    motions: { on: "An", off: "Aus" },
    cleaning: "Aufräumen",
    ticked: "Von Anfang an ausgewählt",
    tickedText: "Das ist beim schnellen Aufräumen schon ausgewählt. Sie können es jedes Mal ändern.",
    ask: "Vor dem Löschen fragen",
    askText: "Immer an. Ohne Ihr Ja wird nie etwas gelöscht.",
    checking: "Prüfung",
    drives: "Laufwerke, die geprüft werden",
    drivesText: "Das gilt für die vollständige Prüfung. Das schnelle Aufräumen sucht immer an den üblichen Stellen.",
    hidden: "Was Sie ausgeblendet haben",
    hiddenNone: "Sie haben nichts ausgeblendet.",
    about: "Info",
    version: "Version {version}",
    never: "Meltem rührt Ihre Dokumente, Fotos, Videos, Spiele und Passwörter nie an und läuft nie im Hintergrund.",
    summaryLater: "Prüfen Sie zuerst Ihren PC, dann können Sie eine Zusammenfassung kopieren.",
  },

  drives: {
    free: "{free} von {total} frei",
    full: "Fast voll",
    title: "Wo der Platz geblieben ist",
    share: "{size}, {percent} des Laufwerks",
    parts: {
      programs: "Windows und Programme",
      games: "Spiele",
      check: "Einen Blick wert",
      safe: "Gefahrlos löschbar",
      other: "Alles andere",
      free: "Frei",
    },
    table: "Als Tabelle anzeigen",
    drive: "Laufwerk",
  },

  grew: {
    title: "Seit dem {date}",
    less: "Auf {drive} sind {size} weniger frei.",
    more: "Auf {drive} sind {size} mehr frei.",
    most: "Am meisten gewachsen:",
    nothing: "Nichts ist viel größer geworden.",
  },

  headline: {
    tidy: "Ihr PC sieht aufgeräumt aus.",
    nothing: "Meltem hat nichts Großes zum Löschen gefunden.",
  },

  tabs: {
    safe: {
      name: "Gefahrlos löschbar",
      text: "Ihre eigenen Dateien sind hier nicht dabei. Wählen Sie aus, was Sie löschen möchten.",
      empty: "Hier ist nichts. Es gibt keine großen Dateien, die sich mit Sicherheit gefahrlos löschen lassen.",
    },
    check: {
      name: "Einen Blick wert",
      text: "Vielleicht brauchen Sie das nicht mehr, aber das wissen nur Sie. Meltem löscht hier nie etwas. Öffnen Sie den Ordner und sehen Sie nach, bevor Sie entscheiden.",
      empty: "Hier ist nichts. Meltem hat nichts Großes gefunden, das vergessen aussieht.",
    },
    games: {
      name: "Spiele",
      text: "Alle Spiele, die Meltem gefunden hat. Um ein Spiel zu entfernen, deinstallieren Sie es. Wird nur der Ordner gelöscht, können Reste bleiben.",
      empty: "Keine Spiele gefunden.",
    },
    keep: {
      name: "Muss bleiben",
      text: "Das hier ist groß, aber Ihr PC braucht es. So sehen Sie, wo der Platz geblieben ist.",
      empty: "Hier ist nichts.",
    },
  },

  list: {
    tick: "Löschen: {name}",
    showInFolder: "Im Ordner anzeigen",
    showNamed: "Im Ordner anzeigen: {name}",
    showAll: "Alle {n} anzeigen",
    details: "Details",
    where: "Speicherort",
    inside: "Das Größte darin",
    ifGone: "Nach dem Löschen:",
    keep: "Nicht mehr anzeigen",
    kept: { one: "{n} Eintrag, den Sie ausgeblendet haben", other: "{n} Einträge, die Sie ausgeblendet haben" },
    unkeep: "Wieder anzeigen",
    changed: "Zuletzt geändert: {when}",
    unpackedTo: "Wohl die gepackte Kopie von {path}",
    copies: { one: "{n} identische Datei", other: "{n} identische Dateien" },
    stays: "{size} bleiben, weil sie neuer sind oder Ihnen wichtig sein könnten.",
    byWindows: "Das kann nur Windows löschen.",
    openCleanup: "Windows-Bereinigung öffnen",
    openBin: "Papierkorb öffnen",
    openApps: "App-Liste öffnen",
  },

  games: {
    sort: "Reihenfolge",
    biggest: "Größte zuerst",
    unplayed: "Am längsten nicht gespielte zuerst",
    played: "Zuletzt gespielt: {when}",
    notKnown: "Zuletzt gespielt: unbekannt",
    uninstall: "Deinstallieren",
    uninstallSteam: "In Steam deinstallieren",
    uninstallNamed: "{name} deinstallieren",
  },

  clear: {
    title: "{size} löschen?",
    yours: "Ihre Dokumente, Fotos, Spiele und Passwörter bleiben.",
    forever: "Das kommt nicht in den Papierkorb und lässt sich nicht rückgängig machen.",
    no: "Alles behalten",
    yes: "{size} löschen",
    working: "Wird gelöscht",
    soFar: "Bisher {size} gelöscht",
    nothing: "Im Moment gibt es nichts, was sich zu löschen lohnt.",
    nothingText: "Kommen Sie wieder, wenn der Platz knapp wird.",
    done: "Sie haben {size} zurückgewonnen",
    doneNone: "Es wurde nichts gelöscht",
    stopped: "Abgebrochen. Sie haben {size} zurückgewonnen",
    freeNow: "Auf {drive} sind jetzt {free} frei.",
    comesBack: "Ein Teil davon sammelt sich wieder an, wenn Sie Ihren PC benutzen. Das ist normal.",
    stayed: "Was geblieben ist",
    open: "{name}: Bitte zuerst schließen, dann noch einmal versuchen. Vielleicht läuft das Programm noch unten neben der Uhr.",
    changed: "{name}: Seit der Prüfung hat sich etwas geändert. Bitte zuerst erneut prüfen.",
    notAllowed: "{name}: Das kann Meltem nicht löschen.",
    inUse: "{name}: Ein offenes Programm benutzt gerade {size}.",
    denied: "{name}: Windows oder Ihr Virenschutz schützt {size}.",
  },

  summary: {
    button: "Zusammenfassung kopieren",
    done: "Kopiert",
    title: "Meltem: Zusammenfassung vom {date}",
    hint: "Nur Gesamtgrößen, keine Dateinamen. Praktisch zum Verschicken, wenn Ihnen jemand hilft.",
  },

  kinds: {
    shaderCache: {
      name: "Grafik-Caches",
      what: "Hier bewahrt Ihre [Grafikkarte|gpu] fertige [Shader|shader] auf, damit Spiele flüssig laufen.",
      after: "Spiele können beim ersten Start wieder etwas ruckeln.",
    },
    tempFiles: {
      name: "Temporäre Dateien",
      what: "Dateien, die Programme bei der Arbeit zurückgelassen haben. Nur solche, die seit einer Woche unberührt sind.",
      after: "Sie sollten nichts davon merken.",
    },
    crashReports: {
      name: "Absturzberichte",
      what: "Notizen, die Windows gespeichert hat, als ein Programm abgestürzt ist.",
      after: "nichts ändert sich, es sei denn, jemand braucht sie, um Ihnen zu helfen.",
    },
    browserCache: {
      name: "Browser-Caches",
      what: "Kopien von Bildern und Seiten, die Ihr Browser von besuchten Websites aufbewahrt.",
      after: "Websites laden beim ersten Mal etwas langsamer. Sie bleiben angemeldet.",
    },
    appCache: {
      name: "App-Caches",
      what: "Kopien von Bildern und Seiten, die Apps wie Discord oder Steam aufbewahren.",
      after: "die App öffnet sich beim ersten Mal etwas langsamer. Ihre Nachrichten und Einstellungen bleiben.",
    },
    windowsUpdate: {
      name: "Downloads von Windows Update",
      what: "Updates, die Windows schon heruntergeladen hat.",
      after: "Windows lädt sie bei Bedarf noch einmal herunter.",
    },
    packageCache: {
      name: "Downloads zum Programmieren",
      what: "Bausteine, die Werkzeuge zum Programmieren heruntergeladen haben.",
      after: "die Werkzeuge laden sie noch einmal herunter. Dafür ist Internet nötig.",
    },
    buildOutput: {
      name: "Automatisch erzeugte Projektdateien",
      what: "Entstehen von selbst beim Erstellen eines Programms oder Spiels. Das Projekt selbst ist getrennt gespeichert.",
      after: "das nächste Erstellen dauert länger. Kopieren Sie fertige Programme vorher an einen anderen Ort.",
    },
    recycleBin: {
      name: "Papierkorb",
      what: "Dinge, die Sie schon gelöscht haben. Sie brauchen Platz, bis Sie den Papierkorb leeren.",
      after: "alles darin ist endgültig weg. Sehen Sie vorher nach, ob Sie etwas zurückhaben möchten.",
    },
    oldWindows: {
      name: "Ihr vorheriges Windows",
      what: "Nach einem großen Update behält Windows die alte Version noch eine Weile.",
      after: "Sie können nicht mehr zur alten Version zurück.",
    },
    phoneBackup: {
      name: "Handy-Sicherungen",
      what: "Sicherungen eines iPhones oder iPads, die auf diesem PC gemacht wurden.",
      after: "die Sicherung ist endgültig weg. Vielleicht ist sie die einzige Kopie alter Fotos oder Nachrichten.",
    },
    driverFiles: {
      name: "Treiber-Downloads",
      what: "Heruntergeladene Installationsdateien für [Grafiktreiber|driver].",
      after: "die Treiber funktionieren weiter. Die App, die sie geladen hat, lädt sie vielleicht noch einmal herunter.",
    },
    appStorage: {
      name: "Apps, die viel speichern",
      what: "Diese Apps speichern viele Daten, ohne darauf hinzuweisen.",
      after: "Sie könnten Dinge verlieren, die Sie behalten möchten. Schaffen Sie lieber in den Einstellungen der App Platz.",
    },
    extractedArchive: {
      name: "Gepackte Dateien, wohl schon entpackt",
      what: "[Gepackte Dateien|archive], zu denen Sie schon einen passenden Ordner haben.",
      after: "es geht nichts verloren, wenn der Ordner funktioniert.",
    },
    archive: {
      name: "Gepackte Dateien",
      what: "Große [gepackte Dateien|archive] oder [Datenträgerabbilder|discImage].",
      after: "der gepackte Inhalt ist weg. Öffnen Sie die Datei also vorher, wenn Sie nicht sicher sind.",
    },
    installer: {
      name: "Alte Installationsdateien",
      what: "Installationsdateien in Ihren Downloads, die älter als ein Monat sind.",
      after: "das installierte Programm funktioniert weiter.",
    },
    copies: {
      name: "Dateien, die Sie wohl doppelt haben",
      what: "Dateien, die genau gleich aussehen. Die Größe zeigt, was Sie gewinnen, wenn Sie eine davon behalten.",
      after: "es geht nichts verloren, solange eine Kopie bleibt.",
    },
    forgotten: {
      name: "Vielleicht vergessen",
      what: "Große Dinge in Download-Ordnern oder Ordnern namens „Neuer Ordner“, die sich seit einem Monat nicht geändert haben.",
      after: "der Inhalt ist weg. Sehen Sie also vorher nach.",
    },
    leftover: {
      name: "Vielleicht Reste alter Programme",
      what: "[Programmdaten|programData], die zu keinem installierten Programm passen.",
      after: "nichts ändert sich, wenn es das Programm nicht mehr gibt. Falls Sie es noch benutzen, könnten Einstellungen oder darin Gespeichertes verloren gehen.",
    },
    personal: {
      name: "Ihre eigenen Ordner",
      what: "Ihre Dokumente, Fotos, Videos und Downloads. Das Größte finden Sie unter „Details“.",
      after: "Ihre eigenen Dateien wären verloren. Entfernen Sie nur, was Sie kennen.",
    },
    unknown: {
      name: "Große Ordner, die Meltem nicht kennt",
      what: "Sie brauchen viel Platz, aber nirgends steht, wofür sie da sind.",
      after: "das hängt vom Inhalt ab. Sehen Sie also vorher nach.",
    },
    systemFile: {
      name: "Speicherdateien von Windows",
      what: "Windows nutzt sie, wenn der [Arbeitsspeicher|ram] knapp wird oder der PC schläft.",
      after: "diese Dateien lassen sich nicht wie normale Dateien löschen. Windows legt sie immer wieder neu an.",
    },
    windows: {
      name: "Windows",
      what: "Windows selbst.",
      after: "Ihr PC funktioniert nicht mehr.",
    },
    programs: {
      name: "Installierte Programme",
      what: "Die Programme auf Ihrem PC und die Daten, die sie gemeinsam nutzen.",
      after: "Programme funktionieren nicht mehr. Um eines zu entfernen, deinstallieren Sie es in den Windows-Einstellungen unter „Apps“.",
    },
  },

  names: {
    you: "Ihr Konto",
    windows: "Windows",
    programData: "Gemeinsame Programmdaten",
    desktop: "Desktop",
    documents: "Dokumente",
    downloads: "Downloads",
    pictures: "Bilder",
    videos: "Videos",
    music: "Musik",
    oneDrive: "OneDrive",
  },

  /** Short tags on a row, each with an explanation. */
  cautions: {
    gameSaves: ["Enthält Spielstände", "Ihr Fortschritt in einem Spiel. Wenn Sie ihn löschen, fangen Sie von vorn an."],
    documents: ["Enthält Dokumente", "Dateien wie Briefe, PDFs oder Tabellen. Es könnten Ihre sein."],
    profileData: ["Enthält Messdaten von Programmen", "Messungen, die beim Programmieren gesammelt wurden. Sie zu wiederholen kann Stunden dauern."],
    sourceCode: ["Enthält ein Programmierprojekt", "Daran hat jemand programmiert."],
    recentlyUsed: ["In den letzten 2 Wochen benutzt", "Wahrscheinlich arbeitet noch jemand damit."],
    program: ["Enthält ein Programm", "Hier ist etwas dabei, das Sie starten können."],
    holdsOthers: ["Enthält anderes aus dieser Liste", "Wenn Sie diesen Ordner löschen, ist auch das weg. In der Größe ist es nicht mitgezählt."],
    inOneDrive: ["Auch in OneDrive", "Wenn Sie es hier löschen, verschwindet es auch online und auf Ihren anderen Geräten."],
  },

  launchers: { steam: "Steam", epic: "Epic Games", riot: "Riot Games", ea: "EA", gog: "GOG", folder: "Spiele-Ordner" },

  /** A few words each, for someone who has never used a PC much. */
  explain: {
    archive: "Viele Dateien, zu einer zusammengepackt, zum Beispiel als .zip oder .rar.",
    cache: "Kopien, mit denen ein Programm schneller öffnet. Es legt selbst neue an.",
    discImage: "Eine ganze CD oder DVD, als eine Datei gespeichert.",
    driver: "Hilft Windows, mit einem Teil Ihres PCs zu sprechen.",
    gpu: "Der Teil Ihres PCs, der Spiele und Videos auf den Bildschirm bringt.",
    programData: "Einstellungen und Dateien, die ein Programm für sich selbst speichert.",
    ram: "Damit hält Ihr PC offene Programme bereit. Beim Ausschalten wird er geleert.",
    shader: "Kleine Anweisungen, die in Spielen Licht, Farben und Schatten zeichnen.",
    temp: "Dateien, die ein Programm nur braucht, während es arbeitet.",
    nearlyFull: "Windows braucht etwas freien Platz für Updates und um schnell zu bleiben.",
    other: "Dateien, die für die Liste zu klein sind, und Ordner, die Windows nicht öffnet.",
    uninstallSteam: "Steam öffnet sich und fragt Sie dort.",
    uninstallWindows: "Öffnet die Liste der Apps in Windows. Suchen Sie das Spiel dort.",
    byWindows: "Öffnet die Windows-Einstellungen. Dort wählen Sie aus, was entfernt wird.",
    keep: "Blendet es in dieser Liste aus. Die Dateien bleiben, wo sie sind.",
  },

  problems: {
    title: "Das hat nicht geklappt",
    busy: "Meltem ist noch mit etwas anderem beschäftigt. Warten Sie kurz und versuchen Sie es noch einmal.",
    failed: "Etwas ist schiefgegangen und Meltem musste aufhören. Versuchen Sie es noch einmal.",
    notListed: "Das kam in der letzten Prüfung nicht vor. Bitte zuerst erneut prüfen.",
    gone: "Das ist nicht mehr da. Vielleicht wurde es seit der Prüfung verschoben oder gelöscht.",
    noDrives: "Windows hat keine Laufwerke gemeldet. Schließen Sie Meltem und öffnen Sie es wieder.",
  },
};
