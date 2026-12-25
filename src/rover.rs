//! Petit rover qui traverse de temps en temps le fond de l'horloge, derrière les
//! textes : il arrive, s'arrête, tire au laser (ChemCam ou SuperCam), puis repart.
//!
//! Il brûle les chiffres qui changent : le « 59 » disparaît sous le tir juste avant
//! « 00 ». Si aucun ne change à cet instant, il analyse une roche. L'alarme fait de
//! même une fois par jour, à l'heure choisie, ou toutes les heures, puis continue
//! sur la roche.
//!
//! Un seul rover à la fois. Priorité : alarme du jour, alarme horaire, passages ; ce
//! qui gênerait plus important que soi n'a pas lieu.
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
/// Le tir attend ensuite la prochaine minute LMST.
const WAIT: std::ops::Range<u64> = 180..360;
/// Temps entre deux images pendant un passage.
pub const FRAME: Duration = Duration::from_millis(33);

/// Points par seconde.
const SPEED: f32 = 22.0;
/// Le rover entre et sort entièrement caché.
const START: f32 = -45.0;
const STOP: f32 = 215.0;
const END: f32 = 390.0;
/// Durée de l'arrêt avant le tir, et autant après (davantage pour l'alarme).
const HALT: f32 = 2.5;
/// Durée d'un passage avant et après le tir.
const LEAD: f32 = HALT + (STOP - START) / SPEED;
const TAIL: f32 = HALT + LEAVE;
/// Temps pour sortir de l'horloge.
const LEAVE: f32 = (END - STOP) / SPEED;
/// Horloge vide avant et après le passage d'une alarme.
const CLEAR: f32 = 1.0;

/// Cadence des tirs : trois par seconde, comme SuperCam dans l'enregistrement.
const SHOT: f32 = 1.0 / 3.0;
/// Fin du tir sur la roche ; tous les tirs commencent à `-BURN`, et ceux sur les
/// chiffres finissent quand ils changent.
const ROCK_END: f32 = 1.0;
/// Avance pour réveiller la sortie audio : le premier démarrage prend parfois 2 s.
const WARM_UP: f32 = 4.0;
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

    /// Les mêmes heures à un autre instant.
    fn moved_to(&self, unix: f64) -> Self {
        let secs = unix - self.unix;
        Self {
            unix,
            local: (self.local + secs).rem_euclid(86400.0),
            lmst: (self.lmst + secs / MARS_SECOND).rem_euclid(86400.0),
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
    /// Durée du tir en secondes, de 1 à 60.
    pub seconds: u32,
    /// Niveau du bruit, de 0 (muet) à 100.
    pub volume: u32,
}

impl Default for Alarm {
    fn default() -> Self {
        Self { on: false, hour: 12, minute: 0, base: Base::Lmst, seconds: 15, volume: 100 }
    }
}

/// Tir au début de chaque heure, pendant `HOURLY` secondes.
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Hourly {
    pub on: bool,
    /// LMST ou UTC.
    pub base: Base,
    /// Niveau du bruit, de 0 (muet) à 100.
    pub volume: u32,
}

const HOURLY: u32 = 3;

impl Default for Hourly {
    fn default() -> Self {
        Self { on: false, base: Base::Lmst, volume: 100 }
    }
}

/// Une alarme, autour d'un instant donné.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Ring {
    /// Temps par rapport au tir le plus proche, négatif avant.
    t: f64,
    base: Base,
    seconds: u32,
    volume: u32,
    hourly: bool,
}

impl Ring {
    /// Fin du tir, par rapport au changement de minute.
    fn until(&self) -> f32 {
        self.seconds.clamp(1, 60) as f32 - BURN
    }

    /// Départ du rover.
    fn hold(&self) -> f32 {
        HALT.max(self.until() + 1.0)
    }

    /// Fin du passage.
    fn end(&self) -> f32 {
        self.hold() + LEAVE
    }

