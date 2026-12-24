//! Petit rover qui traverse de temps en temps le fond de l'horloge, derrière les
//! textes : il arrive, s'arrête, tire au laser (ChemCam ou SuperCam), puis repart.
//!
//! Au hasard, il analyse une roche. À intervalle régulier, il brûle les chiffres
//! qui changent : le « 59 » disparaît sous le tir juste avant « 00 ». L'alarme
//! fait de même une fois par jour, à l'heure choisie.
//!
//! Tous les temps sont comptés, en secondes terrestres, à partir de cet instant.
//! Les distances sont en points, à zoom 1 ; x part du bord gauche de l'horloge,
//! y monte depuis le sol.

use crate::theme::{mix, Theme};
use crate::RoverId;
use eframe::egui::{text::LayoutJob, vec2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke, TextFormat};
use std::sync::Mutex;
use std::time::Duration;

/// Attente avant le premier passage au hasard, puis entre deux (bornes).
const FIRST: f64 = 8.0;
const WAIT: std::ops::Range<u64> = 180..420;
/// Temps entre deux images pendant un passage.
pub const FRAME: Duration = Duration::from_millis(33);

/// Points par seconde.
const SPEED: f32 = 22.0;
/// Le rover entre et sort entièrement caché.
const START: f32 = -45.0;
const STOP: f32 = 215.0;
const END: f32 = 390.0;
/// Durée de l'arrêt avant le tir, et autant après.
const HALT: f32 = 2.5;
/// Durée d'un passage avant et après le tir.
const LEAD: f32 = HALT + (STOP - START) / SPEED;
const TAIL: f32 = HALT + (END - STOP) / SPEED;

/// Cadence des tirs : trois par seconde, comme SuperCam dans l'enregistrement.
const SHOT: f32 = 1.0 / 3.0;
/// Tirs sur la roche, puis sur les chiffres ; les deux commencent à `-BURN`.
const SHOTS: usize = 6;
const DIGIT_SHOTS: usize = 3;
/// Avance pour réveiller la sortie audio : rover arrêté, et son pas encore fini.
const WARM_UP: f32 = 0.8;
const ROCK: f32 = STOP + 62.0;
/// Le tir sur les chiffres dure le temps du « 59 » ; les nouveaux refroidissent.
const BURN: f32 = 1.0;
const COOL: f32 = 0.8;

const WHEEL: f32 = 6.0;
const WHEELS: [f32; 3] = [-22.0, -1.0, 21.0];
/// Bas du dessin au-dessus du bord de l'horloge : évite les coins arrondis.
const GROUND: f32 = 7.0;
const MARGIN: f32 = 5.0;

/// Secondes terrestres par seconde LMST.
const MARS_SECOND: f64 = 1.027_491_251_7;

/// Heure qui règle les passages à intervalle régulier.
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Base {
    /// Heure locale de l'ordinateur.
    Local,
    /// Heure LMST du rover choisi.
    Lmst,
    Utc,
}

/// Heures à un même instant : secondes Unix, et secondes depuis minuit.
#[derive(Clone, Copy, Default)]
pub struct Clocks {
    pub unix: f64,
    pub local: f64,
    pub lmst: f64,
}

impl Clocks {
    /// Secondes depuis minuit dans l'heure `base`, et leur durée en secondes terrestres.
    fn of(&self, base: Base) -> (f64, f64) {
        match base {
            Base::Local => (self.local, 1.0),
            Base::Lmst => (self.lmst, MARS_SECOND),
            Base::Utc => (self.unix.rem_euclid(86400.0), 1.0),
        }
    }
}

/// Tir quotidien à heure fixe.
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Alarm {
    pub on: bool,
    pub hour: u32,
    pub minute: u32,
    /// LMST ou UTC.
    pub base: Base,
    pub sound: bool,
}

impl Default for Alarm {
    fn default() -> Self {
        Self { on: false, hour: 12, minute: 0, base: Base::Lmst, sound: true }
    }
}

impl Alarm {
    /// Temps par rapport au tir le plus proche, négatif avant.
    fn time(&self, now: &Clocks) -> Option<f64> {
        let (secs, rate) = now.of(self.base);
        let at = f64::from(self.hour * 3600 + self.minute * 60);
        self.on.then(|| ((secs - at + 43200.0).rem_euclid(86400.0) - 43200.0) * rate)
    }
}

