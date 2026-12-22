//! Traductions de l'interface : français, anglais, allemand, espagnol, italien, russe.
//!
//! La langue courante est globale (lue aussi par les gestionnaires de l'icône
//! de notification, qui tournent hors de `update`).

use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Lang {
    Fr,
    En,
    De,
    Es,
    It,
    Ru,
}

impl Lang {
    // Même ordre que les variantes (la langue courante est stockée par index).
    pub const ALL: [Lang; 6] = [Lang::Fr, Lang::En, Lang::De, Lang::Es, Lang::It, Lang::Ru];

    /// Nom de la langue dans cette langue (pour le menu de choix).
    pub fn native_name(self) -> &'static str {
        match self {
            Lang::Fr => "Français",
            Lang::En => "English",
            Lang::De => "Deutsch",
            Lang::Es => "Español",
            Lang::It => "Italiano",
            Lang::Ru => "Русский",
        }
    }

    /// Langue du système (« fr-FR » → `Fr`) ; anglais si elle n'est pas prise en charge.
    pub fn system() -> Lang {
        Self::from_locale(&sys_locale::get_locale().unwrap_or_default())
    }

    pub fn from_locale(locale: &str) -> Lang {
        match locale.get(..2).map(str::to_ascii_lowercase).as_deref() {
            Some("fr") => Lang::Fr,
            Some("de") => Lang::De,
            Some("es") => Lang::Es,
            Some("it") => Lang::It,
            Some("ru") => Lang::Ru,
            _ => Lang::En,
        }
    }

    pub fn texts(self) -> &'static Texts {
        match self {
            Lang::Fr => &FR,
            Lang::En => &EN,
            Lang::De => &DE,
            Lang::Es => &ES,
            Lang::It => &IT,
            Lang::Ru => &RU,
        }
    }
}

static CURRENT: AtomicU8 = AtomicU8::new(0);

pub fn set(lang: Lang) {
    CURRENT.store(lang as u8, Ordering::Relaxed);
}

pub fn current() -> Lang {
    Lang::ALL[CURRENT.load(Ordering::Relaxed) as usize]
}

/// Textes de la langue courante.
pub fn tr() -> &'static Texts {
    current().texts()
}

pub struct Texts {
    pub autostart: &'static str,
    pub check_update: &'static str,
    /// `{v}` = nouvelle version.
    pub update_available: &'static str,
    /// `{v}` = version installée.
    pub up_to_date: &'static str,
    /// `{new}`, `{cur}` = nouvelle version, version installée.
    pub update_prompt: &'static str,
    /// `{e}` = message d'erreur.
    pub update_error: &'static str,
    pub update_title: &'static str,
    pub no_release: &'static str,
    pub utc_name: &'static str,
    /// `{d}` = jour de l'année, `{w}` = semaine ISO.
    pub doy_week: &'static str,
    pub gale: &'static str,
    pub jezero: &'static str,
    pub language: &'static str,
    pub always_on_top: &'static str,
    pub show_hide: &'static str,
    pub hotkey: &'static str,
    pub earth_time: &'static str,
    pub help: &'static str,
    pub about: &'static str,
    pub quit: &'static str,
    pub help_title: &'static str,
    pub about_title: &'static str,
    pub help_text: &'static str,
    /// `{v}` est remplacé par le numéro de version.
    pub about_text: &'static str,
}

// Les paragraphes n'ont pas de retour à la ligne forcé : la boîte de dialogue
// les coupe elle-même à sa largeur.

