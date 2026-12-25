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

/// Tenu par les tests qui changent la langue, commune à tous.
#[cfg(test)]
pub static TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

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
    /// `{e}` = message d'erreur.
    pub update_error: &'static str,
    pub no_release: &'static str,
    pub utc_name: &'static str,
    /// `{d}` = jour de l'année, `{w}` = semaine ISO.
    pub doy_week: &'static str,
    pub gale: &'static str,
    pub jezero: &'static str,
    pub language: &'static str,
    pub always_on_top: &'static str,
    pub show_hide: &'static str,
    /// Touches des raccourcis sous Windows, suivies de « + ».
    pub key_ctrl: &'static str,
    pub key_shift: &'static str,
    pub earth_time: &'static str,
    pub help: &'static str,
    pub about: &'static str,
    /// Entrée du menu ; sans « … », titre de la fenêtre.
    pub settings: &'static str,
    /// Entrée du menu et titre de la fenêtre de conversion.
    pub convert: &'static str,
    pub convert_mars: &'static str,
    pub convert_computer: &'static str,
    pub convert_now: &'static str,
    pub convert_invalid: &'static str,
    pub convert_hint: &'static str,
    pub shortcut: &'static str,
    pub shortcut_change: &'static str,
    pub shortcut_default: &'static str,
    pub shortcut_press: &'static str,
    pub shortcut_hint: &'static str,
    /// Raccourci global sous Wayland (Linux).
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub shortcut_wayland: &'static str,
    /// `{k}` = combinaison refusée par le système.
    pub shortcut_taken: &'static str,
    pub background: &'static str,
    /// Bouton et titre de la palette.
    pub background_choose: &'static str,
    pub close: &'static str,
    pub licences: &'static str,
    /// Réglages de l'animation ; `anim_every` est suivi du nombre de minutes.
    pub anim: &'static str,
    pub anim_random: &'static str,
    pub anim_every: &'static str,
    pub anim_base: &'static str,
    pub anim_local: &'static str,
    pub anim_lmst: &'static str,
    pub sound: &'static str,
    pub sound_listen: &'static str,
    /// Suivi de l'heure de l'alarme.
    pub alarm: &'static str,
    pub alarm_length: &'static str,
    pub hourly: &'static str,
    pub lmst_for: &'static str,
    pub lmst_landing: &'static str,
    pub lmst_current: &'static str,
    pub lmst_fetch: &'static str,
    /// `{n}` = sol de la position publiée.
    pub lmst_jpl: &'static str,
    pub lmst_manual: &'static str,
    /// `{e}` = message d'erreur.
    pub lmst_error: &'static str,
    pub checking: &'static str,
    pub download_page: &'static str,
    pub quit: &'static str,
    pub help_title: &'static str,
    pub about_title: &'static str,
    /// `{hotkey}` = raccourci global ; lire [`Texts::help_text`].
    help_template: &'static str,
    /// `{v}` est remplacé par le numéro de version.
    pub about_text: &'static str,
}

impl Texts {
    /// Texte d'aide ; `hotkey` est le libellé du raccourci global actuel.
    pub fn help_text(&self, hotkey: &str) -> String {
        self.help_template.replace("{hotkey}", hotkey)
    }
}

// Les paragraphes n'ont pas de retour à la ligne forcé : la boîte de dialogue
// les coupe elle-même à sa largeur.

