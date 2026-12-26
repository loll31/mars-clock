//! Mars Clock — widget bureau affichant l'heure LMST (Local Mean Solar Time)
//! des rovers Curiosity (Gale) et Perseverance (Jezero).
//!
//! Algorithme : Mars24 (NASA GISS, Allison & McEwen 2000).
//!   MSD = (JD_TT - 2451549.5) / 1.0274912517 + 44796.0 - 0.0009626
//!   LMST = frac(MSD + λ_est/360) * 24 h
//! Sol n = floor(MSD_local) - floor(MSD_local à l'atterrissage).

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod about;
mod convert;
mod flags;
mod hotkey;
mod i18n;
mod icon;
#[cfg(target_os = "linux")]
mod linux;
mod position;
mod rover;
mod settings;
mod sound;
mod theme;

use chrono::{DateTime, Offset, Utc};
use eframe::egui;
use i18n::{tr, Lang};
use std::sync::mpsc::{self, Receiver};
use egui::{Align, FontId, Layout, Margin, RichText, Rounding, Stroke};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// TT - UTC = 37 s (secondes intercalaires) + 32.184 s. Valide depuis 2017.
const DELTA_TT_UTC: f64 = 69.184;

// ---------------------------------------------------------------------------
// Temps martien
// ---------------------------------------------------------------------------

/// Mars Sol Date (jours solaires martiens écoulés depuis l'époque de référence).
fn msd(unix: f64) -> f64 {
    let jd_ut = unix / 86400.0 + 2_440_587.5;
    let jd_tt = jd_ut + DELTA_TT_UTC / 86400.0;
    (jd_tt - 2_451_549.5) / 1.027_491_251_7 + 44_796.0 - 0.000_962_6
}

pub struct RoverData {
    pub name: &'static str,
    /// Longitude Est de l'horloge officielle de la mission (degrés) : celle du site
    /// visé, que le JPL a gardée après l'atterrissage (Mars24, noyaux SPICE LMST).
    pub lon_east: f64,
    /// Instant d'atterrissage (SCET), secondes Unix UTC.
    pub landing_unix: f64,
}

/// Curiosity (MSL) — Gale, atterrissage 2012-08-06 05:17:57 UTC.
pub static CURIOSITY: RoverData = RoverData {
    name: "Curiosity",
    lon_east: 137.42,
    landing_unix: 1_344_230_277.0,
};

/// Perseverance (Mars 2020) — Jezero, atterrissage 2021-02-18 20:55:34 UTC.
pub static PERSEVERANCE: RoverData = RoverData {
    name: "Perseverance",
    lon_east: 77.43,
    landing_unix: 1_613_681_734.0,
};

pub struct MarsTime {
    pub sol: i64,
    /// Heure LMST en heures martiennes décimales [0, 24).
    pub lmst_hours: f64,
    /// Coordinated Mars Time (heure au méridien zéro), heures décimales.
    pub mtc_hours: f64,
}

/// Heure et sol à la longitude Est `lon` (degrés).
pub fn mars_time(unix: f64, rover: &RoverData, lon: f64) -> MarsTime {
    let sols = mission_sols(unix, rover, lon);
    MarsTime {
        sol: sols.floor() as i64,
        lmst_hours: sols.rem_euclid(1.0) * 24.0,
        mtc_hours: msd(unix).rem_euclid(1.0) * 24.0,
    }
}

/// MSD du début du sol 0 de la mission, à la longitude Est `lon` (degrés).
fn mission_start(rover: &RoverData, lon: f64) -> f64 {
    // Même tour que la mission : le compte des sols ne saute pas si la longitude
    // est saisie autrement (−282,6° pour 77,4°).
    let lon = rover.lon_east + position::offset(lon, rover.lon_east);
    let local_landing = msd(rover.landing_unix) + rover.lon_east / 360.0;
    local_landing.floor() - lon / 360.0
}

/// Sols de mission écoulés : la partie entière est le sol, le reste l'heure LMST.
fn mission_sols(unix: f64, rover: &RoverData, lon: f64) -> f64 {
    msd(unix) - mission_start(rover, lon)
}

/// Instant (secondes Unix) où `sols` sols de mission sont écoulés : inverse de
/// `mission_sols`.
fn mission_unix(sols: f64, rover: &RoverData, lon: f64) -> f64 {
    let days = (sols + mission_start(rover, lon) - 44_796.0 + 0.000_962_6) * 1.027_491_251_7;
    let jd_tt = days + 2_451_549.5;
    (jd_tt - 2_440_587.5) * 86400.0 - DELTA_TT_UTC
}

fn fmt_hms(hours: f64) -> String {
    let total = (hours * 3600.0) as i64;
    format!("{:02}:{:02}:{:02}", total / 3600, (total / 60) % 60, total % 60)
}

#[cfg(test)]
fn fmt_hm(hours: f64) -> String {
    let total = (hours * 3600.0) as i64;
    format!("{:02}:{:02}", total / 3600, (total / 60) % 60)
}

// ---------------------------------------------------------------------------
// Application
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
enum RoverId {
    Curiosity,
    Perseverance,
}

impl RoverId {
    fn data(self) -> &'static RoverData {
        match self {
            RoverId::Curiosity => &CURIOSITY,
            RoverId::Perseverance => &PERSEVERANCE,
        }
    }

    const ALL: [RoverId; 2] = [RoverId::Curiosity, RoverId::Perseverance];

    /// Site d'atterrissage, dans la langue courante.
    fn site(self) -> &'static str {
        match self {
            RoverId::Curiosity => tr().gale,
            RoverId::Perseverance => tr().jezero,
        }
    }

    /// « Curiosity — Cratère Gale », pour les menus.
    fn label(self) -> String {
        format!("{} — {}", self.data().name, self.site())
    }
}

/// Heure affichée dans l'horloge.
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
enum View {
    /// Sol et LMST du rover choisi.
    Rover,
    Jpl,
    Lanl,
    Toulouse,
    Utc,
}

impl View {
    /// Ordre de Page préc. / Page suiv. (UTC n'y est pas : touche U).
    const CYCLE: [View; 4] = [View::Rover, View::Jpl, View::Lanl, View::Toulouse];
    /// Vues des centres, dans l'ordre de `EARTH_SITES`.
    const SITES: [View; 3] = [View::Jpl, View::Lanl, View::Toulouse];

    fn cycle(self, step: isize) -> View {
        let n = Self::CYCLE.len() as isize;
        match Self::CYCLE.iter().position(|&v| v == self) {
            Some(i) => Self::CYCLE[(i as isize + step).rem_euclid(n) as usize],
            // Depuis UTC : suivant = rover, précédent = Toulouse.
            None if step > 0 => View::Rover,
            None => View::Toulouse,
        }
    }

