//! Fenêtre de conversion entre l'heure LMST d'un rover et l'heure sur Terre :
//! modifier un côté calcule l'autre.

use crate::i18n::tr;
use crate::settings::dialog;
use crate::theme::Theme;
use crate::{doy_week_label, utc_offset_label, window, MarsClockApp, RoverData, RoverId, EARTH_SITES};
use chrono::{DateTime, Local, NaiveDate, NaiveDateTime, NaiveTime, Offset, TimeZone, Utc};
use eframe::egui::{self, Key, RichText, ViewportCommand};

const SIZE: [f32; 2] = [430.0, 265.0];

/// Fuseau de l'heure terrestre.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Zone {
    /// Celui de l'ordinateur.
    Computer,
    /// Centre de la mission (indice dans `EARTH_SITES`).
    Site(usize),
    Utc,
}

impl Zone {
    const ALL: [Zone; 5] = [Zone::Computer, Zone::Site(0), Zone::Site(1), Zone::Site(2), Zone::Utc];

    fn label(self) -> String {
        match self {
            Zone::Computer => tr().convert_computer.to_string(),
            Zone::Site(n) => format!("{} ({})", EARTH_SITES[n].code, EARTH_SITES[n].city),
            Zone::Utc => "UTC".to_string(),
        }
    }

    /// Date et heure locales, avec le décalage UTC en secondes.
    fn local(self, unix: i64) -> Option<(NaiveDateTime, i32)> {
        fn parts<T: TimeZone>(t: DateTime<T>) -> (NaiveDateTime, i32) {
            (t.naive_local(), t.offset().fix().local_minus_utc())
        }
        let utc = DateTime::<Utc>::from_timestamp(unix, 0)?;
        Some(match self {
            Zone::Computer => parts(utc.with_timezone(&Local)),
            Zone::Site(n) => parts(utc.with_timezone(&EARTH_SITES[n].tz)),
            Zone::Utc => parts(utc),
        })
    }

    /// Instant de l'heure locale : le premier des deux au passage à l'heure
    /// d'hiver, aucun pour l'heure sautée au passage à l'heure d'été.
    fn unix(self, local: NaiveDateTime) -> Option<i64> {
        match self {
            Zone::Computer => Local.from_local_datetime(&local).earliest().map(|t| t.timestamp()),
            Zone::Site(n) => {
                EARTH_SITES[n].tz.from_local_datetime(&local).earliest().map(|t| t.timestamp())
            }
            Zone::Utc => Some(local.and_utc().timestamp()),
        }
    }
}

/// Sol et heure LMST arrondie à la seconde (martienne).
fn to_mars(unix: f64, rover: &RoverData, lon: f64) -> (i64, u32) {
    let total = (crate::mission_sols(unix, rover, lon) * 86400.0).round() as i64;
    (total.div_euclid(86400), total.rem_euclid(86400) as u32)
}

