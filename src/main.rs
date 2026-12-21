//! Mars Clock — widget bureau affichant l'heure LMST (Local Mean Solar Time)
//! des rovers Curiosity (Gale) et Perseverance (Jezero).
//!
//! Algorithme : Mars24 (NASA GISS, Allison & McEwen 2000).
//!   MSD = (JD_TT - 2451549.5) / 1.0274912517 + 44796.0 - 0.0009626
//!   LMST = frac(MSD + λ_est/360) * 24 h
//! Sol n = floor(MSD_local) - floor(MSD_local à l'atterrissage).

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui;
use egui::{Align, Color32, FontId, Layout, Margin, RichText, Rounding, Stroke};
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
    pub site: &'static str,
    /// Longitude planétocentrique Est du site d'atterrissage (degrés).
    pub lon_east: f64,
    /// Instant d'atterrissage (SCET), secondes Unix UTC.
    pub landing_unix: f64,
}

/// Curiosity (MSL) — Gale, atterrissage 2012-08-06 05:17:57 UTC.
pub static CURIOSITY: RoverData = RoverData {
    name: "Curiosity",
    site: "Cratère Gale",
    lon_east: 137.4417,
    landing_unix: 1_344_230_277.0,
};

/// Perseverance (Mars 2020) — Jezero, atterrissage 2021-02-18 20:55:34 UTC.
pub static PERSEVERANCE: RoverData = RoverData {
    name: "Perseverance",
    site: "Cratère Jezero",
    lon_east: 77.450_88,
    landing_unix: 1_613_681_734.0,
};

pub struct MarsTime {
    pub sol: i64,
    /// Heure LMST en heures martiennes décimales [0, 24).
    pub lmst_hours: f64,
    /// Coordinated Mars Time (heure au méridien zéro), heures décimales.
    pub mtc_hours: f64,
}

pub fn mars_time(unix: f64, rover: &RoverData) -> MarsTime {
    let m = msd(unix);
    let local = m + rover.lon_east / 360.0;
    let local_landing = msd(rover.landing_unix) + rover.lon_east / 360.0;
    MarsTime {
        sol: local.floor() as i64 - local_landing.floor() as i64,
        lmst_hours: local.rem_euclid(1.0) * 24.0,
        mtc_hours: m.rem_euclid(1.0) * 24.0,
    }
}

fn fmt_hms(hours: f64) -> String {
    let total = (hours * 3600.0) as i64;
    format!("{:02}:{:02}:{:02}", total / 3600, (total / 60) % 60, total % 60)
}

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
}

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct MarsClockApp {
    rover: RoverId,
    always_on_top: bool,
    show_time_primary: bool, // Mode: true pour Heure LMST, false pour Numéro SOL
}

impl Default for MarsClockApp {
    fn default() -> Self {
        Self {
            rover: RoverId::Curiosity,
            always_on_top: true,
            show_time_primary: true, // Par défaut : afficher l'heure en priorité
        }
    }
}

impl MarsClockApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        cc.egui_ctx.set_visuals(egui::Visuals::dark());
        cc.storage
            .and_then(|s| eframe::get_value(s, eframe::APP_KEY))
            .unwrap_or_default()
    }
}

const ACCENT: Color32 = Color32::from_rgb(232, 125, 62); // orange martien
const DIM: Color32 = Color32::from_rgb(154, 134, 125);
const FAINT: Color32 = Color32::from_rgb(110, 95, 88);

