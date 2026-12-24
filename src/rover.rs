//! Petit rover qui traverse de temps en temps le fond de l'horloge, derrière les
//! textes : il arrive, s'arrête, analyse une roche au laser (ChemCam ou
//! SuperCam), puis repart.
//!
//! Les distances sont en points, à zoom 1 ; x part du bord gauche de l'horloge,
//! y monte depuis le sol.

use crate::theme::Theme;
use crate::RoverId;
use eframe::egui::{vec2, Color32, Painter, Pos2, Rect, Shape, Stroke};
use std::time::{Duration, Instant};

/// Premier passage, peu après le lancement.
const FIRST: Duration = Duration::from_secs(8);
/// Attente entre deux passages, tirée au hasard entre ces bornes.
const WAIT: std::ops::Range<u64> = 180..420;
/// Temps entre deux images pendant un passage.
pub const FRAME: Duration = Duration::from_millis(33);

/// Points par seconde.
const SPEED: f32 = 22.0;
/// Le rover entre et sort entièrement caché.
const START: f32 = -45.0;
const STOP: f32 = 165.0;
const END: f32 = 390.0;
/// Durée de l'arrêt devant la roche, en secondes.
const PAUSE: f32 = 5.0;
/// Tirs laser : début après l'arrêt, durée et nombre.
const SHOTS_AFTER: f32 = 1.2;
const SHOT: f32 = 0.5;
const SHOTS: usize = 5;
const ROCK: f32 = STOP + 62.0;

const WHEEL: f32 = 6.0;
const WHEELS: [f32; 3] = [-22.0, -1.0, 21.0];
/// Bas du dessin au-dessus du bord de l'horloge : évite les coins arrondis.
const GROUND: f32 = 7.0;
const MARGIN: f32 = 5.0;

/// Passages du rover.
pub struct Passes {
    next: Instant,
    /// Début du passage en cours et rover qui passe.
    current: Option<(Instant, RoverId)>,
}

impl Default for Passes {
    fn default() -> Self {
        Self { next: Instant::now() + FIRST, current: None }
    }
}

impl Passes {
    /// Dessine le passage en cours dans la carte ; `true` s'il y en a un.
    pub fn paint(&mut self, painter: &Painter, card: Rect, zoom: f32, rover: RoverId, colors: &Theme) -> bool {
        let now = Instant::now();
        if self.current.is_none() && now >= self.next {
            self.current = Some((now, rover));
        }
        let Some((start, shown)) = self.current else { return false };
        // Un autre rover choisi pendant le passage : il s'en va.
        let pose = pose((now - start).as_secs_f32()).filter(|_| shown == rover);
        let Some(pose) = pose else {
            self.current = None;
            self.next = now + wait(random());
            return false;
        };
        let clip = card.shrink2(vec2(MARGIN, 1.0) * zoom);
        let pen = Pen {
            painter: painter.with_clip_rect(clip.intersect(painter.clip_rect())),
            origin: card.left_bottom() - vec2(0.0, GROUND * zoom),
            zoom,
        };
        draw(&pen, &pose, rover, colors);
        true
    }
}

/// Hasard suffisant ici, sans bibliothèque : les nanosecondes de l'heure.
fn random() -> u64 {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    u64::from(now.map_or(0, |t| t.subsec_nanos()) / 1000)
}

fn wait(random: u64) -> Duration {
    Duration::from_secs(WAIT.start + random % (WAIT.end - WAIT.start))
}

/// État du passage à un instant.
#[derive(Debug, PartialEq)]
struct Pose {
    x: f32,
    /// Éclat du tir laser en cours, de 0 à 1.
    laser: f32,
    /// Visibilité du sol et de la roche, de 0 à 1.
    ground: f32,
}

/// `None` une fois le rover sorti.
fn pose(t: f32) -> Option<Pose> {
    let arrive = (STOP - START) / SPEED;
    let leave = arrive + PAUSE;
    let end = leave + (END - STOP) / SPEED;
    if t >= end {
        return None;
    }
    let x = if t < arrive {
        START + t * SPEED
    } else if t < leave {
        STOP
    } else {
        STOP + (t - leave) * SPEED
    };
    let shot = (t - arrive - SHOTS_AFTER) / SHOT;
    let laser = if shot >= 0.0 && shot < SHOTS as f32 {
        // Bref éclat au début de chaque tir.
        (1.0 - shot.fract() * 2.0).max(0.0)
    } else {
        0.0
    };
    let ground = (t.min(end - t) / 1.5).clamp(0.0, 1.0);
    Some(Pose { x, laser, ground })
}