static FR: Texts = Texts {
    autostart: "Lancer à l'ouverture de session",
    check_update: "Rechercher une mise à jour…",
    update_available: "Nouvelle version {v} disponible…",
    up_to_date: "Vous utilisez la dernière version ({v}).",
    update_error: "Impossible de vérifier les mises à jour.\n\n{e}",
    no_release: "Aucune version n'est encore publiée sur GitHub.",
    utc_name: "Temps universel coordonné",
    doy_week: "Jour de l'année : {d} · Semaine : {w}",
    gale: "Cratère Gale",
    jezero: "Cratère Jezero",
    language: "Langue",
    always_on_top: "Toujours au premier plan",
    show_hide: "Afficher / cacher",
    key_ctrl: "Ctrl+",
    key_shift: "Maj+",
    earth_time: "Heure sur Terre",
    help: "Aide…",
    about: "À propos…",
    settings: "Réglages…",
    convert: "Convertir une heure…",
    convert_mars: "Heure du rover",
    convert_computer: "Cet ordinateur",
    convert_now: "Maintenant",
    convert_invalid: "Date ou heure non valable. Formats : AAAA-MM-JJ et HH:MM:SS.",
    convert_hint: "Modifiez un côté : l'autre est calculé, à la seconde près.\nTab : nombre suivant · + et − : augmenter ou diminuer.",
    shortcut: "Afficher / cacher l'horloge :",
    shortcut_change: "Modifier",
    shortcut_default: "Par défaut",
    shortcut_press: "Tapez la combinaison… (Échap : annuler)",
    shortcut_hint: "Lettre, chiffre ou F1 à F12, avec au moins deux touches de modification. Si le raccourci reste sans effet, une autre application l'utilise : choisissez-en un autre.",
    shortcut_wayland: "Sous Wayland, ce raccourci peut rester sans effet : dans les réglages clavier du bureau, associez plutôt une touche à la commande mars-clock --toggle.",
    shortcut_taken: "{k} est déjà utilisé par une autre application.",
    background: "Couleur du fond :",
    background_choose: "Palette…",
    close: "Fermer",
    licences: "Licences…",
    anim: "Animation : un rover traverse l'horloge",
    anim_random: "Au hasard, toutes les 3 à 7 minutes (LMST)",
    anim_every: "Toutes les",
    anim_base: "Calé sur :",
    anim_local: "heure locale",
    anim_lmst: "heure LMST",
    sound: "Son du laser :",
    sound_listen: "Écouter",
    alarm: "Alarme : tir laser à",
    alarm_length: "Durée :",
    hourly: "Alarme horaire, 3 secondes :",
    lmst_for: "Heure LMST calculée pour :",
    lmst_landing: "Site d'atterrissage (heure officielle de la mission)",
    lmst_current: "Position actuelle du rover (longitude est)",
    lmst_fetch: "Lire les positions au JPL",
    lmst_jpl: "JPL, sol {n}",
    lmst_manual: "saisie manuelle",
    lmst_error: "Positions du JPL indisponibles : {e}",
    checking: "Vérification en cours…",
    download_page: "Page de téléchargement",
    quit: "Quitter",
    help_title: "Mars Clock — Aide",
    about_title: "À propos de Mars Clock",
    help_template: "\
RACCOURCIS CLAVIER (cliquer d'abord sur l'horloge)
Page préc. / Page suiv.   heure affichée : rover, JPL, LANL, Toulouse
C / P   Curiosity / Perseverance
J / L / T   JPL (Pasadena) / LANL (Los Alamos) / CNES (Toulouse)
U   temps universel coordonné (UTC)
X   convertir une heure du rover en heure sur Terre, et inversement
H   cette aide
← ↑ → ↓   déplacer l'horloge sans sortir de l'écran (Maj : pas fin)
Ctrl + flèche   envoyer l'horloge sur l'écran voisin dans cette direction
+ / −   agrandir / réduire (60 % à 300 %)
Échap ou double-clic   cacher l'horloge
{hotkey}   afficher ou cacher l'horloge (fonctionne partout, modifiable dans les réglages)

SOURIS
Glisser l'horloge pour la déplacer, clic droit pour son menu. Icône de la zone de notification : clic gauche pour afficher ou cacher, clic droit pour le menu (rover, heures sur Terre, langue, réglages, aide).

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

JD est le jour julien et 69,184 s l'écart entre temps terrestre et UTC (37 s intercalaires + 32,184 s). MSD est la Mars Sol Date, le nombre de sols écoulés depuis l'époque de référence ; le MSD local y ajoute λ / 360. λ est la longitude est, au choix dans les réglages : celle du site d'atterrissage visé, sur laquelle le JPL règle l'horloge officielle de la mission (137,42° pour Curiosity, 77,43° pour Perseverance), ou la position actuelle du rover. Un sol dure 1,0275 jour terrestre ; une heure martienne vaut 1/24 de sol, soit environ 1 h 01 min 39 s.",
    about_text: "\
Mars Clock {v}

Horloge LMST des rovers martiens Curiosity (cratère Gale) et Perseverance (cratère Jezero) : heure solaire locale, numéro de sol de la mission et heure UTC.
Cet outil a été développé pour l'équipe opérationnelle opérant les instruments CCAM et SCAM à partir du FOCSE martien du CNES.

Calcul : algorithme Mars24 (NASA GISS).
Écrit en Rust avec egui / eframe.
Licence MIT.",
};