static FR: Texts = Texts {
    autostart: "Lancer à l'ouverture de session",
    check_update: "Rechercher une mise à jour…",
    update_available: "Nouvelle version {v} disponible…",
    up_to_date: "Vous utilisez la dernière version ({v}).",
    update_prompt: "La version {new} est disponible (version installée : {cur}).\n\nOuvrir la page de téléchargement ?",
    update_error: "Impossible de vérifier les mises à jour.\n\n{e}",
    update_title: "Mars Clock — Mise à jour",
    no_release: "Aucune version n'est encore publiée sur GitHub.",
    utc_name: "Temps universel coordonné",
    doy_week: "Jour de l'année : {d} · Semaine : {w}",
    gale: "Cratère Gale",
    jezero: "Cratère Jezero",
    language: "Langue",
    always_on_top: "Toujours au premier plan",
    show_hide: "Afficher / cacher",
    hotkey: "Ctrl+Alt+R",
    earth_time: "Heure sur Terre",
    help: "Aide…",
    about: "À propos…",
    quit: "Quitter",
    help_title: "Mars Clock — Aide",
    about_title: "À propos de Mars Clock",
    help_text: "\
RACCOURCIS CLAVIER (cliquer d'abord sur l'horloge)
Page préc. / Page suiv.   heure affichée : rover, JPL, LANL, Toulouse
C / P   Curiosity / Perseverance
J / L / T   JPL (Pasadena) / LANL (Los Alamos) / CNES (Toulouse)
U   temps universel coordonné (UTC)
← ↑ → ↓   déplacer l'horloge sans sortir de l'écran (Maj : pas fin)
Ctrl + flèche   envoyer l'horloge sur l'écran voisin dans cette direction
+ / −   agrandir / réduire (60 % à 300 %)
Échap   cacher l'horloge
Ctrl+Alt+R   réafficher l'horloge (fonctionne partout)

SOURIS
Glisser l'horloge pour la déplacer, clic droit pour son menu. Icône de la zone de notification : clic gauche pour afficher ou cacher, clic droit pour le menu (rover, heures sur Terre, langue, aide).

AFFICHAGE
Ligne 1 : rover ou centre (JPL, LANL, CNES) et son site, heure UTC.
Ligne 2 : numéro de sol et heure LMST du rover, ou heure locale du centre avec son décalage UTC.
Le menu de l'icône donne aussi l'heure des centres (un clic l'affiche dans l'horloge), le jour de l'année et le numéro de semaine ISO.

CALCUL DE L'HEURE LMST
La LMST (Local Mean Solar Time) est l'heure solaire moyenne au site du rover. Elle est calculée avec l'algorithme Mars24 de la NASA (GISS), d'après Allison & McEwen (2000) :

JD_TT = JD_UTC + 69,184 s
MSD = (JD_TT − 2451549,5) / 1,0274912517 + 44796,0 − 0,0009626
LMST = 24 h × partie décimale de (MSD + λ / 360)
Sol = partie entière du MSD local − celle du MSD local à l'atterrissage

JD est le jour julien et 69,184 s l'écart entre temps terrestre et UTC (37 s intercalaires + 32,184 s). MSD est la Mars Sol Date, le nombre de sols écoulés depuis l'époque de référence ; le MSD local y ajoute λ / 360. λ est la longitude est du site : 137,44° pour Gale (Curiosity), 77,45° pour Jezero (Perseverance). Un sol dure 1,0275 jour terrestre ; une heure martienne vaut 1/24 de sol, soit environ 1 h 01 min 39 s.",
    about_text: "\
Mars Clock {v}

Horloge LMST des rovers martiens Curiosity (cratère Gale) et Perseverance (cratère Jezero) : heure solaire locale, numéro de sol de la mission et heure UTC.

Calcul : algorithme Mars24 (NASA GISS).
Écrit en Rust avec egui / eframe.
Licence MIT.",
};

