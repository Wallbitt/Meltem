// Italian. Same entries as en.js, which explains the markings.

export default {
  language: "Italiano",

  app: {
    name: "Meltem",
    title: "Scopri cosa sta riempiendo il tuo PC",
    quick: "Pulizia rapida",
    quickText: "Elimina i [file temporanei|temp] e le [cache|cache]. I programmi li ricreano quando servono.",
    full: "Controlla il mio PC",
    fullText: "Guarda nelle tue unità e ti dice, con parole semplici, cosa occupa tanto spazio e se ti serve.",
    promise: "Non viene eliminato nulla finché non lo decidi tu.",
    again: "Controlla di nuovo",
    stop: "Interrompi",
    stopping: "Interruzione in corso",
    close: "Chiudi",
    looking: "Controllo delle unità in corso",
    lookingQuick: "Ricerca di cosa si può eliminare",
    counter: "{files} file, {size}",
    footnote: "Controllati {files} file in {time}.",
    unreadable: "Windows non ha lasciato aprire {folders} cartelle protette, quindi le loro dimensioni non sono incluse.",
  },

  window: {
    minimise: "Riduci a icona",
    maximise: "Ingrandisci",
    restore: "Ripristina le dimensioni della finestra",
  },

  pages: {
    label: "Pagine",
    overview: "Panoramica",
    clean: "Pulizia",
  },

  home: {
    safe: "si possono eliminare senza problemi",
    check: "Solo tu puoi decidere",
    biggest: "Il più grande: {name}, {size}",
    keep: "Windows e i tuoi programmi",
  },

  /** What a page will show, before the first check. */
  before: {
    clean: "Qui vedrai cache, file temporanei e segnalazioni di errori che si ricreano da soli.",
    check: "Qui vedrai le cose grandi che forse hai dimenticato, così decidi tu.",
    games: "Qui vedrai i tuoi giochi, quanto occupano e quando hai giocato per l'ultima volta.",
    keep: "Qui vedrai le cose grandi che servono al tuo PC, per sapere dove è finito lo spazio.",
  },

  clean: {
    title: "Scegli cosa eliminare",
    recommended: "Consigliati",
    all: "Seleziona tutto",
    none: "Deseleziona tutto",
    chosen: "{size} selezionati",
    nothing: "Nessuna selezione",
    once: "Non si può annullare. Prima te lo chiederemo ancora una volta.",
    of: "di {size}",
    what: "Che cos'è",
    can: "Posso eliminarlo?",
    yes: "Sì, senza problemi",
    after: "Cosa succede dopo",
  },

  settings: {
    title: "Impostazioni",
    look: "Aspetto",
    language: "Lingua",
    theme: "Sfondo",
    themes: { system: "Come Windows", light: "Chiaro", dark: "Scuro", contrast: "Contrasto elevato" },
    colors: "Colori",
    colorSets: {
      standard: "Normali",
      redGreen: "Per daltonismo rosso-verde",
      blueYellow: "Per daltonismo blu-giallo",
      none: "Senza colori, con motivi",
    },
    size: "Dimensioni del testo",
    sizes: { normal: "Normale", large: "Grande", largest: "Molto grande" },
    example: "Ecco come appare il testo con queste dimensioni.",
    motion: "Animazioni",
    motions: { on: "Sì", off: "No" },
    cleaning: "Pulizia",
    ticked: "Già selezionati",
    tickedText: "La pulizia rapida parte con questi selezionati. Puoi cambiare idea ogni volta.",
    ask: "Chiedi prima di eliminare",
    askText: "Sempre attivo. Non viene mai eliminato nulla senza il tuo sì.",
    checking: "Controllo",
    drives: "Unità da controllare",
    drivesText: "Vale per il controllo completo. La pulizia rapida guarda sempre nei soliti posti.",
    hidden: "Cose che hai scelto di non vedere",
    hiddenNone: "Non hai nascosto nulla.",
    about: "Informazioni",
    version: "Versione {version}",
    never: "Meltem non tocca mai i tuoi documenti, foto, video, giochi o password e non resta mai attivo in background.",
    summaryLater: "Prima controlla il tuo PC, poi potrai copiare un riepilogo.",
  },

  drives: {
    free: "{free} liberi su {total}",
    full: "Spazio quasi esaurito",
    title: "Dove è finito lo spazio",
    share: "{size}, {percent} dell'unità",
    parts: {
      programs: "Windows e programmi",
      games: "Giochi",
      check: "Da controllare",
      safe: "Si può eliminare",
      other: "Tutto il resto",
      free: "Libero",
    },
    table: "Mostra come tabella",
    drive: "Unità",
  },

  grew: {
    title: "Dal controllo precedente ({date})",
    less: "{drive} ha {size} di spazio libero in meno.",
    more: "{drive} ha {size} di spazio libero in più.",
    most: "Cosa è cresciuto di più:",
    nothing: "Nulla è cresciuto di molto.",
  },

  headline: {
    tidy: "Il tuo PC sembra in ordine.",
    nothing: "Meltem non ha trovato nulla di grande da eliminare.",
  },

  tabs: {
    safe: {
      name: "Si può eliminare",
      text: "Qui non ci sono file tuoi. Seleziona quello che vuoi eliminare.",
      empty: "Qui non c'è nulla. Non ci sono file grandi che sia del tutto sicuro eliminare.",
    },
    check: {
      name: "Da controllare",
      text: "Forse queste cose non ti servono, ma solo tu puoi saperlo. Meltem non le elimina mai. Apri la cartella e guarda prima di decidere.",
      empty: "Qui non c'è nulla. Meltem non ha trovato nulla di grande che sembri dimenticato.",
    },
    games: {
      name: "Giochi",
      text: "Tutti i giochi trovati da Meltem. Per togliere un gioco, disinstallalo. Se elimini la sua cartella, può restare qualcosa.",
      empty: "Nessun gioco trovato.",
    },
    keep: {
      name: "Deve restare",
      text: "Occupano molto spazio, ma servono al tuo PC. Sono qui per farti sapere dove è finito lo spazio.",
      empty: "Qui non c'è nulla.",
    },
  },

  list: {
    tick: "Elimina {name}",
    showInFolder: "Mostra nella cartella",
    showNamed: "Mostra {name} nella sua cartella",
    showAll: "Mostra tutto ({n})",
    details: "Dettagli",
    where: "Dove si trova",
    inside: "Cosa occupa di più all'interno",
    ifGone: "Cosa succede senza:",
    keep: "Non mostrare più",
    kept: { one: "{n} elemento che hai scelto di non vedere", other: "{n} elementi che hai scelto di non vedere" },
    unkeep: "Mostra di nuovo",
    changed: "Ultima modifica: {when}",
    unpackedTo: "Sembra la copia compressa di {path}",
    copies: { one: "{n} file identico", other: "{n} file identici" },
    stays: "{size} non verranno eliminati: sono più recenti o potrebbero servirti.",
    byWindows: "Solo Windows può eliminare questi dati.",
    openCleanup: "Apri la pulizia di Windows",
    openBin: "Apri il Cestino",
    openApps: "Apri l'elenco delle app",
  },

  games: {
    sort: "Ordine",
    biggest: "Prima i più grandi",
    unplayed: "Prima quelli a cui non giochi da più tempo",
    played: "Ultima partita: {when}",
    notKnown: "Ultima partita: non si sa",
    uninstall: "Disinstalla",
    uninstallSteam: "Disinstalla da Steam",
    uninstallNamed: "Disinstalla {name}",
  },

  clear: {
    title: "Eliminare {size}?",
    yours: "I tuoi documenti, foto, giochi e password restano.",
    forever: "I file non passano dal Cestino, quindi non si può tornare indietro.",
    no: "Tieni tutto",
    yes: "Elimina {size}",
    working: "Eliminazione in corso",
    soFar: "{size} eliminati finora",
    nothing: "Al momento non c'è nulla che valga la pena eliminare.",
    nothingText: "Torna quando lo spazio inizia a scarseggiare.",
    done: "Hai recuperato {size}",
    doneNone: "Non è stato eliminato nulla",
    stopped: "Pulizia interrotta. Hai recuperato {size}",
    freeNow: "{drive} ora ha {free} liberi.",
    comesBack: "Una parte tornerà man mano che usi il PC. È normale.",
    stayed: "Cosa non è stato eliminato",
    open: "{name}: chiudi prima il programma, poi riprova. Potrebbe essere ancora aperto vicino all'orologio.",
    changed: "{name}: qualcosa è cambiato dopo il controllo. Prima controlla di nuovo.",
    notAllowed: "{name}: Meltem non può eliminare questi dati.",
    inUse: "{name}: un programma aperto sta usando {size}.",
    denied: "{name}: Windows o il tuo antivirus sta proteggendo {size}.",
  },

  summary: {
    button: "Copia un riepilogo",
    done: "Copiato",
    title: "Riepilogo di Meltem, {date}",
    hint: "Solo totali, senza nomi di file. Utile da inviare a chi ti sta aiutando.",
  },

  kinds: {
    shaderCache: {
      name: "Cache della grafica",
      what: "La tua [scheda grafica|gpu] conserva qui gli [shader|shader] già pronti, così i giochi sono più fluidi.",
      after: "i giochi potrebbero andare un po' a scatti la prima volta che li riapri.",
    },
    tempFiles: {
      name: "File temporanei",
      what: "File lasciati dai programmi mentre lavoravano. Sono inclusi solo quelli non toccati da una settimana.",
      after: "non dovresti notare nulla.",
    },
    crashReports: {
      name: "Segnalazioni di errori",
      what: "Note salvate da Windows quando un programma si è chiuso per un errore.",
      after: "non cambia nulla, a meno che chi ti sta aiutando non te le abbia chieste.",
    },
    browserCache: {
      name: "Cache del browser",
      what: "Copie di immagini e pagine che il tuo browser conserva dai siti che hai visitato.",
      after: "i siti si caricano un po' più lentamente la prima volta. Non dovrai accedere di nuovo.",
    },
    appCache: {
      name: "Cache delle app",
      what: "Copie di immagini e pagine conservate da app come Discord o Steam.",
      after: "l'app si apre un po' più lentamente la prima volta. I tuoi messaggi e le tue impostazioni restano.",
    },
    windowsUpdate: {
      name: "Download di Windows Update",
      what: "Aggiornamenti che Windows ha già scaricato.",
      after: "Windows li scarica di nuovo se gli servono.",
    },
    packageCache: {
      name: "Download per programmare",
      what: "Componenti scaricati dagli strumenti per creare programmi.",
      after: "gli strumenti li scaricano di nuovo, e per farlo serve internet.",
    },
    buildOutput: {
      name: "File di compilazione",
      what: "Si creano da soli quando si compila un programma o un gioco. Il progetto vero e proprio è salvato a parte.",
      after: "la prossima compilazione richiede più tempo. Prima di eliminare, copia altrove i programmi già finiti.",
    },
    recycleBin: {
      name: "Cestino",
      what: "Cose che hai già eliminato. Occupano spazio finché non svuoti il Cestino.",
      after: "spariscono per sempre, quindi controlla prima se vuoi recuperare qualcosa.",
    },
    oldWindows: {
      name: "La tua versione precedente di Windows",
      what: "Windows conserva per un po' la vecchia versione dopo un grande aggiornamento.",
      after: "non puoi tornare alla vecchia versione.",
    },
    phoneBackup: {
      name: "Backup del telefono",
      what: "Backup di un iPhone o iPad, fatti su questo PC.",
      after: "il backup è perso per sempre. Potrebbe essere l'unica copia di vecchie foto o messaggi.",
    },
    driverFiles: {
      name: "Download dei driver",
      what: "Programmi di installazione scaricati per i [driver|driver] della scheda grafica.",
      after: "i driver continuano a funzionare. L'app che ha scaricato questi file potrebbe scaricarli di nuovo.",
    },
    appStorage: {
      name: "App che conservano molto",
      what: "Queste app salvano molti dati senza dirlo.",
      after: "potresti perdere cose che ti interessano. Meglio liberare spazio dalle impostazioni dell'app stessa.",
    },
    extractedArchive: {
      name: "File compressi che probabilmente hai già aperto",
      what: "[File compressi|archive] che corrispondono a una cartella che hai già.",
      after: "non perdi nulla se la cartella funziona.",
    },
    archive: {
      name: "File compressi",
      what: "[File compressi|archive] o [immagini disco|discImage] di grandi dimensioni.",
      after: "perdi quello che c'è dentro, quindi se hai dubbi aprili prima.",
    },
    installer: {
      name: "Vecchi programmi di installazione",
      what: "Programmi di installazione nella cartella Download, che hanno più di un mese.",
      after: "il programma installato continua a funzionare.",
    },
    copies: {
      name: "File che sembrano doppi",
      what: "File che sembrano esattamente uguali. Le dimensioni indicano quanto recupereresti tenendone uno.",
      after: "non perdi nulla finché resta una copia.",
    },
    forgotten: {
      name: "Forse dimenticati",
      what: "Cose grandi in cartelle di download o chiamate «Nuova cartella», che non cambiano da un mese.",
      after: "perdi quello che c'è dentro, quindi guarda prima.",
    },
    leftover: {
      name: "Possibili resti di vecchi programmi",
      what: "[Dati di programmi|programData] che non corrispondono a nulla di installato.",
      after: "non cambia nulla se il programma non c'è più. Se lo usi ancora, potresti perdere le sue impostazioni o ciò che vi hai salvato.",
    },
    personal: {
      name: "Le tue cartelle",
      what: "I tuoi documenti, foto, video e download. Le cose più grandi sono in Dettagli.",
      after: "perderesti i tuoi file. Elimina solo quello che conosci.",
    },
    unknown: {
      name: "Cartelle grandi che Meltem non riconosce",
      what: "Occupano molto spazio, ma nulla indica a cosa servono.",
      after: "dipende da cosa c'è dentro, quindi guarda prima.",
    },
    systemFile: {
      name: "File di memoria di Windows",
      what: "Windows li usa quando la [memoria|ram] scarseggia o il PC è in sospensione.",
      after: "Windows li ricrea. Non si possono eliminare come i file normali.",
    },
    windows: {
      name: "Windows",
      what: "Windows stesso.",
      after: "il tuo PC smette di funzionare.",
    },
    programs: {
      name: "Programmi installati",
      what: "I programmi del tuo PC e i dati che condividono.",
      after: "i programmi smettono di funzionare. Per toglierne uno, disinstallalo nelle Impostazioni di Windows, alla voce App.",
    },
  },

  names: {
    you: "Il tuo account",
    windows: "Windows",
    programData: "Dati condivisi dei programmi",
    desktop: "Desktop",
    documents: "Documenti",
    downloads: "Download",
    pictures: "Immagini",
    videos: "Video",
    music: "Musica",
    oneDrive: "OneDrive",
  },

  /** Short tags on a row, each with an explanation. */
  cautions: {
    gameSaves: ["Contiene salvataggi di giochi", "I tuoi progressi in un gioco. Se li elimini, devi ricominciare da capo."],
    documents: ["Contiene documenti", "File come lettere, PDF o fogli di calcolo. Potrebbero essere tuoi."],
    profileData: ["Contiene misurazioni di programmi", "Misurazioni raccolte da chi programma. Rifarle può richiedere ore."],
    sourceCode: ["Contiene un progetto di codice", "Il lavoro di qualcuno che programma."],
    recentlyUsed: ["In uso nelle ultime 2 settimane", "Probabilmente qualcuno ci sta ancora lavorando."],
    program: ["Contiene un programma", "Qui dentro c'è qualcosa che puoi avviare."],
    holdsOthers: ["Contiene altre cose di questo elenco", "Se elimini questa cartella, elimini anche quelle. Le dimensioni non le comprendono."],
    inOneDrive: ["È anche su OneDrive", "Se lo elimini qui, si elimina anche online e sugli altri tuoi dispositivi."],
  },

  launchers: { steam: "Steam", epic: "Epic Games", riot: "Riot Games", ea: "EA", gog: "GOG", folder: "Cartella dei giochi" },

  /** A few words each, for someone who has never used a PC much. */
  explain: {
    archive: "Tanti file riuniti in uno solo che occupa meno, come un .zip o un .rar.",
    cache: "Copie che un programma conserva per aprirsi più in fretta. Poi ne crea di nuove.",
    discImage: "Un intero CD o DVD salvato in un unico file.",
    driver: "Aiuta Windows a comunicare con un componente del PC.",
    gpu: "Il componente del PC che disegna giochi e video.",
    programData: "Impostazioni e file che un programma conserva per sé.",
    ram: "Serve al PC per tenere pronti i programmi aperti. Si svuota quando lo spegni.",
    shader: "Piccole istruzioni che disegnano luci, colori e ombre nei giochi.",
    temp: "File che servono a un programma solo mentre lavora.",
    nearlyFull: "A Windows serve un po' di spazio libero per aggiornarsi e restare veloce.",
    other: "File troppo piccoli per l'elenco e cartelle che Windows non lascia aprire.",
    uninstallSteam: "Si apre Steam e ti chiede conferma lì.",
    uninstallWindows: "Apre l'elenco delle app di Windows. Cerca il gioco lì.",
    byWindows: "Apre le Impostazioni di Windows, dove scegli cosa togliere.",
    keep: "Lo nasconde da questo elenco. I file restano dove sono.",
  },

  problems: {
    title: "Non ha funzionato",
    busy: "Meltem sta ancora facendo altro. Aspetta un momento e riprova.",
    failed: "Qualcosa è andato storto e Meltem si è dovuto fermare. Riprova.",
    notListed: "Non è presente nell'ultimo controllo. Prima controlla di nuovo.",
    gone: "Non c'è più. Potrebbe essere stato spostato o eliminato dopo il controllo.",
    noDrives: "Windows non ha mostrato nessuna unità. Chiudi Meltem e riaprilo.",
  },
};
