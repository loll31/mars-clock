//! Fenêtre de conversion entre l'heure LMST d'un rover et l'heure sur Terre :
//! modifier un côté calcule l'autre.

use crate::i18n::tr;
use crate::settings::dialog;
use crate::theme::Theme;
use crate::{doy_week_label, utc_offset_label, window, MarsClockApp, RoverData, RoverId, EARTH_SITES};
use chrono::{DateTime, Datelike, Local, Months, NaiveDate, NaiveDateTime, NaiveTime, Offset, TimeZone, Timelike, Utc};
use eframe::egui::text::{CCursor, CCursorRange};
use eframe::egui::text_edit::TextEditState;
use eframe::egui::{self, Key, RichText, ViewportCommand};

const SIZE: [f32; 2] = [430.0, 280.0];

/// Nombres à saisir, chacun dans son champ, dans l'ordre de la touche Tab.
const SOL: usize = 0;
/// Heure, minute, seconde LMST.
const LMST: usize = 1;
/// Année, mois, jour.
const DATE: usize = 4;
/// Heure, minute, seconde sur Terre.
const TIME: usize = 7;
const FIELDS: usize = 10;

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

fn parse_time([h, m, s]: [&str; 3]) -> Option<u32> {
    let (h, m, s): (u32, u32, u32) = (h.parse().ok()?, m.parse().ok()?, s.parse().ok()?);
    (h < 24 && m < 60 && s < 60).then_some(h * 3600 + m * 60 + s)
}

fn parse_sol(s: &str) -> Option<i64> {
    s.parse().ok().filter(|n: &i64| n.abs() < 1_000_000)
}

fn parse_local([y, m, d]: [&str; 3], time: [&str; 3]) -> Option<NaiveDateTime> {
    let y = y.parse().ok().filter(|y| (1..=9999).contains(y))?;
    let date = NaiveDate::from_ymd_opt(y, m.parse().ok()?, d.parse().ok()?)?;
    Some(date.and_time(NaiveTime::from_num_seconds_from_midnight_opt(parse_time(time)?, 0)?))
}

pub struct State {
    rover: RoverId,
    zone: Zone,
    /// Longitude du calcul affiché.
    lon: f64,
    /// Instant converti ; les champs en sont le texte, ou l'inverse.
    unix: f64,
    fields: [String; FIELDS],
    /// Le dernier champ modifié n'est pas une heure valable.
    invalid: bool,
    /// Champ qui avait le focus à l'image précédente.
    focused: Option<usize>,
    /// Champ qui doit prendre le focus.
    focus: Option<usize>,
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
            fields: Default::default(),
            invalid: false,
            focused: None,
            focus: Some(SOL),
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

    fn write(&mut self, first: usize, numbers: [u32; 3]) {
        for (field, n) in self.fields[first..].iter_mut().zip(numbers) {
            *field = format!("{n:02}");
        }
    }

    fn three(&self, first: usize) -> [&str; 3] {
        [0, 1, 2].map(|k| self.fields[first + k].as_str())
    }

    fn write_mars(&mut self) {
        let (sol, secs) = to_mars(self.unix, self.rover.data(), self.lon);
        self.fields[SOL] = sol.to_string();
        self.write(LMST, [secs / 3600, secs / 60 % 60, secs % 60]);
        self.invalid = false;
    }

    fn write_earth(&mut self) {
        if let Some((local, _)) = self.zone.local(self.unix.round() as i64) {
            self.fields[DATE] = format!("{:04}", local.year());
            self.fields[DATE + 1] = format!("{:02}", local.month());
            self.fields[DATE + 2] = format!("{:02}", local.day());
            self.write(TIME, [local.hour(), local.minute(), local.second()]);
        }
        self.invalid = false;
    }