static EN: Texts = Texts {
    autostart: "Start at login",
    check_update: "Check for updates…",
    update_available: "New version {v} available…",
    up_to_date: "You are using the latest version ({v}).",
    update_error: "Could not check for updates.\n\n{e}",
    no_release: "No version has been published on GitHub yet.",
    utc_name: "Coordinated Universal Time",
    doy_week: "Day of year: {d} · Week: {w}",
    gale: "Gale Crater",
    jezero: "Jezero Crater",
    language: "Language",
    always_on_top: "Always on top",
    show_hide: "Show / hide",
    key_ctrl: "Ctrl+",
    key_shift: "Shift+",
    earth_time: "Time on Earth",
    help: "Help…",
    about: "About…",
    settings: "Settings…",
    convert: "Convert a time…",
    convert_mars: "Rover time",
    convert_computer: "This computer",
    convert_now: "Now",
    convert_invalid: "Invalid date or time. Formats: YYYY-MM-DD and HH:MM:SS.",
    convert_hint: "Edit either side: the other is calculated, to the nearest second.\nTab: next number · + and −: increase or decrease.",
    shortcut: "Show / hide the clock:",
    shortcut_change: "Change",
    shortcut_default: "Default",
    shortcut_press: "Press the keys… (Esc: cancel)",
    shortcut_hint: "Letter, digit or F1 to F12, with at least two modifier keys. If the shortcut has no effect, another application is using it: choose a different one.",
    shortcut_wayland: "On Wayland this shortcut may have no effect: in the desktop's keyboard settings, bind a key to the command mars-clock --toggle instead.",
    shortcut_taken: "{k} is already used by another application.",
    background: "Background colour:",
    background_choose: "Palette…",
    close: "Close",
    licences: "Licences…",
    anim: "Animation: a rover drives across the clock",
    anim_random: "At random, every 3 to 7 minutes (LMST)",
    anim_every: "Every",
    anim_base: "Synchronised with:",
    anim_local: "local time",
    anim_lmst: "LMST",
    sound: "Laser sound:",
    sound_listen: "Listen",
    alarm: "Alarm: laser shot at",
    alarm_length: "Duration:",
    hourly: "Hourly alarm, 3 seconds:",
    lmst_for: "LMST computed for:",
    lmst_landing: "Landing site (official mission time)",
    lmst_current: "Rover's current position (east longitude)",
    lmst_fetch: "Get positions from JPL",
    lmst_jpl: "JPL, sol {n}",
    lmst_manual: "entered manually",
    lmst_error: "JPL positions unavailable: {e}",
    checking: "Checking…",
    download_page: "Download page",
    quit: "Quit",
    help_title: "Mars Clock — Help",
    about_title: "About Mars Clock",
    help_template: "\
KEYBOARD SHORTCUTS (click the clock first)
Page Up / Page Down   displayed time: rover, JPL, LANL, Toulouse
C / P   Curiosity / Perseverance
J / L / T   JPL (Pasadena) / LANL (Los Alamos) / CNES (Toulouse)
U   Coordinated Universal Time (UTC)
X   convert a rover time to a time on Earth, and back
H   this help
← ↑ → ↓   move the clock without leaving the screen (Shift: fine steps)
Ctrl + arrow   send the clock to the neighbouring screen in that direction
+ / −   enlarge / shrink (60 % to 300 %)
Esc or double-click   hide the clock
{hotkey}   show or hide the clock (works anywhere, can be changed in the settings)

MOUSE
Drag the clock to move it; right-click it for its menu. Notification area icon: left-click to show or hide, right-click for the menu (rover, Earth times, language, settings, help).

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

JD is the Julian date and 69.184 s the offset between Terrestrial Time and UTC (37 leap seconds + 32.184 s). MSD is the Mars Sol Date, the number of sols elapsed since the reference epoch; local MSD adds λ / 360. λ is the east longitude, chosen in the settings: that of the targeted landing site, on which JPL sets the official mission clock (137.42° for Curiosity, 77.43° for Perseverance), or the rover's current position. A sol lasts 1.0275 Earth days; a Mars hour is 1/24 of a sol, about 1 h 01 min 39 s.",
    about_text: "\
Mars Clock {v}

LMST clock for the Mars rovers Curiosity (Gale crater) and Perseverance (Jezero crater): local solar time, mission sol number and UTC time.
This tool was developed for the operations team running the CCAM and SCAM instruments from the CNES Mars FOCSE.

Computation: Mars24 algorithm (NASA GISS).
Written in Rust with egui / eframe.
MIT licence.",
};