    /// Un passage dont le tir est à `t` et qui dure jusqu'à `end` laisse-t-il la
    /// place à celui-ci ?
    fn spares(&self, t: f64, end: f32) -> bool {
        let gap = (self.t - t) as f32; // instant de l'autre tir, moins celui de l'alarme
        gap + end + CLEAR < -LEAD || gap - LEAD - CLEAR > self.end()
    }

    fn running(&self) -> bool {
        (-LEAD..self.end()).contains(&(self.t as f32))
    }
}

/// Écart, en secondes terrestres, au multiple de `period` le plus proche après `at`.
fn nearest(now: &Clocks, base: Base, at: f64, period: f64) -> f64 {
    let (secs, rate) = now.of(base);
    ((secs - at + period / 2.0).rem_euclid(period) - period / 2.0) * rate
}

impl Alarm {
    fn ring(&self, now: &Clocks) -> Option<Ring> {
        let at = f64::from(self.hour * 3600 + self.minute * 60);
        let &Self { base, seconds, volume, .. } = self;
        let t = nearest(now, base, at, 86400.0);
        self.on.then_some(Ring { t, base, seconds, volume, hourly: false })
    }
}

impl Hourly {
    fn ring(&self, now: &Clocks) -> Option<Ring> {
        let &Self { base, volume, .. } = self;
        let t = nearest(now, base, 0.0, 3600.0);
        self.on.then_some(Ring { t, base, seconds: HOURLY, volume, hourly: true })
    }
}

/// Réglages de l'animation.
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Settings {
    pub on: bool,
    /// Passages au hasard, calés sur une minute LMST ; sinon toutes les `minutes`.
    pub random: bool,
    /// De 1 à 60, comptées depuis minuit dans l'heure `base`.
    pub minutes: u32,
    pub base: Base,
    /// Niveau du bruit pendant ces passages, de 0 (muet) à 100.
    pub volume: u32,
    /// Indépendante des passages.
    pub alarm: Alarm,
    pub hourly: Hourly,
}

impl Settings {
    /// Alarmes qui ont lieu, autour de `now` : celle du jour empêche l'alarme horaire
    /// qui la gênerait.
    fn rings(&self, now: &Clocks) -> [Option<Ring>; 2] {
        let daily = self.alarm.ring(now);
        let hourly = self.hourly.ring(now).filter(|h| daily.is_none_or(|d| d.spares(h.t, h.end())));
        [daily, hourly]
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self { on: true, random: true, minutes: 10, base: Base::Local, volume: 0, alarm: Alarm::default(), hourly: Hourly::default() }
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

/// Bruit à lancer.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Cue {
    /// Bientôt : réveille la sortie audio, en silence.
    Prepare { shots: usize },
    Fire { shots: usize, volume: u32 },
    /// Le passage a disparu (réglages, vue) : plus rien à entendre.
    Stop,
}

/// Passage en cours.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Pass {
    /// Temps par rapport au changement de minute, négatif avant.
    t: f32,
    target: Target,
    /// Fin du tir.
    until: f32,
    /// Départ du rover.
    hold: f32,
    /// Une roche est posée au sol.
    rock: bool,
}

impl Pass {
    fn regular(t: f32, target: Target) -> Self {
        let rock = target == Target::Rock;
        Self { t, target, until: if rock { ROCK_END } else { 0.0 }, hold: HALT, rock }
    }

    /// `cut` : instant où l'alarme a été arrêtée ; le rover repart aussitôt.
    fn alarm(alarm: &Ring, target: Target, cut: Option<f32>) -> Self {
        let t = alarm.t as f32;
        let rock = target == Target::Rock || alarm.until() > 0.0;
        let cut = cut.unwrap_or(f32::INFINITY);
        Self { t, target, until: alarm.until().min(cut), hold: alarm.hold().min(cut.max(-HALT)), rock }
    }

    fn end(&self) -> f32 {
        self.hold + LEAVE
    }

