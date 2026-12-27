// Spanish, for Spain and Latin America. Same entries as en.js, which explains the markings.

export default {
  language: "Español",

  app: {
    name: "Meltem",
    title: "Descubre qué está llenando tu PC",
    quick: "Limpieza rápida",
    quickText: "Borra [archivos temporales|temp] y [cachés|cache]. Los programas los vuelven a crear cuando los necesitan.",
    full: "Revisar mi PC",
    fullText: "Mira en tus unidades y te dice, con palabras sencillas, qué ocupa mucho y si lo necesitas.",
    promise: "No se borra nada hasta que tú lo digas.",
    again: "Revisar de nuevo",
    stop: "Detener",
    stopping: "Deteniendo",
    close: "Cerrar",
    looking: "Revisando tus unidades",
    lookingQuick: "Buscando qué se puede borrar",
    counter: "{files} archivos, {size}",
    footnote: "Se revisaron {files} archivos en {time}.",
    unreadable: "Windows no dejó abrir {folders} carpetas protegidas, así que su tamaño no está incluido.",
  },

  window: {
    minimise: "Minimizar",
    maximise: "Maximizar",
    restore: "Restaurar el tamaño de la ventana",
  },

  pages: {
    label: "Páginas",
    overview: "Resumen",
    clean: "Limpiar",
  },

  home: {
    safe: "se pueden borrar sin problema",
    check: "Solo tú puedes decidir sobre esto",
    biggest: "El más grande: {name}, {size}",
    keep: "Windows y tus programas",
  },

  /** What a page will show, before the first check. */
  before: {
    clean: "Aquí verás cachés, archivos temporales e informes de errores que se vuelven a crear solos.",
    check: "Aquí verás cosas grandes que quizá olvidaste, para que decidas tú.",
    games: "Aquí verás tus juegos, cuánto ocupan y cuándo jugaste por última vez.",
    keep: "Aquí verás las cosas grandes que tu PC necesita, para que sepas en qué se va el espacio.",
  },

  clean: {
    title: "Elige qué borrar",
    recommended: "Recomendado",
    all: "Marcar todo",
    none: "Desmarcar todo",
    chosen: "{size} elegidos",
    nothing: "No has elegido nada",
    once: "No se puede deshacer. Antes te preguntaremos una vez más.",
    of: "de {size}",
    what: "Qué es",
    can: "¿Puedo borrarlo?",
    yes: "Sí, sin problema",
    after: "Qué pasa después",
  },

  settings: {
    title: "Configuración",
    look: "Aspecto",
    language: "Idioma",
    theme: "Fondo",
    themes: { system: "Igual que Windows", light: "Claro", dark: "Oscuro", contrast: "Contraste alto" },
    colors: "Colores",
    colorSets: {
      standard: "Normales",
      redGreen: "Para daltonismo rojo-verde",
      blueYellow: "Para daltonismo azul-amarillo",
      none: "Sin colores, con patrones",
    },
    size: "Tamaño del texto",
    sizes: { normal: "Normal", large: "Grande", largest: "Muy grande" },
    example: "Así se ve el texto con este tamaño.",
    motion: "Animaciones",
    motions: { on: "Sí", off: "No" },
    cleaning: "Limpieza",
    ticked: "Marcado desde el principio",
    tickedText: "La limpieza rápida empieza con esto marcado. Puedes cambiarlo cada vez.",
    ask: "Preguntar antes de borrar",
    askText: "Siempre activado. Nunca se borra nada sin tu permiso.",
    checking: "Revisión",
    drives: "Unidades que se revisan",
    drivesText: "Esto es para la revisión completa. La limpieza rápida siempre mira en los lugares habituales.",
    hidden: "Lo que decidiste no ver",
    hiddenNone: "No has ocultado nada.",
    about: "Acerca de",
    version: "Versión {version}",
    never: "Meltem nunca toca tus documentos, fotos, videos, juegos ni contraseñas, y nunca se ejecuta en segundo plano.",
    summaryLater: "Primero revisa tu PC y luego podrás copiar un resumen.",
  },

  drives: {
    free: "{free} libres de {total}",
    full: "Casi sin espacio",
    title: "En qué se va el espacio",
    share: "{size}, {percent} de la unidad",
    parts: {
      programs: "Windows y programas",
      games: "Juegos",
      check: "Para revisar",
      safe: "Se puede borrar",
      other: "Todo lo demás",
      free: "Libre",
    },
    table: "Ver como tabla",
    drive: "Unidad",
  },

  grew: {
    title: "Desde el {date}",
    less: "{drive} tiene {size} menos de espacio libre.",
    more: "{drive} tiene {size} más de espacio libre.",
    most: "Lo que más creció:",
    nothing: "Nada creció mucho.",
  },

  headline: {
    tidy: "Tu PC parece estar en orden.",
    nothing: "Meltem no encontró nada grande que borrar.",
  },

  tabs: {
    safe: {
      name: "Se puede borrar",
      text: "Aquí no hay archivos tuyos. Marca lo que quieras borrar.",
      empty: "Aquí no hay nada. No hay archivos grandes que sea del todo seguro borrar.",
    },
    check: {
      name: "Para revisar",
      text: "Quizá no necesites estas cosas, pero solo tú puedes saberlo. Meltem nunca las borra. Abre la carpeta y mira antes de decidir.",
      empty: "Aquí no hay nada. Meltem no encontró nada grande que parezca olvidado.",
    },
    games: {
      name: "Juegos",
      text: "Todos los juegos que encontró Meltem. Para quitar un juego, desinstálalo. Si borras su carpeta, pueden quedar restos.",
      empty: "No se encontraron juegos.",
    },
    keep: {
      name: "Lo que debe quedarse",
      text: "Ocupan mucho, pero tu PC los necesita. Están aquí para que sepas en qué se va el espacio.",
      empty: "Aquí no hay nada.",
    },
  },

  list: {
    tick: "Borrar {name}",
    showInFolder: "Mostrar en la carpeta",
    showNamed: "Mostrar {name} en su carpeta",
    showAll: "Mostrar todo ({n})",
    details: "Detalles",
    where: "Dónde está",
    inside: "Lo que más ocupa dentro",
    ifGone: "Sin esto:",
    keep: "No mostrar más",
    kept: { one: "{n} elemento que decidiste no ver", other: "{n} elementos que decidiste no ver" },
    unkeep: "Volver a mostrar",
    changed: "Último cambio: {when}",
    unpackedTo: "Parece la copia comprimida de {path}",
    copies: { one: "{n} archivo idéntico", other: "{n} archivos idénticos" },
    stays: "{size} no se borrarán: son más recientes o podrían importarte.",
    byWindows: "Solo Windows puede borrar esto.",
    openCleanup: "Abrir la limpieza de Windows",
    openBin: "Abrir la Papelera de reciclaje",
    openApps: "Abrir la lista de aplicaciones",
  },

  games: {
    sort: "Orden",
    biggest: "Primero los más grandes",
    unplayed: "Primero los que hace más que no juegas",
    played: "Última partida: {when}",
    notKnown: "Última partida: no se sabe",
    uninstall: "Desinstalar",
    uninstallSteam: "Desinstalar desde Steam",
    uninstallNamed: "Desinstalar {name}",
  },

  clear: {
    title: "¿Borrar {size}?",
    yours: "Tus documentos, fotos, juegos y contraseñas se conservan.",
    forever: "Esto no pasa por la Papelera de reciclaje, así que no se puede deshacer.",
    no: "Conservar todo",
    yes: "Borrar {size}",
    working: "Borrando",
    soFar: "{size} borrados hasta ahora",
    nothing: "Ahora mismo no hay nada que valga la pena borrar.",
    nothingText: "Vuelve cuando te quede poco espacio.",
    done: "Recuperaste {size}",
    doneNone: "No se borró nada",
    stopped: "Limpieza detenida. Recuperaste {size}",
    freeNow: "{drive} ahora tiene {free} libres.",
    comesBack: "Parte de esto volverá a aparecer a medida que uses tu PC. Es normal.",
    stayed: "Lo que no se borró",
    open: "{name}: cierra primero el programa y vuelve a intentarlo. Puede que siga abierto junto al reloj.",
    changed: "{name}: algo cambió desde la revisión. Primero revisa de nuevo.",
    notAllowed: "{name}: Meltem no puede borrar esto.",
    inUse: "{name}: un programa abierto está usando {size}.",
    denied: "{name}: Windows o tu antivirus está protegiendo {size}.",
  },

  summary: {
    button: "Copiar un resumen",
    done: "Copiado",
    title: "Resumen de Meltem, {date}",
    hint: "Solo totales, sin nombres de archivos. Útil para enviárselo a alguien que te esté ayudando.",
  },

  kinds: {
    shaderCache: {
      name: "Cachés de gráficos",
      what: "Tu [tarjeta gráfica|gpu] guarda aquí [sombreadores|shader] ya preparados para que los juegos funcionen con fluidez.",
      after: "los juegos pueden dar pequeños tirones la primera vez que vuelvas a jugar.",
    },
    tempFiles: {
      name: "Archivos temporales",
      what: "Archivos que los programas dejaron mientras trabajaban. Solo se incluyen los que llevan una semana sin tocarse.",
      after: "no deberías notar nada.",
    },
    crashReports: {
      name: "Informes de errores",
      what: "Notas que Windows guardó cuando un programa falló.",
      after: "no cambia nada, a menos que alguien que te ayuda te los haya pedido.",
    },
    browserCache: {
      name: "Cachés del navegador",
      what: "Copias de imágenes y páginas que tu navegador guarda de los sitios que has visitado.",
      after: "los sitios tardan un poco más en cargar la primera vez. No tendrás que volver a iniciar sesión.",
    },
    appCache: {
      name: "Cachés de aplicaciones",
      what: "Copias de imágenes y páginas que guardan aplicaciones como Discord o Steam.",
      after: "la aplicación tarda un poco más en abrirse la primera vez. Tus mensajes y tu configuración se conservan.",
    },
    windowsUpdate: {
      name: "Descargas de Windows Update",
      what: "Actualizaciones que Windows ya descargó.",
      after: "Windows las vuelve a descargar si las necesita.",
    },
    packageCache: {
      name: "Descargas para programar",
      what: "Piezas que descargaron las herramientas para crear programas.",
      after: "las herramientas las vuelven a descargar, y para eso hace falta internet.",
    },
    buildOutput: {
      name: "Archivos de compilación",
      what: "Se crean solos al compilar un programa o un juego. El proyecto en sí se guarda aparte.",
      after: "la próxima compilación tardará más. Antes de borrar, copia a otro lugar los programas ya terminados.",
    },
    recycleBin: {
      name: "Papelera de reciclaje",
      what: "Cosas que ya borraste. Ocupan espacio hasta que vacías la papelera.",
      after: "desaparecen para siempre, así que mira antes si quieres recuperar algo.",
    },
    oldWindows: {
      name: "Tu versión anterior de Windows",
      what: "Windows conserva la versión anterior un tiempo después de una actualización grande.",
      after: "no podrás volver a la versión anterior.",
    },
    phoneBackup: {
      name: "Copias de seguridad del teléfono",
      what: "Copias de seguridad de un iPhone o iPad hechas en tu PC.",
      after: "la copia se pierde para siempre. Puede ser la única que exista de fotos o mensajes antiguos.",
    },
    driverFiles: {
      name: "Descargas de controladores",
      what: "Instaladores descargados para los [controladores|driver] de la tarjeta gráfica.",
      after: "los controladores siguen funcionando. La aplicación que descargó los instaladores puede volver a bajarlos.",
    },
    appStorage: {
      name: "Aplicaciones que guardan mucho",
      what: "Estas aplicaciones guardan muchos datos sin avisar.",
      after: "podrías perder cosas que quieres conservar. Mejor libera espacio desde la configuración de la propia aplicación.",
    },
    extractedArchive: {
      name: "Archivos comprimidos que probablemente ya abriste",
      what: "[Archivos comprimidos|archive] que coinciden con una carpeta que ya tienes.",
      after: "no se pierde nada si la carpeta funciona.",
    },
    archive: {
      name: "Archivos comprimidos",
      what: "[Archivos comprimidos|archive] o [imágenes de disco|discImage] de gran tamaño.",
      after: "pierdes lo que hay dentro, así que ábrelos antes si tienes dudas.",
    },
    installer: {
      name: "Instaladores antiguos",
      what: "Instaladores de tu carpeta Descargas con más de un mes.",
      after: "el programa instalado sigue funcionando.",
    },
    copies: {
      name: "Archivos que parecen repetidos",
      what: "Archivos que parecen exactamente iguales. El tamaño es lo que recuperarías si te quedas con uno.",
      after: "no se pierde nada mientras conserves una copia.",
    },
    forgotten: {
      name: "Posiblemente olvidado",
      what: "Cosas grandes en carpetas de descargas o llamadas «Nueva carpeta» que no han cambiado en un mes.",
      after: "pierdes lo que hay dentro, así que mira primero.",
    },
    leftover: {
      name: "Posibles restos de programas antiguos",
      what: "[Datos de programas|programData] que no corresponden a nada instalado.",
      after: "no cambia nada si el programa ya no está. Si todavía lo usas, podrías perder su configuración o lo que hayas guardado en él.",
    },
    personal: {
      name: "Tus carpetas",
      what: "Tus documentos, fotos, videos y descargas. Lo que más ocupa está en Detalles.",
      after: "perderías tus propios archivos. Borra solo lo que conozcas.",
    },
    unknown: {
      name: "Carpetas grandes que Meltem no reconoce",
      what: "Ocupan mucho espacio, pero nada indica para qué sirven.",
      after: "depende de lo que haya dentro, así que mira primero.",
    },
    systemFile: {
      name: "Archivos de memoria de Windows",
      what: "Windows los usa cuando queda poca [memoria|ram] o cuando tu PC está en suspensión.",
      after: "Windows los volvería a crear. No se pueden borrar como los archivos normales.",
    },
    windows: {
      name: "Windows",
      what: "El propio Windows.",
      after: "tu PC deja de funcionar.",
    },
    programs: {
      name: "Programas instalados",
      what: "Los programas de tu PC y los datos que comparten.",
      after: "los programas dejan de funcionar. Para quitar uno, desinstálalo en la Configuración de Windows, en Aplicaciones.",
    },
  },

  names: {
    you: "Tu cuenta",
    windows: "Windows",
    programData: "Datos compartidos de programas",
    desktop: "Escritorio",
    documents: "Documentos",
    downloads: "Descargas",
    pictures: "Imágenes",
    videos: "Videos",
    music: "Música",
    oneDrive: "OneDrive",
  },

  /** Short tags on a row, each with an explanation. */
  cautions: {
    gameSaves: ["Contiene partidas guardadas", "Tu progreso en un juego. Si lo borras, tendrás que empezar de cero."],
    documents: ["Contiene documentos", "Archivos como cartas, PDF u hojas de cálculo. Podrían ser tuyos."],
    profileData: ["Contiene mediciones de programas", "Mediciones hechas al programar. Repetirlas puede llevar horas."],
    sourceCode: ["Contiene un proyecto de código", "El trabajo de alguien que programa."],
    recentlyUsed: ["Con uso en las últimas 2 semanas", "Es probable que alguien todavía esté trabajando con esto."],
    program: ["Contiene un programa", "Aquí dentro hay algo que puedes ejecutar."],
    holdsOthers: ["Contiene otras cosas de esta lista", "Si borras esta carpeta, también se borran. El tamaño no las incluye."],
    inOneDrive: ["También está en OneDrive", "Si lo borras aquí, también se borra en internet y en tus otros dispositivos."],
  },

  launchers: { steam: "Steam", epic: "Epic Games", riot: "Riot Games", ea: "EA", gog: "GOG", folder: "Carpeta de juegos" },

  /** A few words each, for someone who has never used a PC much. */
  explain: {
    archive: "Muchos archivos reunidos en uno que ocupa menos, como un .zip o un .rar.",
    cache: "Copias que guarda un programa para abrirse más rápido. Luego crea otras nuevas.",
    discImage: "Un CD o DVD completo guardado en un solo archivo.",
    driver: "Ayuda a Windows a comunicarse con una pieza de tu PC.",
    gpu: "La pieza de tu PC que dibuja los juegos y los videos.",
    programData: "Configuración y archivos que un programa guarda para su propio uso.",
    ram: "Lo que usa tu PC para tener listos los programas abiertos. Se vacía al apagar.",
    shader: "Pequeñas instrucciones que dibujan luces, colores y sombras en los juegos.",
    temp: "Archivos que un programa solo necesita mientras trabaja.",
    nearlyFull: "Windows necesita algo de espacio libre para actualizarse y seguir siendo rápido.",
    other: "Archivos demasiado pequeños para la lista y carpetas que Windows no deja abrir.",
    uninstallSteam: "Se abre Steam y te pregunta ahí.",
    uninstallWindows: "Abre la lista de aplicaciones de Windows. Busca el juego ahí.",
    byWindows: "Abre la Configuración de Windows, donde eliges qué quitar.",
    keep: "Lo oculta de esta lista. Los archivos se quedan donde están.",
  },

  problems: {
    title: "No funcionó",
    busy: "Meltem todavía está ocupado con otra cosa. Espera un momento y vuelve a intentarlo.",
    failed: "Algo salió mal y Meltem tuvo que detenerse. Vuelve a intentarlo.",
    notListed: "Eso no está en la última revisión. Primero revisa de nuevo.",
    gone: "Ya no está ahí. Puede que se haya movido o borrado después de la revisión.",
    noDrives: "Windows no mostró ninguna unidad. Cierra Meltem y vuelve a abrirlo.",
  },
};