static DE: Texts = Texts {
    autostart: "Bei Anmeldung starten",
    check_update: "Nach Updates suchen…",
    update_available: "Neue Version {v} verfügbar…",
    up_to_date: "Sie verwenden die neueste Version ({v}).",
    update_error: "Updates konnten nicht geprüft werden.\n\n{e}",
    no_release: "Auf GitHub wurde noch keine Version veröffentlicht.",
    utc_name: "Koordinierte Weltzeit",
    doy_week: "Tag des Jahres: {d} · KW: {w}",
    gale: "Gale-Krater",
    jezero: "Jezero-Krater",
    language: "Sprache",
    always_on_top: "Immer im Vordergrund",
    show_hide: "Ein- / ausblenden",
    key_ctrl: "Strg+",
    key_shift: "Umschalt+",
    earth_time: "Uhrzeit auf der Erde",
    help: "Hilfe…",
    about: "Über…",
    settings: "Einstellungen…",
    convert: "Uhrzeit umrechnen…",
    convert_mars: "Uhrzeit des Rovers",
    convert_computer: "Dieser Computer",
    convert_now: "Jetzt",
    convert_invalid: "Ungültiges Datum oder ungültige Uhrzeit. Formate: JJJJ-MM-TT und HH:MM:SS.",
    convert_hint: "Eine Seite ändern: Die andere wird sekundengenau berechnet.\nTab: nächste Zahl · + und −: erhöhen oder verringern.",
    shortcut: "Uhr ein- / ausblenden:",
    shortcut_change: "Ändern",
    shortcut_default: "Standard",
    shortcut_press: "Tasten drücken… (Esc: abbrechen)",
    shortcut_hint: "Buchstabe, Ziffer oder F1 bis F12 mit mindestens zwei Zusatztasten. Bleibt das Tastenkürzel wirkungslos, wird es von einer anderen Anwendung verwendet: Bitte ein anderes wählen.",
    shortcut_wayland: "Unter Wayland bleibt dieses Kürzel eventuell wirkungslos: Weisen Sie in den Tastatureinstellungen des Desktops dem Befehl mars-clock --toggle eine Taste zu.",
    shortcut_taken: "{k} wird bereits von einer anderen Anwendung verwendet.",
    background: "Hintergrundfarbe:",
    background_choose: "Palette…",
    close: "Schließen",
    licences: "Lizenzen…",
    anim: "Animation: ein Rover fährt durch die Uhr",
    anim_random: "Zufällig, alle 3 bis 7 Minuten (LMST)",
    anim_every: "Alle",
    anim_base: "Abgestimmt auf:",
    anim_local: "Ortszeit",
    anim_lmst: "LMST",
    sound: "Laserklang:",
    sound_listen: "Anhören",
    alarm: "Alarm: Laserschuss um",
    alarm_length: "Dauer:",
    hourly: "Stündlicher Alarm, 3 Sekunden:",
    lmst_for: "LMST berechnet für:",
    lmst_landing: "Landeplatz (offizielle Missionszeit)",
    lmst_current: "Aktuelle Position des Rovers (östliche Länge)",
    lmst_fetch: "Positionen vom JPL abrufen",
    lmst_jpl: "JPL, Sol {n}",
    lmst_manual: "manuell eingegeben",
    lmst_error: "JPL-Positionen nicht verfügbar: {e}",
    checking: "Suche läuft…",
    download_page: "Download-Seite",
    quit: "Beenden",
    help_title: "Mars Clock — Hilfe",
    about_title: "Über Mars Clock",
    help_template: "\
TASTENKÜRZEL (zuerst auf die Uhr klicken)
Bild↑ / Bild↓   angezeigte Uhrzeit: Rover, JPL, LANL, Toulouse
C / P   Curiosity / Perseverance
J / L / T   JPL (Pasadena) / LANL (Los Alamos) / CNES (Toulouse)
U   Koordinierte Weltzeit (UTC)
X   Roverzeit in Erdzeit umrechnen und umgekehrt
H   diese Hilfe
← ↑ → ↓   Uhr verschieben, ohne den Bildschirm zu verlassen (Umschalt: feine Schritte)
Strg + Pfeil   Uhr auf den benachbarten Bildschirm in dieser Richtung verschieben
+ / −   vergrößern / verkleinern (60 % bis 300 %)
Esc oder Doppelklick   Uhr ausblenden
{hotkey}   Uhr ein- oder ausblenden (funktioniert überall, in den Einstellungen änderbar)

MAUS
Uhr ziehen, um sie zu verschieben; Rechtsklick öffnet ihr Menü. Symbol im Infobereich: Linksklick blendet die Uhr ein oder aus, Rechtsklick öffnet das Menü (Rover, Uhrzeiten auf der Erde, Sprache, Einstellungen, Hilfe).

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

JD ist das julianische Datum, 69,184 s der Abstand zwischen Terrestrischer Zeit und UTC (37 Schaltsekunden + 32,184 s). MSD ist das Mars Sol Date, die Zahl der seit der Referenzepoche vergangenen Sols; das lokale MSD addiert λ / 360. λ ist die östliche Länge, wählbar in den Einstellungen: die des geplanten Landeplatzes, nach der das JPL die offizielle Missionsuhr stellt (137,42° für Curiosity, 77,43° für Perseverance), oder die aktuelle Position des Rovers. Ein Sol dauert 1,0275 Erdtage; eine Marsstunde ist 1/24 Sol, also etwa 1 h 01 min 39 s.",
    about_text: "\
Mars Clock {v}

LMST-Uhr der Marsrover Curiosity (Gale-Krater) und Perseverance (Jezero-Krater): lokale Sonnenzeit, Sol-Nummer der Mission und UTC-Zeit.
Dieses Werkzeug wurde für das Betriebsteam entwickelt, das die Instrumente CCAM und SCAM vom Mars-FOCSE des CNES aus betreibt.

Berechnung: Mars24-Algorithmus (NASA GISS).
Geschrieben in Rust mit egui / eframe.
MIT-Lizenz.",
};