    fn site(self) -> Option<&'static EarthSite> {
        Self::SITES.iter().position(|&v| v == self).map(|i| &EARTH_SITES[i])
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct MarsClockApp {
    rover: RoverId,
    /// Heure affichée (rover, centre ou UTC).
    view: View,
    always_on_top: bool,
    /// Langue choisie ; `None` = langue du système.
    language: Option<Lang>,
    /// Raccourci global afficher / cacher.
    shortcut: hotkey::Shortcut,
    /// Longitude utilisée pour l'heure LMST.
    lon_mode: position::LonMode,
    /// Positions actuelles des rovers.
    positions: position::Positions,
    /// Dernière lecture des positions au JPL.
    #[serde(skip)]
    positions_read: Option<std::time::Instant>,
    #[serde(skip)]
    positions_error: Option<String>,
    /// Couleur de fond de l'horloge (RVB).
    background: [u8; 3],
    /// Facteur d'échelle (police et fenêtre), réglé avec flèches haut/bas.
    zoom: f32,
    /// Premier affichage déjà traité (non persisté).
    #[serde(skip)]
    sized: bool,
    /// Réglages du rover qui passe dans le fond de l'horloge.
    animation: rover::Settings,
    /// Passages du rover.
    #[serde(skip)]
    passes: rover::Passes,
    /// Enregistrement du raccourci global ; `None` si le système le refuse.
    #[serde(skip)]
    hotkey: Option<hotkey::Registrar>,
    /// Fenêtre des réglages, si elle est ouverte.
    #[serde(skip)]
    settings: Option<settings::State>,
    /// Fenêtre de conversion, si elle est ouverte.
    #[serde(skip)]
    convert: Option<convert::State>,
    /// Fenêtre « À propos », si elle est ouverte.
    #[serde(skip)]
    about: Option<about::State>,
    /// Icône de la zone de notification créée.
    #[serde(skip)]
    has_tray: bool,
    /// Commandes envoyées par le menu de l'icône.
    #[serde(skip)]
    commands: Option<Receiver<Cmd>>,
    /// Rover coché dans le menu de l'icône.
    #[serde(skip)]
    tray_rover: Option<RoverId>,
    /// Langue appliquée aux menus de l'icône.
    #[serde(skip)]
    tray_lang: Option<Lang>,
    #[cfg(target_os = "linux")]
    #[serde(skip)]
    linux: linux::State,
}

/// Commandes du menu de l'icône vers l'application.
enum Cmd {
    SetRover(RoverId),
    SetView(View),
    SetLanguage(Lang),
    OpenSettings,
    OpenConvert,
    OpenAbout,
    #[cfg(target_os = "linux")]
    OpenHelp,
}

impl Default for MarsClockApp {
    fn default() -> Self {
        Self {
            rover: RoverId::Curiosity,
            view: View::Rover,
            always_on_top: true,
            language: None,
            shortcut: hotkey::Shortcut::default(),
            lon_mode: position::LonMode::default(),
            positions: position::LAST_KNOWN,
            positions_read: None,
            positions_error: None,
            background: theme::DEFAULT_BACKGROUND,
            zoom: 1.0,
            sized: false,
            animation: rover::Settings::default(),
            passes: rover::Passes::default(),
            hotkey: None,
            settings: None,
            about: None,
            convert: None,
            has_tray: false,
            commands: None,
            tray_rover: None,
            tray_lang: None,
            #[cfg(target_os = "linux")]
            linux: linux::State::default(),
        }
    }
}

impl MarsClockApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        // Sombre même si le système est en thème clair (fenêtre des réglages).
        cc.egui_ctx.set_theme(egui::Theme::Dark);
        // Le zoom ne concerne que l'horloge : celui d'egui, commun à toutes les
        // fenêtres et mémorisé par les versions précédentes, reste à 1.
        cc.egui_ctx.set_zoom_factor(1.0);
        // Avant chaque dessin, pour toutes les fenêtres, y compris les nouvelles.
        #[cfg(target_os = "macos")]
        cc.egui_ctx.on_begin_pass("couleurs", std::sync::Arc::new(|_| macos::fix_colors()));
        cc.egui_ctx.options_mut(|o| o.zoom_with_keyboard = false);
        // Textes non sélectionnables : ils ne captent pas les clics, toute la
        // carte sert à déplacer la fenêtre et au clic droit.
        cc.egui_ctx.all_styles_mut(|s| s.interaction.selectable_labels = false);
        let mut app: Self = cc
            .storage
            .and_then(|s| eframe::get_value(s, eframe::APP_KEY))
            .unwrap_or_default();
        app.zoom = round_zoom(app.zoom);
        i18n::set(app.language.unwrap_or_else(Lang::system));
        window::init(cc);
        #[cfg(target_os = "linux")]
        linux::instance::listen(&cc.egui_ctx);
        let ctx = cc.egui_ctx.clone();
        app.hotkey = hotkey::Registrar::new(move || window::toggle(&ctx));
        app.apply_shortcut();
        let (tx, rx) = mpsc::channel();
        app.has_tray = tray::create(&cc.egui_ctx, tx);
        autostart::refresh();
        let ctx = cc.egui_ctx.clone();
        update::spawn_periodic(move || ctx.request_repaint());
        let ctx = cc.egui_ctx.clone();
        rover::watch(move |hourly| {
            if !window::is_wanted() {
                window::show_quietly(&ctx, hourly);
            }
        });
        app.commands = Some(rx);
        app
    }

    fn window_level(&self) -> egui::WindowLevel {
        if self.always_on_top {
            egui::WindowLevel::AlwaysOnTop
        } else {
            egui::WindowLevel::Normal
        }
    }

    /// Enregistre le raccourci choisi et l'affiche dans le menu ; `false` s'il est refusé.
    fn apply_shortcut(&mut self) -> bool {
        let ok = self.hotkey.as_mut().is_some_and(|h| h.set(&self.shortcut));
        tray::set_shortcut(ok.then(|| self.shortcut.clone()));
        ok
    }

    fn has_hotkey(&self) -> bool {
        self.hotkey.as_ref().is_some_and(|h| h.is_active())
    }

    /// Longitude du rover pour le calcul de l'heure.
    fn longitude(&self, rover: RoverId) -> f64 {
        match self.lon_mode {
            position::LonMode::Landing => rover.data().lon_east,
            position::LonMode::Current => self.positions[rover as usize].lon,
        }
    }

    /// Lit les positions publiées par le JPL.
    fn fetch_positions(&mut self, ctx: &egui::Context, requested: bool) {
        self.positions_read = Some(std::time::Instant::now());
        self.positions_error = None;
        let ctx = ctx.clone();
        position::fetch(requested, move || ctx.request_repaint_of(egui::ViewportId::ROOT));
    }

    /// Adopte les positions reçues et les relit une fois par jour si elles servent.
    fn refresh_positions(&mut self, ctx: &egui::Context) {
        if let Some(fetched) = position::take_result() {
            for (slot, new) in self.positions.iter_mut().zip(fetched.positions) {
                match new {
                    // Une longitude saisie n'est remplacée que sur demande.
                    Ok(p) if fetched.requested || slot.sol.is_some() => *slot = p,
                    Ok(_) => {}
                    Err(e) => self.positions_error = Some(e),
                }
            }
        }
        let used = self.lon_mode == position::LonMode::Current
            && self.positions.iter().any(|p| p.sol.is_some());
        let due = self.positions_read.is_none_or(|t| t.elapsed() >= position::REFRESH_EVERY);
        if used && due {
            self.fetch_positions(ctx, false);
        }
    }

    fn set_zoom(&mut self, ctx: &egui::Context, zoom: f32) {
        self.zoom = round_zoom(zoom);
        let size = egui::Vec2::from(WINDOW_SIZE) * self.zoom;
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
        ctx.request_repaint();
    }

    fn select_rover(&mut self, rover: RoverId) {
        self.rover = rover;
        self.view = View::Rover;
    }

    /// Raccourcis clavier (fenêtre active) : voir l'aide (`i18n`).
    fn handle_keys(&mut self, ctx: &egui::Context) {
        use egui::Key;
        struct Pressed {
            ctrl: bool,
            letters: bool,
            fine: bool,
            left: i32,
            right: i32,
            up: i32,
            down: i32,
            page_up: i32,
            page_down: i32,
            plus: i32,
            minus: i32,
            esc: bool,
            j: bool,
            l: bool,
            t: bool,
            u: bool,
            c: bool,
            p: bool,
            h: bool,
            x: bool,
        }
        // num_presses compte aussi plusieurs appuis (ou répétitions) reçus dans
        // la même image.
        let k = ctx.input(|i| {
            let n = |key| i.num_presses(key) as i32;
            Pressed {
                ctrl: i.modifiers.ctrl,
                letters: !i.modifiers.ctrl && !i.modifiers.alt && !i.modifiers.command,
                fine: i.modifiers.shift,
                left: n(Key::ArrowLeft),
                right: n(Key::ArrowRight),
                up: n(Key::ArrowUp),
                down: n(Key::ArrowDown),
                page_up: n(Key::PageUp),
                page_down: n(Key::PageDown),
                plus: n(Key::Plus) + n(Key::Equals),
                minus: n(Key::Minus),
                esc: i.key_pressed(Key::Escape),
                j: i.key_pressed(Key::J),
                l: i.key_pressed(Key::L),
                t: i.key_pressed(Key::T),
                u: i.key_pressed(Key::U),
                c: i.key_pressed(Key::C),
                p: i.key_pressed(Key::P),
                h: i.key_pressed(Key::H),
                x: i.key_pressed(Key::X),
            }
        });

        if k.page_up != k.page_down {
            self.view = self.view.cycle((k.page_down - k.page_up) as isize);
        }
        if k.letters {
            if k.j {
                self.view = View::Jpl;
            }
            if k.l {
                self.view = View::Lanl;
            }
            if k.t {
                self.view = View::Toulouse;
            }
            if k.u {
                self.view = View::Utc;
            }
            if k.c {
                self.select_rover(RoverId::Curiosity);
            }
            if k.p {
                self.select_rover(RoverId::Perseverance);
            }
            if k.x {
                self.open_convert();
            }
            if k.h {
                self.open_help();
            }
        }

        let (dx, dy) = (k.right - k.left, k.down - k.up);
        if k.ctrl {
            // Une flèche à la fois : écran voisin dans cette direction.
            if dx != 0 {
                window::move_to_screen(ctx, dx.signum(), 0);
            } else if dy != 0 {
                window::move_to_screen(ctx, 0, dy.signum());
            }
        } else if dx != 0 || dy != 0 {
            let step = if k.fine { MOVE_STEP_FINE } else { MOVE_STEP };
            window::move_by(ctx, dx * step, dy * step);
        }

        if k.plus != k.minus {
            self.set_zoom(ctx, self.zoom + (k.plus - k.minus) as f32 * ZOOM_STEP);
        }
        if k.esc {
            self.hide_clock(ctx);
        }
    }

    /// Cache l'horloge si elle peut être réaffichée : par le raccourci global ou
    /// l'icône, ou en relançant l'application sous Linux.
    fn hide_clock(&self, ctx: &egui::Context) {
        if self.has_hotkey() || self.has_tray || cfg!(target_os = "linux") {
            window::hide(ctx);
        }
    }

    fn open_help(&mut self) {
        #[cfg(target_os = "linux")]
        self.linux.open_help();
        #[cfg(windows)]
        tray::show_help();
        // L'aide bloque l'appelant jusqu'à sa fermeture : on l'ouvre une fois
        // l'image en cours terminée.
        #[cfg(target_os = "macos")]
        macos::on_next_turn(tray::show_help);
    }
}

/// Pas de déplacement de la fenêtre au clavier, en pixels (Maj : pas fin).
const MOVE_STEP: i32 = 10;
const MOVE_STEP_FINE: i32 = 1;

const ZOOM_MIN: f32 = 0.6;
const ZOOM_MAX: f32 = 3.0;
const ZOOM_STEP: f32 = 0.1;

fn round_zoom(zoom: f32) -> f32 {
    ((zoom * 10.0).round() / 10.0).clamp(ZOOM_MIN, ZOOM_MAX)
}

// ---------------------------------------------------------------------------
// Heures sur Terre (menu de l'icône)
// ---------------------------------------------------------------------------

/// Centre de la mission, avec son fuseau (heure d'été comprise).
pub struct EarthSite {
    pub code: &'static str,
    pub city: &'static str,
    pub tz: chrono_tz::Tz,
}

const EARTH_SITES: [EarthSite; 3] = [
    EarthSite { code: "JPL", city: "Pasadena", tz: chrono_tz::America::Los_Angeles },
    EarthSite { code: "LANL", city: "Los Alamos", tz: chrono_tz::America::Denver },
    EarthSite { code: "CNES", city: "Toulouse", tz: chrono_tz::Europe::Paris },
];

/// « UTC-8 », « UTC+1 », « UTC+5:30 ».
fn utc_offset_label(offset_secs: i32) -> String {
    let (h, m) = (offset_secs / 3600, (offset_secs.abs() % 3600) / 60);
    if m == 0 {
        format!("UTC{h:+}")
    } else {
        format!("UTC{h:+}:{m:02}")
    }
}

fn site_offset(site: &EarthSite, now: DateTime<Utc>) -> i32 {
    now.with_timezone(&site.tz).offset().fix().local_minus_utc()
}

/// « JPL (Pasadena)⇥16:05  (UTC-8) » ; la tabulation aligne l'heure à droite du menu.
fn earth_clock_label(site: &EarthSite, now: DateTime<Utc>) -> String {
    let local = now.with_timezone(&site.tz);
    format!(
        "{} ({})\t{}  ({})",
        site.code,
        site.city,
        local.format("%H:%M"),
        utc_offset_label(site_offset(site, now))
    )
}