    /// Nombre de tirs qui restent : tous, sauf si l'application a pris du retard.
    fn shots(&self) -> usize {
        ((self.until - self.t.max(-BURN)) / SHOT).round().max(0.0) as usize
    }

    /// Passage pendant lequel les chiffres `target` brûlent ou refroidissent.
    pub fn burning(self, target: Target) -> Option<f32> {
        let lit = self.t < self.until || self.until >= 0.0;
        (self.target == target && lit).then_some(self.t)
    }
}

/// Suivi des passages.
#[derive(Default)]
pub struct Passes {
    /// Prochain tir au hasard (secondes Unix).
    next: Option<f64>,
    /// Temps du passage à l'image précédente.
    last: Option<f32>,
    /// Le passage en cours est celui de l'alarme.
    ringing: bool,
    /// Instant où l'alarme en cours a été arrêtée.
    cut: Option<f32>,
}

impl Passes {
    /// Passage en cours et bruit à lancer ; `lmst_shown` : l'horloge affiche
    /// l'heure du rover.
    pub fn at(&mut self, settings: &Settings, now: &Clocks, lmst_shown: bool) -> (Option<Pass>, Option<Cue>) {
        let rings = settings.rings(now);
        let regular = self.time(settings, now);
        // Même arrêtée avant la fin, une alarme garde sa place jusqu'au bout.
        let running = rings.into_iter().flatten().find(Ring::running);
        if running.is_none() {
            self.cut = None;
        }
        let ringing = running
            .map(|ring| Pass::alarm(&ring, target(ring.base, lmst_shown), self.cut))
            .filter(|pass| pass.t < pass.end());
        self.ringing = ringing.is_some();
        let (pass, volume) = if let Some(ring) = running {
            // Plusieurs tirs au même instant : le bruit le plus fort.
            let same = |t: f64| (t - ring.t).abs() < 0.5;
            let regular = regular.filter(|&t| same(t.into())).map(|_| settings.volume);
            let hourly = settings.hourly.ring(now).filter(|h| same(h.t)).map(|h| h.volume);
            (ringing, ring.volume.max(regular.unwrap_or(0)).max(hourly.unwrap_or(0)))
        } else {
            let base = if settings.random { Base::Lmst } else { settings.base };
            let regular = regular.filter(|&t| rings.iter().flatten().all(|ring| ring.spares(t.into(), TAIL)));
            (regular.map(|t| Pass::regular(t, target(base, lmst_shown))), settings.volume)
        };

        let last = std::mem::replace(&mut self.last, pass.map(|p| p.t));
        let Some(p) = pass else { return (None, last.map(|_| Cue::Stop)) };
        // Première image après `at`.
        let reached = |at: f32| last.is_some_and(|l| l < at) && p.t >= at;
        let cue = if volume == 0 || self.cut.is_some() {
            None
        } else if reached(-BURN) && p.shots() > 0 {
            Some(Cue::Fire { shots: p.shots(), volume })
        } else {
            reached(-BURN - WARM_UP).then_some(Cue::Prepare { shots: p.shots() })
        };
        (pass, cue)
    }

    /// Arrête l'alarme en cours : plus de tir, et le rover reprend sa route.
    /// `false` si aucune alarme n'est en cours.
    pub fn silence(&mut self) -> bool {
        if self.ringing && self.cut.is_none() {
            self.cut = self.last;
        }
        self.ringing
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
            // Le prochain changement de minute LMST après `wait` secondes.
            let after = |wait: f64| {
                let next = unix + wait + f64::from(LEAD);
                next + 60.0 * MARS_SECOND + minute_offset(next, now)
            };
            let next = *self.next.get_or_insert_with(|| after(FIRST));
            let t = (unix - next) as f32;
            // Passé, ou horloge du système reculée.
            if t >= TAIL || t < -(WAIT.end as f32) - LEAD - 62.0 {
                self.next = Some(after(wait(random())));
                return None;
            }
            // L'heure LMST change avec le rover et la longitude choisis.
            let off = minute_offset(next, now);
            let near = if off < -30.0 * MARS_SECOND { off + 60.0 * MARS_SECOND } else { off };
            self.next = Some(next + near);
            (unix - next - near) as f32
        } else {
            let (secs, rate) = now.of(settings.base);
            around_tick(secs, settings.minutes, rate)
        };
        (-LEAD..TAIL).contains(&t).then_some(t)
    }
}