impl eframe::App for MarsClockApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0] // coins transparents autour de la carte arrondie
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, eframe::APP_KEY, self);
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let unix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs_f64();
        let rd = self.rover.data();
        let mt = mars_time(unix, rd);
        let utc = chrono::Utc::now();

        let card = egui::Frame::none()
            .fill(Color32::from_rgb(24, 17, 14))
            .rounding(Rounding::same(16.0))
            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(92, 54, 38)))
            .inner_margin(Margin::symmetric(16.0, 12.0));

        egui::CentralPanel::default().frame(card).show(ctx, |ui| {
            // Fond interactif : déplacement de la fenêtre + menu contextuel.
            let bg = ui.interact(
                ui.max_rect(),
                egui::Id::new("window-drag"),
                egui::Sense::click_and_drag(),
            );
            if bg.drag_started() {
                ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }
            bg.context_menu(|ui| {
                ui.label(RichText::new("Rover").small().color(DIM));
                if ui
                    .radio_value(&mut self.rover, RoverId::Curiosity, "Curiosity — Gale")
                    .clicked()
                    || ui
                        .radio_value(
                            &mut self.rover,
                            RoverId::Perseverance,
                            "Perseverance — Jezero",
                        )
                        .clicked()
                {
                    ui.close_menu();
                }
                ui.separator();
                if ui
                    .checkbox(&mut self.always_on_top, "Toujours au premier plan")
                    .clicked()
                {
                    let level = if self.always_on_top {
                        egui::WindowLevel::AlwaysOnTop
                    } else {
                        egui::WindowLevel::Normal
                    };
                    ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(level));
                    ui.close_menu();
                }
                ui.separator();
                // Nouveau : Toggle de l'affichage primaire (SOL vs Heure)
                if ui
                    .radio_value(&mut self.show_time_primary, true, "Afficher l'Heure LMST en priorité")
                    .clicked()
                    || ui
                        .radio_value(
                            &mut self.show_time_primary,
                            false,
                            "Afficher le Numéro SOL en priorité",
                        )
                        .clicked()
                {
                    ui.close_menu();
                }
                ui.separator();
                if ui.button("Quitter").clicked() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });

            // En-tête : pastille Mars + nom du rover | SOL à droite.
            ui.horizontal(|ui| {
                let (dot, _) =
                    ui.allocate_exact_size(egui::vec2(12.0, 12.0), egui::Sense::hover());
                ui.painter().circle_filled(dot.center(), 4.5, ACCENT);
                ui.label(
                    RichText::new(rd.name)
                        .color(Color32::from_rgb(235, 220, 210))
                        .size(15.0)
                        .strong(),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if self.show_time_primary {
                        // Mode LMST: Affiche uniquement SOL pour garder la structure simple.
                        ui.label(
                            RichText::new(format!("SOL {}", mt.sol))
                                .color(ACCENT)
                                .size(14.0)
                                .strong(),
                        );
                    } else {
                        // Mode SOL: Affiche SOL et LMST (horloge secondaire).
                        ui.label(
                            RichText::new(format!("SOL {}", mt.sol))
                                .color(ACCENT)
                                .size(14.0)
                                .strong(),
                        );
                        ui.label(
                            RichText::new(format!(" | LMST {}", fmt_hm(mt.lmst_hours)))
                                .color(DIM)
                                .size(10.5),
                        );
                    }
                });
            });

            ui.add_space(2.0);

            // Heure LMST ou Numéro SOL, grand format.
            ui.vertical_centered(|ui| {
                if self.show_time_primary {
                    // Afficher l'heure LMST
                    ui.label(
                        RichText::new(fmt_hms(mt.lmst_hours))
                            .font(FontId::monospace(40.0))
                            .color(Color32::from_rgb(245, 230, 220)),
                    );
                    ui.label(RichText::new("LMST — heure solaire moyenne locale").size(10.5).color(DIM));
                } else {
                    // Afficher le Numéro SOL
                    ui.label(
                        RichText::new(format!("{}", mt.sol)) // Afficher uniquement le nombre
                            .font(FontId::monospace(28.0))
                            .color(Color32::from_rgb(245, 230, 220)),
                    );
                    ui.label(RichText::new("Numéro Sol (SOL) Marsien").size(10.5).color(DIM));
                }
            });

            ui.add_space(6.0);

            // Pied : site, MTC, heure Terre.
            ui.horizontal(|ui| {
                ui.label(RichText::new(rd.site).size(10.5).color(FAINT));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!("MTC {}  ·  UTC {}",
                            fmt_hm(mt.mtc_hours),
                            utc.format("%H:%M")
                        ))
                        .size(10.5)
                        .color(FAINT),
                    );
                });
            });
        });

        // Horloge à la seconde : rafraîchissement 4x/s suffit.
        ctx.request_repaint_after(Duration::from_millis(250));
    }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([270.0, 132.0])
            .with_decorations(false)
            .with_transparent(true)
            .with_resizable(false)
            .with_window_level(egui::WindowLevel::AlwaysOnTop),
        persist_window: true,
        ..Default::default()
    };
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
        let c = mars_time(t, &CURIOSITY);
        assert_eq!(c.sol, 5110);
        assert_eq!(fmt_hm(c.lmst_hours), "00:41");
        assert_eq!(fmt_hm(c.mtc_hours), "15:31");

        let p = mars_time(t, &PERSEVERANCE);
        assert_eq!(p.sol, 2074);
        assert_eq!(fmt_hm(p.lmst_hours), "20:41");
    }

    /// À l'atterrissage, chaque mission définit le sol 0.
    #[test]
    fn landing_sols() {
        let c = mars_time(CURIOSITY.landing_unix, &CURIOSITY);
        assert_eq!(c.sol, 0);
        assert_eq!(fmt_hms(c.lmst_hours), "15:03:16"); // ~15:03 LMST documenté

        let p = mars_time(PERSEVERANCE.landing_unix, &PERSEVERANCE);
        assert_eq!(p.sol, 0);
        assert_eq!(fmt_hms(p.lmst_hours), "16:04:52");
    }

    /// Un sol dure 24 h 39 min 35 s terrestres : l'horloge LMST doit avancer
    /// d'exactement 24 h martiennes sur cette durée.
    #[test]
    fn sol_duration() {
        let t0 = unix(2026, 1, 1, 0, 0, 0);
        let sol_s = 88_775.244;
        let a = mars_time(t0, &CURIOSITY);
        let b = mars_time(t0 + sol_s, &CURIOSITY);
        assert_eq!(b.sol, a.sol + 1);
        assert!((b.lmst_hours - a.lmst_hours).abs() < 0.0001);
    }
}