static ES: Texts = Texts {
    autostart: "Iniciar al abrir sesión",
    check_update: "Buscar actualizaciones…",
    update_available: "Nueva versión {v} disponible…",
    up_to_date: "Está usando la última versión ({v}).",
    update_error: "No se pudo comprobar si hay actualizaciones.\n\n{e}",
    no_release: "Todavía no se ha publicado ninguna versión en GitHub.",
    utc_name: "Tiempo universal coordinado",
    doy_week: "Día del año: {d} · Semana: {w}",
    gale: "Cráter Gale",
    jezero: "Cráter Jezero",
    language: "Idioma",
    always_on_top: "Siempre visible",
    show_hide: "Mostrar / ocultar",
    key_ctrl: "Ctrl+",
    key_shift: "Mayús+",
    earth_time: "Hora en la Tierra",
    help: "Ayuda…",
    about: "Acerca de…",
    settings: "Ajustes…",
    convert: "Convertir una hora…",
    convert_mars: "Hora del rover",
    convert_computer: "Este ordenador",
    convert_now: "Ahora",
    convert_invalid: "Fecha u hora no válida. Formatos: AAAA-MM-DD y HH:MM:SS.",
    convert_hint: "Modifique un lado: el otro se calcula, con precisión de un segundo.\nTab: número siguiente · + y −: aumentar o disminuir.",
    shortcut: "Mostrar / ocultar el reloj:",
    shortcut_change: "Cambiar",
    shortcut_default: "Predeterminado",
    shortcut_press: "Pulse la combinación… (Esc: cancelar)",
    shortcut_hint: "Letra, cifra o F1 a F12, con al menos dos teclas modificadoras. Si el atajo no tiene efecto, otra aplicación lo utiliza: elija otro.",
    shortcut_wayland: "En Wayland este atajo puede no tener efecto: en los ajustes de teclado del escritorio, asigne una tecla al comando mars-clock --toggle.",
    shortcut_taken: "Otra aplicación ya utiliza {k}.",
    background: "Color de fondo:",
    background_choose: "Paleta…",
    close: "Cerrar",
    licences: "Licencias…",
    anim: "Animación: un rover cruza el reloj",
    anim_random: "Al azar, cada 3 a 7 minutos (LMST)",
    anim_every: "Cada",
    anim_base: "Sincronizado con:",
    anim_local: "hora local",
    anim_lmst: "hora LMST",
    sound: "Sonido del láser:",
    sound_listen: "Escuchar",
    alarm: "Alarma: disparo láser a las",
    alarm_length: "Duración:",
    hourly: "Alarma cada hora, 3 segundos:",
    lmst_for: "Hora LMST calculada para:",
    lmst_landing: "Lugar de aterrizaje (hora oficial de la misión)",
    lmst_current: "Posición actual del rover (longitud este)",
    lmst_fetch: "Obtener posiciones del JPL",
    lmst_jpl: "JPL, sol {n}",
    lmst_manual: "introducida a mano",
    lmst_error: "Posiciones del JPL no disponibles: {e}",
    checking: "Comprobando…",
    download_page: "Página de descarga",
    quit: "Salir",
    help_title: "Mars Clock — Ayuda",
    about_title: "Acerca de Mars Clock",
    help_template: "\
ATAJOS DE TECLADO (haga clic primero en el reloj)
Re Pág / Av Pág   hora mostrada: rover, JPL, LANL, Toulouse
C / P   Curiosity / Perseverance
J / L / T   JPL (Pasadena) / LANL (Los Alamos) / CNES (Toulouse)
U   tiempo universal coordinado (UTC)
X   convertir una hora del rover en hora terrestre, y viceversa
H   esta ayuda
← ↑ → ↓   mover el reloj sin salir de la pantalla (Mayús: pasos finos)
Ctrl + flecha   enviar el reloj a la pantalla vecina en esa dirección
+ / −   agrandar / reducir (del 60 % al 300 %)
Esc o doble clic   ocultar el reloj
{hotkey}   mostrar u ocultar el reloj (funciona en todas partes, se puede cambiar en los ajustes)

RATÓN
Arrastre el reloj para moverlo; clic derecho para abrir su menú. Icono del área de notificación: clic izquierdo para mostrar u ocultar, clic derecho para el menú (rover, horas en la Tierra, idioma, ajustes, ayuda).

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

JD es la fecha juliana y 69,184 s la diferencia entre el Tiempo Terrestre y UTC (37 segundos intercalares + 32,184 s). MSD es la Mars Sol Date, el número de soles transcurridos desde la época de referencia; el MSD local suma λ / 360. λ es la longitud este, a elegir en los ajustes: la del lugar de aterrizaje previsto, con la que el JPL regula el reloj oficial de la misión (137,42° para Curiosity, 77,43° para Perseverance), o la posición actual del rover. Un sol dura 1,0275 días terrestres; una hora marciana es 1/24 de sol, unos 1 h 01 min 39 s.",
    about_text: "\
Mars Clock {v}

Reloj LMST de los rovers marcianos Curiosity (cráter Gale) y Perseverance (cráter Jezero): hora solar local, número de sol de la misión y hora UTC.
Esta herramienta se desarrolló para el equipo de operaciones que maneja los instrumentos CCAM y SCAM desde el FOCSE marciano del CNES.

Cálculo: algoritmo Mars24 (NASA GISS).
Escrito en Rust con egui / eframe.
Licencia MIT.",
};