/// « Jour de l'année : 356 · Semaine : 52 » (semaine ISO 8601).
fn doy_week_label(date: chrono::NaiveDate) -> String {
    use chrono::Datelike;
    tr().doy_week
        .replace("{d}", &date.ordinal().to_string())
        .replace("{w}", &date.iso_week().week().to_string())
}

// ---------------------------------------------------------------------------
// Déplacement de la fenêtre entre et dans les écrans
// ---------------------------------------------------------------------------

/// Rectangle en pixels physiques (droite et bas exclus).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IRect {
    pub l: i32,
    pub t: i32,
    pub r: i32,
    pub b: i32,
}

#[cfg_attr(target_os = "macos", allow(dead_code))] // déplacement : Windows et Linux
impl IRect {
    fn w(&self) -> i32 {
        self.r - self.l
    }
    fn h(&self) -> i32 {
        self.b - self.t
    }
}

/// Coin haut-gauche de `win` décalé de (dx, dy), gardé dans `area`.
#[cfg_attr(target_os = "macos", allow(dead_code))] // déplacement : Windows et Linux
fn shift_within(win: IRect, dx: i32, dy: i32, area: IRect) -> (i32, i32) {
    let x = (win.l + dx).clamp(area.l, (area.r - win.w()).max(area.l));
    let y = (win.t + dy).clamp(area.t, (area.b - win.h()).max(area.t));
    (x, y)
}

/// Écran voisin de `current` dans la direction (dx, dy) (une seule composante
/// non nulle) : parmi les écrans situés entièrement au-delà du bord concerné,
/// le plus proche, en préférant les écrans alignés à ceux en diagonale.
#[cfg_attr(target_os = "macos", allow(dead_code))] // déplacement : Windows et Linux
fn neighbour_screen(current: IRect, screens: &[IRect], dx: i32, dy: i32) -> Option<IRect> {
    // Centres ×2 pour rester en entiers.
    let centre = |r: &IRect| (r.l + r.r, r.t + r.b);
    let (cx, cy) = centre(&current);
    screens
        .iter()
        .filter(|s| match (dx, dy) {
            (1, _) => s.l >= current.r,
            (-1, _) => s.r <= current.l,
            (_, 1) => s.t >= current.b,
            _ => s.b <= current.t,
        })
        .filter_map(|s| {
            let (sx, sy) = centre(s);
            let (ex, ey) = (sx - cx, sy - cy);
            let along = ex * dx + ey * dy;
            let across = if dx != 0 { ey.abs() } else { ex.abs() };
            (along > 0).then_some((along + 2 * across, *s))
        })
        .min_by_key(|(score, _)| *score)
        .map(|(_, s)| s)
}

/// Position de `win` transportée de l'écran `from` vers `to`, à la même place
/// relative (proportionnelle), gardée dans `to`.
#[cfg_attr(target_os = "macos", allow(dead_code))] // déplacement : Windows et Linux
fn carry_over(win: IRect, from: IRect, to: IRect) -> (i32, i32) {
    let place = |pos: i32, from_start: i32, from_room: i32, to_start: i32, to_room: i32| {
        let frac = if from_room > 0 {
            ((pos - from_start) as f64 / from_room as f64).clamp(0.0, 1.0)
        } else {
            0.0
        };
        to_start + (frac * to_room.max(0) as f64).round() as i32
    };
    (
        place(win.l, from.l, from.w() - win.w(), to.l, to.w() - win.w()),
        place(win.t, from.t, from.h() - win.h(), to.t, to.h() - win.h()),
    )
}

// ---------------------------------------------------------------------------
// Visibilité de la fenêtre
// ---------------------------------------------------------------------------

/// Afficher / cacher / fermer la fenêtre, y compris depuis l'icône ou le
/// raccourci global. Fenêtre cachée, egui ne produit plus d'images et ne traite
/// donc plus les commandes de viewport : sous Windows on agit directement sur
/// la fenêtre native.
mod window {
    use eframe::egui;
    use std::sync::atomic::{AtomicBool, Ordering};

    static VISIBLE: AtomicBool = AtomicBool::new(true);
    /// Affichée le temps d'une alarme horaire seulement.
    static BRIEF: AtomicBool = AtomicBool::new(false);
    #[cfg(windows)]
    static HWND: std::sync::OnceLock<isize> = std::sync::OnceLock::new();
    /// Vue native de l'horloge (adresse d'une NSView).
    #[cfg(target_os = "macos")]
    static NS_VIEW: std::sync::OnceLock<usize> = std::sync::OnceLock::new();

    pub fn init(_cc: &eframe::CreationContext<'_>) {
        #[cfg(windows)]
        if let Some(h) = super::win32::hwnd(_cc) {
            let _ = HWND.set(h);
        }
        #[cfg(target_os = "macos")]
        if let Some(v) = super::macos::ns_view(_cc) {
            let _ = NS_VIEW.set(v);
        }
    }

    pub fn is_visible() -> bool {
        #[cfg(windows)]
        if let Some(&h) = HWND.get() {
            return super::win32::is_visible(h);
        }
        VISIBLE.load(Ordering::Relaxed)
    }

    /// Dernier état demandé (la fenêtre native ne le suit qu'à l'image suivante).
    pub fn is_wanted() -> bool {
        VISIBLE.load(Ordering::Relaxed)
    }

    pub fn show(ctx: &egui::Context) {
        VISIBLE.store(true, Ordering::Relaxed);
        #[cfg(windows)]
        if let Some(&h) = HWND.get() {
            super::win32::show(h);
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        ctx.request_repaint();
    }

    /// Affiche l'horloge pour une alarme, sans prendre le clavier ; `brief` : elle
    /// se recachera ensuite.
    pub fn show_quietly(ctx: &egui::Context, brief: bool) {
        BRIEF.store(brief, Ordering::Relaxed);
        VISIBLE.store(true, Ordering::Relaxed);
        #[cfg(windows)]
        if let Some(&h) = HWND.get() {
            super::win32::show_quietly(h);
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
        ctx.request_repaint();
    }

    /// L'horloge doit-elle se recacher ? Oublié ensuite.
    pub fn take_brief() -> bool {
        BRIEF.swap(false, Ordering::Relaxed)
    }

    pub fn hide(ctx: &egui::Context) {
        BRIEF.store(false, Ordering::Relaxed);
        VISIBLE.store(false, Ordering::Relaxed);
        super::sound::stop();
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        ctx.request_repaint();
    }

    pub fn toggle(ctx: &egui::Context) {
        if is_visible() {
            hide(ctx)
        } else {
            show(ctx)
        }
    }

    /// Déplace la fenêtre de (dx, dy) pixels sans sortir de la zone de travail de l'écran.
    pub fn move_by(ctx: &egui::Context, dx: i32, dy: i32) {
        #[cfg(windows)]
        if let Some(&h) = HWND.get() {
            let win = super::win32::window_rect(h);
            let (x, y) = super::shift_within(win, dx, dy, super::win32::work_area(h));
            super::win32::move_to(h, x, y);
            return;
        }
        #[cfg(target_os = "linux")]
        if let Some((win, from, _)) = super::linux::placement(ctx) {
            super::linux::move_to(ctx, super::shift_within(win, dx, dy, from));
            return;
        }
        // Autres systèmes : via egui, limité à l'écran courant.
        let (outer, monitor) = ctx.input(|i| (i.viewport().outer_rect, i.viewport().monitor_size));
        if let (Some(outer), Some(monitor)) = (outer, monitor) {
            let ppp = ctx.pixels_per_point();
            let max = (monitor - outer.size()).max(egui::Vec2::ZERO);
            let pos = (outer.min + egui::vec2(dx as f32, dy as f32) / ppp)
                .clamp(egui::Pos2::ZERO, max.to_pos2());
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos));
        }
    }

    /// Envoie la fenêtre sur l'écran voisin dans la direction (dx, dy), s'il existe.
    pub fn move_to_screen(_ctx: &egui::Context, _dx: i32, _dy: i32) {
        #[cfg(windows)]
        if let Some(&h) = HWND.get() {
            let win = super::win32::window_rect(h);
            let from = super::win32::work_area(h);
            let screens = super::win32::work_areas();
            if let Some(to) = super::neighbour_screen(from, &screens, _dx, _dy) {
                let (x, y) = super::carry_over(win, from, to);
                super::win32::move_to(h, x, y);
            }
        }
        #[cfg(target_os = "linux")]
        if let Some((win, from, screens)) = super::linux::placement(_ctx) {
            if let Some(to) = super::neighbour_screen(from, &screens, _dx, _dy) {
                super::linux::move_to(_ctx, super::carry_over(win, from, to));
            }
        }
    }

    /// Ouvre le menu de l'icône à la position de la souris, sur la fenêtre.
    #[cfg(not(target_os = "linux"))]
    pub fn popup_menu() {
        #[cfg(windows)]
        if let Some(&h) = HWND.get() {
            super::tray::popup(h);
        }
        // Le menu bloque l'appelant jusqu'à sa fermeture : on l'ouvre une fois
        // l'image en cours terminée.
        #[cfg(target_os = "macos")]
        super::macos::on_next_turn(|| {
            if let Some(&v) = NS_VIEW.get() {
                super::tray::popup(v);
            }
        });
    }

    /// Ferme l'application proprement (préférences sauvegardées), même fenêtre cachée.
    pub fn close(ctx: &egui::Context) {
        #[cfg(windows)]
        if let Some(&h) = HWND.get() {
            super::win32::post_close(h);
            return;
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        ctx.request_repaint();
    }
}

#[cfg(target_os = "macos")]
mod macos {
    use objc2::{
        class, msg_send,
        runtime::{AnyClass, AnyObject},
        sel,
    };
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use std::ffi::c_void;

    extern "C" {
        static _dispatch_main_q: c_void;
        fn dispatch_async_f(queue: *const c_void, context: *mut c_void, work: extern "C" fn(*mut c_void));
    }

    pub fn ns_view(cc: &eframe::CreationContext<'_>) -> Option<usize> {
        match cc.window_handle().ok()?.as_raw() {
            RawWindowHandle::AppKit(h) => Some(h.ns_view.as_ptr() as usize),
            _ => None,
        }
    }