static EN: Texts = Texts {
    autostart: "Start at login",
    check_update: "Check for updates…",
    update_available: "New version {v} available…",
    up_to_date: "You are using the latest version ({v}).",
    update_prompt: "Version {new} is available (installed: {cur}).\n\nOpen the download page?",
    update_error: "Could not check for updates.\n\n{e}",
    update_title: "Mars Clock — Update",
    no_release: "No version has been published on GitHub yet.",
    utc_name: "Coordinated Universal Time",
    doy_week: "Day of year: {d} · Week: {w}",
    gale: "Gale Crater",
    jezero: "Jezero Crater",
    language: "Language",
    always_on_top: "Always on top",
    show_hide: "Show / hide",
    hotkey: "Ctrl+Alt+R",
    earth_time: "Time on Earth",
    help: "Help…",
    about: "About…",
    quit: "Quit",
    help_title: "Mars Clock — Help",
    about_title: "About Mars Clock",
    help_text: "\
KEYBOARD SHORTCUTS (click the clock first)
Page Up / Page Down   displayed time: rover, JPL, LANL, Toulouse
C / P   Curiosity / Perseverance
J / L / T   JPL (Pasadena) / LANL (Los Alamos) / CNES (Toulouse)
U   Coordinated Universal Time (UTC)
← ↑ → ↓   move the clock without leaving the screen (Shift: fine steps)
Ctrl + arrow   send the clock to the neighbouring screen in that direction
+ / −   enlarge / shrink (60 % to 300 %)
Esc   hide the clock
Ctrl+Alt+R   show the clock again (works anywhere)

MOUSE
Drag the clock to move it; right-click it for its menu. Notification area icon: left-click to show or hide, right-click for the menu (rover, Earth times, language, help).

DISPLAY
Line 1: rover or centre (JPL, LANL, CNES) and its site, UTC time.
Line 2: the rover's sol number and LMST, or the centre's local time with its UTC offset.
The notification icon menu also shows the centres' times (click one to display it in the clock), the day of the year and the ISO week number.

HOW LMST IS COMPUTED
LMST (Local Mean Solar Time) is the mean solar time at the rover's site. It is computed with the Mars24 algorithm from NASA GISS, after Allison & McEwen (2000):

JD_TT = JD_UTC + 69.184 s
MSD = (JD_TT − 2451549.5) / 1.0274912517 + 44796.0 − 0.0009626
LMST = 24 h × fractional part of (MSD + λ / 360)
Sol = integer part of local MSD − that of local MSD at landing

JD is the Julian date and 69.184 s the offset between Terrestrial Time and UTC (37 leap seconds + 32.184 s). MSD is the Mars Sol Date, the number of sols elapsed since the reference epoch; local MSD adds λ / 360. λ is the site's east longitude: 137.44° for Gale (Curiosity), 77.45° for Jezero (Perseverance). A sol lasts 1.0275 Earth days; a Mars hour is 1/24 of a sol, about 1 h 01 min 39 s.",
    about_text: "\
Mars Clock {v}

LMST clock for the Mars rovers Curiosity (Gale crater) and Perseverance (Jezero crater): local solar time, mission sol number and UTC time.

Computation: Mars24 algorithm (NASA GISS).
Written in Rust with egui / eframe.
MIT licence.",
};