static IT: Texts = Texts {
    autostart: "Avvia all'accesso",
    check_update: "Cerca aggiornamenti…",
    update_available: "Nuova versione {v} disponibile…",
    up_to_date: "Stai usando l'ultima versione ({v}).",
    update_error: "Impossibile verificare gli aggiornamenti.\n\n{e}",
    no_release: "Nessuna versione è ancora pubblicata su GitHub.",
    utc_name: "Tempo coordinato universale",
    doy_week: "Giorno dell'anno: {d} · Settimana: {w}",
    gale: "Cratere Gale",
    jezero: "Cratere Jezero",
    language: "Lingua",
    always_on_top: "Sempre in primo piano",
    show_hide: "Mostra / nascondi",
    key_ctrl: "Ctrl+",
    key_shift: "Maiusc+",
    earth_time: "Ora sulla Terra",
    help: "Guida…",
    about: "Informazioni…",
    settings: "Impostazioni…",
    convert: "Converti un'ora…",
    convert_mars: "Ora del rover",
    convert_computer: "Questo computer",
    convert_now: "Adesso",
    convert_invalid: "Data o ora non valida. Formati: AAAA-MM-GG e HH:MM:SS.",
    convert_hint: "Modificare un lato: l'altro viene calcolato, al secondo.\nTab: numero successivo · + e −: aumentare o diminuire.",
    shortcut: "Mostra / nascondi l'orologio:",
    shortcut_change: "Modifica",
    shortcut_default: "Ripristina",
    shortcut_press: "Premere la combinazione… (Esc: annulla)",
    shortcut_hint: "Lettera, cifra o F1–F12, con almeno due tasti modificatori. Se la scorciatoia non ha effetto, è usata da un'altra applicazione: sceglierne una diversa.",
    shortcut_wayland: "Con Wayland questa scorciatoia può non avere effetto: nelle impostazioni della tastiera del desktop, associare un tasto al comando mars-clock --toggle.",
    shortcut_taken: "{k} è già usata da un'altra applicazione.",
    background: "Colore di sfondo:",
    background_choose: "Tavolozza…",
    close: "Chiudi",
    licences: "Licenze…",
    anim: "Animazione: un rover attraversa l'orologio",
    anim_random: "A caso, ogni 3-7 minuti (LMST)",
    anim_every: "Ogni",
    anim_base: "Sincronizzato con:",
    anim_local: "ora locale",
    anim_lmst: "ora LMST",
    sound: "Suono del laser:",
    sound_listen: "Ascolta",
    alarm: "Sveglia: colpo laser alle",
    alarm_length: "Durata:",
    hourly: "Sveglia ogni ora, 3 secondi:",
    lmst_for: "Ora LMST calcolata per:",
    lmst_landing: "Sito di atterraggio (ora ufficiale della missione)",
    lmst_current: "Posizione attuale del rover (longitudine est)",
    lmst_fetch: "Leggi le posizioni dal JPL",
    lmst_jpl: "JPL, sol {n}",
    lmst_manual: "inserita a mano",
    lmst_error: "Posizioni del JPL non disponibili: {e}",
    checking: "Verifica in corso…",
    download_page: "Pagina di download",
    quit: "Esci",
    help_title: "Mars Clock — Guida",
    about_title: "Informazioni su Mars Clock",
    help_template: "\
SCORCIATOIE DA TASTIERA (fare prima clic sull'orologio)
Pag↑ / Pag↓   ora visualizzata: rover, JPL, LANL, Toulouse
C / P   Curiosity / Perseverance
J / L / T   JPL (Pasadena) / LANL (Los Alamos) / CNES (Toulouse)
U   tempo coordinato universale (UTC)
X   convertire un'ora del rover in ora terrestre, e viceversa
H   questa guida
← ↑ → ↓   spostare l'orologio senza uscire dallo schermo (Maiusc: passi fini)
Ctrl + freccia   spostare l'orologio sullo schermo vicino in quella direzione
+ / −   ingrandire / ridurre (dal 60 % al 300 %)
Esc o doppio clic   nascondere l'orologio
{hotkey}   mostrare o nascondere l'orologio (funziona ovunque, modificabile nelle impostazioni)

MOUSE
Trascinare l'orologio per spostarlo; clic destro per il suo menu. Icona nell'area di notifica: clic sinistro per mostrare o nascondere, clic destro per il menu (rover, ore sulla Terra, lingua, impostazioni, guida).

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

JD è la data giuliana e 69,184 s lo scarto tra Tempo Terrestre e UTC (37 secondi intercalari + 32,184 s). MSD è la Mars Sol Date, il numero di sol trascorsi dall'epoca di riferimento; l'MSD locale aggiunge λ / 360. λ è la longitudine est, a scelta nelle impostazioni: quella del sito di atterraggio previsto, su cui il JPL regola l'orologio ufficiale della missione (137,42° per Curiosity, 77,43° per Perseverance), o la posizione attuale del rover. Un sol dura 1,0275 giorni terrestri; un'ora marziana è 1/24 di sol, circa 1 h 01 min 39 s.",
    about_text: "\
Mars Clock {v}

Orologio LMST dei rover marziani Curiosity (cratere Gale) e Perseverance (cratere Jezero): ora solare locale, numero del sol della missione e ora UTC.
Questo strumento è stato sviluppato per il team operativo che gestisce gli strumenti CCAM e SCAM dal FOCSE marziano del CNES.

Calcolo: algoritmo Mars24 (NASA GISS).
Scritto in Rust con egui / eframe.
Licenza MIT.",
};