    /// Garde visibles les images (drapeaux) du menu `ns_menu` et de ses sous-menus.
    ///
    /// Les applications compilées avec le SDK de macOS 27 n'affichent plus les
    /// images des menus, sauf demande explicite pour chaque entrée.
    ///
    /// # Safety
    /// `ns_menu` est un `NSMenu` valide ; à appeler sur le fil principal.
    pub unsafe fn show_menu_images(ns_menu: *mut c_void) {
        const VISIBLE: isize = 1; // NSMenuItemImageVisibilityVisible
        let menu: *mut AnyObject = ns_menu.cast();
        let count: isize = msg_send![menu, numberOfItems];
        for i in 0..count {
            let item: *mut AnyObject = msg_send![menu, itemAtIndex: i];
            // Absent avant macOS 27, où les images sont toujours affichées.
            let sel = sel!(setPreferredImageVisibility:);
            let known: bool = msg_send![item, respondsToSelector: sel];
            if !known {
                return;
            }
            let _: () = msg_send![item, setPreferredImageVisibility: VISIBLE];
            let submenu: *mut AnyObject = msg_send![item, submenu];
            if !submenu.is_null() {
                show_menu_images(submenu.cast());
            }
        }
    }

    /// Donne à chaque fenêtre un profil de couleur fixe (sRGB).
    ///
    /// Sans cela, une fenêtre suit le profil de l'écran. macOS garde avec chaque
    /// tampon OpenGL le profil du moment où il l'a reçu : si l'écran en change
    /// (ouverture de session, veille, autre écran), les tampons n'ont plus tous le
    /// même et les couleurs clignotent d'une image à l'autre. À appeler sur le fil
    /// principal, avant le premier dessin d'une fenêtre.
    pub fn fix_colors() {
        let Some(winit) = AnyClass::get(c"WinitWindow") else { return };
        // SAFETY : objets AppKit valides, utilisés sur le fil principal.
        unsafe {
            let srgb: *mut AnyObject = msg_send![class!(NSColorSpace), sRGBColorSpace];
            let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
            let windows: *mut AnyObject = msg_send![app, windows];
            let count: usize = msg_send![windows, count];
            for i in 0..count {
                let window: *mut AnyObject = msg_send![windows, objectAtIndex: i];
                let ours: bool = msg_send![window, isKindOfClass: winit];
                if !ours {
                    continue;
                }
                let current: *mut AnyObject = msg_send![window, colorSpace];
                let same: bool = msg_send![srgb, isEqual: current];
                if !same {
                    let _: () = msg_send![window, setColorSpace: srgb];
                }
            }
        }
    }

    /// Exécute `f` sur le fil principal, après l'événement en cours.
    pub fn on_next_turn(f: fn()) {
        extern "C" fn run(f: *mut c_void) {
            // SAFETY : pointeur créé ci-dessous à partir d'un `fn()`.
            let f: fn() = unsafe { std::mem::transmute(f) };
            f();
        }
        // SAFETY : file principale du système ; `run` reçoit bien un `fn()`.
        unsafe { dispatch_async_f(std::ptr::addr_of!(_dispatch_main_q), f as *mut c_void, run) }
    }
}

#[cfg(windows)]
mod win32 {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    #[link(name = "user32")]
    extern "system" {
        fn ShowWindow(hwnd: isize, cmd: i32) -> i32;
        fn SetForegroundWindow(hwnd: isize) -> i32;
        fn IsWindowVisible(hwnd: isize) -> i32;
        fn PostMessageW(hwnd: isize, msg: u32, wparam: usize, lparam: isize) -> i32;
        fn GetWindowRect(hwnd: isize, rect: *mut Rect) -> i32;
        fn MonitorFromWindow(hwnd: isize, flags: u32) -> isize;
        fn GetMonitorInfoW(monitor: isize, info: *mut MonitorInfo) -> i32;
        fn EnumDisplayMonitors(
            hdc: isize,
            clip: *const Rect,
            callback: unsafe extern "system" fn(isize, isize, *mut Rect, isize) -> i32,
            data: isize,
        ) -> i32;
        fn SetWindowPos(hwnd: isize, after: isize, x: i32, y: i32, cx: i32, cy: i32, flags: u32) -> i32;
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct Rect {
        l: i32,
        t: i32,
        r: i32,
        b: i32,
    }

    #[repr(C)]
    #[derive(Default)]
    struct MonitorInfo {
        cb: u32,
        monitor: Rect,
        work: Rect,
        flags: u32,
    }

    fn irect(r: Rect) -> super::IRect {
        super::IRect { l: r.l, t: r.t, r: r.r, b: r.b }
    }

    fn monitor_work(monitor: isize) -> Option<super::IRect> {
        let mut info = MonitorInfo { cb: std::mem::size_of::<MonitorInfo>() as u32, ..Default::default() };
        (unsafe { GetMonitorInfoW(monitor, &mut info) } != 0).then(|| irect(info.work))
    }

    pub fn hwnd(cc: &eframe::CreationContext<'_>) -> Option<isize> {
        match cc.window_handle().ok()?.as_raw() {
            RawWindowHandle::Win32(h) => Some(h.hwnd.get()),
            _ => None,
        }
    }

    // SAFETY (fonctions ci-dessous) : handle de la fenêtre principale, valide
    // tant que l'application tourne.

    pub fn show(hwnd: isize) {
        const SW_SHOW: i32 = 5;
        unsafe {
            ShowWindow(hwnd, SW_SHOW);
            SetForegroundWindow(hwnd);
        }
    }

    /// Affiche la fenêtre sans l'activer.
    pub fn show_quietly(hwnd: isize) {
        const SW_SHOWNA: i32 = 8;
        unsafe { ShowWindow(hwnd, SW_SHOWNA) };
    }

    pub fn is_visible(hwnd: isize) -> bool {
        unsafe { IsWindowVisible(hwnd) != 0 }
    }

    pub fn window_rect(hwnd: isize) -> super::IRect {
        let mut r = Rect::default();
        unsafe { GetWindowRect(hwnd, &mut r) };
        irect(r)
    }

    /// Zone de travail (sans la barre des tâches) de l'écran de la fenêtre.
    pub fn work_area(hwnd: isize) -> super::IRect {
        const MONITOR_DEFAULTTONEAREST: u32 = 2;
        let monitor = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) };
        monitor_work(monitor).unwrap_or_else(|| window_rect(hwnd))
    }

    /// Zones de travail de tous les écrans.
    pub fn work_areas() -> Vec<super::IRect> {
        unsafe extern "system" fn collect(monitor: isize, _: isize, _: *mut Rect, data: isize) -> i32 {
            (*(data as *mut Vec<isize>)).push(monitor);
            1
        }
        let mut monitors: Vec<isize> = Vec::new();
        unsafe {
            EnumDisplayMonitors(0, std::ptr::null(), collect, &mut monitors as *mut _ as isize)
        };
        monitors.into_iter().filter_map(monitor_work).collect()
    }

    pub fn move_to(hwnd: isize, x: i32, y: i32) {
        const SWP_NOSIZE: u32 = 0x1;
        const SWP_NOZORDER: u32 = 0x4;
        const SWP_NOACTIVATE: u32 = 0x10;
        unsafe { SetWindowPos(hwnd, 0, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE) };
    }

    pub fn post_close(hwnd: isize) {
        const WM_CLOSE: u32 = 0x0010;
        unsafe {
            PostMessageW(hwnd, WM_CLOSE, 0, 0);
        }
    }
}

// ---------------------------------------------------------------------------
// Icône de la zone de notification
// ---------------------------------------------------------------------------

mod tray {
    use super::{doy_week_label, earth_clock_label, window, Cmd, RoverId, View, EARTH_SITES};
    use crate::hotkey::Shortcut;
    use crate::i18n::{self, tr, Lang};
    use eframe::egui;
    use std::cell::{Cell, RefCell};
    use std::sync::mpsc::Sender;
    use std::sync::Arc;
    use tray_icon::menu::{
        CheckMenuItem, IconMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu,
    };
    use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

    struct Tray {
        _icon: TrayIcon,
        /// Menu partagé avec le clic droit sur l'horloge.
        #[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
        menu: Menu,
        /// « Réglages… », avec la nouvelle version s'il y en a une.
        settings: MenuItem,
        convert: MenuItem,
        rovers: Vec<(RoverId, CheckMenuItem)>,
        earth_header: MenuItem,
        clocks: Vec<MenuItem>,
        /// Jour de l'année et semaine.
        doy_week: MenuItem,
        /// Minute (Unix) des heures affichées : on ne les réécrit qu'une fois par minute.
        clocks_minute: Cell<i64>,
        lang_menu: Submenu,
        /// Langues avec leur drapeau ; la langue active est marquée d'un ✓.
        langs: Vec<(Lang, IconMenuItem)>,
        toggle: MenuItem,
        help: MenuItem,
        about: MenuItem,
        quit: MenuItem,
    }

    // Les éléments de menu ne sont utilisables que sur le fil principal, où
    // tournent aussi les gestionnaires d'événements.
    thread_local! {
        static TRAY: RefCell<Option<Tray>> = const { RefCell::new(None) };
        static SHORTCUT: RefCell<Option<Shortcut>> = const { RefCell::new(None) };
    }

    fn with_tray(f: impl FnOnce(&Tray)) {
        TRAY.with(|t| {
            if let Some(tray) = &*t.borrow() {
                f(tray)
            }
        });
    }

    /// Crée l'icône et son menu ; `false` en cas d'échec.
    pub fn create(ctx: &egui::Context, tx: Sender<Cmd>) -> bool {
        match build(ctx, tx) {
            Ok(tray) => {
                TRAY.with(|t| *t.borrow_mut() = Some(tray));
                apply_language();
                refresh_clocks();
                true
            }
            Err(_) => false,
        }
    }

    /// Retire l'icône.
    #[cfg(target_os = "linux")]
    pub fn remove() {
        let tray = TRAY.with(|t| t.borrow_mut().take());
        drop(tray);
    }

    /// Coche le rover affiché.
    pub fn set_rover(rover: RoverId) {
        with_tray(|t| {
            for (r, item) in &t.rovers {
                item.set_checked(*r == rover);
            }
        });
    }