static DE: Texts = Texts {
    autostart: "Bei Anmeldung starten",
    check_update: "Nach Updates suchen…",
    update_available: "Neue Version {v} verfügbar…",
    up_to_date: "Sie verwenden die neueste Version ({v}).",
    update_prompt: "Version {new} ist verfügbar (installiert: {cur}).\n\nDownloadseite öffnen?",
    update_error: "Updates konnten nicht geprüft werden.\n\n{e}",
    update_title: "Mars Clock — Aktualisierung",
    no_release: "Auf GitHub wurde noch keine Version veröffentlicht.",
    utc_name: "Koordinierte Weltzeit",
    doy_week: "Tag des Jahres: {d} · KW: {w}",
    gale: "Gale-Krater",
    jezero: "Jezero-Krater",
    language: "Sprache",
    always_on_top: "Immer im Vordergrund",
    show_hide: "Ein- / ausblenden",
    hotkey: "Strg+Alt+R",
    earth_time: "Uhrzeit auf der Erde",
    help: "Hilfe…",
    about: "Über…",
    quit: "Beenden",
    help_title: "Mars Clock — Hilfe",
    about_title: "Über Mars Clock",
    help_text: "\
TASTENKÜRZEL (zuerst auf die Uhr klicken)
Bild↑ / Bild↓   angezeigte Uhrzeit: Rover, JPL, LANL, Toulouse
C / P   Curiosity / Perseverance
J / L / T   JPL (Pasadena) / LANL (Los Alamos) / CNES (Toulouse)
U   Koordinierte Weltzeit (UTC)
← ↑ → ↓   Uhr verschieben, ohne den Bildschirm zu verlassen (Umschalt: feine Schritte)
Strg + Pfeil   Uhr auf den benachbarten Bildschirm in dieser Richtung verschieben
+ / −   vergrößern / verkleinern (60 % bis 300 %)
Esc   Uhr ausblenden
Strg+Alt+R   Uhr wieder einblenden (funktioniert überall)

MAUS
Uhr ziehen, um sie zu verschieben; Rechtsklick öffnet ihr Menü. Symbol im Infobereich: Linksklick blendet die Uhr ein oder aus, Rechtsklick öffnet das Menü (Rover, Uhrzeiten auf der Erde, Sprache, Hilfe).

ANZEIGE
Zeile 1: Rover oder Zentrum (JPL, LANL, CNES) und sein Standort, UTC-Zeit.
Zeile 2: Sol-Nummer und LMST des Rovers oder Ortszeit des Zentrums mit UTC-Versatz.
Das Menü des Infobereichssymbols zeigt außerdem die Uhrzeiten der Zentren (ein Klick zeigt sie in der Uhr an), den Tag des Jahres und die ISO-Kalenderwoche.

BERECHNUNG DER LMST
Die LMST (Local Mean Solar Time) ist die mittlere Sonnenzeit am Standort des Rovers. Sie wird mit dem Mars24-Algorithmus des NASA GISS nach Allison & McEwen (2000) berechnet:

JD_TT = JD_UTC + 69,184 s
MSD = (JD_TT − 2451549,5) / 1,0274912517 + 44796,0 − 0,0009626
LMST = 24 h × Nachkommaanteil von (MSD + λ / 360)
Sol = ganzzahliger Anteil des lokalen MSD − derjenige des lokalen MSD bei der Landung

JD ist das julianische Datum, 69,184 s der Abstand zwischen Terrestrischer Zeit und UTC (37 Schaltsekunden + 32,184 s). MSD ist das Mars Sol Date, die Zahl der seit der Referenzepoche vergangenen Sols; das lokale MSD addiert λ / 360. λ ist die östliche Länge des Standorts: 137,44° für Gale (Curiosity), 77,45° für Jezero (Perseverance). Ein Sol dauert 1,0275 Erdtage; eine Marsstunde ist 1/24 Sol, also etwa 1 h 01 min 39 s.",
    about_text: "\
Mars Clock {v}

LMST-Uhr der Marsrover Curiosity (Gale-Krater) und Perseverance (Jezero-Krater): lokale Sonnenzeit, Sol-Nummer der Mission und UTC-Zeit.

Berechnung: Mars24-Algorithmus (NASA GISS).
Geschrieben in Rust mit egui / eframe.
MIT-Lizenz.",
};