/// Réglages de l'animation.
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Settings {
    pub on: bool,
    /// Passages au hasard, sinon toutes les `minutes`.
    pub random: bool,
    /// De 1 à 60, comptées depuis minuit dans l'heure `base`.
    pub minutes: u32,
    pub base: Base,
    /// Bruit du laser pendant ces passages.
    pub sound: bool,
    /// Indépendante des passages.
    pub alarm: Alarm,
}

impl Default for Settings {
    fn default() -> Self {
        Self { on: true, random: true, minutes: 5, base: Base::Lmst, sound: false, alarm: Alarm::default() }
    }
}

/// Cible du laser.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Target {
    Rock,
    /// Grande heure de l'horloge.
    Time,
    /// Heure UTC, dans le coin.
    Corner,
}

/// Ce qui change à l'écran quand la minute change dans l'heure `base` ; la roche
/// si rien ne change.
fn target(base: Base, lmst_shown: bool) -> Target {
    match (base, lmst_shown) {
        (Base::Lmst, true) | (Base::Local | Base::Utc, false) => Target::Time,
        // Les minutes changent en même temps en heure locale et en UTC.
        (Base::Local | Base::Utc, true) => Target::Corner,
        (Base::Lmst, false) => Target::Rock,
    }
}

/// Bruit à lancer, avec son nombre de tirs.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Cue {
    /// Bientôt : réveille la sortie audio, en silence.
    Prepare(usize),
    Fire(usize),
}

/// Passage en cours.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Pass {
    /// Temps par rapport au tir, négatif avant.
    pub t: f32,
    pub target: Target,
    /// Bruit à lancer à cette image.
    pub cue: Option<Cue>,
}

/// Suivi des passages.
#[derive(Default)]
pub struct Passes {
    /// Prochain tir au hasard (secondes Unix).
    next: Option<f64>,
    /// Temps du passage à l'image précédente.
    last: Option<f32>,
}

impl Passes {
    /// Passage en cours ; `lmst_shown` : l'horloge affiche l'heure du rover.
    pub fn at(&mut self, settings: &Settings, now: &Clocks, lmst_shown: bool) -> Option<Pass> {
        let alarm = settings.alarm.time(now);
        // Un seul rover à la fois : l'alarme remplace les passages qui la gêneraient.
        let gap = |t: f32| alarm.map_or(f64::INFINITY, |a| (a - f64::from(t)).abs());
        let regular = self.time(settings, now);
        let ringing = alarm.map(|a| a as f32).filter(|a| (-LEAD..TAIL).contains(a));
        let current = if let Some(t) = ringing {
            // Les deux au même instant : le son de l'un ou de l'autre.
            let both = settings.sound && regular.is_some_and(|r| gap(r) < 0.5);
            Some((t, target(settings.alarm.base, lmst_shown), settings.alarm.sound || both))
        } else {
            let target = if settings.random { Target::Rock } else { target(settings.base, lmst_shown) };
            regular.filter(|&t| gap(t) > f64::from(LEAD + TAIL)).map(|t| (t, target, settings.sound))
        };
        let last = std::mem::replace(&mut self.last, current.map(|c| c.0));
        current.map(|(t, target, sound)| {
            // Première image après `at` ; trop tard, le son serait décalé.
            let reached = |at: f32| last.is_some_and(|l| l < at) && (at..at + SHOT).contains(&t);
            let shots = if target == Target::Rock { SHOTS } else { DIGIT_SHOTS };
            let cue = if !sound {
                None
            } else if reached(-BURN) {
                Some(Cue::Fire(shots))
            } else {
                reached(-BURN - WARM_UP).then_some(Cue::Prepare(shots))
            };
            Pass { t, target, cue }
        })
    }

    /// Temps par rapport au tir du passage en cours, au hasard ou à intervalle
    /// régulier, négatif avant ; `None` si aucun rover ne passe.
    fn time(&mut self, settings: &Settings, now: &Clocks) -> Option<f32> {
        if !settings.on || !settings.random {
            self.next = None;
        }
        if !settings.on {
            return None;
        }
        let t = if settings.random {
            let unix = now.unix;
            let next = *self.next.get_or_insert(unix + FIRST + f64::from(LEAD));
            let t = (unix - next) as f32;
            // Passé, ou horloge du système reculée.
            if t >= TAIL || t < -(WAIT.end as f32) - LEAD {
                self.next = Some(unix + wait(random()) + f64::from(LEAD));
                return None;
            }
            t
        } else {
            let (secs, rate) = now.of(settings.base);
            around_tick(secs, settings.minutes, rate)
        };
        (-LEAD..TAIL).contains(&t).then_some(t)
    }
}