    /// Raccourci global affiché dans le menu et l'aide (`None` : aucun actif).
    pub fn set_shortcut(shortcut: Option<Shortcut>) {
        SHORTCUT.with(|s| *s.borrow_mut() = shortcut);
        apply_language();
    }

    /// Affiche l'aide (fil principal seulement : le raccourci y est mémorisé).
    #[cfg(not(target_os = "linux"))]
    pub fn show_help() {
        let key = shortcut_label().unwrap_or_else(|| "—".into());
        super::show_info(tr().help_title, tr().help_text(&key));
    }

    fn shortcut_label() -> Option<String> {
        SHORTCUT.with(|s| s.borrow().as_ref().map(Shortcut::label))
    }

    /// Affiche le menu à la position de la souris, rattaché à la fenêtre `hwnd`.
    #[cfg(windows)]
    pub fn popup(hwnd: isize) {
        use tray_icon::menu::ContextMenu;
        // Les choix sont traités par le gestionnaire d'événements du menu.
        // SAFETY : handle de la fenêtre principale, valide.
        with_tray(|t| unsafe {
            t.menu.show_context_menu_for_hwnd(hwnd, None);
        });
    }

    /// Affiche le menu à la position de la souris, rattaché à la vue `ns_view`.
    #[cfg(target_os = "macos")]
    pub fn popup(ns_view: usize) {
        use tray_icon::menu::ContextMenu;
        refresh_clocks();
        refresh_update();
        // SAFETY : vue de la fenêtre principale, valide tant que l'application tourne.
        with_tray(|t| unsafe {
            t.menu.show_context_menu_for_nsview(ns_view as *const _, None);
        });
    }

    /// Réécrit les libellés dans la langue courante et coche celle-ci.
    pub fn apply_language() {
        with_tray(|t| {
            let tx = tr();
            for (r, item) in &t.rovers {
                item.set_text(r.label());
            }
            t.earth_header.set_text(tx.earth_time);
            t.lang_menu.set_text(tx.language);
            // Drapeau de la langue active sur la ligne « Langue ».
            t.lang_menu.set_icon(flag_icon(i18n::current()));
            for (l, item) in &t.langs {
                // Windows dessine l'icône à la place de la coche : ✓ à droite.
                let mark = match *l == i18n::current() {
                    true if cfg!(target_os = "linux") => " ✓",
                    true => "\t✓",
                    false => "",
                };
                item.set_text(format!("{}{mark}", l.native_name()));
            }
            t.toggle.set_text(match shortcut_label() {
                Some(k) if cfg!(target_os = "linux") => format!("{} ({k})", tx.show_hide),
                Some(k) => format!("{}\t{k}", tx.show_hide),
                None => tx.show_hide.to_string(),
            });
            let with_key = |text: &str, key: &str| match cfg!(target_os = "linux") {
                true => format!("{text} ({key})"),
                false => format!("{text}\t{key}"),
            };
            t.convert.set_text(with_key(tx.convert, "X"));
            t.help.set_text(with_key(tx.help, "H"));
            t.about.set_text(tx.about);
            t.quit.set_text(tx.quit);
            t.clocks_minute.set(i64::MIN);
        });
        refresh_clocks();
        refresh_update();
    }

    /// Signale une nouvelle version sur l'entrée « Réglages… ».
    pub fn refresh_update() {
        with_tray(|t| {
            let tx = tr();
            t.settings.set_text(match crate::update::available() {
                Some(rel) => {
                    let news = tx.update_available.replace("{v}", &rel.version);
                    format!("{} ({})", tx.settings, news.trim_end_matches('…'))
                }
                None => tx.settings.to_string(),
            });
        });
    }

    /// Met à jour les heures terrestres si la minute a changé.
    pub fn refresh_clocks() {
        with_tray(|t| {
            let now = chrono::Utc::now();
            let minute = now.timestamp().div_euclid(60);
            if t.clocks_minute.replace(minute) != minute {
                for (item, site) in t.clocks.iter().zip(&EARTH_SITES) {
                    let label = earth_clock_label(site, now);
                    // Les menus Linux n'alignent pas les tabulations.
                    item.set_text(match cfg!(target_os = "linux") {
                        true => label.replace('\t', "  "),
                        false => label,
                    });
                }
                t.doy_week.set_text(doy_week_label(chrono::Local::now().date_naive()));
            }
        });
    }

    fn build(ctx: &egui::Context, tx: Sender<Cmd>) -> Result<Tray, Box<dyn std::error::Error>> {
        // Libellés posés ensuite par apply_language et refresh_clocks.
        let rovers: Vec<(RoverId, CheckMenuItem)> = RoverId::ALL
            .iter()
            .map(|&r| (r, CheckMenuItem::new(r.label(), true, false, None)))
            .collect();
        let earth_header = MenuItem::new("-", false, None);
        let clocks: Vec<MenuItem> =
            EARTH_SITES.iter().map(|_| MenuItem::new("-", true, None)).collect();
        let doy_week = MenuItem::new("-", false, None);
        let langs: Vec<(Lang, IconMenuItem)> = Lang::ALL
            .iter()
            .map(|&l| (l, IconMenuItem::new(l.native_name(), true, flag_icon(l), None)))
            .collect();
        let lang_menu = Submenu::new("-", true);
        for (_, item) in &langs {
            lang_menu.append(item)?;
        }
        let toggle = MenuItem::new("-", true, None);
        let settings = MenuItem::new("-", true, None);
        let convert = MenuItem::new("-", true, None);
        let help = MenuItem::new("-", true, None);
        let about = MenuItem::new("-", true, None);
        let quit = MenuItem::new("-", true, None);

        let menu = Menu::new();
        for (_, item) in &rovers {
            menu.append(item)?;
        }
        menu.append(&PredefinedMenuItem::separator())?;
        menu.append(&earth_header)?;
        for item in &clocks {
            menu.append(item)?;
        }
        menu.append(&doy_week)?;
        menu.append_items(&[
            &PredefinedMenuItem::separator(),
            &toggle,
            &convert,
            &lang_menu,
            &settings,
            &PredefinedMenuItem::separator(),
            &help,
            &about,
            &PredefinedMenuItem::separator(),
            &quit,
        ])?;

        #[cfg(target_os = "macos")]
        {
            use tray_icon::menu::ContextMenu;
            // SAFETY : menu créé ci-dessus, sur le fil principal.
            unsafe { super::macos::show_menu_images(menu.ns_menu()) };
        }

        let rover_ids: Vec<_> = rovers.iter().map(|(r, i)| (i.id().clone(), *r)).collect();
        let lang_ids: Vec<_> = langs.iter().map(|(l, i)| (i.id().clone(), *l)).collect();
        let clock_ids: Vec<_> = clocks.iter().map(|i| i.id().clone()).collect();
        let settings_id = settings.id().clone();
        let convert_id = convert.id().clone();
        let (toggle_id, help_id, about_id, quit_id) = (
            toggle.id().clone(),
            help.id().clone(),
            about.id().clone(),
            quit.id().clone(),
        );
        let menu_ctx = ctx.clone();
        MenuEvent::set_event_handler(Some(Arc::new(move |e: MenuEvent| {
            let id = e.id();
            if let Some(&(_, r)) = rover_ids.iter().find(|(i, _)| i == id) {
                set_rover(r);
                let _ = tx.send(Cmd::SetRover(r));
                menu_ctx.request_repaint();
            } else if let Some(n) = clock_ids.iter().position(|i| i == id) {
                // Clic sur l'heure d'un centre : l'afficher dans l'horloge.
                let _ = tx.send(Cmd::SetView(View::SITES[n]));
                menu_ctx.request_repaint();
            } else if let Some(&(_, l)) = lang_ids.iter().find(|(i, _)| i == id) {
                i18n::set(l);
                apply_language();
                let _ = tx.send(Cmd::SetLanguage(l));
                menu_ctx.request_repaint();
            } else if id == &toggle_id {
                window::toggle(&menu_ctx);
            } else if id == &settings_id {
                // Fenêtre cachée, egui ne dessine plus : l'horloge doit être visible.
                let _ = tx.send(Cmd::OpenSettings);
                window::show(&menu_ctx);
            } else if id == &convert_id {
                let _ = tx.send(Cmd::OpenConvert);
                window::show(&menu_ctx);
            } else if id == &help_id {
                #[cfg(not(target_os = "linux"))]
                show_help();
                #[cfg(target_os = "linux")]
                {
                    let _ = tx.send(Cmd::OpenHelp);
                    window::show(&menu_ctx);
                }
            } else if id == &about_id {
                let _ = tx.send(Cmd::OpenAbout);
                window::show(&menu_ctx);
            } else if id == &quit_id {
                window::close(&menu_ctx);
            }
        })));

        // Clic gauche : afficher / cacher ; clic droit : menu. Chaque événement
        // (survol, clic) arrive avant l'ouverture du menu : on y met les heures à
        // jour, même fenêtre cachée.
        let click_ctx = ctx.clone();
        TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
            refresh_clocks();
            refresh_update();
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = e
            {
                window::toggle(&click_ctx);
            }
        }));

        let icon = TrayIconBuilder::new()
            .with_menu(Box::new(menu.clone()))
            .with_menu_on_left_click(false)
            .with_tooltip("Mars Clock")
            .with_icon(mars_icon()?)
            .build()?;
        Ok(Tray {
            _icon: icon,
            menu,
            settings,
            convert,
            rovers,
            earth_header,
            clocks,
            doy_week,
            clocks_minute: Cell::new(i64::MIN),
            lang_menu,
            langs,
            toggle,
            help,
            about,
            quit,
        })
    }

    /// Drapeau 16 × 16 (taille des icônes de menu sous Windows).
    fn flag_icon(lang: Lang) -> Option<tray_icon::menu::Icon> {
        tray_icon::menu::Icon::from_rgba(crate::flags::flag_rgba(lang, 16), 16, 16).ok()
    }

    /// Petite planète orange dessinée à la volée (32×32, bord anti-aliasé).
    fn mars_icon() -> Result<Icon, tray_icon::BadIcon> {
        Icon::from_rgba(crate::icon::mars_rgba(32), 32, 32)
    }
}

// ---------------------------------------------------------------------------
// Lancement à l'ouverture de session
// ---------------------------------------------------------------------------