static ES: Texts = Texts {
    autostart: "Iniciar al abrir sesión",
    check_update: "Buscar actualizaciones…",
    update_available: "Nueva versión {v} disponible…",
    up_to_date: "Está usando la última versión ({v}).",
    update_prompt: "La versión {new} está disponible (instalada: {cur}).\n\n¿Abrir la página de descarga?",
    update_error: "No se pudo comprobar si hay actualizaciones.\n\n{e}",
    update_title: "Mars Clock — Actualización",
    no_release: "Todavía no se ha publicado ninguna versión en GitHub.",
    utc_name: "Tiempo universal coordinado",
    doy_week: "Día del año: {d} · Semana: {w}",
    gale: "Cráter Gale",
    jezero: "Cráter Jezero",
    language: "Idioma",
    always_on_top: "Siempre visible",
    show_hide: "Mostrar / ocultar",
    hotkey: "Ctrl+Alt+R",
    earth_time: "Hora en la Tierra",
    help: "Ayuda…",
    about: "Acerca de…",
    quit: "Salir",
    help_title: "Mars Clock — Ayuda",
    about_title: "Acerca de Mars Clock",
    help_text: "\
ATAJOS DE TECLADO (haga clic primero en el reloj)
Re Pág / Av Pág   hora mostrada: rover, JPL, LANL, Toulouse
C / P   Curiosity / Perseverance
J / L / T   JPL (Pasadena) / LANL (Los Alamos) / CNES (Toulouse)
U   tiempo universal coordinado (UTC)
← ↑ → ↓   mover el reloj sin salir de la pantalla (Mayús: pasos finos)
Ctrl + flecha   enviar el reloj a la pantalla vecina en esa dirección
+ / −   agrandar / reducir (del 60 % al 300 %)
Esc   ocultar el reloj
Ctrl+Alt+R   volver a mostrar el reloj (funciona en todas partes)

RATÓN
Arrastre el reloj para moverlo; clic derecho para abrir su menú. Icono del área de notificación: clic izquierdo para mostrar u ocultar, clic derecho para el menú (rover, horas en la Tierra, idioma, ayuda).

PANTALLA
Línea 1: rover o centro (JPL, LANL, CNES) y su sitio, hora UTC.
Línea 2: número de sol y hora LMST del rover, o la hora local del centro con su desfase respecto a UTC.
El menú del icono también muestra la hora de los centros (un clic la muestra en el reloj), el día del año y el número de semana ISO.

CÁLCULO DE LA HORA LMST
La LMST (Local Mean Solar Time) es la hora solar media en el sitio del rover. Se calcula con el algoritmo Mars24 de la NASA (GISS), según Allison & McEwen (2000):

JD_TT = JD_UTC + 69,184 s
MSD = (JD_TT − 2451549,5) / 1,0274912517 + 44796,0 − 0,0009626
LMST = 24 h × parte decimal de (MSD + λ / 360)
Sol = parte entera del MSD local − la del MSD local en el aterrizaje

JD es la fecha juliana y 69,184 s la diferencia entre el Tiempo Terrestre y UTC (37 segundos intercalares + 32,184 s). MSD es la Mars Sol Date, el número de soles transcurridos desde la época de referencia; el MSD local suma λ / 360. λ es la longitud este del sitio: 137,44° para Gale (Curiosity), 77,45° para Jezero (Perseverance). Un sol dura 1,0275 días terrestres; una hora marciana es 1/24 de sol, unos 1 h 01 min 39 s.",
    about_text: "\
Mars Clock {v}

Reloj LMST de los rovers marcianos Curiosity (cráter Gale) y Perseverance (cráter Jezero): hora solar local, número de sol de la misión y hora UTC.

Cálculo: algoritmo Mars24 (NASA GISS).
Escrito en Rust con egui / eframe.
Licencia MIT.",
};