/// Entrée en scène du rover pour l'alarme : un instant (secondes Unix) et le
/// temps entre deux alarmes.
static ALARM: Mutex<Option<(f64, f64)>> = Mutex::new(None);

/// Tient à jour l'heure de l'alarme pour `watch`.
pub fn schedule(settings: &Settings, now: &Clocks) {
    let next = settings.alarm.time(now).map(|t| {
        let (_, rate) = now.of(settings.alarm.base);
        (now.unix - t - f64::from(LEAD), 86400.0 * rate)
    });
    *ALARM.lock().unwrap() = next;
}

/// Le rover de l'alarme est-il en route, avant le tir ?
fn coming((start, period): (f64, f64), unix: f64) -> bool {
    (unix - start).rem_euclid(period) < f64::from(LEAD)
}

/// Appelle `show` quand le rover de l'alarme entre en scène. Horloge cachée,
/// egui ne dessine plus : rien d'autre ne surveillerait l'heure.
pub fn watch(show: impl Fn() + Send + 'static) {
    std::thread::spawn(move || {
        // Une fois par alarme : l'horloge peut être recachée entre-temps.
        let mut was = false;
        loop {
            std::thread::sleep(Duration::from_millis(500));
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
            let unix = now.map_or(0.0, |t| t.as_secs_f64());
            let is = ALARM.lock().unwrap().is_some_and(|alarm| coming(alarm, unix));
            if is && !was {
                show();
            }
            was = is;
        }
    });
}

/// Temps par rapport au multiple de `minutes` le plus proche du passage :
/// celui qui vient, ou celui qui vient d'avoir lieu.
fn around_tick(now: f64, minutes: u32, rate: f64) -> f32 {
    let period = f64::from(minutes.clamp(1, 60) * 60);
    let last = (now / period).floor() * period;
    let next = (last + period).min(86400.0);
    let (since, until) = (((now - last) * rate) as f32, ((next - now) * rate) as f32);
    if since < TAIL { since } else { -until }
}

/// Hasard suffisant ici, sans bibliothèque : les microsecondes de l'heure.
fn random() -> u64 {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    u64::from(now.map_or(0, |t| t.subsec_nanos()) / 1000)
}

fn wait(random: u64) -> f64 {
    (WAIT.start + random % (WAIT.end - WAIT.start)) as f64
}

/// État du passage à un instant.
#[derive(Debug, PartialEq)]
struct Pose {
    x: f32,
    /// Éclat du tir sur la roche, de 0 à 1.
    shot: f32,
    /// Visibilité du sol et de la roche, de 0 à 1.
    ground: f32,
}

fn pose(t: f32) -> Pose {
    let x = if t < -HALT {
        STOP + (t + HALT) * SPEED
    } else if t < HALT {
        STOP
    } else {
        STOP + (t - HALT) * SPEED
    };
    let shot = (t + BURN) / SHOT;
    let shot = if shot >= 0.0 && shot < SHOTS as f32 {
        // Bref éclat au début de chaque tir.
        (1.0 - shot.fract() * 2.0).max(0.0)
    } else {
        0.0
    };
    let ground = ((t + LEAD).min(TAIL - t) / 1.5).clamp(0.0, 1.0);
    Pose { x, shot, ground }
}

/// Nombre de caractères brûlés à la fin de `text` (« HH:MM:SS », ou « … HH:MM »
/// dans le coin) : les secondes, et les minutes ou les heures arrivées au bout.
fn burnt(text: &str, target: Target, t: f32) -> usize {
    let (minute, hour) = if t < 0.0 { ("59", "23") } else { ("00", "00") };
    let group = |n: usize| text.get(text.len().saturating_sub(3 * n - 1)..).and_then(|s| s.get(..2));
    let groups = match target {
        Target::Rock => return 0,
        Target::Corner if group(1) == Some(minute) => 2,
        Target::Corner => 1,
        Target::Time if group(2) != Some(minute) => 1,
        Target::Time if group(3) != Some(hour) => 2,
        Target::Time => 3,
    };
    3 * groups - 1
}