fn hms(secs: u32) -> String {
    format!("{:02}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60)
}

/// « HH:MM » ou « HH:MM:SS », en secondes.
fn parse_time(s: &str) -> Option<u32> {
    let parts: Vec<u32> = s.trim().split(':').map(|p| p.trim().parse().ok()).collect::<Option<_>>()?;
    let (h, m, s) = match parts[..] {
        [h, m] => (h, m, 0),
        [h, m, s] => (h, m, s),
        _ => return None,
    };
    (h < 24 && m < 60 && s < 60).then_some(h * 3600 + m * 60 + s)
}

fn parse_sol(s: &str) -> Option<i64> {
    s.trim().parse().ok().filter(|n: &i64| n.abs() < 1_000_000)
}

fn parse_local(date: &str, time: &str) -> Option<NaiveDateTime> {
    let date = NaiveDate::parse_from_str(date.trim(), "%Y-%m-%d").ok()?;
    Some(date.and_time(NaiveTime::from_num_seconds_from_midnight_opt(parse_time(time)?, 0)?))
}

pub struct State {
    rover: RoverId,
    zone: Zone,
    /// Longitude du calcul affiché.
    lon: f64,
    /// Instant converti ; les champs en sont le texte, ou l'inverse.
    unix: f64,
    sol: String,
    lmst: String,
    date: String,
    time: String,
    /// Le dernier champ modifié n'est pas une heure valable.
    invalid: bool,
    /// Images à attendre avant de prendre le focus.
    focus_in: u8,
}

impl State {
    fn new(rover: RoverId, lon: f64, unix: f64) -> Self {
        let mut st = Self {
            rover,
            zone: Zone::Computer,
            lon,
            unix: 0.0,
            sol: String::new(),
            lmst: String::new(),
            date: String::new(),
            time: String::new(),
            invalid: false,
            focus_in: 2,
        };
        st.set_instant(unix);
        st
    }

    fn set_instant(&mut self, unix: f64) {
        self.unix = unix;
        self.write_mars();
        self.write_earth();
    }

    fn write_mars(&mut self) {
        let (sol, secs) = to_mars(self.unix, self.rover.data(), self.lon);
        self.sol = sol.to_string();
        self.lmst = hms(secs);
        self.invalid = false;
    }

    fn write_earth(&mut self) {
        if let Some((local, _)) = self.zone.local(self.unix.round() as i64) {
            self.date = local.format("%Y-%m-%d").to_string();
            self.time = local.format("%H:%M:%S").to_string();
        }
        self.invalid = false;
    }

    /// Sol ou LMST modifié : calcule l'heure sur Terre.
    fn mars_edited(&mut self) {
        match (parse_sol(&self.sol), parse_time(&self.lmst)) {
            (Some(sol), Some(secs)) => {
                let sols = sol as f64 + f64::from(secs) / 86400.0;
                self.unix = crate::mission_unix(sols, self.rover.data(), self.lon);
                self.write_earth();
            }
            _ => self.invalid = true,
        }
    }

    /// Date ou heure terrestre modifiée : calcule l'heure du rover.
    fn earth_edited(&mut self) {
        match parse_local(&self.date, &self.time).and_then(|t| self.zone.unix(t)) {
            Some(unix) => {
                self.unix = unix as f64;
                self.write_mars();
            }
            None => self.invalid = true,
        }
    }
}

fn viewport_id() -> egui::ViewportId {
    egui::ViewportId::from_hash_of("convert")
}

fn now() -> f64 {
    Utc::now().timestamp_millis() as f64 / 1000.0
}

impl MarsClockApp {
    pub fn open_convert(&mut self) {
        match &mut self.convert {
            Some(st) => st.focus_in = 2,
            None => self.convert = Some(State::new(self.rover, self.longitude(self.rover), now())),
        }
    }

    pub fn show_convert(&mut self, ctx: &egui::Context) {
        // Horloge cachée, egui ne dessine plus : la fenêtre se ferme avec elle.
        if !window::is_wanted() {
            self.convert = None;
        }
        let Some(mut st) = self.convert.take() else { return };
        // Rover choisi dans la fenêtre, ou longitude changée dans les réglages :
        // l'instant reste le même.
        let lon = self.longitude(st.rover);
        if lon != st.lon {
            st.lon = lon;
            st.write_mars();
            st.write_earth();
        }

        // Mêmes couleurs que l'horloge.
        let colors = Theme::new(self.background);
        let builder = dialog(&crate::settings::own_title(tr().convert), SIZE, self.window_level());
        let close = ctx.show_viewport_immediate(viewport_id(), builder, |ctx, _| {
            let close = egui::CentralPanel::default()
                .frame(egui::Frame::none().fill(colors.background).inner_margin(18.0))
                .show(ctx, |ui| contents(ui, &mut st, &colors))
                .inner;
            close || ctx.input(|i| i.viewport().close_requested() || i.key_pressed(Key::Escape))
        });
        if st.focus_in > 0 {
            st.focus_in -= 1;
            if st.focus_in == 0 {
                ctx.send_viewport_cmd_to(viewport_id(), ViewportCommand::Focus);
            }
        }
        // Un autre rover a pu être choisi : recalcul à l'image suivante.
        ctx.request_repaint();
        if !close {
            self.convert = Some(st);
        }
    }
}

/// Contenu de la fenêtre ; `true` pour fermer.
fn contents(ui: &mut egui::Ui, st: &mut State, colors: &Theme) -> bool {
    let tx = tr();
    let visuals = colors.visuals();
    *ui.visuals_mut() = visuals.clone();
    // Hauteur des champs, pour y centrer les textes voisins.
    ui.spacing_mut().interact_size.y = 24.0;
    let field = |ui: &mut egui::Ui, text: &mut String, width: f32| {
        let edit = egui::TextEdit::singleline(text)
            .font(egui::FontId::monospace(16.0))
            .desired_width(width);
        ui.add(edit).changed()
    };

    ui.horizontal(|ui| {
        for r in RoverId::ALL {
            ui.radio_value(&mut st.rover, r, r.data().name);
            ui.add_space(12.0);
        }
    });

    ui.add_space(12.0);
    ui.label(RichText::new(tx.convert_mars).color(colors.accent));
    ui.add_space(2.0);
    ui.horizontal(|ui| {
        ui.label("Sol");
        let mut edited = field(ui, &mut st.sol, 62.0);
        ui.add_space(8.0);
        edited |= field(ui, &mut st.lmst, 84.0);
        ui.label("LMST");
        if edited {
            st.mars_edited();
        }
    });

    ui.add_space(12.0);
    ui.label(RichText::new(tx.earth_time).color(colors.accent));
    ui.add_space(2.0);
    ui.horizontal(|ui| {
        let mut edited = field(ui, &mut st.date, 100.0);
        edited |= field(ui, &mut st.time, 84.0);
        if edited {
            st.earth_edited();
        }
        let zone = st.zone;
        egui::ComboBox::from_id_salt("zone").width(150.0).selected_text(zone.label()).show_ui(ui, |ui| {
            *ui.visuals_mut() = visuals.clone(); // la liste est une couche à part
            for z in Zone::ALL {
                ui.selectable_value(&mut st.zone, z, z.label());
            }
        });
        // Même instant dans l'autre fuseau.
        if st.zone != zone {
            st.write_mars();
            st.write_earth();
        }
    });
    ui.add_space(4.0);
    let small = |s: String| RichText::new(s).size(11.0);
    if st.invalid {
        ui.label(small(tx.convert_invalid.to_string()).color(colors.error));
    } else if let Some((local, offset)) = st.zone.local(st.unix.round() as i64) {
        let text = format!("{} · {}", utc_offset_label(offset), doy_week_label(local.date()));
        ui.label(small(text).color(colors.dim));
    }

    ui.add_space(10.0);
    ui.label(small(tx.convert_hint.to_string()).color(colors.dim));
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        if ui.button(tx.convert_now).clicked() {
            st.set_instant(now());
        }
        ui.button(tx.close).clicked()
    })
    .inner
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{mars_time, CURIOSITY, PERSEVERANCE};

    const NOW: f64 = 1_798_000_000.0;

    fn state(rover: RoverId) -> State {
        State::new(rover, rover.data().lon_east, NOW)
    }

    #[test]
    fn same_time_as_the_clock() {
        for rover in [&CURIOSITY, &PERSEVERANCE] {
            for k in 0..500 {
                let unix = NOW + f64::from(k) * 12_345.67;
                let clock = mars_time(unix, rover, rover.lon_east);
                let (sol, secs) = to_mars(unix, rover, rover.lon_east);
                let gap = (sol - clock.sol) as f64 * 86400.0 + f64::from(secs)
                    - clock.lmst_hours * 3600.0;
                assert!(gap.abs() <= 0.51, "{gap}");
            }
        }
    }

    #[test]
    fn mars_to_earth_and_back() {
        for rover in RoverId::ALL {
            for (sol, lmst) in [("0", "23:59:59"), ("1", "00:00:00"), ("5111", "12:34:56"), ("-3", "06:00:01")] {
                let mut st = state(rover);
                st.zone = Zone::Utc;
                (st.sol, st.lmst) = (sol.into(), lmst.into());
                st.mars_edited();
                assert!(!st.invalid);
                // L'heure terrestre, à la seconde près, redonne la même heure martienne.
                st.earth_edited();
                assert_eq!((st.sol.as_str(), st.lmst.as_str()), (sol, lmst));
            }
        }
    }

    #[test]
    fn landing_is_on_sol_zero_or_day_of_landing() {
        // Atterrissages : 2012-08-06 05:17:57 et 2021-02-18 20:55:34 UTC, sol 0.
        for (rover, date, time) in [
            (RoverId::Curiosity, "2012-08-06", "05:17:57"),
            (RoverId::Perseverance, "2021-02-18", "20:55:34"),
        ] {
            let mut st = state(rover);
            st.zone = Zone::Utc;
            (st.date, st.time) = (date.into(), time.into());
            st.earth_edited();
            assert_eq!(st.sol, "0");
        }
    }

    #[test]
    fn changing_rover_or_zone_keeps_the_instant() {
        let mut st = state(RoverId::Curiosity);
        st.zone = Zone::Site(2);
        st.write_earth();
        let paris = st.time.clone();
        st.zone = Zone::Utc;
        st.write_earth();
        assert_ne!(st.time, paris);
        assert_eq!(st.unix, NOW);
    }

    #[test]
    fn summer_time() {
        let paris = Zone::Site(2);
        let at = |d, t| parse_local(d, t).and_then(|l| paris.unix(l));
        let utc = |d, t| parse_local(d, t).and_then(|l| Zone::Utc.unix(l));
        assert_eq!(at("2026-07-01", "12:00"), utc("2026-07-01", "10:00"));
        assert_eq!(at("2026-12-01", "12:00"), utc("2026-12-01", "11:00"));
        assert_eq!(at("2026-03-29", "02:30"), None); // heure sautée
        assert_eq!(at("2026-10-25", "02:30"), utc("2026-10-25", "00:30")); // heure doublée
    }

    #[test]
    fn invalid_input_changes_nothing_else() {
        let mut st = state(RoverId::Curiosity);
        let date = st.date.clone();
        for bad in ["", "24:00:00", "12:60", "12", "1:2:3:4", "ab:cd"] {
            st.lmst = bad.into();
            st.mars_edited();
            assert!(st.invalid, "{bad}");
        }
        assert_eq!((st.unix, &st.date), (NOW, &date));
        st.lmst = "9:05".into();
        st.mars_edited();
        assert!(!st.invalid);
        assert_eq!(parse_sol("99999999"), None);
    }
}