/// Lancement automatique : clé « Run » du registre utilisateur sous Windows,
/// LaunchAgent sous macOS. L'état réel est lu dans le système, pas mémorisé.
mod autostart {
    use auto_launch::{AutoLaunch, AutoLaunchBuilder, MacOSLaunchMode};

    fn launcher() -> Option<AutoLaunch> {
        let exe = std::env::current_exe().ok()?;
        AutoLaunchBuilder::new()
            .set_app_name("Mars Clock")
            .set_app_path(exe.to_str()?)
            .set_macos_launch_mode(MacOSLaunchMode::LaunchAgent)
            .build()
            .ok()
    }

    pub fn is_enabled() -> bool {
        launcher().and_then(|l| l.is_enabled().ok()).unwrap_or(false)
    }

    pub fn set(enabled: bool) {
        if let Some(l) = launcher() {
            let _ = if enabled { l.enable() } else { l.disable() };
        }
    }

    /// Si l'option est active, réécrit l'entrée avec le chemin actuel de
    /// l'exécutable (au cas où il aurait été déplacé).
    pub fn refresh() {
        if is_enabled() {
            set(true);
        }
    }
}

// ---------------------------------------------------------------------------
// Vérification d'une nouvelle version (GitHub Releases)
// ---------------------------------------------------------------------------

mod update {
    use std::sync::Mutex;
    use std::time::Duration;

    /// Dépôt GitHub dont on lit la dernière « release ».
    pub const REPO: &str = "loll31/mars-clock";

    /// Dépôt surveillé ; la variable d'environnement `MARS_CLOCK_UPDATE_REPO`
    /// (« propriétaire/dépôt ») permet de tester ou de suivre un fork.
    fn repo() -> String {
        std::env::var("MARS_CLOCK_UPDATE_REPO").unwrap_or_else(|_| REPO.to_string())
    }
    /// Vérification automatique : peu après le lancement, puis une fois par jour.
    const FIRST_CHECK: Duration = Duration::from_secs(10);
    const CHECK_EVERY: Duration = Duration::from_secs(24 * 3600);

    #[derive(Clone, Debug, PartialEq)]
    pub struct Release {
        pub version: String,
        pub url: String,
    }

    #[derive(Clone)]
    pub enum Outcome {
        UpToDate,
        Newer(Release),
        /// Aucune release publiée (dépôt vide ou absent).
        NoRelease,
        Error(String),
    }

    /// Dernière version plus récente trouvée, lue par le menu.
    static AVAILABLE: Mutex<Option<Release>> = Mutex::new(None);

    pub fn available() -> Option<Release> {
        AVAILABLE.lock().ok()?.clone()
    }

    /// « v1.2.3 » ou « 1.2.3 » → (1, 2, 3) ; un suffixe « -beta » est ignoré.
    pub fn parse_version(s: &str) -> Option<(u64, u64, u64)> {
        let core = s.trim().trim_start_matches(['v', 'V']).split(['-', '+']).next()?;
        let mut parts = core.split('.').map(|p| p.parse::<u64>());
        let major = parts.next()?.ok()?;
        let minor = parts.next().unwrap_or(Ok(0)).ok()?;
        let patch = parts.next().unwrap_or(Ok(0)).ok()?;
        Some((major, minor, patch))
    }

    pub fn is_newer(latest: &str, current: &str) -> bool {
        match (parse_version(latest), parse_version(current)) {
            (Some(l), Some(c)) => l > c,
            _ => false,
        }
    }

    /// Seule information envoyée aux serveurs interrogés.
    pub const USER_AGENT: &str = concat!("mars-clock/", env!("CARGO_PKG_VERSION"));

    pub fn agent() -> ureq::Agent {
        #[cfg(not(target_os = "linux"))]
        let tls = ureq::tls::TlsConfig::builder()
            .provider(ureq::tls::TlsProvider::NativeTls)
            .build();
        // `ring` plutôt qu'`aws-lc-rs`, plus lourd à compiler ; l'échange de clés
        // post-quantique qui lui manque est inutile pour lire des données publiques.
        #[cfg(target_os = "linux")]
        #[allow(deprecated)]
        let tls = ureq::tls::TlsConfig::builder()
            .provider(ureq::tls::TlsProvider::Rustls)
            .unversioned_rustls_crypto_provider(std::sync::Arc::new(
                rustls::crypto::ring::default_provider(),
            ))
            .build();
        ureq::Agent::config_builder()
            .tls_config(tls)
            .timeout_global(Some(Duration::from_secs(15)))
            .build()
            .into()
    }

    /// Interroge l'API GitHub. Rien n'est envoyé hormis l'en-tête User-Agent
    /// « mars-clock/<version> » exigé par GitHub.
    pub fn check() -> Outcome {
        #[derive(serde::Deserialize)]
        struct ApiRelease {
            tag_name: String,
            html_url: String,
        }
        let url = format!("https://api.github.com/repos/{}/releases/latest", repo());
        let response = agent()
            .get(&url)
            .header("User-Agent", USER_AGENT)
            .header("Accept", "application/vnd.github+json")
            .call();
        let outcome = match response {
            Ok(mut r) => match r.body_mut().read_json::<ApiRelease>() {
                Ok(rel) if is_newer(&rel.tag_name, env!("CARGO_PKG_VERSION")) => {
                    Outcome::Newer(Release {
                        version: rel.tag_name.trim_start_matches(['v', 'V']).to_string(),
                        url: rel.html_url,
                    })
                }
                Ok(_) => Outcome::UpToDate,
                Err(e) => Outcome::Error(e.to_string()),
            },
            Err(ureq::Error::StatusCode(404)) => Outcome::NoRelease,
            Err(e) => Outcome::Error(e.to_string()),
        };
        if let Ok(mut slot) = AVAILABLE.lock() {
            match &outcome {
                Outcome::Newer(rel) => *slot = Some(rel.clone()),
                Outcome::UpToDate | Outcome::NoRelease => *slot = None,
                Outcome::Error(_) => {}
            }
        }
        outcome
    }

    /// Vérification automatique en tâche de fond ; `on_result` est appelé
    /// après chaque vérification (pour rafraîchir le menu).
    pub fn spawn_periodic(on_result: impl Fn() + Send + 'static) {
        std::thread::spawn(move || {
            std::thread::sleep(FIRST_CHECK);
            loop {
                check();
                on_result();
                std::thread::sleep(CHECK_EVERY);
            }
        });
    }

    /// Vérification demandée depuis les réglages.
    #[derive(Clone)]
    pub enum Request {
        None,
        Running,
        Done(Outcome),
    }

    static REQUEST: Mutex<Request> = Mutex::new(Request::None);

    pub fn request() -> Request {
        REQUEST.lock().map_or(Request::None, |r| r.clone())
    }

    fn set_request(r: Request) {
        if let Ok(mut slot) = REQUEST.lock() {
            *slot = r;
        }
    }

    /// Oublie le résultat précédent (ouverture des réglages).
    pub fn reset_request() {
        if !matches!(request(), Request::Running) {
            set_request(Request::None);
        }
    }

    pub fn check_now(on_result: impl Fn() + Send + 'static) {
        set_request(Request::Running);
        std::thread::spawn(move || {
            let outcome = check();
            set_request(Request::Done(outcome));
            on_result();
        });
    }
}

// ---------------------------------------------------------------------------
// Aide et À propos
// ---------------------------------------------------------------------------

/// Nom de version, sa photo (`versions/<nom>.jpg`) et l'auteur de la photo.
/// Sans photo à ce nom, la compilation échoue : les deux changent ensemble.
macro_rules! version_name {
    ($name:literal, photo: $author:literal) => {
        const VERSION_NAME: &str = $name;
        const VERSION_PHOTO: &[u8] = include_bytes!(concat!("../versions/", $name, ".jpg"));
        const VERSION_PHOTO_AUTHOR: &str = $author;
    };
}
version_name!("Chambeyron", photo: "LJR");

/// Titulaire des droits, affiché dans « À propos » (nom complet dans `LICENSE`).
const COPYRIGHT: &str = "© 2026 LJR";

/// Texte de « À propos » : version, nom de version et copyright.
fn about_text() -> String {
    let version = format!("{} « {VERSION_NAME} »", env!("CARGO_PKG_VERSION"));
    format!("{}\n\n{COPYRIGHT}", tr().about_text.replace("{v}", &version))
}

/// Ouvre une adresse dans le navigateur par défaut.
fn open_url(url: &str) {
    #[cfg(windows)]
    let program = "explorer";
    #[cfg(target_os = "macos")]
    let program = "open";
    #[cfg(not(any(windows, target_os = "macos")))]
    let program = "xdg-open";
    let _ = std::process::Command::new(program).arg(url).spawn();
}

/// Boîte de dialogue d'information. Sous Windows elle tourne sur son propre
/// fil pour ne pas figer l'horloge. (Linux : fenêtre d'aide de `linux`.)
#[cfg(not(target_os = "linux"))]
fn show_info(title: &'static str, text: String) {
    // Une seule à la fois, même si la touche H est répétée.
    static OPEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if OPEN.swap(true, std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    let dialog = move || {
        rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Info)
            .set_title(title)
            .set_description(text)
            .set_buttons(rfd::MessageButtons::Ok)
            .show();
        OPEN.store(false, std::sync::atomic::Ordering::Relaxed);
    };
    #[cfg(windows)]
    std::thread::spawn(dialog);
    #[cfg(not(windows))]
    dialog();
}

/// Taille du widget en points, à zoom 1 (la taille persistée par eframe est ignorée).
const WINDOW_SIZE: [f32; 2] = [340.0, 84.0];