/// Couleur des chiffres visés : ils chauffent, disparaissent, puis les nouveaux
/// refroidissent.
fn heat(t: f32, normal: Color32, colors: &Theme) -> Color32 {
    let hot = colors.hot();
    let burn = 1.0 + t / BURN;
    if t >= 0.0 {
        mix(hot, normal, (t / COOL).min(1.0))
    } else if burn < 0.7 {
        mix(normal, hot, (burn / 0.7).max(0.0))
    } else {
        hot.gamma_multiply((1.0 - burn) / 0.3)
    }
}

/// Texte de l'horloge visé par le laser.
pub struct Burn {
    font: FontId,
    /// Partie brûlée, à la fin du texte ; vide hors du tir.
    end: String,
}

impl Burn {
    /// Ajoute `text` à `job`, avec la fin brûlée si `t` et `target` le demandent.
    pub fn append(
        job: &mut LayoutJob,
        text: &str,
        font: FontId,
        normal: Color32,
        pass: Option<(f32, Target)>,
        colors: &Theme,
    ) -> Self {
        let (n, color) = match pass {
            Some((t, target)) if (-BURN..COOL).contains(&t) => (burnt(text, target, t), heat(t, normal, colors)),
            _ => (0, normal),
        };
        let (start, end) = text.split_at(text.len() - n);
        job.append(start, 0.0, TextFormat::simple(font.clone(), normal));
        job.append(end, 0.0, TextFormat::simple(font.clone(), color));
        Self { font, end: end.to_string() }
    }

    /// Place des chiffres brûlés, à droite du texte affiché dans `rect`.
    pub fn place(&self, painter: &Painter, rect: Rect) -> Option<Rect> {
        if self.end.is_empty() {
            return None;
        }
        let galley = painter.layout_no_wrap(self.end.clone(), self.font.clone(), Color32::WHITE);
        Some(Rect::from_min_max(rect.right_top() - vec2(galley.size().x, 0.0), rect.right_bottom()))
    }
}

/// Hauteur du sol, légèrement bosselé.
fn terrain(x: f32) -> f32 {
    0.9 * (x * 0.071).sin() + 0.6 * (x * 0.163 + 1.0).sin()
}

pub struct Pen {
    painter: Painter,
    origin: Pos2,
    zoom: f32,
}

impl Pen {
    pub fn new(painter: &Painter, card: Rect, zoom: f32) -> Self {
        let clip = card.shrink2(vec2(MARGIN, 1.0) * zoom);
        Self {
            painter: painter.with_clip_rect(clip.intersect(painter.clip_rect())),
            origin: card.left_bottom() - vec2(0.0, GROUND * zoom),
            zoom,
        }
    }

    fn at(&self, p: (f32, f32)) -> Pos2 {
        self.origin + vec2(p.0, -p.1) * self.zoom
    }

    fn line(&self, points: &[(f32, f32)], width: f32, color: Color32) {
        let points = points.iter().map(|&p| self.at(p)).collect();
        self.painter.add(Shape::line(points, Stroke::new(width * self.zoom, color)));
    }

    /// Polygone convexe.
    fn fill(&self, points: &[(f32, f32)], color: Color32) {
        let points = points.iter().map(|&p| self.at(p)).collect();
        self.painter.add(Shape::convex_polygon(points, color, Stroke::NONE));
    }

    fn disc(&self, center: (f32, f32), radius: f32, color: Color32) {
        self.painter.circle_filled(self.at(center), radius * self.zoom, color);
    }
}

/// Sol sous les roues et assiette de la caisse.
struct Stance {
    x: f32,
    ground: [f32; 3],
    slope: f32,
    lift: f32,
}

impl Stance {
    fn new(x: f32) -> Self {
        let ground = WHEELS.map(|w| terrain(x + w));
        let slope = (ground[2] - ground[0]) / (WHEELS[2] - WHEELS[0]);
        Self { x, ground, slope, lift: (ground[0] + ground[2]) / 2.0 }
    }

    /// Point de la caisse, qui suit la pente moyenne sous les roues.
    fn body(&self, x: f32, y: f32) -> (f32, f32) {
        (self.x + x, y + self.lift + self.slope * x)
    }

    fn hub(&self, i: usize) -> (f32, f32) {
        (self.x + WHEELS[i], self.ground[i] + WHEEL)
    }
}

/// Demi-largeur et demi-hauteur de la tête, rayon de l'objectif : ChemCam, ou
/// SuperCam, plus large.
fn head(rover: RoverId) -> (f32, f32, f32) {
    match rover {
        RoverId::Curiosity => (5.0, 3.5, 2.0),
        RoverId::Perseverance => (6.5, 4.5, 2.8),
    }
}