static RU: Texts = Texts {
    autostart: "Запускать при входе в систему",
    check_update: "Проверить обновления…",
    update_available: "Доступна новая версия {v}…",
    up_to_date: "У вас последняя версия ({v}).",
    update_error: "Не удалось проверить обновления.\n\n{e}",
    no_release: "На GitHub ещё не опубликовано ни одной версии.",
    utc_name: "Всемирное время",
    doy_week: "День года: {d} · Неделя: {w}",
    gale: "Кратер Гейл",
    jezero: "Кратер Езеро",
    language: "Язык",
    always_on_top: "Поверх всех окон",
    show_hide: "Показать / скрыть",
    key_ctrl: "Ctrl+",
    key_shift: "Shift+",
    earth_time: "Время на Земле",
    help: "Справка…",
    about: "О программе…",
    settings: "Настройки…",
    convert: "Перевести время…",
    convert_mars: "Время марсохода",
    convert_computer: "Этот компьютер",
    convert_now: "Сейчас",
    convert_invalid: "Неверная дата или время. Форматы: ГГГГ-ММ-ДД и ЧЧ:ММ:СС.",
    convert_hint: "Измените одну сторону: другая вычисляется с точностью до секунды.\nTab: следующее число · + и −: увеличить или уменьшить.",
    shortcut: "Показать / скрыть часы:",
    shortcut_change: "Изменить",
    shortcut_default: "По умолчанию",
    shortcut_press: "Нажмите сочетание… (Esc: отмена)",
    shortcut_hint: "Буква, цифра или F1–F12 и не менее двух клавиш-модификаторов. Если сочетание не действует, его использует другое приложение: выберите другое.",
    shortcut_wayland: "В Wayland это сочетание может не действовать: в настройках клавиатуры рабочего стола назначьте клавишу команде mars-clock --toggle.",
    shortcut_taken: "Сочетание {k} уже занято другим приложением.",
    background: "Цвет фона:",
    background_choose: "Палитра…",
    close: "Закрыть",
    licences: "Лицензии…",
    anim: "Анимация: марсоход проезжает по часам",
    anim_random: "Случайно, каждые 3–7 минут (LMST)",
    anim_every: "Каждые",
    anim_base: "Привязка:",
    anim_local: "местное время",
    anim_lmst: "время LMST",
    sound: "Звук лазера:",
    sound_listen: "Слушать",
    alarm: "Будильник: выстрел лазера в",
    alarm_length: "Длительность:",
    hourly: "Ежечасный сигнал, 3 секунды:",
    lmst_for: "Время LMST вычисляется для:",
    lmst_landing: "Место посадки (официальное время миссии)",
    lmst_current: "Текущее положение марсохода (восточная долгота)",
    lmst_fetch: "Получить координаты из JPL",
    lmst_jpl: "JPL, сол {n}",
    lmst_manual: "введено вручную",
    lmst_error: "Координаты JPL недоступны: {e}",
    checking: "Проверка…",
    download_page: "Страница загрузки",
    quit: "Выход",
    help_title: "Mars Clock — Справка",
    about_title: "О программе Mars Clock",
    help_template: "\
КЛАВИШИ (сначала щёлкните по часам)
PgUp / PgDn   показываемое время: марсоход, JPL, LANL, Toulouse
C / P   Curiosity / Perseverance
J / L / T   JPL (Pasadena) / LANL (Los Alamos) / CNES (Toulouse)
U   всемирное координированное время (UTC)
X   перевести время марсохода в земное и обратно
H   эта справка
← ↑ → ↓   переместить часы, не выходя за край экрана (Shift: мелкий шаг)
Ctrl + стрелка   перенести часы на соседний экран в этом направлении
+ / −   увеличить / уменьшить (от 60 % до 300 %)
Esc или двойной щелчок   скрыть часы
{hotkey}   показать или скрыть часы (работает везде, можно изменить в настройках)

МЫШЬ
Перетащите часы, чтобы переместить их; правый щелчок открывает их меню. Значок в области уведомлений: левый щелчок показывает или скрывает часы, правый открывает меню (марсоход, время на Земле, язык, настройки, справка).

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

JD — юлианская дата, 69,184 с — разница между земным временем и UTC (37 дополнительных секунд + 32,184 с). MSD — марсианская солнечная дата (Mars Sol Date), число солов с опорной эпохи; местный MSD добавляет λ / 360. λ — восточная долгота, выбираемая в настройках: долгота расчётного места посадки, по которой JPL ведёт официальные часы миссии (137,42° для Curiosity, 77,43° для Perseverance), или текущее положение марсохода. Сол длится 1,0275 земных суток; марсианский час — 1/24 сола, около 1 ч 01 мин 39 с.",
    about_text: "\
Mars Clock {v}

Часы LMST марсоходов Curiosity (кратер Гейл) и Perseverance (кратер Езеро): местное солнечное время, номер сола миссии и время UTC.
Эта программа разработана для оперативной группы, управляющей приборами CCAM и SCAM из марсианского центра FOCSE CNES.

Расчёт: алгоритм Mars24 (NASA GISS).
Написано на Rust с egui / eframe.
Лицензия MIT.",
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn help_shows_hotkey() {
        for lang in Lang::ALL {
            let help = lang.texts().help_text("Ctrl+Alt+K");
            assert!(help.contains("Ctrl+Alt+K"));
            assert!(!help.contains("{hotkey}"));
        }
    }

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