impl eframe::App for MarsClockApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0] // coins transparents autour de la carte arrondie
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, eframe::APP_KEY, self);
    }

    /// Retire l'icône avant la fin du fil principal, où elle ne pourrait plus
    /// s'arrêter proprement, et libère la place pour la prochaine horloge.
    #[cfg(target_os = "linux")]
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        tray::remove();
        linux::instance::stop();
    }

    /// Sauvegarde fréquente des réglages (rover, langue, taille, position),
    /// en plus de celle faite à la fermeture.
    fn auto_save_interval(&self) -> Duration {
        Duration::from_secs(5)
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let unix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs_f64();
        let utc = chrono::Utc::now();

        if !self.sized {
            // Premier affichage : applique les réglages mémorisés.
            self.sized = true;
            self.set_zoom(ctx, self.zoom);
            ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(self.window_level()));
        }
        let commands: Vec<Cmd> = match &self.commands {
            Some(rx) => rx.try_iter().collect(),
            None => Vec::new(),
        };
        for cmd in commands {
            match cmd {
                Cmd::SetRover(r) => {
                    self.select_rover(r);
                    // Le menu a pu décocher lui-même l'entrée choisie.
                    self.tray_rover = None;
                }
                Cmd::SetView(v) => self.view = v,
                Cmd::SetLanguage(l) => self.language = Some(l),
                Cmd::OpenSettings => self.open_settings(),
                Cmd::OpenConvert => self.open_convert(),
                Cmd::OpenAbout => self.open_about(ctx),
                #[cfg(target_os = "linux")]
                Cmd::OpenHelp => self.linux.open_help(),
            }
        }
        self.handle_keys(ctx);
        let rd = self.rover.data();
        self.refresh_positions(ctx);
        let mt = mars_time(unix, rd, self.longitude(self.rover));

        let colors = theme::Theme::new(self.background);
        let z = self.zoom;
        let card = egui::Frame::none()
            .fill(colors.background)
            .rounding(Rounding::same(16.0 * z))
            .stroke(Stroke::new(z, colors.border))
            .inner_margin(Margin::symmetric(16.0 * z, 12.0 * z));

        // Même instant que l'heure affichée : le tir tombe juste au changement.
        let offset = chrono::Local::now().offset().local_minus_utc();
        let local = (unix + f64::from(offset)).rem_euclid(86400.0);
        let clocks = rover::Clocks { unix, local, lmst: mt.lmst_hours * 3600.0 };
        rover::remember(&self.animation, &clocks);
        let (pass, cue) = self.passes.at(&self.animation, &clocks, self.view == View::Rover);
        match cue {
            Some(rover::Cue::Prepare { shots }) => sound::prepare(shots),
            Some(rover::Cue::Fire { shots, volume }) => sound::laser(shots, volume),
            Some(rover::Cue::Stop) => {
                sound::stop();
                // Affichée pour l'alarme horaire, l'horloge se recache, sauf si une
                // autre fenêtre a été ouverte entre-temps.
                let busy = self.settings.is_some() || self.convert.is_some() || self.about.is_some();
                if window::take_brief() && !busy {
                    window::hide(ctx);
                }
            }
            None => {}
        }

        egui::CentralPanel::default().frame(card).show(ctx, |ui| {
            let spacing = ui.spacing_mut();
            spacing.item_spacing *= z;
            spacing.interact_size *= z;
            // Le rover d'abord : les textes passent devant lui.
            let area = ui.max_rect().expand2(egui::vec2(16.0, 12.0) * z);
            let pen = rover::Pen::new(ui.painter(), area, z);
            if let Some(pass) = &pass {
                rover::draw(&pen, pass, self.rover, &colors);
                ctx.request_repaint_after(rover::FRAME);
            }
            // Place des chiffres brûlés par le laser.
            let mut burnt = None;
            // Contenu selon la vue : (titre, lieu, coin droit, étiquette, heure).
            let utc_hm = format!("UTC {}", utc.format("%H:%M"));
            let (title, place, corner, tag, time) = match self.view {
                View::Rover => (
                    rd.name.to_string(),
                    match self.lon_mode {
                        position::LonMode::Landing => self.rover.site().to_string(),
                        position::LonMode::Current => {
                            format!("{}  {:.2}° E", self.rover.site(), self.longitude(self.rover))
                        }
                    },
                    utc_hm,
                    format!("SOL {}", mt.sol),
                    fmt_hms(mt.lmst_hours),
                ),
                View::Utc => (
                    "UTC".to_string(),
                    tr().utc_name.to_string(),
                    utc.format("%Y-%m-%d").to_string(),
                    "UTC".to_string(),
                    utc.format("%H:%M:%S").to_string(),
                ),
                site_view => {
                    let site = site_view.site().expect("vue d'un centre");
                    let local = utc.with_timezone(&site.tz);
                    (
                        site.code.to_string(),
                        site.city.to_string(),
                        utc_hm,
                        utc_offset_label(site_offset(site, utc)),
                        local.format("%H:%M:%S").to_string(),
                    )
                }
            };

            // Ligne 1 : pastille + rover ou centre | lieu | coin droit.
            ui.horizontal(|ui| {
                let (dot, _) =
                    ui.allocate_exact_size(egui::Vec2::splat(12.0 * z), egui::Sense::hover());
                ui.painter().circle_filled(dot.center(), 4.5 * z, colors.accent);
                ui.label(
                    RichText::new(title)
                        .color(colors.title)
                        .size(14.0 * z)
                        .strong(),
                );
                ui.label(RichText::new(format!("|  {place}")).size(12.0 * z).color(colors.dim));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let font = FontId::proportional(12.0 * z);
                    let mut job = egui::text::LayoutJob::default();
                    let target = rover::Target::Corner;
                    let burn = rover::Burn::append(&mut job, &corner, font, colors.faint, target, pass, &colors);
                    let rect = ui.label(job).rect;
                    burnt = burnt.or(burn.place(ui.painter(), rect));
                });
            });

            ui.add_space(4.0 * z);

            // Ligne 2 : étiquette (SOL ####, UTC±X) et heure, centrées.
            ui.vertical_centered(|ui| {
                let font = FontId::monospace(26.0 * z);
                let mut job = egui::text::LayoutJob::default();
                job.append(
                    &format!("{tag}  "),
                    0.0,
                    egui::TextFormat::simple(font.clone(), colors.accent),
                );
                let target = rover::Target::Time;
                let burn = rover::Burn::append(&mut job, &time, font, colors.time, target, pass, &colors);
                let rect = ui.add(egui::Label::new(job).extend()).rect;
                burnt = burnt.or(burn.place(ui.painter(), rect));
            });
            if let (Some(pass), Some(digits)) = (&pass, burnt) {
                rover::draw_burn(&pen, pass, digits, self.rover, &colors);
            }

            // Zone interactive sur toute la carte : déplacement + clic droit.
            // Déclarée après le contenu pour passer au-dessus des textes.
            let bg = ui.interact(
                ui.max_rect(),
                egui::Id::new("window-drag"),
                egui::Sense::click_and_drag(),
            );
            // Bouton gauche seulement : avec le droit, le déplacement natif
            // avalerait le clic du menu.
            if bg.drag_started_by(egui::PointerButton::Primary) {
                ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }
            // Un clic arrête l'alarme en cours.
            if bg.clicked_by(egui::PointerButton::Primary) && self.passes.silence() {
                sound::stop();
            }
            if bg.double_clicked_by(egui::PointerButton::Primary) {
                self.hide_clock(ctx);
            }
            // Clic droit : même menu natif que l'icône de notification (un menu
            // egui serait coupé par la petite fenêtre).
            if bg.secondary_clicked() {
                #[cfg(target_os = "linux")]
                self.linux.open_menu(ctx, bg.interact_pointer_pos());
                #[cfg(not(target_os = "linux"))]
                window::popup_menu();
            }
        });

        // Le rover a pu changer au clavier ou par le clic droit.
        if self.tray_rover != Some(self.rover) {
            self.tray_rover = Some(self.rover);
            tray::set_rover(self.rover);
        }
        // La langue a pu changer par le clic droit.
        if self.tray_lang != Some(i18n::current()) {
            self.tray_lang = Some(i18n::current());
            tray::apply_language();
        }
        self.show_settings(ctx);
        self.show_convert(ctx);
        self.show_about(ctx);
        #[cfg(target_os = "linux")]
        self.show_linux(ctx);
        tray::refresh_clocks();
        tray::refresh_update();

        // Horloge à la seconde : rafraîchissement 4x/s suffit.
        ctx.request_repaint_after(Duration::from_millis(250));
    }
}

fn main() -> eframe::Result {
    #[cfg(target_os = "linux")]
    if !linux::instance::start() {
        return Ok(()); // l'horloge déjà lancée a reçu la demande
    }
    #[cfg_attr(not(target_os = "linux"), allow(unused_mut))]
    let mut options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size(WINDOW_SIZE)
            .with_decorations(false)
            .with_icon(egui::IconData {
                rgba: icon::mars_rgba(64),
                width: 64,
                height: 64,
            })
            .with_taskbar(false) // présent seulement dans la zone de notification
            .with_transparent(true)
            .with_resizable(false)
            .with_window_level(egui::WindowLevel::AlwaysOnTop),
        persist_window: true,
        ..Default::default()
    };
    #[cfg(target_os = "linux")]
    linux::configure(&mut options);
    eframe::run_native(
        "Mars Clock",
        options,
        Box::new(|cc| Ok(Box::new(MarsClockApp::new(cc)))),
    )
}

