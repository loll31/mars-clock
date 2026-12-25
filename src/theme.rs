//! Couleurs de l'horloge, déduites de la couleur de fond choisie.

use eframe::egui::{Color32, Stroke, Visuals};

pub const ACCENT: Color32 = Color32::from_rgb(232, 125, 62); // orange martien
pub const DIM: Color32 = Color32::from_rgb(154, 134, 125);

pub const DEFAULT_BACKGROUND: [u8; 3] = [24, 17, 14];

const ERROR_LIGHT: Color32 = Color32::from_rgb(255, 120, 110);

/// Fonds proposés dans la palette.
pub const PRESETS: [[u8; 3]; 16] = [
    DEFAULT_BACKGROUND,
    [0, 0, 0],
    [45, 45, 48],
    [92, 96, 102],
    [16, 28, 48],
    [24, 62, 110],
    [14, 58, 62],
    [24, 60, 36],
    [72, 24, 20],
    [128, 52, 28],
    [58, 28, 78],
    [104, 30, 66],
    [255, 255, 255],
    [244, 232, 214],
    [214, 228, 240],
    [246, 205, 168],
];

pub struct Theme {
    pub background: Color32,
    pub border: Color32,
    pub title: Color32,
    pub dim: Color32,
    pub faint: Color32,
    pub accent: Color32,
    pub time: Color32,
    pub error: Color32,
}

impl Theme {
    pub fn new(rgb: [u8; 3]) -> Self {
        let background = color(rgb);
        if rgb == DEFAULT_BACKGROUND {
            return Self {
                background,
                border: Color32::from_rgb(92, 54, 38),
                title: Color32::from_rgb(235, 220, 210),
                dim: DIM,
                faint: Color32::from_rgb(110, 95, 88),
                accent: ACCENT,
                time: Color32::from_rgb(245, 230, 220),
                error: ERROR_LIGHT,
            };
        }
        // Texte clair ou foncé, selon ce qui se lit le mieux sur ce fond.
        let light = Color32::from_rgb(250, 240, 232);
        let dark = Color32::from_rgb(20, 14, 12);
        let text = if contrast(light, background) >= contrast(dark, background) {
            light
        } else {
            dark
        };
        let accent = [ACCENT, Color32::from_rgb(150, 62, 18)]
            .into_iter()
            .find(|&c| contrast(c, background) >= 3.0)
            .unwrap_or(text);
        Self {
            background,
            border: mix(background, text, 0.25),
            title: text,
            dim: mix(background, text, 0.8),
            faint: mix(background, text, 0.7),
            accent,
            time: text,
            error: [ERROR_LIGHT, Color32::from_rgb(150, 0, 0)]
                .into_iter()
                .find(|&c| contrast(c, background) >= 4.0)
                .unwrap_or(text),
        }
    }

    /// Fond légèrement teinté vers la couleur du texte, de 0 à 1.
    pub fn shade(&self, t: f32) -> Color32 {
        mix(self.background, self.time, t)
    }

    /// Chiffres chauffés par le laser : orange clair, ou rouge sur fond clair.
    pub fn hot(&self) -> Color32 {
        let (light, dark) = (Color32::from_rgb(255, 176, 64), Color32::from_rgb(200, 30, 0));
        if contrast(light, self.background) >= contrast(dark, self.background) { light } else { dark }
    }

    /// Champs, boutons et listes d'une fenêtre aux couleurs de l'horloge.
    pub fn visuals(&self) -> Visuals {
        let mut v = Visuals::dark();
        let fill = |t| self.shade(t);
        v.panel_fill = self.background;
        v.window_fill = self.background;
        v.window_stroke = Stroke::new(1.0_f32, self.border);
        v.extreme_bg_color = fill(0.08);
        v.error_fg_color = self.error;
        v.text_cursor.stroke.color = self.accent;
        // Sélection : fond discret, texte inchangé.
        v.selection.bg_fill = fill(0.25);
        v.selection.stroke = Stroke::new(1.0_f32, self.time);
        let w = &mut v.widgets;
        for (state, t) in [
            (&mut w.noninteractive, 0.0),
            (&mut w.inactive, 0.14),
            (&mut w.hovered, 0.22),
            (&mut w.active, 0.3),
            (&mut w.open, 0.14),
        ] {
            state.bg_fill = fill(t);
            state.weak_bg_fill = fill(t);
            state.fg_stroke.color = self.time;
            state.bg_stroke.color = self.border;
        }
        w.noninteractive.fg_stroke.color = self.dim;
        v
    }
}

pub fn color([r, g, b]: [u8; 3]) -> Color32 {
    Color32::from_rgb(r, g, b)
}

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

/// Rapport de contraste WCAG (1 à 21).
fn contrast(a: Color32, b: Color32) -> f32 {
    let lum = |c: Color32| {
        let l = |v: u8| {
            let v = v as f32 / 255.0;
            if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * l(c.r()) + 0.7152 * l(c.g()) + 0.0722 * l(c.b())
    };
    let (a, b) = (lum(a), lum(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Heure et étiquette lisibles sur n'importe quel fond.
    #[test]
    fn text_is_readable_on_any_background() {
        let steps = (0..=255).step_by(15).map(|v| v as u8);
        for r in steps.clone() {
            for g in steps.clone() {
                for b in steps.clone() {
                    let t = Theme::new([r, g, b]);
                    assert!(contrast(t.time, t.background) >= 4.0, "{r},{g},{b}");
                    assert!(contrast(t.accent, t.background) >= 3.0, "{r},{g},{b}");
                    assert!(contrast(t.faint, t.background) >= 2.0, "{r},{g},{b}");
                    assert!(contrast(t.error, t.background) >= 4.0, "{r},{g},{b}");
                    // Champs, boutons et sélection des fenêtres.
                    let v = t.visuals();
                    for fill in [v.extreme_bg_color, v.widgets.inactive.bg_fill, v.selection.bg_fill] {
                        assert!(contrast(t.time, fill) >= 2.5, "{r},{g},{b}");
                    }
                }
            }
        }
    }
}