static IT: Texts = Texts {
    autostart: "Avvia all'accesso",
    check_update: "Cerca aggiornamenti…",
    update_available: "Nuova versione {v} disponibile…",
    up_to_date: "Stai usando l'ultima versione ({v}).",
    update_prompt: "È disponibile la versione {new} (installata: {cur}).\n\nAprire la pagina di download?",
    update_error: "Impossibile verificare gli aggiornamenti.\n\n{e}",
    update_title: "Mars Clock — Aggiornamento",
    no_release: "Nessuna versione è ancora pubblicata su GitHub.",
    utc_name: "Tempo coordinato universale",
    doy_week: "Giorno dell'anno: {d} · Settimana: {w}",
    gale: "Cratere Gale",
    jezero: "Cratere Jezero",
    language: "Lingua",
    always_on_top: "Sempre in primo piano",
    show_hide: "Mostra / nascondi",
    hotkey: "Ctrl+Alt+R",
    earth_time: "Ora sulla Terra",
    help: "Guida…",
    about: "Informazioni…",
    quit: "Esci",
    help_title: "Mars Clock — Guida",
    about_title: "Informazioni su Mars Clock",
    help_text: "\
SCORCIATOIE DA TASTIERA (fare prima clic sull'orologio)
Pag↑ / Pag↓   ora visualizzata: rover, JPL, LANL, Toulouse
C / P   Curiosity / Perseverance
J / L / T   JPL (Pasadena) / LANL (Los Alamos) / CNES (Toulouse)
U   tempo coordinato universale (UTC)
← ↑ → ↓   spostare l'orologio senza uscire dallo schermo (Maiusc: passi fini)
Ctrl + freccia   spostare l'orologio sullo schermo vicino in quella direzione
+ / −   ingrandire / ridurre (dal 60 % al 300 %)
Esc   nascondere l'orologio
Ctrl+Alt+R   mostrare di nuovo l'orologio (funziona ovunque)

MOUSE
Trascinare l'orologio per spostarlo; clic destro per il suo menu. Icona nell'area di notifica: clic sinistro per mostrare o nascondere, clic destro per il menu (rover, ore sulla Terra, lingua, guida).

VISUALIZZAZIONE
Riga 1: rover o centro (JPL, LANL, CNES) e il suo sito, ora UTC.
Riga 2: numero del sol e ora LMST del rover, oppure ora locale del centro con lo scarto UTC.
Il menu dell'icona di notifica mostra anche le ore dei centri (un clic la visualizza nell'orologio), il giorno dell'anno e il numero di settimana ISO.

CALCOLO DELL'ORA LMST
La LMST (Local Mean Solar Time) è l'ora solare media nel sito del rover. È calcolata con l'algoritmo Mars24 della NASA (GISS), secondo Allison & McEwen (2000):

JD_TT = JD_UTC + 69,184 s
MSD = (JD_TT − 2451549,5) / 1,0274912517 + 44796,0 − 0,0009626
LMST = 24 h × parte decimale di (MSD + λ / 360)
Sol = parte intera dell'MSD locale − quella dell'MSD locale all'atterraggio

JD è la data giuliana e 69,184 s lo scarto tra Tempo Terrestre e UTC (37 secondi intercalari + 32,184 s). MSD è la Mars Sol Date, il numero di sol trascorsi dall'epoca di riferimento; l'MSD locale aggiunge λ / 360. λ è la longitudine est del sito: 137,44° per Gale (Curiosity), 77,45° per Jezero (Perseverance). Un sol dura 1,0275 giorni terrestri; un'ora marziana è 1/24 di sol, circa 1 h 01 min 39 s.",
    about_text: "\
Mars Clock {v}

Orologio LMST dei rover marziani Curiosity (cratere Gale) e Perseverance (cratere Jezero): ora solare locale, numero del sol della missione e ora UTC.

Calcolo: algoritmo Mars24 (NASA GISS).
Scritto in Rust con egui / eframe.
Licenza MIT.",
};