    /// Sol ou LMST modifié : calcule l'heure sur Terre.
    fn mars_edited(&mut self) {
        match (parse_sol(&self.fields[SOL]), parse_time(self.three(LMST))) {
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
        match parse_local(self.three(DATE), self.three(TIME)).and_then(|t| self.zone.unix(t)) {
            Some(unix) => {
                self.unix = unix as f64;
                self.write_mars();
            }
            None => self.invalid = true,
        }
    }

    /// Le texte du champ `i` vient de changer ; `before` est l'ancien.
    ///
    /// Un séparateur passe au nombre suivant : on peut taper « 12:34:56 » d'une
    /// traite, ou coller une heure ou une date entière.
    fn edited(&mut self, i: usize, before: String) {
        let end = if i < DATE { DATE } else { FIELDS };
        let text = std::mem::take(&mut self.fields[i]);
        let minus = i == SOL && text.trim_start().starts_with('-');
        let clean: String = text
            .trim()
            .trim_start_matches('-')
            .chars()
            .filter_map(|c| match c {
                '0'..='9' => Some(c),
                ':' | '-' | '/' | '.' | ',' | ' ' | 'T' | 'h' => Some(':'),
                _ => None,
            })
            .collect();
        // `trim` retire l'espace final, qui est aussi un séparateur.
        let next = clean.ends_with(':') || text.ends_with(' ');
        let numbers: Vec<&str> = clean.split(':').filter(|n| !n.is_empty()).collect();
        if numbers.is_empty() && !text.is_empty() {
            self.fields[i] = before; // aucun chiffre : le nombre ne change pas
        }
        let mut last = i;
        for (k, n) in (i..end).zip(&numbers) {
            self.fields[k] = if k == SOL && minus { format!("-{n}") } else { n.to_string() };
            last = k;
        }
        // Heure collée sans les secondes.
        if last > i && !next && (last == LMST + 1 || last == TIME + 1) {
            self.fields[last + 1] = "00".into();
        }
        if next || last > i {
            self.focus = Some((last + usize::from(next)).min(end - 1));
        }
        if i < DATE {
            self.mars_edited();
        } else {
            self.earth_edited();
        }
    }

    /// Ajoute `n` au nombre du champ `i`, avec retenue (59 min + 1 = l'heure
    /// suivante), à partir de la dernière heure valable.
    fn step(&mut self, i: usize, n: i64) {
        const UNIT: [i64; 3] = [3600, 60, 1];
        if i < DATE {
            let (sol, secs) = to_mars(self.unix, self.rover.data(), self.lon);
            let unit = if i == SOL { 86400 } else { UNIT[i - LMST] };
            let total = sol * 86400 + i64::from(secs) + n * unit;
            if total.div_euclid(86400).abs() < 1_000_000 {
                let unix = crate::mission_unix(total as f64 / 86400.0, self.rover.data(), self.lon);
                self.set_instant(unix);
            }
            return;
        }
        let unix = self.unix.round() as i64;
        let moved = if i >= TIME {
            Some(unix + n * UNIT[i - TIME])
        } else {
            self.zone.local(unix).and_then(|(local, _)| {
                let months = Months::new(n.unsigned_abs() as u32 * if i == DATE { 12 } else { 1 });
                let to = match i {
                    _ if i == DATE + 2 => local.checked_add_signed(chrono::Duration::days(n)),
                    _ if n < 0 => local.checked_sub_months(months),
                    _ => local.checked_add_months(months),
                }?;
                // Heure sautée au passage à l'heure d'été : une heure plus tard.
                self.zone.unix(to).or_else(|| self.zone.unix(to + chrono::Duration::hours(1)))
            })
        };
        let valid = |t: &i64| {
            self.zone.local(*t).is_some_and(|(l, _)| (1..=9999).contains(&l.year()))
        };
        if let Some(unix) = moved.filter(valid) {
            self.set_instant(unix as f64);
        }
    }
}

/// Touches + et − : retirées des événements, pour ne pas s'écrire dans le
/// champ. Le texte tapé convient à tous les claviers. Les lettres sont ignorées :
/// elles effaceraient le nombre sélectionné.
fn plus_minus(ui: &egui::Ui) -> i64 {
    ui.input_mut(|input| {
        let mut n = 0;
        input.events.retain(|e| match e {
            egui::Event::Text(t) if t == "+" => {
                n += 1;
                false
            }
            egui::Event::Text(t) if t == "-" || t == "−" => {
                n -= 1;
                false
            }
            egui::Event::Text(t) => t.chars().any(|c| c.is_ascii_digit() || ":/., ".contains(c)),
            _ => true,
        });
        n
    })
}

fn field_id(i: usize) -> egui::Id {
    egui::Id::new(("convert", i))
}

/// Champ du nombre `i`.
fn number(ui: &mut egui::Ui, st: &mut State, i: usize, width: f32) {
    let id = field_id(i);
    if ui.memory(|m| m.has_focus(id)) {
        let n = plus_minus(ui);
        if n != 0 {
            st.step(i, n);
        }
        // Nombre sélectionné à l'arrivée dans le champ : taper le remplace.
        if n != 0 || st.focused != Some(i) {
            let mut edit = TextEditState::load(ui.ctx(), id).unwrap_or_default();
            let end = CCursor::new(st.fields[i].chars().count());
            edit.cursor.set_char_range(Some(CCursorRange::two(CCursor::new(0), end)));
            edit.store(ui.ctx(), id);
        }
    }
    let before = st.fields[i].clone();
    let edit = egui::TextEdit::singleline(&mut st.fields[i])
        .id(id)
        .font(egui::FontId::monospace(16.0))
        .horizontal_align(egui::Align::Center)
        .return_key(None)
        .desired_width(width);
    let response = ui.add(edit);
    if response.changed() {
        st.edited(i, before);
    }
    if response.has_focus() {
        st.focused = Some(i);
    } else if st.focused == Some(i) {
        st.focused = None;
        // « 9 » devient « 09 ».
        if !st.invalid {
            st.write_mars();
            st.write_earth();
        }
    }
}

/// Trois nombres séparés par `sep`.
fn numbers(ui: &mut egui::Ui, st: &mut State, first: usize, sep: &str) {
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        for k in 0..3 {
            if k > 0 {
                ui.label(sep);
            }
            number(ui, st, first + k, if first + k == DATE { 40.0 } else { 20.0 });
        }
    });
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
    // Avant de dessiner : la touche qui change de champ ne compte qu'une fois.
    if let Some(i) = st.focus.take() {
        ui.memory_mut(|m| m.request_focus(field_id(i)));
    }
    // Hauteur des champs, pour y centrer les textes voisins.
    ui.spacing_mut().interact_size.y = 24.0;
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
        number(ui, st, SOL, 62.0);
        ui.add_space(8.0);
        numbers(ui, st, LMST, ":");
        ui.label("LMST");
    });

    ui.add_space(12.0);
    ui.label(RichText::new(tx.earth_time).color(colors.accent));
    ui.add_space(2.0);
    ui.horizontal(|ui| {
        numbers(ui, st, DATE, "-");
        ui.add_space(2.0);
        numbers(ui, st, TIME, ":");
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

    /// Remplace le texte du champ, comme une saisie ou un collage.
    fn type_in(st: &mut State, i: usize, text: &str) {
        let before = std::mem::replace(&mut st.fields[i], text.into());
        st.edited(i, before);
    }

    fn mars(st: &State) -> String {
        format!("{} {}", st.fields[SOL], st.three(LMST).join(":"))
    }

    fn earth(st: &State) -> String {
        format!("{} {}", st.three(DATE).join("-"), st.three(TIME).join(":"))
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
            for time in ["0 23:59:59", "1 00:00:00", "5111 12:34:56", "-3 06:00:01"] {
                let mut st = state(rover);
                st.zone = Zone::Utc;
                type_in(&mut st, SOL, time);
                assert!(!st.invalid);
                // L'heure terrestre, à la seconde près, redonne la même heure martienne.
                st.earth_edited();
                assert_eq!(mars(&st), time);
            }
        }
    }

    #[test]
    fn landing_is_on_sol_zero_or_day_of_landing() {
        // Atterrissages : 2012-08-06 05:17:57 et 2021-02-18 20:55:34 UTC, sol 0.
        for (rover, time) in [
            (RoverId::Curiosity, "2012-08-06 05:17:57"),
            (RoverId::Perseverance, "2021-02-18T20:55:34"),
        ] {
            let mut st = state(rover);
            st.zone = Zone::Utc;
            type_in(&mut st, DATE, time);
            assert_eq!(st.fields[SOL], "0");
        }
    }

    #[test]
    fn changing_rover_or_zone_keeps_the_instant() {
        let mut st = state(RoverId::Curiosity);
        st.zone = Zone::Site(2);
        st.write_earth();
        let paris = earth(&st);
        st.zone = Zone::Utc;
        st.write_earth();
        assert_ne!(earth(&st), paris);
        assert_eq!(st.unix, NOW);
    }

    #[test]
    fn summer_time() {
        let paris = Zone::Site(2);
        let parse = |d: &str, t: &str| {
            let (d, t): (Vec<_>, Vec<_>) = (d.split('-').collect(), t.split(':').collect());
            parse_local([d[0], d[1], d[2]], [t[0], t[1], "00"])
        };
        let at = |d, t| parse(d, t).and_then(|l| paris.unix(l));
        let utc = |d, t| parse(d, t).and_then(|l| Zone::Utc.unix(l));
        assert_eq!(at("2026-07-01", "12:00"), utc("2026-07-01", "10:00"));
        assert_eq!(at("2026-12-01", "12:00"), utc("2026-12-01", "11:00"));
        assert_eq!(at("2026-03-29", "02:30"), None); // heure sautée
        assert_eq!(at("2026-10-25", "02:30"), utc("2026-10-25", "00:30")); // heure doublée
    }

    #[test]
    fn invalid_input_changes_nothing_else() {
        let mut st = state(RoverId::Curiosity);
        let before = earth(&st);
        for (i, bad) in [(LMST, "24"), (LMST + 1, "60"), (LMST, ""), (SOL, "99999999")] {
            type_in(&mut st, i, bad);
            assert!(st.invalid, "{bad}");
            assert_eq!((st.unix, earth(&st)), (NOW, before.clone()));
            st.write_mars();
        }
        type_in(&mut st, SOL, "ab"); // collage sans chiffre
        assert!(!st.invalid);
        type_in(&mut st, DATE + 1, "13");
        assert!(st.invalid);
        type_in(&mut st, DATE + 1, "9");
        assert!(!st.invalid);
    }

    #[test]
    fn separator_goes_to_the_next_number() {
        let mut st = state(RoverId::Curiosity);
        st.focus = None;
        type_in(&mut st, LMST, "12");
        assert_eq!(st.focus, None);
        type_in(&mut st, LMST, "12:");
        assert_eq!((st.fields[LMST].as_str(), st.focus), ("12", Some(LMST + 1)));
        type_in(&mut st, LMST + 1, ":"); // séparateur seul : minutes gardées
        assert!(!st.invalid);
        assert_eq!(st.focus, Some(LMST + 2));
        type_in(&mut st, LMST, "8:05"); // collé sans les secondes
        assert!(mars(&st).ends_with(" 8:05:00"));
        // La saisie côté Mars ne déborde pas sur la date.
        type_in(&mut st, LMST + 2, "7:99:99");
        assert!(mars(&st).ends_with(" 8:05:7") && !st.invalid);
    }

    #[test]
    fn plus_and_minus_carry() {
        let mut st = state(RoverId::Curiosity);
        type_in(&mut st, SOL, "100 23:59:59");
        for (i, n, want) in [
            (LMST + 2, 1, "101 00:00:00"),
            (LMST + 1, -1, "100 23:59:00"),
            (LMST, 1, "101 00:59:00"),
            (SOL, -102, "-1 00:59:00"),
        ] {
            st.step(i, n);
            assert_eq!(mars(&st), want);
        }
        st.zone = Zone::Site(2);
        for (from, i, n, want) in [
            ("2026-12-31 23:59:59", TIME + 2, 1, "2027-01-01 00:00:00"),
            ("2027-01-31 12:00:00", DATE + 1, 1, "2027-02-28 12:00:00"),
            ("2028-02-29 12:00:00", DATE, -1, "2027-02-28 12:00:00"),
            ("2027-03-01 12:00:00", DATE + 2, -1, "2027-02-28 12:00:00"),
            // Passage à l'heure d'été : l'heure de 2 h n'existe pas.
            ("2026-03-29 01:30:00", TIME, 1, "2026-03-29 03:30:00"),
            ("2026-03-28 02:30:00", DATE + 2, 1, "2026-03-29 03:30:00"),
            ("9999-12-31 12:00:00", DATE, 1, "9999-12-31 12:00:00"),
        ] {
            type_in(&mut st, DATE, from);
            st.step(i, n);
            assert_eq!(earth(&st), want);
        }
    }

    /// Dessine la fenêtre sans écran, avec ces événements ; donne la place prise.
    fn frame(ctx: &egui::Context, st: &mut State, events: Vec<egui::Event>) -> egui::Vec2 {
        let mut used = egui::Vec2::ZERO;
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, SIZE.into())),
            events,
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| {
            egui::CentralPanel::default()
                .frame(egui::Frame::none().inner_margin(18.0))
                .show(ctx, |ui| {
                    let colors = Theme::new(crate::theme::DEFAULT_BACKGROUND);
                    let place = ui.scope(|ui| contents(ui, st, &colors)).response.rect;
                    used = place.max.to_vec2() + egui::Vec2::splat(18.0);
                });
        });
        used
    }

    fn press(ctx: &egui::Context, st: &mut State, key: Key, modifiers: egui::Modifiers) {
        for pressed in [true, false] {
            let event = egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers };
            frame(ctx, st, vec![event]);
        }
        frame(ctx, st, vec![]);
    }

    fn text(ctx: &egui::Context, st: &mut State, text: &str) {
        for c in text.chars() {
            frame(ctx, st, vec![egui::Event::Text(c.into())]);
        }
        frame(ctx, st, vec![]);
    }

    #[test]
    fn keyboard() {
        use egui::Modifiers;
        let (ctx, mut st) = (egui::Context::default(), state(RoverId::Curiosity));
        st.zone = Zone::Utc;
        type_in(&mut st, SOL, "100 10:20:30");
        st.focus = Some(SOL);
        frame(&ctx, &mut st, vec![]);
        frame(&ctx, &mut st, vec![]);
        assert_eq!(st.focused, Some(SOL)); // à l'ouverture

        text(&ctx, &mut st, "xéh"); // lettres ignorées
        assert_eq!((mars(&st).as_str(), st.invalid), ("100 10:20:30", false));
        text(&ctx, &mut st, "++-+");
        assert_eq!(mars(&st), "102 10:20:30");
        // Tab passe par tous les nombres, dans l'ordre.
        for i in 1..FIELDS {
            press(&ctx, &mut st, Key::Tab, Modifiers::NONE);
            assert_eq!(st.focused, Some(i));
        }
        for i in (0..FIELDS - 1).rev() {
            press(&ctx, &mut st, Key::Tab, Modifiers::SHIFT);
            assert_eq!(st.focused, Some(i));
        }
        // Le nombre atteint est sélectionné : taper le remplace.
        press(&ctx, &mut st, Key::Tab, Modifiers::NONE);
        text(&ctx, &mut st, "9");
        press(&ctx, &mut st, Key::Tab, Modifiers::NONE);
        assert_eq!(mars(&st), "102 09:20:30");
        text(&ctx, &mut st, "-");
        assert_eq!(mars(&st), "102 09:19:30");
        // Heure tapée d'une traite.
        press(&ctx, &mut st, Key::Tab, Modifiers::SHIFT);
        text(&ctx, &mut st, "12:34:56");
        assert_eq!((mars(&st).as_str(), st.focused), ("102 12:34:56", Some(LMST + 2)));
        // Un nombre non valable est signalé ; + repart de la dernière heure valable.
        text(&ctx, &mut st, "7");
        assert!(st.invalid);
        text(&ctx, &mut st, "+");
        assert!(!st.invalid);
        assert_eq!(mars(&st), "102 12:34:57");
        // Après le dernier nombre, Tab continue vers le fuseau et les boutons,
        // puis revient aux rovers et au sol.
        st.focus = Some(FIELDS - 1);
        frame(&ctx, &mut st, vec![]);
        let mut others = 0;
        loop {
            press(&ctx, &mut st, Key::Tab, Modifiers::NONE);
            if st.focused.is_some() {
                break;
            }
            others += 1;
            assert!(others < 10);
        }
        assert_eq!(st.focused, Some(SOL));
        assert!(others >= 5, "{others}"); // fuseau, deux boutons, deux rovers
    }

    #[test]
    fn everything_fits_in_the_window() {
        let _lock = crate::i18n::TEST_LOCK.lock();
        for lang in crate::i18n::Lang::ALL {
            crate::i18n::set(lang);
            for (zone, invalid) in [(Zone::Site(2), false), (Zone::Site(1), true)] {
                let (ctx, mut st) = (egui::Context::default(), state(RoverId::Curiosity));
                st.zone = zone;
                frame(&ctx, &mut st, vec![]);
                st.invalid = invalid;
                let used = frame(&ctx, &mut st, vec![]);
                assert!(used.x <= SIZE[0] && used.y <= SIZE[1], "{lang:?} {used}");
                println!("{lang:?} {used}");
            }
        }
        crate::i18n::set(crate::i18n::Lang::ALL[0]);
    }
}