/// Réglages et heures de la dernière image, pour `watch`.
static LATEST: Mutex<Option<(Settings, Clocks)>> = Mutex::new(None);

pub fn remember(settings: &Settings, now: &Clocks) {
    *LATEST.lock().unwrap() = Some((*settings, *now));
}

/// Alarme dont le rover est en route, avant le tir ; `true` si elle est horaire.
fn coming(settings: &Settings, now: &Clocks) -> Option<bool> {
    let rings = settings.rings(now).into_iter().flatten();
    rings.filter(|ring| (-LEAD..0.0).contains(&(ring.t as f32))).map(|ring| ring.hourly).next()
}

/// Appelle `show` quand le rover d'une alarme entre en scène, avec `true` si elle
/// est horaire. Horloge cachée, egui ne dessine plus : rien d'autre ne
/// surveillerait l'heure.
pub fn watch(show: impl Fn(bool) + Send + 'static) {
    std::thread::spawn(move || {
        // Une fois par alarme : l'horloge peut être recachée entre-temps.
        let mut was = None;
        loop {
            std::thread::sleep(Duration::from_millis(500));
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
            let unix = now.map_or(0.0, |t| t.as_secs_f64());
            let latest = *LATEST.lock().unwrap();
            let is = latest.and_then(|(settings, clocks)| coming(&settings, &clocks.moved_to(unix)));
            if let Some(hourly) = is.filter(|_| was != is) {
                show(hourly);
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

/// Temps entre l'instant `unix` et le changement de minute LMST qui le précède,
/// négatif.
fn minute_offset(unix: f64, now: &Clocks) -> f64 {
    let lmst = now.lmst + (unix - now.unix) / MARS_SECOND;
    -lmst.rem_euclid(60.0) * MARS_SECOND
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

fn pose(pass: &Pass) -> Pose {
    let t = pass.t;
    let x = if t < -HALT {
        STOP + (t + HALT) * SPEED
    } else if t < pass.hold {
        STOP
    } else {
        STOP + (t - pass.hold) * SPEED
    };
    // La roche seule, ou une fois les chiffres brûlés.
    let from = if pass.target == Target::Rock { -BURN } else { 0.0 };
    let shot = if t >= from && t < pass.until {
        // Bref éclat au début de chaque tir.
        (1.0 - ((t + BURN) / SHOT).fract() * 2.0).max(0.0)
    } else {
        0.0
    };
    let ground = ((t + LEAD).min(pass.end() - t) / 1.5).clamp(0.0, 1.0);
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
    /// Ajoute `text` à `job`, avec la fin brûlée si le laser vise `target`.
    pub fn append(
        job: &mut LayoutJob,
        text: &str,
        font: FontId,
        normal: Color32,
        target: Target,
        pass: Option<Pass>,
        colors: &Theme,
    ) -> Self {
        let (n, color) = match pass.and_then(|p| p.burning(target)) {
            Some(t) if (-BURN..COOL).contains(&t) => (burnt(text, target, t), heat(t, normal, colors)),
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
pub fn draw_burn(pen: &Pen, pass: &Pass, digits: Rect, rover: RoverId, colors: &Theme) {
    let hot = colors.hot();
    let t = pass.t;
    let from = pen.at(lens(&Stance::new(pose(pass).x), rover));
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
pub fn draw(pen: &Pen, pass: &Pass, rover: RoverId, colors: &Theme) {
    let pose = &pose(pass);
    let percy = rover == RoverId::Perseverance;
    // Teintes proches du fond : l'heure reste lisible par-dessus.
    let (body, detail, soil) = (colors.shade(0.13), colors.shade(0.22), colors.shade(0.16 * pose.ground));

    // Sol et roche.
    let width = pen.painter.clip_rect().right() - pen.origin.x;
    let steps = (width / pen.zoom / 6.0).ceil() as i32;
    let line: Vec<_> = (0..=steps).map(|i| i as f32 * 6.0).map(|x| (x, terrain(x))).collect();
    pen.line(&line, 1.0, soil);
    if pass.rock {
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

    if pose.shot > 0.0 {
        let target = (ROCK - 4.0, terrain(ROCK) + 5.0);
        pen.line(&[lens, target], 1.0, colors.accent.gamma_multiply(0.7 * pose.shot));
        pen.disc(target, 1.0 + 2.5 * pose.shot, colors.accent.gamma_multiply(pose.shot));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Un passage entier, à 30 images par seconde.
    fn poses(pass: impl Fn(f32) -> Pass) -> Vec<Pose> {
        (0..).map(|i| pass(-LEAD + i as f32 / 30.0)).take_while(|p| p.t < p.end()).map(|p| pose(&p)).collect()
    }

    fn rock(t: f32) -> Pass {
        Pass::regular(t, Target::Rock)
    }

    fn flashes(poses: &[Pose]) -> usize {
        poses.windows(2).filter(|p| p[0].shot == 0.0 && p[1].shot > 0.0).count()
    }

    fn regular(minutes: u32, base: Base) -> Settings {
        Settings { random: false, minutes, base, ..Settings::default() }
    }

    fn unix(unix: f64) -> Clocks {
        Clocks { unix, local: 0.0, lmst: (unix / MARS_SECOND).rem_euclid(86400.0) }
    }

    /// Même heure partout.
    fn all(secs: f64) -> Clocks {
        Clocks { unix: secs, local: secs, lmst: secs }
    }

    #[test]
    fn goes_through_the_clock() {
        let poses = poses(rock);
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
        let poses = poses(rock);
        assert!(poses.iter().filter(|p| p.shot > 0.0).all(|p| p.x == STOP));
        assert_eq!((flashes(&poses), rock(-BURN).shots()), (6, 6));
        assert_eq!(Pass::regular(-2.0, Target::Time).shots(), 3);
        assert!(BURN < HALT && COOL < HALT);
        assert!(BURN + WARM_UP < LEAD);
    }

    #[test]
    fn random_passes() {
        for r in [0, 1, 239, 240, 999_999] {
            assert!((180.0..360.0).contains(&wait(r)));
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
        Alarm { on: true, hour, minute, base, seconds: 1, volume: 100 }
    }

    #[test]
    fn alarm_shoots_once_a_day_on_time() {
        // Sans les autres passages.
        let settings = Settings { on: false, alarm: alarm(14, 30, Base::Utc), ..Settings::default() };
        let mut passes = Passes::default();
        let at = 14.5 * 3600.0;
        let mut t = |secs| passes.at(&settings, &all(secs), false).0.map(|p| p.t);
        assert_eq!((t(at), t(at - 1.0), t(at + 86400.0), t(at + 3600.0)), (Some(0.0), Some(-1.0), Some(0.0), None));
        // Juste avant et après minuit.
        let night = alarm(0, 0, Base::Lmst);
        assert!((night.ring(&all(86399.0)).unwrap().t + MARS_SECOND).abs() < 1e-6);
        assert!((night.ring(&all(1.0)).unwrap().t - MARS_SECOND).abs() < 1e-6);
        assert_eq!(Alarm { on: false, ..night }.ring(&all(1.0)), None);
    }

    /// Bruits entendus de `from` à `to`, à 30 images par seconde : début, tirs, niveau.
    fn heard(settings: &Settings, from: f64, to: f64) -> Vec<(f64, usize, u32)> {
        let mut passes = Passes::default();
        let frames = ((to - from) * 30.0) as u32;
        (0..frames)
            .map(|i| from + f64::from(i) / 30.0)
            .filter_map(|t| match passes.at(settings, &all(t), true).1? {
                Cue::Fire { shots, volume } => Some((t, shots, volume)),
                _ => None,
            })
            .collect()
    }

    const NOON: f64 = 43200.0;

    #[test]
    fn sound_starts_with_the_laser() {
        let quiet = regular(5, Base::Local);
        assert_eq!(heard(&quiet, NOON - 60.0, NOON + 600.0), []);
        let loud = Settings { volume: 40, ..quiet };
        let sounds = heard(&loud, NOON - 60.0, NOON + 590.0);
        assert_eq!(sounds.len(), 2);
        for ((t, shots, volume), tick) in sounds.iter().zip([NOON, NOON + 300.0]) {
            assert!((0.0..0.04).contains(&(t - (tick - 1.0))) && (*shots, *volume) == (3, 40));
        }
    }

    /// Au hasard, le tir tombe quand même sur un changement de minute LMST.
    #[test]
    fn random_passes_shoot_on_the_lmst_minute() {
        let settings = Settings { volume: 100, ..Settings::default() };
        let mut passes = Passes::default();
        let mut shots = Vec::new();
        for i in 0..36_000 {
            let secs = f64::from(i) / 10.0;
            let now = Clocks { unix: 1e9 + secs, local: 0.0, lmst: 1000.0 + secs / MARS_SECOND };
            if let (Some(pass), Some(Cue::Fire { .. })) = passes.at(&settings, &now, true) {
                assert_eq!(pass.target, Target::Time);
                let left = 60.0 - now.lmst % 60.0;
                assert!((left * MARS_SECOND + f64::from(pass.t)).abs() < 0.01, "{left} {}", pass.t);
                shots.push(secs);
            }
        }
        assert!((8.0..85.0).contains(&shots[0]), "{shots:?}");
        // Entre deux tirs : l'attente, le passage et au plus une minute.
        assert!(shots.windows(2).all(|w| (200.0..450.0).contains(&(w[1] - w[0]))), "{shots:?}");
        assert!(shots.len() >= 8);
    }

    #[test]
    fn alarm_and_passes_have_their_own_volume() {
        let at = |settings: Settings| -> Vec<u32> {
            heard(&settings, NOON - 90.0, NOON + 390.0).iter().map(|s| s.2).collect()
        };
        let both = Settings { alarm: alarm(12, 0, Base::Utc), ..regular(5, Base::Local) };
        let silent = Alarm { volume: 0, ..both.alarm };
        assert_eq!(at(both), [100]); // alarme seule
        assert_eq!(at(Settings { volume: 30, ..both }), [100, 30]); // et 12:05, une fois chacun
        assert_eq!(at(Settings { volume: 30, alarm: silent, ..both }), [30, 30]);
        assert!(at(Settings { alarm: silent, ..both }).is_empty());
    }

    #[test]
    fn alarm_lasts_as_long_as_asked() {
        for seconds in [1, 15, 60] {
            let alarm = Alarm { seconds, ..alarm(12, 0, Base::Lmst) };
            let settings = Settings { on: false, alarm, ..Settings::default() };
            assert_eq!(heard(&settings, NOON - 20.0, NOON + 90.0)[0].1, 3 * seconds as usize);
            // Sur la roche, dès que les chiffres ont changé.
            let poses = poses(|t| {
                let ring = Ring { t: t.into(), ..alarm.ring(&all(NOON)).unwrap() };
                Pass::alarm(&ring, Target::Time, None)
            });
            assert_eq!(flashes(&poses), 3 * (seconds as usize - 1));
            assert!(poses.iter().filter(|p| p.shot > 0.0).all(|p| p.x == STOP));
        }
    }

    /// Un clic arrête le tir et le bruit ; le rover repart de là où il est.
    #[test]
    fn click_silences_the_alarm() {
        let settings = Settings {
            alarm: Alarm { seconds: 15, ..alarm(12, 0, Base::Utc) },
            ..regular(1, Base::Local)
        };
        for click in [-10.0, -0.5, 5.0] {
            let mut passes = Passes::default();
            let (mut last, mut stopped, mut fired) = (None::<Pose>, None, false);
            // Jusqu’à l’arrivée du passage de 12:01.
            for i in 0..1950 {
                let t = -20.0 + f64::from(i) / 30.0;
                let (pass, cue) = passes.at(&settings, &all(NOON + t), true);
                fired |= matches!(cue, Some(Cue::Fire { .. }));
                if let Some(p) = pass {
                    let pose = pose(&p);
                    if let Some(last) = &last {
                        assert!((0.0..1.0).contains(&(pose.x - last.x)), "{click} {t}");
                    }
                    if t > click + 0.1 {
                        assert!(pose.shot == 0.0 && (t < -2.0 || pose.x > STOP - 1.0));
                        assert!(p.t < -BURN || p.t > COOL || click > 0.0 || p.burning(Target::Time).is_none());
                    }
                    last = Some(pose);
                } else if last.is_some() && stopped.is_none() {
                    stopped = Some(t);
                }
                if t >= click && t < click + 0.03 {
                    assert!(passes.silence());
                }
                if t > 30.0 {
                    assert!(!passes.silence());
                }
            }
            // Sorti sans attendre la fin prévue, et il ne revient pas.
            let expected = click.max(-f64::from(HALT)) + f64::from(LEAVE);
            assert!((stopped.unwrap() - expected).abs() < 0.1, "{click} {stopped:?}");
            assert_eq!(fired, click > -1.0);
            assert_eq!(last.unwrap().x.round(), END);
        }
    }

    /// Application bloquée au moment du tir : l'alarme s'entend quand même.
    #[test]
    fn late_alarm_is_still_heard() {
        let settings = Settings { alarm: Alarm { seconds: 15, ..alarm(12, 0, Base::Utc) }, ..Settings::default() };
        let mut passes = Passes::default();
        passes.at(&settings, &all(NOON - 2.0), true);
        let (_, cue) = passes.at(&settings, &all(NOON + 4.0), true);
        assert_eq!(cue, Some(Cue::Fire { shots: 30, volume: 100 }));
        assert_eq!(passes.at(&settings, &all(NOON + 4.1), true).1, None);
    }

    #[test]
    fn sound_stops_with_the_pass() {
        let on = Settings { alarm: alarm(12, 0, Base::Utc), ..Settings::default() };
        let mut passes = Passes::default();
        assert!(passes.at(&on, &all(NOON), true).0.is_some());
        let off = Settings { on: false, ..Settings::default() };
        assert_eq!(passes.at(&off, &all(NOON), true), (None, Some(Cue::Stop)));
        assert_eq!(passes.at(&off, &all(NOON), true), (None, None));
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
            let t = passes.at(&settings, &now, true).0.map(|p| p.t);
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
        let seen = all(3600.0); // dernière image avant de cacher l'horloge
        let at = |settings: &Settings, unix| coming(settings, &seen.moved_to(unix));
        for day in [0.0, 86400.0, 5.0 * 86400.0] {
            let noon = NOON + day;
            assert_eq!(at(&settings, noon - f64::from(LEAD) - 1.0), None);
            assert_eq!(at(&settings, noon - f64::from(LEAD) + 1.0), Some(false));
            assert_eq!((at(&settings, noon - 1.0), at(&settings, noon + 1.0)), (Some(false), None));
        }
        // À midi, l'alarme du jour remplace l'alarme horaire.
        let both = Settings { hourly: hourly(Base::Utc), ..settings };
        assert_eq!((at(&both, NOON - 1.0), at(&both, NOON + 3599.0)), (Some(false), Some(true)));
        assert_eq!(at(&Settings::default(), NOON - 1.0), None);
        // L'heure LMST avance moins vite.
        let moved = seen.moved_to(3600.0 + 60.0 * MARS_SECOND);
        assert!((moved.lmst - 3660.0).abs() < 1e-6 && (moved.local - 3660.0 * 1.0).abs() < 2.0);
    }

    fn hourly(base: Base) -> Hourly {
        Hourly { on: true, base, volume: 70 }
    }

    #[test]
    fn hourly_alarm_lasts_three_seconds() {
        let settings = Settings { on: false, hourly: hourly(Base::Utc), ..Settings::default() };
        let sounds = heard(&settings, NOON - 60.0, NOON + 3.0 * 3600.0 - 60.0);
        assert_eq!(sounds.iter().map(|s| (s.1, s.2)).collect::<Vec<_>>(), [(9, 70); 3]);
        for (i, (t, ..)) in sounds.iter().enumerate() {
            assert!((0.0..0.04).contains(&(t - (NOON + 3600.0 * i as f64 - 1.0))));
        }
        // L'alarme du jour au même instant : une seule, avec sa durée.
        let both = Settings { alarm: Alarm { seconds: 15, ..alarm(12, 0, Base::Utc) }, ..settings };
        assert_eq!(heard(&both, NOON - 60.0, NOON + 60.0).iter().map(|s| (s.1, s.2)).collect::<Vec<_>>(), [(45, 100)]);
    }

    /// Alarmes et passages, tous activés, avec tous les décalages entre LMST et UTC :
    /// chaque alarme passe en entier, sur une horloge vide avant et après.
    #[test]
    fn nothing_gets_in_the_way_of_an_alarm() {
        for case in 0..240 {
            let shift = f64::from(case) * 5.0; // LMST − UTC
            let (one, other) = if case % 2 == 0 { (Base::Utc, Base::Lmst) } else { (Base::Lmst, Base::Utc) };
            let settings = Settings {
                on: true,
                random: case % 3 == 0,
                minutes: 1,
                base: if case % 4 < 2 { Base::Local } else { Base::Lmst },
                volume: 10,
                alarm: Alarm { seconds: 1 + case % 60, ..alarm(12, 5 * (case % 3), one) },
                hourly: hourly(other),
            };
            let start = Clocks { unix: NOON - 200.0, local: NOON - 200.0, lmst: NOON - 200.0 + shift };
            let mut passes = Passes::default();
            // Passages : premier et dernier instant, et alarme (`true`) ou non.
            let mut seen: Vec<(f64, f64, bool)> = Vec::new();
            let mut last: Option<f32> = None;
            let mut expected = Vec::new();
            for i in 0..12_000 {
                let secs = f64::from(i) / 10.0;
                let now = start.moved_to(start.unix + secs);
                let pass = passes.at(&settings, &now, true).0;
                if let Some(ring) = settings.rings(&now).into_iter().flatten().find(Ring::running) {
                    assert!(passes.ringing && (pass.unwrap().t - ring.t as f32).abs() < 1e-3);
                    let shot = secs - ring.t;
                    if expected.last().is_none_or(|e: &f64| (e - shot).abs() > 1.0) {
                        expected.push(shot);
                    }
                }
                match (pass, last) {
                    (Some(p), Some(before)) => {
                        assert!((0.0..0.2).contains(&(p.t - before)), "{case} {secs}: {before} {}", p.t);
                        let current = seen.last_mut().unwrap();
                        assert_eq!(current.2, passes.ringing);
                        current.1 = secs;
                    }
                    (Some(_), None) => seen.push((secs, secs, passes.ringing)),
                    _ => {}
                }
                last = pass.map(|p| p.t);
            }
            assert_eq!(seen.iter().filter(|s| s.2).count(), expected.len(), "{case}");
            assert!(!expected.is_empty() || shift > 900.0, "{case}");
            // Au moins une seconde vide autour des alarmes.
            for w in seen.windows(2).filter(|w| w[0].2 || w[1].2) {
                assert!(w[1].0 - w[0].1 >= 0.9, "{case} {w:?}");
            }
        }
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