fn lens(stance: &Stance, rover: RoverId) -> (f32, f32) {
    let (w, _, eye) = head(rover);
    stance.body(14.0 + w - eye - 0.8, 46.0)
}

/// Tir sur les chiffres placés dans `digits`, par-dessus les textes.
pub fn draw_burn(pen: &Pen, t: f32, digits: Rect, rover: RoverId, colors: &Theme) {
    let hot = colors.hot();
    let from = pen.at(lens(&Stance::new(pose(t).x), rover));
    // Le faisceau balaie les chiffres et s'éteint à l'instant où ils changent.
    let burn = (1.0 + t / BURN).clamp(0.0, 1.0);
    let hit = Pos2::new(digits.left() + burn * digits.width(), digits.center().y);
    if t < 0.0 {
        // Un éclat par tir, en même temps que le bruit.
        let power = 1.0 - 0.7 * ((t + BURN) / SHOT).fract();
        let z = pen.zoom;
        pen.painter.line_segment([from, hit], Stroke::new(3.0 * z, hot.gamma_multiply(0.25 * power)));
        pen.painter.line_segment([from, hit], Stroke::new(1.2 * z, hot.gamma_multiply(power)));
        pen.painter.circle_filled(hit, (2.0 + power) * z, hot.gamma_multiply(power));
    }
    // Étincelles, qui montent encore un peu après le tir.
    let fade = if t < 0.0 { 1.0 } else { (1.0 - t / COOL).max(0.0) };
    for k in 0..8 {
        let k = k as f32;
        let age = ((t + BURN) * 1.6 + k * 0.37).fract();
        let x = digits.left() + (k * 0.618).fract() * digits.width() * burn;
        let at = Pos2::new(x + (k * 2.4).sin() * 8.0 * age * pen.zoom, digits.center().y - 18.0 * age * pen.zoom);
        pen.painter.circle_filled(at, 0.9 * pen.zoom, hot.gamma_multiply((1.0 - age) * fade));
    }
}