static RU: Texts = Texts {
    autostart: "Запускать при входе в систему",
    check_update: "Проверить обновления…",
    update_available: "Доступна новая версия {v}…",
    up_to_date: "У вас последняя версия ({v}).",
    update_prompt: "Доступна версия {new} (установлена {cur}).\n\nОткрыть страницу загрузки?",
    update_error: "Не удалось проверить обновления.\n\n{e}",
    update_title: "Mars Clock — Обновление",
    no_release: "На GitHub ещё не опубликовано ни одной версии.",
    utc_name: "Всемирное время",
    doy_week: "День года: {d} · Неделя: {w}",
    gale: "Кратер Гейл",
    jezero: "Кратер Езеро",
    language: "Язык",
    always_on_top: "Поверх всех окон",
    show_hide: "Показать / скрыть",
    hotkey: "Ctrl+Alt+R",
    earth_time: "Время на Земле",
    help: "Справка…",
    about: "О программе…",
    quit: "Выход",
    help_title: "Mars Clock — Справка",
    about_title: "О программе Mars Clock",
    help_text: "\
КЛАВИШИ (сначала щёлкните по часам)
PgUp / PgDn   показываемое время: марсоход, JPL, LANL, Toulouse
C / P   Curiosity / Perseverance
J / L / T   JPL (Pasadena) / LANL (Los Alamos) / CNES (Toulouse)
U   всемирное координированное время (UTC)
← ↑ → ↓   переместить часы, не выходя за край экрана (Shift: мелкий шаг)
Ctrl + стрелка   перенести часы на соседний экран в этом направлении
+ / −   увеличить / уменьшить (от 60 % до 300 %)
Esc   скрыть часы
Ctrl+Alt+R   снова показать часы (работает везде)

МЫШЬ
Перетащите часы, чтобы переместить их; правый щелчок открывает их меню. Значок в области уведомлений: левый щелчок показывает или скрывает часы, правый открывает меню (марсоход, время на Земле, язык, справка).

ОТОБРАЖЕНИЕ
Строка 1: марсоход или центр (JPL, LANL, CNES) и его место, время UTC.
Строка 2: номер сола и время LMST марсохода или местное время центра со смещением от UTC.
Меню значка в области уведомлений также показывает время центров (щелчок выводит его на часы), день года и номер недели ISO.

РАСЧЁТ ВРЕМЕНИ LMST
LMST (Local Mean Solar Time) — среднее солнечное время в месте нахождения марсохода. Оно рассчитывается по алгоритму Mars24 NASA (GISS) по Allison & McEwen (2000):

JD_TT = JD_UTC + 69,184 с
MSD = (JD_TT − 2451549,5) / 1,0274912517 + 44796,0 − 0,0009626
LMST = 24 ч × дробная часть (MSD + λ / 360)
Сол = целая часть местного MSD − целая часть местного MSD в момент посадки

JD — юлианская дата, 69,184 с — разница между земным временем и UTC (37 дополнительных секунд + 32,184 с). MSD — марсианская солнечная дата (Mars Sol Date), число солов с опорной эпохи; местный MSD добавляет λ / 360. λ — восточная долгота места: 137,44° для кратера Гейл (Curiosity), 77,45° для кратера Езеро (Perseverance). Сол длится 1,0275 земных суток; марсианский час — 1/24 сола, около 1 ч 01 мин 39 с.",
    about_text: "\
Mars Clock {v}

Часы LMST марсоходов Curiosity (кратер Гейл) и Perseverance (кратер Езеро): местное солнечное время, номер сола миссии и время UTC.

Расчёт: алгоритм Mars24 (NASA GISS).
Написано на Rust с egui / eframe.
Лицензия MIT.",
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locale_detection() {
        assert_eq!(Lang::from_locale("fr-FR"), Lang::Fr);
        assert_eq!(Lang::from_locale("de-CH"), Lang::De);
        assert_eq!(Lang::from_locale("it_IT"), Lang::It);
        assert_eq!(Lang::from_locale("ru-RU"), Lang::Ru);
        assert_eq!(Lang::from_locale("en-US"), Lang::En);
        assert_eq!(Lang::from_locale("es-ES"), Lang::Es);
        assert_eq!(Lang::from_locale("pt-BR"), Lang::En);
        assert_eq!(Lang::from_locale(""), Lang::En);
    }
}