// ---------------------------------------------------------------------------
// Tests — valeurs croisées avec Mars24 / sites de suivi mission (21 déc 2026)
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn unix(y: i32, mo: u32, d: u32, h: u32, mi: u32, s: u32) -> f64 {
        chrono::Utc
            .with_ymd_and_hms(y, mo, d, h, mi, s)
            .unwrap()
            .timestamp() as f64
    }

    /// Référence : 2026-12-21 02:04 UTC → Curiosity sol 5110, LMST 00:41 ;
    /// Perseverance sol 2074, LMST 20:41 ; MTC 15:31 (orbitalradar/marsprogress).
    #[test]
    fn reference_2026_12_21() {
        let t = unix(2026, 12, 21, 2, 4, 0);
        let c = mars_time(t, &CURIOSITY, CURIOSITY.lon_east);
        assert_eq!(c.sol, 5110);
        assert_eq!(fmt_hm(c.lmst_hours), "00:41");
        assert_eq!(fmt_hm(c.mtc_hours), "15:31");

        let p = mars_time(t, &PERSEVERANCE, PERSEVERANCE.lon_east);
        assert_eq!(p.sol, 2074);
        assert_eq!(fmt_hm(p.lmst_hours), "20:41");
    }

    /// À l'atterrissage, chaque mission définit le sol 0.
    /// Horloges officielles du JPL (noyaux SPICE msl_lmst_ops120808_v1 et
    /// m2020_lmst_ops210303_v1) : minuit du sol 0 en ET, puis 88 775,244 s par sol.
    #[test]
    fn matches_jpl_mission_clocks() {
        let t = unix(2026, 12, 22, 12, 0, 0);
        let et = t - 946_728_000.0 + DELTA_TT_UTC;
        for (rover, sol0) in [(&CURIOSITY, 397_446_666.183), (&PERSEVERANCE, 666_894_324.991)] {
            let jpl = (et - sol0) / 88_775.244;
            let m = mars_time(t, rover, rover.lon_east);
            assert_eq!(m.sol, jpl.floor() as i64);
            let gap_s = (m.lmst_hours - jpl.fract() * 24.0) * 3600.0;
            assert!(gap_s.abs() < 1.0, "{} : {gap_s} s", rover.name);
        }
    }

    /// 15° vers l'est : une heure de plus, même écrit avec un tour de moins.
    #[test]
    fn current_position_shifts_time() {
        let t = unix(2026, 12, 22, 12, 0, 0);
        let base = mars_time(t, &CURIOSITY, 137.42);
        let east = mars_time(t, &CURIOSITY, 152.42);
        let hours = |m: &MarsTime| m.sol as f64 * 24.0 + m.lmst_hours;
        assert!((hours(&east) - hours(&base) - 1.0).abs() < 1e-6);
        let west_notation = mars_time(t, &CURIOSITY, 137.42 - 360.0);
        assert!((hours(&west_notation) - hours(&base)).abs() < 1e-6);
    }

    #[test]
    fn landing_sols() {
        let c = mars_time(CURIOSITY.landing_unix, &CURIOSITY, CURIOSITY.lon_east);
        assert_eq!(c.sol, 0);
        assert_eq!(fmt_hms(c.lmst_hours), "15:03:11"); // ~15:03 LMST documenté

        let p = mars_time(PERSEVERANCE.landing_unix, &PERSEVERANCE, PERSEVERANCE.lon_east);
        assert_eq!(p.sol, 0);
        assert_eq!(fmt_hms(p.lmst_hours), "16:04:47");
    }

    /// Un sol dure 24 h 39 min 35 s terrestres : l'horloge LMST doit avancer
    /// d'exactement 24 h martiennes sur cette durée.
    #[test]
    fn sol_duration() {
        let t0 = unix(2026, 1, 1, 0, 0, 0);
        let sol_s = 88_775.244;
        let a = mars_time(t0, &CURIOSITY, CURIOSITY.lon_east);
        let b = mars_time(t0 + sol_s, &CURIOSITY, CURIOSITY.lon_east);
        assert_eq!(b.sol, a.sol + 1);
        assert!((b.lmst_hours - a.lmst_hours).abs() < 0.0001);
    }

    #[test]
    fn earth_clocks_follow_daylight_saving() {
        let label = |i: usize, t: f64| {
            let now = chrono::DateTime::from_timestamp(t as i64, 0).unwrap();
            earth_clock_label(&EARTH_SITES[i], now)
        };
        // Hiver : 21 déc 2026 12:00 UTC.
        let winter = unix(2026, 12, 21, 12, 0, 0);
        assert_eq!(label(0, winter), "JPL (Pasadena)\t04:00  (UTC-8)");
        assert_eq!(label(1, winter), "LANL (Los Alamos)\t05:00  (UTC-7)");
        assert_eq!(label(2, winter), "CNES (Toulouse)\t13:00  (UTC+1)");
        // Été : 1er juil 2026 12:00 UTC.
        let summer = unix(2026, 7, 1, 12, 0, 0);
        assert_eq!(label(0, summer), "JPL (Pasadena)\t05:00  (UTC-7)");
        assert_eq!(label(1, summer), "LANL (Los Alamos)\t06:00  (UTC-6)");
        assert_eq!(label(2, summer), "CNES (Toulouse)\t14:00  (UTC+2)");
        assert_eq!(utc_offset_label(19800), "UTC+5:30");
    }

    #[test]
    fn day_of_year_and_iso_week() {
        let _lock = crate::i18n::TEST_LOCK.lock();
        crate::i18n::set(crate::i18n::Lang::En);
        let d = |y, m, j| chrono::NaiveDate::from_ymd_opt(y, m, j).unwrap();
        assert_eq!(doy_week_label(d(2026, 12, 22)), "Day of year: 356 · Week: 52");
        // 1er janvier 2027 (vendredi) : semaine 53 de l'année ISO 2026.
        assert_eq!(doy_week_label(d(2027, 1, 1)), "Day of year: 1 · Week: 53");
        assert_eq!(doy_week_label(d(2024, 12, 31)), "Day of year: 366 · Week: 1");
    }

    #[test]
    fn view_cycle() {
        assert_eq!(View::Rover.cycle(1), View::Jpl);
        assert_eq!(View::Toulouse.cycle(1), View::Rover);
        assert_eq!(View::Rover.cycle(-1), View::Toulouse);
        assert_eq!(View::Utc.cycle(1), View::Rover);
        assert_eq!(View::Utc.cycle(-1), View::Toulouse);
    }

    #[test]
    fn keyboard_move_stays_on_screen() {
        let area = IRect { l: 0, t: 0, r: 1920, b: 1040 };
        let win = IRect { l: 1500, t: 10, r: 1840, b: 94 };
        assert_eq!(shift_within(win, 10, 0, area), (1510, 10));
        assert_eq!(shift_within(win, 500, -50, area), (1580, 0));
        let win = IRect { l: 5, t: 950, r: 345, b: 1034 };
        assert_eq!(shift_within(win, -10, 10, area), (0, 956));
    }

    #[test]
    fn neighbour_screens() {
        let main = IRect { l: 0, t: 0, r: 1920, b: 1040 };
        let right = IRect { l: 1920, t: 0, r: 4480, b: 1400 };
        let above = IRect { l: 200, t: -1080, r: 2120, b: 0 };
        let left_low = IRect { l: -1280, t: 300, r: 0, b: 1324 };
        let all = [main, right, above, left_low];
        assert_eq!(neighbour_screen(main, &all, 1, 0), Some(right));
        assert_eq!(neighbour_screen(main, &all, 0, -1), Some(above));
        assert_eq!(neighbour_screen(main, &all, -1, 0), Some(left_low));
        assert_eq!(neighbour_screen(main, &all, 0, 1), None);
        assert_eq!(neighbour_screen(right, &all, -1, 0), Some(main));
        assert_eq!(neighbour_screen(main, &[main], 1, 0), None);
        // Même place relative : coin bas-droit → coin bas-droit.
        let win = IRect { l: 1580, t: 956, r: 1920, b: 1040 };
        assert_eq!(carry_over(win, main, right), (4140, 1316));
    }

    /// Instants exacts des changements d'heure 2027 : une seconde avant, puis à l'instant.
    #[test]
    fn earth_clocks_at_dst_transitions() {
        let at = |i: usize, y, mo, d, h, mi, sec| {
            let now = chrono::DateTime::from_timestamp(unix(y, mo, d, h, mi, sec) as i64, 0).unwrap();
            earth_clock_label(&EARTH_SITES[i], now)
        };
        // États-Unis, passage à l'heure d'été : dimanche 14 mars 2027, 2 h locales.
        assert_eq!(at(0, 2027, 3, 14, 9, 59, 59), "JPL (Pasadena)\t01:59  (UTC-8)");
        assert_eq!(at(0, 2027, 3, 14, 10, 0, 0), "JPL (Pasadena)\t03:00  (UTC-7)");
        assert_eq!(at(1, 2027, 3, 14, 8, 59, 59), "LANL (Los Alamos)\t01:59  (UTC-7)");
        assert_eq!(at(1, 2027, 3, 14, 9, 0, 0), "LANL (Los Alamos)\t03:00  (UTC-6)");
        // Entre les deux passages, la France est encore à l'heure d'hiver.
        assert_eq!(at(2, 2027, 3, 20, 12, 0, 0), "CNES (Toulouse)\t13:00  (UTC+1)");
        // Europe, heure d'été : dimanche 28 mars 2027, 1 h UTC.
        assert_eq!(at(2, 2027, 3, 28, 0, 59, 59), "CNES (Toulouse)\t01:59  (UTC+1)");
        assert_eq!(at(2, 2027, 3, 28, 1, 0, 0), "CNES (Toulouse)\t03:00  (UTC+2)");
        // Europe, retour à l'heure d'hiver : dimanche 31 octobre 2027, 1 h UTC.
        assert_eq!(at(2, 2027, 10, 31, 0, 59, 59), "CNES (Toulouse)\t02:59  (UTC+2)");
        assert_eq!(at(2, 2027, 10, 31, 1, 0, 0), "CNES (Toulouse)\t02:00  (UTC+1)");
        // États-Unis, heure d'hiver : dimanche 7 novembre 2027, 2 h locales (heure d'été).
        assert_eq!(at(0, 2027, 11, 7, 8, 59, 59), "JPL (Pasadena)\t01:59  (UTC-7)");
        assert_eq!(at(0, 2027, 11, 7, 9, 0, 0), "JPL (Pasadena)\t01:00  (UTC-8)");
        assert_eq!(at(1, 2027, 11, 7, 7, 59, 59), "LANL (Los Alamos)\t01:59  (UTC-6)");
        assert_eq!(at(1, 2027, 11, 7, 8, 0, 0), "LANL (Los Alamos)\t01:00  (UTC-7)");
    }

    #[test]
    fn version_comparison() {
        use update::{is_newer, parse_version};
        assert_eq!(parse_version("v1.2.3"), Some((1, 2, 3)));
        assert_eq!(parse_version("2.0"), Some((2, 0, 0)));
        assert_eq!(parse_version("1.1.0-beta"), Some((1, 1, 0)));
        assert_eq!(parse_version("chambeyron"), None);
        assert!(is_newer("v1.0.1", "1.0.0"));
        assert!(is_newer("1.10.0", "1.9.9"));
        assert!(!is_newer("v1.0.0", "1.0.0"));
        assert!(!is_newer("0.9.0", "1.0.0"));
        assert!(!is_newer("n/a", "1.0.0"));
    }
}