/// Rover, sol et roche éventuelle, à dessiner avant les textes.
pub fn draw(pen: &Pen, t: f32, target: Target, rover: RoverId, colors: &Theme) {
    let pose = &pose(t);
    let percy = rover == RoverId::Perseverance;
    // Teintes proches du fond : l'heure reste lisible par-dessus.
    let (body, detail, soil) = (colors.shade(0.13), colors.shade(0.22), colors.shade(0.16 * pose.ground));

    // Sol et roche.
    let width = pen.painter.clip_rect().right() - pen.origin.x;
    let steps = (width / pen.zoom / 6.0).ceil() as i32;
    let line: Vec<_> = (0..=steps).map(|i| i as f32 * 6.0).map(|x| (x, terrain(x))).collect();
    pen.line(&line, 1.0, soil);
    if target == Target::Rock {
        let g = terrain(ROCK) - 0.5;
        pen.fill(&[(ROCK - 7.0, g), (ROCK - 5.0, g + 5.0), (ROCK + 1.0, g + 7.5), (ROCK + 6.0, g + 4.0), (ROCK + 8.0, g)], soil);
    }

    let stance = Stance::new(pose.x);
    let p = |x: f32, y: f32| stance.body(x, y);
    let hub = |i: usize| stance.hub(i);

    // Générateur nucléaire, à l'arrière.
    pen.fill(&[p(-37.0, 27.0), p(-27.0, 21.0), p(-23.0, 29.0), p(-33.0, 35.0)], detail);
    // Mât et antenne.
    pen.line(&[p(14.0, 28.0), p(14.0, 43.0)], 2.5, detail);
    pen.line(&[p(-12.0, 28.0), p(-12.0, 33.0)], 1.5, detail);
    pen.disc(p(-12.0, 34.5), 4.0, detail);
    // Caisse.
    pen.fill(&[p(-26.0, 17.0), p(20.0, 17.0), p(22.0, 20.0), p(22.0, 28.0), p(-26.0, 28.0)], body);
    pen.line(&[p(-26.0, 28.0), p(22.0, 28.0)], 1.5, detail);
    // Bras replié et tourelle, plus grosse sur Perseverance.
    pen.line(&[p(21.0, 23.0), p(31.0, 26.0), p(32.0, 19.0)], 2.0, detail);
    pen.disc(p(32.0, 17.0), if percy { 4.2 } else { 3.2 }, detail);
    let (w, h, eye) = head(rover);
    pen.fill(&[p(14.0 - w, 46.0 - h), p(14.0 + w, 46.0 - h), p(14.0 + w, 46.0 + h), p(14.0 - w, 46.0 + h)], detail);
    let lens = lens(&stance, rover);
    pen.disc(lens, eye, colors.background);

    // Suspension : une barre vers la roue avant, une bascule pour les deux autres.
    let bogie = p(-11.5, 13.0);
    pen.line(&[hub(2), p(12.0, 17.0), p(-2.0, 18.5), bogie], 2.0, detail);
    pen.line(&[hub(0), bogie, hub(1)], 2.0, detail);
    // Roues : elles tournent avec la distance parcourue.
    let spokes = if percy { 6 } else { 5 };
    for i in 0..3 {
        let c = hub(i);
        pen.disc(c, WHEEL, detail);
        pen.disc(c, WHEEL - 1.6, body);
        for k in 0..spokes {
            let a = k as f32 / spokes as f32 * std::f32::consts::TAU - pose.x / WHEEL;
            pen.line(&[c, (c.0 + a.cos() * (WHEEL - 1.0), c.1 + a.sin() * (WHEEL - 1.0))], 1.0, detail);
        }
    }

    if target == Target::Rock && pose.shot > 0.0 {
        let target = (ROCK - 4.0, terrain(ROCK) + 5.0);
        pen.line(&[lens, target], 1.0, colors.accent.gamma_multiply(0.7 * pose.shot));
        pen.disc(target, 1.0 + 2.5 * pose.shot, colors.accent.gamma_multiply(pose.shot));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Un passage entier, à 30 images par seconde.
    fn poses() -> Vec<Pose> {
        (0..).map(|i| -LEAD + i as f32 / 30.0).take_while(|&t| t < TAIL).map(pose).collect()
    }

    fn regular(minutes: u32, base: Base) -> Settings {
        Settings { random: false, minutes, base, ..Settings::default() }
    }

    fn unix(unix: f64) -> Clocks {
        Clocks { unix, ..Clocks::default() }
    }

    /// Même heure partout.
    fn all(secs: f64) -> Clocks {
        Clocks { unix: secs, local: secs, lmst: secs }
    }

    #[test]
    fn goes_through_the_clock() {
        let poses = poses();
        let half = 40.0; // demi-longueur, bras compris
        let width = crate::WINDOW_SIZE[0];
        assert!(poses[0].x + half < MARGIN);
        assert!(poses.last().unwrap().x - half > width - MARGIN);
        assert!(poses.windows(2).all(|p| (0.0..1.0).contains(&(p[1].x - p[0].x))));
        // Le sol apparaît et disparaît en fondu.
        assert!(poses[0].ground < 0.05 && poses.last().unwrap().ground < 0.05);
        // Même toutes les minutes, un passage finit avant le suivant.
        assert!(LEAD + TAIL < 40.0);
    }

    #[test]
    fn shoots_only_when_stopped() {
        let poses = poses();
        assert!(poses.iter().filter(|p| p.shot > 0.0).all(|p| p.x == STOP));
        let shots = poses.windows(2).filter(|p| p[0].shot == 0.0 && p[1].shot > 0.0).count();
        assert_eq!(shots, SHOTS);
        assert!(BURN < HALT && COOL < HALT);
        assert!((DIGIT_SHOTS as f32 * SHOT - BURN).abs() < 1e-6);
        assert!(BURN + WARM_UP < HALT && WARM_UP < DIGIT_SHOTS as f32 * SHOT);
    }

    #[test]
    fn random_passes() {
        for r in [0, 1, 239, 240, 999_999] {
            assert!((180.0..420.0).contains(&wait(r)));
        }
        let (mut passes, settings) = (Passes::default(), Settings::default());
        // Une journée, à quatre images par seconde.
        let shown: Vec<bool> =
            (0..345_600).map(|i| passes.time(&settings, &unix(1e9 + f64::from(i) / 4.0)).is_some()).collect();
        let count = shown.windows(2).filter(|w| !w[0] && w[1]).count();
        assert!((190..430).contains(&count), "{count}");
        // Arrêtée, ou l'horloge du système recule.
        assert_eq!(passes.time(&Settings { on: false, ..settings }, &unix(1e9)), None);
        passes.next = Some(2e9);
        passes.time(&settings, &unix(1e9));
        assert!(passes.next.unwrap() < 1e9 + 500.0);
    }

    #[test]
    fn regular_passes_shoot_on_time() {
        let mut passes = Passes::default();
        let mut at = |minutes, base, secs: f64| passes.time(&regular(minutes, base), &all(secs));
        // 12:05:00 : tir ; avant, le temps qui reste.
        let noon5 = 12.0 * 3600.0 + 300.0;
        assert_eq!(at(5, Base::Local, noon5), Some(0.0));
        assert_eq!(at(5, Base::Local, noon5 - 1.0), Some(-1.0));
        assert_eq!(at(5, Base::Local, noon5 + 1.0), Some(1.0));
        assert_eq!(at(5, Base::Local, noon5 + 60.0), None);
        assert_eq!(at(60, Base::Local, noon5), None);
        assert_eq!(at(60, Base::Local, 13.0 * 3600.0), Some(0.0));
        // Une seconde LMST dure un peu plus d'une seconde terrestre.
        let t = at(5, Base::Lmst, noon5 - 1.0).unwrap();
        assert!((t + 1.0275).abs() < 0.001, "{t}");
        // Minuit, même si la période ne divise pas la journée.
        assert_eq!(at(7, Base::Local, 86399.0), Some(-1.0));
        assert_eq!(at(7, Base::Local, 1.0), Some(1.0));
        // Toutes les minutes : un passage par minute.
        let shown: Vec<bool> = (0..14400).map(|i| at(1, Base::Local, f64::from(i) / 4.0).is_some()).collect();
        assert_eq!(shown.windows(2).filter(|w| !w[0] && w[1]).count(), 60);
    }

    #[test]
    fn target_is_what_changes() {
        assert_eq!(target(Base::Lmst, true), Target::Time);
        assert_eq!(target(Base::Lmst, false), Target::Rock);
        assert_eq!(target(Base::Local, true), Target::Corner);
        assert_eq!(target(Base::Utc, true), Target::Corner);
        assert_eq!(target(Base::Utc, false), Target::Time);
    }

    fn alarm(hour: u32, minute: u32, base: Base) -> Alarm {
        Alarm { on: true, hour, minute, base, sound: true }
    }

    #[test]
    fn alarm_shoots_once_a_day_on_time() {
        // Sans les autres passages.
        let settings = Settings { on: false, alarm: alarm(14, 30, Base::Utc), ..Settings::default() };
        let mut passes = Passes::default();
        let at = 14.5 * 3600.0;
        let mut t = |secs| passes.at(&settings, &all(secs), false).map(|p| p.t);
        assert_eq!((t(at), t(at - 1.0), t(at + 86400.0), t(at + 3600.0)), (Some(0.0), Some(-1.0), Some(0.0), None));
        // Juste avant et après minuit.
        let night = alarm(0, 0, Base::Lmst);
        assert!((night.time(&all(86399.0)).unwrap() + MARS_SECOND).abs() < 1e-6);
        assert!((night.time(&all(1.0)).unwrap() - MARS_SECOND).abs() < 1e-6);
        assert_eq!(Alarm { on: false, ..night }.time(&all(1.0)), None);
    }

    /// Bruits entendus de `from` à `to`, à 30 images par seconde.
    fn heard(settings: &Settings, from: f64, to: f64) -> Vec<(f64, usize)> {
        let mut passes = Passes::default();
        let frames = ((to - from) * 30.0) as u32;
        (0..frames)
            .map(|i| from + f64::from(i) / 30.0)
            .filter_map(|t| match passes.at(settings, &all(t), true)?.cue? {
                Cue::Fire(shots) => Some((t, shots)),
                Cue::Prepare(_) => None,
            })
            .collect()
    }

    #[test]
    fn sound_starts_with_the_laser() {
        let noon = 43200.0;
        let quiet = regular(5, Base::Local);
        assert_eq!(heard(&quiet, noon - 60.0, noon + 600.0), []);
        let loud = Settings { sound: true, ..quiet };
        let sounds = heard(&loud, noon - 60.0, noon + 590.0);
        assert_eq!(sounds.len(), 2);
        for ((t, shots), tick) in sounds.iter().zip([noon, noon + 300.0]) {
            assert!((0.0..0.04).contains(&(t - (tick - 1.0))) && *shots == DIGIT_SHOTS);
        }
        // Au hasard : la roche, avec tous les tirs.
        let random = Settings { sound: true, ..Settings::default() };
        assert_eq!(heard(&random, noon, noon + 60.0).iter().map(|s| s.1).collect::<Vec<_>>(), [SHOTS]);
    }

    #[test]
    fn alarm_and_passes_have_their_own_sound() {
        let noon = 43200.0;
        let at = |settings: Settings| heard(&settings, noon - 90.0, noon + 390.0).len();
        let both = Settings { alarm: alarm(12, 0, Base::Utc), ..regular(5, Base::Local) };
        let silent = Alarm { sound: false, ..both.alarm };
        assert_eq!(at(both), 1); // alarme seule
        assert_eq!(at(Settings { sound: true, ..both }), 2); // et 12:05, une fois chacun
        assert_eq!(at(Settings { sound: true, alarm: silent, ..both }), 2);
        assert_eq!(at(Settings { alarm: silent, ..both }), 0);
    }

    /// Une alarme qui tombe pendant un passage le remplace : le rover ne saute pas.
    #[test]
    fn only_one_rover_at_a_time() {
        let noon = 43200.0;
        // L'heure LMST a ici 20 s d'avance.
        let settings = Settings { alarm: alarm(12, 0, Base::Lmst), ..regular(1, Base::Local) };
        let mut passes = Passes::default();
        let mut starts = 0;
        let mut last: Option<f32> = None;
        for i in 0..7200 {
            let secs = noon - 120.0 + f64::from(i) / 30.0;
            let now = Clocks { lmst: secs + 20.0, ..all(secs) };
            let t = passes.at(&settings, &now, true).map(|p| p.t);
            if let (Some(a), Some(b)) = (last, t) {
                assert!((0.0..0.1).contains(&(b - a)), "{a} {b}");
            }
            starts += u32::from(last.is_none() && t.is_some());
            last = t;
        }
        // Quatre passages, à −120, −60, 60 et 120 s, et l’alarme à la place de celui de midi.
        assert_eq!(starts, 5);
    }

    #[test]
    fn hidden_clock_wakes_for_the_alarm() {
        let settings = Settings { alarm: alarm(12, 0, Base::Utc), ..Settings::default() };
        schedule(&settings, &all(3600.0));
        let next = ALARM.lock().unwrap().unwrap();
        for day in [0.0, 86400.0, 5.0 * 86400.0] {
            let noon = 43200.0 + day;
            assert!(!coming(next, noon - f64::from(LEAD) - 1.0));
            assert!(coming(next, noon - f64::from(LEAD) + 1.0) && coming(next, noon - 1.0));
            assert!(!coming(next, noon + 1.0));
        }
        schedule(&Settings::default(), &all(3600.0));
        assert!(ALARM.lock().unwrap().is_none());
    }

    #[test]
    fn burns_the_digits_that_roll_over() {
        let end = |text: &'static str, target, t| &text[text.len() - burnt(text, target, t)..];
        assert_eq!(end("12:34:59", Target::Time, -0.5), "59");
        assert_eq!(end("12:35:00", Target::Time, 0.1), "00");
        assert_eq!(end("12:59:59", Target::Time, -0.5), "59:59");
        assert_eq!(end("13:00:00", Target::Time, 0.1), "00:00");
        assert_eq!(end("23:59:59", Target::Time, -0.5), "23:59:59");
        assert_eq!(end("00:00:00", Target::Time, 0.1), "00:00:00");
        assert_eq!(end("UTC 12:34", Target::Corner, -0.5), "34");
        assert_eq!(end("UTC 12:59", Target::Corner, -0.5), "12:59");
        assert_eq!(end("UTC 13:00", Target::Corner, 0.1), "13:00");
        assert_eq!(end("12:34:59", Target::Rock, -0.5), "");
    }

    /// Les vieux chiffres ont disparu quand les nouveaux arrivent.
    #[test]
    fn digits_burn_out_exactly_on_the_change() {
        let colors = Theme::new(crate::theme::DEFAULT_BACKGROUND);
        let normal = colors.time;
        assert_eq!(heat(-BURN, normal, &colors), normal);
        assert_eq!(heat(-BURN * 0.3, normal, &colors).a(), 255);
        assert!(heat(-0.01, normal, &colors).a() < 20);
        assert_eq!(heat(0.0, normal, &colors), colors.hot());
        assert_eq!(heat(COOL, normal, &colors), normal);
    }
}