/// Hauteur du sol, légèrement bosselé.
fn terrain(x: f32) -> f32 {
    0.9 * (x * 0.071).sin() + 0.6 * (x * 0.163 + 1.0).sin()
}

struct Pen {
    painter: Painter,
    origin: Pos2,
    zoom: f32,
}

impl Pen {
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

fn draw(pen: &Pen, pose: &Pose, rover: RoverId, colors: &Theme) {
    let percy = rover == RoverId::Perseverance;
    // Teintes proches du fond : l'heure reste lisible par-dessus.
    let (body, detail, soil) = (colors.shade(0.13), colors.shade(0.22), colors.shade(0.16 * pose.ground));

    // Sol et roche.
    let width = pen.painter.clip_rect().right() - pen.origin.x;
    let steps = (width / pen.zoom / 6.0).ceil() as i32;
    let line: Vec<_> = (0..=steps).map(|i| i as f32 * 6.0).map(|x| (x, terrain(x))).collect();
    pen.line(&line, 1.0, soil);
    let g = terrain(ROCK) - 0.5;
    pen.fill(&[(ROCK - 7.0, g), (ROCK - 5.0, g + 5.0), (ROCK + 1.0, g + 7.5), (ROCK + 6.0, g + 4.0), (ROCK + 8.0, g)], soil);

    // Caisse : suit la pente moyenne sous les roues.
    let ground = WHEELS.map(|w| terrain(pose.x + w));
    let slope = (ground[2] - ground[0]) / (WHEELS[2] - WHEELS[0]);
    let lift = (ground[0] + ground[2]) / 2.0;
    let p = |x: f32, y: f32| (pose.x + x, y + lift + slope * x);
    let hub = |i: usize| (pose.x + WHEELS[i], ground[i] + WHEEL);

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
    // Tête : ChemCam, ou SuperCam, plus large.
    let (w, h, eye) = if percy { (6.5, 4.5, 2.8) } else { (5.0, 3.5, 2.0) };
    pen.fill(&[p(14.0 - w, 46.0 - h), p(14.0 + w, 46.0 - h), p(14.0 + w, 46.0 + h), p(14.0 - w, 46.0 + h)], detail);
    let lens = p(14.0 + w - eye - 0.8, 46.0);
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

    if pose.laser > 0.0 {
        let target = (ROCK - 4.0, terrain(ROCK) + 5.0);
        pen.line(&[lens, target], 1.0, colors.accent.gamma_multiply(0.7 * pose.laser));
        pen.disc(target, 1.0 + 2.5 * pose.laser, colors.accent.gamma_multiply(pose.laser));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Un passage entier, à 30 images par seconde.
    fn poses() -> Vec<Pose> {
        (0..).map_while(|i| pose(i as f32 / 30.0)).collect()
    }

    #[test]
    fn goes_through_the_clock() {
        let poses = poses();
        let half = 40.0; // demi-longueur, bras compris
        let width = crate::WINDOW_SIZE[0];
        assert!(poses[0].x + half < MARGIN);
        assert!(poses.last().unwrap().x - half > width - MARGIN);
        assert!(poses.windows(2).all(|p| (0.0..1.0).contains(&(p[1].x - p[0].x))));
        let secs = poses.len() as f32 / 30.0;
        assert!((15.0..35.0).contains(&secs), "{secs}");
        // Sol et roche apparaissent et disparaissent en fondu.
        assert!(poses[0].ground < 0.05 && poses.last().unwrap().ground < 0.05);
    }

    #[test]
    fn shoots_only_when_stopped() {
        let poses = poses();
        assert!(poses.iter().filter(|p| p.laser > 0.0).all(|p| p.x == STOP));
        let shots = poses.windows(2).filter(|p| p[0].laser == 0.0 && p[1].laser > 0.0).count();
        assert_eq!(shots, SHOTS);
    }

    #[test]
    fn waits_between_passes() {
        for r in [0, 1, 239, 240, 999_999] {
            assert!(WAIT.contains(&wait(r).as_secs()));
        }
    }
}
