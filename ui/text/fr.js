// The words on screen in French. Same entries as en.js, which explains how they work.
// The spaces before : ; ? ! and inside « » are no-break spaces.

export default {
  language: "Français",

  app: {
    name: "Meltem",
    title: "Voyez ce qui remplit votre PC",
    quick: "Nettoyage rapide",
    quickText: "Supprime les [fichiers temporaires|temp] et les [caches|cache]. Les programmes les recréent en cas de besoin.",
    full: "Analyser mon PC",
    fullText: "Parcourt vos disques et vous dit, avec des mots simples, ce qui prend de la place et si vous en avez besoin.",
    promise: "Rien n'est supprimé sans votre accord.",
    again: "Relancer l'analyse",
    stop: "Arrêter",
    stopping: "Arrêt en cours",
    close: "Fermer",
    looking: "Analyse de vos disques en cours",
    lookingQuick: "Recherche de ce qui peut être supprimé",
    counter: "{files} fichiers, {size}",
    footnote: "{files} fichiers analysés en {time}.",
    unreadable: "Dossiers protégés que Windows n'a pas laissé ouvrir : {folders}. Leur taille n'est pas comptée.",
  },

  window: {
    minimise: "Réduire",
    maximise: "Agrandir",
    restore: "Rétablir la taille de la fenêtre",
  },

  pages: {
    label: "Pages",
    overview: "Vue d'ensemble",
    clean: "Nettoyer",
  },

  home: {
    safe: "peuvent être supprimés sans risque",
    check: "Vous seul pouvez décider",
    biggest: "Le plus gros : {name}, {size}",
    keep: "Windows et vos programmes",
  },

  /** What a page will show, before the first check. */
  before: {
    clean: "Ici s'affichent les caches, fichiers temporaires et rapports d'erreurs qui se recréent tout seuls.",
    check: "Ici s'affichent les gros éléments que vous avez peut-être oubliés. C'est vous qui décidez.",
    games: "Ici s'affichent vos jeux, leur taille et la dernière fois que vous y avez joué.",
    keep: "Ici s'affichent les gros éléments dont votre PC a besoin, pour savoir où est passé l'espace.",
  },

  clean: {
    title: "Choisissez quoi supprimer",
    recommended: "Recommandé",
    all: "Tout cocher",
    none: "Tout décocher",
    chosen: "{size} sélectionnés",
    nothing: "Rien de sélectionné",
    once: "C'est irréversible. Nous vous demanderons encore une fois avant.",
    of: "sur {size}",
    what: "Qu'est-ce que c'est ?",
    can: "Puis-je le supprimer ?",
    yes: "Oui, sans risque",
    after: "Que se passe-t-il ensuite ?",
  },

  settings: {
    title: "Paramètres",
    look: "Apparence",
    language: "Langue",
    theme: "Fond",
    themes: { system: "Comme Windows", light: "Clair", dark: "Sombre", contrast: "Contraste élevé" },
    colors: "Couleurs",
    colorSets: {
      standard: "Standard",
      redGreen: "Pour le daltonisme rouge-vert",
      blueYellow: "Pour le daltonisme bleu-jaune",
      none: "Des motifs au lieu des couleurs",
    },
    size: "Taille du texte",
    sizes: { normal: "Normale", large: "Grande", largest: "Très grande" },
    example: "Voici le texte à cette taille.",
    motion: "Animations",
    motions: { on: "Oui", off: "Non" },
    cleaning: "Nettoyage",
    ticked: "Coché dès le départ",
    tickedText: "Le nettoyage rapide commence avec ces éléments cochés. Vous pouvez changer à chaque fois.",
    ask: "Demander avant de supprimer",
    askText: "Toujours actif. Rien n'est jamais supprimé sans votre accord.",
    checking: "Analyse",
    drives: "Disques à analyser",
    drivesText: "Ceci concerne l'analyse complète. Le nettoyage rapide regarde toujours aux endroits habituels.",
    hidden: "Ce que vous avez masqué",
    hiddenNone: "Vous n'avez rien masqué.",
    about: "À propos",
    version: "Version {version}",
    never: "Meltem ne touche jamais à vos documents, photos, vidéos, jeux ou mots de passe et ne tourne jamais en arrière-plan.",
    summaryLater: "Analysez d'abord votre PC, vous pourrez ensuite copier un résumé.",
  },

  drives: {
    free: "{free} libres sur {total}",
    full: "Presque plein",
    title: "Où est passé l'espace",
    share: "{size}, {percent} du disque",
    parts: {
      programs: "Windows et programmes",
      games: "Jeux",
      check: "À vérifier",
      safe: "Supprimable sans risque",
      other: "Tout le reste",
      free: "Libre",
    },
    table: "Afficher sous forme de tableau",
    drive: "Disque",
  },

  grew: {
    title: "Depuis le {date}",
    less: "{size} d'espace libre en moins sur {drive}.",
    more: "{size} d'espace libre en plus sur {drive}.",
    most: "Ce qui a le plus grossi :",
    nothing: "Rien n'a beaucoup grossi.",
  },

  headline: {
    tidy: "Votre PC a l'air bien rangé.",
    nothing: "Meltem n'a rien trouvé de volumineux à supprimer.",
  },

  tabs: {
    safe: {
      name: "Supprimable sans risque",
      text: "Aucun de vos fichiers personnels n'est ici. Cochez ce que vous voulez supprimer.",
      empty: "Rien ici. Aucun gros fichier ne peut être supprimé sans risque de façon certaine.",
    },
    check: {
      name: "À vérifier",
      text: "Vous n'en avez peut-être plus besoin, mais c'est à vous d'en juger. Meltem ne supprime jamais rien ici. Ouvrez le dossier et regardez avant de décider.",
      empty: "Rien ici. Meltem n'a rien trouvé de volumineux qui semble oublié.",
    },
    games: {
      name: "Jeux",
      text: "Tous les jeux trouvés par Meltem. Pour enlever un jeu, désinstallez-le. Supprimer son dossier peut laisser des restes.",
      empty: "Aucun jeu trouvé.",
    },
    keep: {
      name: "À garder",
      text: "C'est volumineux, mais votre PC en a besoin. Vous voyez ainsi où est passé l'espace.",
      empty: "Rien ici.",
    },
  },

  list: {
    tick: "Supprimer : {name}",
    showInFolder: "Afficher dans le dossier",
    showNamed: "Afficher dans le dossier : {name}",
    showAll: "Tout afficher ({n})",
    details: "Détails",
    where: "Emplacement",
    inside: "Plus gros éléments à l'intérieur",
    ifGone: "Après suppression :",
    keep: "Ne plus afficher",
    kept: { one: "{n} élément que vous avez masqué", other: "{n} éléments que vous avez masqués" },
    unkeep: "Afficher à nouveau",
    changed: "Dernière modification : {when}",
    unpackedTo: "Semble être la copie compressée de {path}",
    copies: { one: "{n} fichier identique", other: "{n} fichiers identiques" },
    stays: "Meltem garde {size} de fichiers plus récents ou peut-être importants pour vous.",
    byWindows: "Seul Windows peut supprimer ceci.",
    openCleanup: "Ouvrir le nettoyage de Windows",
    openBin: "Ouvrir la Corbeille",
    openApps: "Ouvrir la liste des applications",
  },

  games: {
    sort: "Ordre",
    biggest: "Les plus gros d'abord",
    unplayed: "Les moins récemment joués d'abord",
    played: "Dernière partie : {when}",
    notKnown: "Dernière partie : date inconnue",
    uninstall: "Désinstaller",
    uninstallSteam: "Désinstaller dans Steam",
    uninstallNamed: "Désinstaller {name}",
  },

  clear: {
    title: "Supprimer {size} ?",
    yours: "Vos documents, photos, jeux et mots de passe restent en place.",
    forever: "Rien ne passe par la Corbeille, vous ne pourrez donc pas revenir en arrière.",
    no: "Tout garder",
    yes: "Supprimer {size}",
    working: "Suppression en cours",
    soFar: "Supprimé jusqu'ici : {size}",
    nothing: "Il n'y a rien qui vaille la peine d'être supprimé pour l'instant.",
    nothingText: "Revenez quand vous manquerez de place.",
    done: "Vous avez récupéré {size}",
    doneNone: "Rien n'a été supprimé",
    stopped: "Arrêté. Vous avez récupéré {size}",
    freeNow: "Il y a maintenant {free} libres sur {drive}.",
    comesBack: "Une partie reviendra quand vous utiliserez votre PC. C'est normal.",
    stayed: "Ce qui est resté",
    open: "{name} : fermez d'abord le programme, puis réessayez. Il est peut-être encore ouvert à côté de l'horloge.",
    changed: "{name} : quelque chose a changé depuis l'analyse. Relancez-la d'abord.",
    notAllowed: "{name} : Meltem ne peut pas supprimer ceci.",
    inUse: "{name} : un programme ouvert utilise {size}.",
    denied: "{name} : Windows ou votre antivirus protège {size}.",
  },

  summary: {
    button: "Copier un résumé",
    done: "Copié",
    title: "Résumé de Meltem, {date}",
    hint: "Seulement des totaux, aucun nom de fichier. Pratique à envoyer à quelqu'un qui vous aide.",
  },

  kinds: {
    shaderCache: {
      name: "Caches graphiques",
      what: "Votre [carte graphique|gpu] garde ici des [shaders|shader] déjà prêts pour que les jeux soient fluides.",
      after: "les jeux peuvent saccader un peu la première fois que vous y rejouez.",
    },
    tempFiles: {
      name: "Fichiers temporaires",
      what: "Fichiers laissés par des programmes pendant leur travail. Seuls ceux restés intacts depuis une semaine sont inclus.",
      after: "vous ne devriez rien remarquer.",
    },
    crashReports: {
      name: "Rapports de plantage",
      what: "Notes enregistrées par Windows quand un programme a planté.",
      after: "rien ne change, sauf si quelqu'un qui vous aide les a demandés.",
    },
    browserCache: {
      name: "Caches du navigateur",
      what: "Copies d'images et de pages que votre navigateur garde des sites que vous avez visités.",
      after: "les sites s'ouvrent un peu moins vite la première fois. Vous n'aurez pas à vous reconnecter.",
    },
    appCache: {
      name: "Caches des applications",
      what: "Copies d'images et de pages gardées par des applications comme Discord ou Steam.",
      after: "l'application s'ouvre un peu moins vite la première fois. Vos messages et vos paramètres restent.",
    },
    windowsUpdate: {
      name: "Téléchargements de Windows Update",
      what: "Mises à jour que Windows a déjà téléchargées.",
      after: "Windows les télécharge à nouveau s'il en a besoin.",
    },
    packageCache: {
      name: "Téléchargements pour la programmation",
      what: "Éléments téléchargés par des outils qui servent à écrire des programmes.",
      after: "les outils les téléchargent à nouveau, ce qui demande une connexion Internet.",
    },
    buildOutput: {
      name: "Fichiers générés par un projet",
      what: "Créés automatiquement pendant la fabrication d'un programme ou d'un jeu. Le projet lui-même est enregistré à part.",
      after: "la prochaine fabrication prendra plus de temps. Copiez d'abord ailleurs tout programme terminé.",
    },
    recycleBin: {
      name: "Corbeille",
      what: "Ce que vous avez déjà supprimé. Cela prend de la place tant que vous ne videz pas la Corbeille.",
      after: "tout est perdu pour de bon. Vérifiez donc d'abord s'il y a quelque chose à récupérer.",
    },
    oldWindows: {
      name: "Votre version précédente de Windows",
      what: "Windows garde l'ancienne version un certain temps après une grosse mise à jour.",
      after: "vous ne pouvez plus revenir à l'ancienne version.",
    },
    phoneBackup: {
      name: "Sauvegardes de téléphone",
      what: "Sauvegardes d'un iPhone ou d'un iPad, faites sur ce PC.",
      after: "la sauvegarde est perdue pour de bon. C'est peut-être la seule copie d'anciennes photos ou d'anciens messages.",
    },
    driverFiles: {
      name: "Téléchargements de pilotes",
      what: "Programmes d'installation téléchargés pour les [pilotes|driver] graphiques.",
      after: "les pilotes continuent de fonctionner. L'application qui les a téléchargés peut le faire à nouveau.",
    },
    appStorage: {
      name: "Applications qui gardent beaucoup",
      what: "Ces applications enregistrent beaucoup de données sans le dire.",
      after: "vous pourriez perdre des choses auxquelles vous tenez. Faites plutôt de la place dans les paramètres de l'application.",
    },
    extractedArchive: {
      name: "Fichiers compressés sans doute déjà ouverts",
      what: "[Fichiers compressés|archive] qui correspondent à un dossier que vous avez déjà.",
      after: "rien n'est perdu si le dossier fonctionne.",
    },
    archive: {
      name: "Fichiers compressés",
      what: "Gros [fichiers compressés|archive] ou [images disque|discImage].",
      after: "vous perdez ce qu'il y a à l'intérieur. En cas de doute, ouvrez donc le fichier d'abord.",
    },
    installer: {
      name: "Anciens programmes d'installation",
      what: "Programmes d'installation de plus d'un mois dans vos Téléchargements.",
      after: "le programme installé continue de fonctionner.",
    },
    copies: {
      name: "Fichiers que vous semblez avoir en double",
      what: "Fichiers qui semblent exactement identiques. La taille indique ce que vous récupérez si vous en gardez un.",
      after: "rien n'est perdu tant qu'il reste une copie.",
    },
    forgotten: {
      name: "Peut-être oublié",
      what: "Éléments volumineux dans vos téléchargements ou des dossiers nommés « Nouveau dossier », inchangés depuis un mois.",
      after: "vous perdez ce qu'il y a à l'intérieur, alors regardez d'abord.",
    },
    leftover: {
      name: "Restes possibles d'anciens programmes",
      what: "[Données de programme|programData] qui ne correspondent à rien d'installé.",
      after: "rien ne change si le programme n'est plus là. Si vous l'utilisez encore, vous pourriez perdre ses paramètres ou ce que vous y avez enregistré.",
    },
    personal: {
      name: "Vos dossiers personnels",
      what: "Vos documents, photos, vidéos et téléchargements. Les plus gros éléments sont dans « Détails ».",
      after: "vos propres fichiers seraient perdus. N'enlevez que ce que vous connaissez.",
    },
    unknown: {
      name: "Gros dossiers que Meltem ne reconnaît pas",
      what: "Ils prennent beaucoup de place, mais rien n'indique à quoi ils servent.",
      after: "cela dépend de ce qu'il y a à l'intérieur, alors regardez d'abord.",
    },
    systemFile: {
      name: "Fichiers de mémoire de Windows",
      what: "Windows s'en sert quand la [mémoire|ram] vient à manquer ou que le PC est en veille.",
      after: "ces fichiers ne se suppriment pas comme des fichiers normaux. Windows les recrée tout seul.",
    },
    windows: {
      name: "Windows",
      what: "Windows lui-même.",
      after: "votre PC ne fonctionne plus.",
    },
    programs: {
      name: "Programmes installés",
      what: "Les programmes de votre PC et les données qu'ils partagent.",
      after: "des programmes ne fonctionnent plus. Pour en enlever un, désinstallez-le dans les Paramètres de Windows, sous « Applications ».",
    },
  },

  names: {
    you: "Votre compte",
    windows: "Windows",
    programData: "Données partagées des programmes",
    desktop: "Bureau",
    documents: "Documents",
    downloads: "Téléchargements",
    pictures: "Images",
    videos: "Vidéos",
    music: "Musique",
    oneDrive: "OneDrive",
  },

  /** Short tags on a row, each with an explanation. */
  cautions: {
    gameSaves: ["Contient des parties enregistrées", "Votre progression dans un jeu. Si vous la supprimez, vous recommencez à zéro."],
    documents: ["Contient des documents", "Des fichiers comme des lettres, des PDF ou des tableaux. Ils sont peut-être à vous."],
    profileData: ["Contient des mesures de programmes", "Des mesures prises en programmant. Les refaire peut prendre des heures."],
    sourceCode: ["Contient un projet de programmation", "Le travail de quelqu'un qui programme."],
    recentlyUsed: ["Utilisé ces 2 dernières semaines", "Quelqu'un s'en sert probablement encore."],
    program: ["Contient un programme", "Il y a ici quelque chose que vous pouvez lancer."],
    holdsOthers: ["Contient d'autres éléments de cette liste", "Supprimer ce dossier les supprime aussi. La taille ne les compte pas."],
    inOneDrive: ["Aussi dans OneDrive", "Le supprimer ici le supprime aussi en ligne et sur vos autres appareils."],
  },

  launchers: { steam: "Steam", epic: "Epic Games", riot: "Riot Games", ea: "EA", gog: "GOG", folder: "Dossier de jeux" },

  /** A few words each, for someone who has never used a PC much. */
  explain: {
    archive: "Plusieurs fichiers réunis en un seul, plus petit, comme un .zip ou un .rar.",
    cache: "Copies qu'un programme garde pour s'ouvrir plus vite. Il en refait de nouvelles.",
    discImage: "Un CD ou un DVD entier enregistré dans un seul fichier.",
    driver: "Aide Windows à communiquer avec une pièce de votre PC.",
    gpu: "La pièce de votre PC qui affiche les jeux et les vidéos.",
    programData: "Paramètres et fichiers qu'un programme garde pour lui-même.",
    ram: "Garde prêts les programmes ouverts. Elle se vide quand vous éteignez le PC.",
    shader: "Petites instructions qui dessinent la lumière, les couleurs et les ombres des jeux.",
    temp: "Fichiers dont un programme n'a besoin que pendant qu'il travaille.",
    nearlyFull: "Windows a besoin d'un peu d'espace libre pour se mettre à jour et rester rapide.",
    other: "Fichiers trop petits pour la liste et dossiers que Windows garde fermés.",
    uninstallSteam: "Steam s'ouvre et vous demande de confirmer.",
    uninstallWindows: "Ouvre la liste des applications de Windows. Cherchez-y le jeu.",
    byWindows: "Ouvre les Paramètres de Windows, où vous choisissez ce qu'il faut supprimer.",
    keep: "Masque l'élément dans cette liste. Les fichiers restent où ils sont.",
  },

  problems: {
    title: "Ça n'a pas marché",
    busy: "Meltem est encore occupé. Attendez un instant et réessayez.",
    failed: "Un problème est survenu et Meltem a dû s'arrêter. Réessayez.",
    notListed: "Cet élément n'est pas dans la dernière analyse. Relancez-la d'abord.",
    gone: "Cet élément n'est plus là. Il a peut-être été déplacé ou supprimé depuis l'analyse.",
    noDrives: "Windows n'a indiqué aucun disque. Fermez Meltem et ouvrez-le à nouveau.",
  },
};
