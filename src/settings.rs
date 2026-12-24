//! Fenêtre des réglages : raccourci global, longitude de l'heure LMST, couleur du
//! fond, animation, alarme, premier plan, lancement à l'ouverture de session et mises à jour.

use crate::hotkey::Shortcut;
use crate::i18n::tr;
use crate::theme::{self, ACCENT, DIM};
use crate::position::{self, LonMode, Position, Positions};
use crate::rover::{self, Base};
use crate::{autostart, sound, update, window, MarsClockApp, RoverId};
use eframe::egui::color_picker::{color_picker_color32, Alpha};
use eframe::egui::{self, Key, RichText, ViewportCommand};

const SIZE: [f32; 2] = [460.0, 700.0];
const PALETTE_SIZE: [f32; 2] = [300.0, 445.0];

pub struct State {
    /// On attend la nouvelle combinaison ; le raccourci actif est suspendu.
    recording: bool,
    /// Combinaison refusée par le système.
    refused: Option<Shortcut>,
    /// État lu dans le système à l'ouverture (trop lent pour chaque image).
    autostart: bool,
    /// Images à attendre avant de prendre le focus (la fenêtre doit exister, et
    /// l'horloge le prend aussi en se réaffichant).
    focus_in: u8,
    /// Palette ouverte : images à attendre avant qu'elle prenne le focus.
    palette: Option<u8>,
}

/// Actions de la fenêtre, appliquées après son affichage.
#[derive(Default)]
struct Actions {
    close: bool,
    record: bool,
    cancel: bool,
    shortcut: Option<Shortcut>,
    on_top: Option<bool>,
    autostart: Option<bool>,
    palette: bool,
    lon_mode: Option<LonMode>,
    position: Option<(RoverId, f64)>,
    fetch: bool,
    animation: Option<rover::Settings>,
}

/// Réglages affichés.
struct View<'a> {
    shortcut: &'a Shortcut,
    background: [u8; 3],
    animation: rover::Settings,
    on_top: bool,
    lon_mode: LonMode,
    positions: &'a Positions,
    positions_error: Option<&'a str>,
}

fn viewport_id() -> egui::ViewportId {
    egui::ViewportId::from_hash_of("settings")
}

fn palette_id() -> egui::ViewportId {
    egui::ViewportId::from_hash_of("palette")
}

/// Titre de fenêtre tiré d'une entrée de menu.
pub fn own_title(label: &str) -> String {
    format!("Mars Clock — {}", label.trim_end_matches('…'))
}

/// Fenêtre fixe, au premier plan si l'horloge y est aussi.
pub fn dialog(title: &str, size: [f32; 2], level: egui::WindowLevel) -> egui::ViewportBuilder {
    egui::ViewportBuilder::default()
        .with_title(title)
        .with_inner_size(size)
        .with_resizable(false)
        .with_minimize_button(false)
        .with_maximize_button(false)
        .with_window_level(level)
}

impl MarsClockApp {
    pub fn open_settings(&mut self) {
        if let Some(st) = &mut self.settings {
            st.focus_in = 2;
            return;
        }
        update::reset_request();
        self.settings = Some(State {
            recording: false,
            refused: None,
            autostart: autostart::is_enabled(),
            focus_in: 2,
            palette: None,
        });
    }

    fn close_settings(&mut self) {
        if self.settings.take().is_some_and(|st| st.recording) {
            self.apply_shortcut();
        }
    }

    pub fn show_settings(&mut self, ctx: &egui::Context) {
        // Horloge cachée, egui ne dessine plus : les réglages se ferment avec elle.
        if !window::is_wanted() {
            self.close_settings();
        }
        let level = self.window_level();
        let Some(st) = &mut self.settings else { return };

        #[cfg_attr(not(target_os = "linux"), allow(unused_mut))]
        let mut size = SIZE;
        #[cfg(target_os = "linux")]
        if crate::linux::is_wayland() {
            size[1] += 32.0; // ligne sur `--toggle`
        }
        let builder = dialog(&own_title(tr().settings), size, level);
        let st_ref = &*st;
        let view = View {
            shortcut: &self.shortcut,
            background: self.background,
            animation: self.animation,
            on_top: self.always_on_top,
            lon_mode: self.lon_mode,
            positions: &self.positions,
            positions_error: self.positions_error.as_deref(),
        };
        let actions = ctx.show_viewport_immediate(viewport_id(), builder, |ctx, _| {
            let mut act = Actions::default();
            read_keys(ctx, st_ref, &mut act);
            egui::CentralPanel::default()
                .frame(egui::Frame::central_panel(&ctx.style()).inner_margin(18.0))
                .show(ctx, |ui| contents(ui, st_ref, &view, &mut act));
            act
        });

        if st.focus_in > 0 {
            st.focus_in -= 1;
            if st.focus_in == 0 {
                ctx.send_viewport_cmd_to(viewport_id(), ViewportCommand::Focus);
            }
            ctx.request_repaint();
        }
        if actions.palette {
            st.palette = Some(2);
        }
        if let Some(focus_in) = &mut st.palette {
            let builder = dialog(&own_title(tr().background_choose), PALETTE_SIZE, level);
            let background = &mut self.background;
            let close = ctx.show_viewport_immediate(palette_id(), builder, |ctx, _| {
                egui::CentralPanel::default()
                    .frame(egui::Frame::central_panel(&ctx.style()).inner_margin(18.0))
                    .show(ctx, |ui| palette(ui, background))
                    .inner
                    || ctx.input(|i| i.viewport().close_requested() || i.key_pressed(Key::Escape))
            });
            if *focus_in > 0 {
                *focus_in -= 1;
                if *focus_in == 0 {
                    ctx.send_viewport_cmd_to(palette_id(), ViewportCommand::Focus);
                }
            }
            if close {
                st.palette = None;
            }
            ctx.request_repaint();
        }
        if let Some(on) = actions.autostart {
            autostart::set(on);
            // La case suit l'état réel (au cas où l'écriture aurait échoué).
            st.autostart = autostart::is_enabled();
        }
        if actions.record {
            // Sinon l'ancienne combinaison cacherait l'horloge pendant la saisie.
            st.recording = true;
            st.refused = None;
            if let Some(h) = &mut self.hotkey {
                h.clear();
            }
        }
        if actions.cancel {
            st.recording = false;
            self.apply_shortcut();
        }
        if let Some(on) = actions.on_top {
            self.always_on_top = on;
            ctx.send_viewport_cmd(ViewportCommand::WindowLevel(self.window_level()));
        }
        if let Some(animation) = actions.animation {
            self.animation = animation;
        }
        if let Some(mode) = actions.lon_mode {
            self.lon_mode = mode;
        }
        if let Some((rover, lon)) = actions.position {
            self.positions[rover as usize] = Position { lon, sol: None };
        }
        if actions.fetch {
            self.fetch_positions(ctx, true);
        }
        if let Some(new) = actions.shortcut {
            self.change_shortcut(new);
        }
        if actions.close {
            self.close_settings();
        }
    }

    /// Adopte la combinaison, ou garde l'ancienne si le système la refuse.
    fn change_shortcut(&mut self, new: Shortcut) {
        let old = std::mem::replace(&mut self.shortcut, new);
        let refused = if self.apply_shortcut() {
            None
        } else {
            let new = std::mem::replace(&mut self.shortcut, old);
            self.apply_shortcut();
            Some(new)
        };
        if let Some(st) = &mut self.settings {
            st.recording = false;
            st.refused = refused;
        }
    }
}

fn read_keys(ctx: &egui::Context, st: &State, act: &mut Actions) {
    ctx.input(|i| {
        act.close = i.viewport().close_requested();
        if i.key_pressed(Key::Escape) {
            if st.recording {
                act.cancel = true;
            } else {
                act.close = true;
            }
        } else if st.recording {
            act.shortcut = i.events.iter().find_map(|e| match e {
                egui::Event::Key { key, physical_key, pressed: true, modifiers, .. } => {
                    Shortcut::from_press(*modifiers, *key, *physical_key)
                }
                // egui transforme Ctrl/Commande + C, X, V en événements de presse-papiers.
                egui::Event::Copy => Shortcut::from_press(i.modifiers, Key::C, None),
                egui::Event::Cut => Shortcut::from_press(i.modifiers, Key::X, None),
                egui::Event::Paste(_) => Shortcut::from_press(i.modifiers, Key::V, None),
                _ => None,
            });
        }
    });
}

fn contents(ui: &mut egui::Ui, st: &State, view: &View<'_>, act: &mut Actions) {
    let tx = tr();
    let &View { shortcut, background, on_top, .. } = view;
    let small = |s: String| RichText::new(s).size(11.0).color(DIM);

    ui.label(tx.shortcut);
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        if st.recording {
            ui.label(RichText::new(tx.shortcut_press).color(ACCENT));
        } else {
            ui.label(RichText::new(shortcut.spelled()).size(16.0).strong().color(ACCENT));
            ui.add_space(8.0);
            act.record = ui.button(tx.shortcut_change).clicked();
            let default = Shortcut::default();
            let changed = *shortcut != default;
            if ui.add_enabled(changed, egui::Button::new(tx.shortcut_default)).clicked() {
                act.shortcut = Some(default);
            }
        }
    });
    ui.add_space(4.0);
    if let Some(k) = &st.refused {
        let text = tx.shortcut_taken.replace("{k}", &k.spelled());
        ui.label(RichText::new(text).color(ui.visuals().error_fg_color));
    }
    ui.label(small(tx.shortcut_hint.to_string()));
    #[cfg(target_os = "linux")]
    if crate::linux::is_wayland() {
        ui.label(small(tx.shortcut_wayland.to_string()));
    }

    ui.add_space(6.0);
    ui.separator();
    ui.add_space(6.0);
    longitude(ui, view, act);

    ui.add_space(6.0);
    ui.separator();
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.label(tx.background);
        act.palette = swatch(ui, background, false).clicked();
        act.palette |= ui.button(tx.background_choose).clicked();
    });
    ui.add_space(4.0);
    let mut checked = on_top;
    if ui.checkbox(&mut checked, tx.always_on_top).changed() {
        act.on_top = Some(checked);
    }
    let mut checked = st.autostart;
    if ui.checkbox(&mut checked, tx.autostart).changed() {
        act.autostart = Some(checked);
    }

    ui.add_space(6.0);
    ui.separator();
    ui.add_space(6.0);
    animation(ui, view.animation, act);

    ui.add_space(6.0);
    ui.separator();
    ui.add_space(6.0);
    let request = update::request();
    let running = matches!(request, update::Request::Running);
    ui.horizontal(|ui| {
        ui.label(format!("Version {}", env!("CARGO_PKG_VERSION")));
        ui.add_space(8.0);
        let check = egui::Button::new(tx.check_update.trim_end_matches('…'));
        if ui.add_enabled(!running, check).clicked() {
            let ctx = ui.ctx().clone();
            update::check_now(move || ctx.request_repaint_of(egui::ViewportId::ROOT));
        }
    });
    ui.add_space(4.0);
    if running {
        ui.label(small(tx.checking.to_string()));
    } else if let update::Request::Done(update::Outcome::Error(e)) = &request {
        let text = tx.update_error.replace("{e}", e).replace("\n\n", " ");
        ui.label(RichText::new(text).size(11.0).color(ui.visuals().error_fg_color));
    } else if let Some(rel) = update::available() {
        ui.horizontal(|ui| {
            let text = tx.update_available.replace("{v}", &rel.version);
            ui.label(RichText::new(text.trim_end_matches('…')).color(ACCENT));
            if ui.button(tx.download_page).clicked() {
                crate::open_url(&rel.url);
            }
        });
    } else if let update::Request::Done(outcome) = &request {
        ui.label(small(match outcome {
            update::Outcome::NoRelease => tx.no_release.to_string(),
            _ => tx.up_to_date.replace("{v}", env!("CARGO_PKG_VERSION")),
        }));
    }
}

/// Rover qui passe dans le fond de l'horloge, et alarmes.
fn animation(ui: &mut egui::Ui, now: rover::Settings, act: &mut Actions) {
    let tx = tr();
    let mut new = now;
    ui.checkbox(&mut new.on, tx.anim);
    ui.add_enabled_ui(new.on, |ui| {
        ui.horizontal(|ui| {
            ui.add_space(20.0);
            ui.radio_value(&mut new.random, true, tx.anim_random);
        });
        ui.horizontal(|ui| {
            ui.add_space(20.0);
            ui.radio_value(&mut new.random, false, tx.anim_every);
            let before = new.minutes;
            ui.add(egui::Slider::new(&mut new.minutes, 1..=60).show_value(false));
            number(ui, &mut new.minutes, 1, 60, " min");
            // Choisir une période choisit aussi ce mode.
            if new.minutes != before {
                new.random = false;
            }
        });
        ui.add_enabled_ui(!new.random, |ui| {
            ui.horizontal(|ui| {
                ui.add_space(42.0);
                ui.label(tx.anim_base);
                ui.radio_value(&mut new.base, Base::Local, tx.anim_local);
                ui.radio_value(&mut new.base, Base::Lmst, tx.anim_lmst);
            });
        });
        laser_sound(ui, &mut new.volume);
    });
    ui.add_space(4.0);
    let alarm = &mut new.alarm;
    ui.horizontal(|ui| {
        ui.checkbox(&mut alarm.on, tx.alarm);
        ui.add_enabled_ui(alarm.on, |ui| {
            number(ui, &mut alarm.hour, 0, 23, "");
            ui.label(":");
            number(ui, &mut alarm.minute, 0, 59, "");
            ui.radio_value(&mut alarm.base, Base::Lmst, "LMST");
            ui.radio_value(&mut alarm.base, Base::Utc, "UTC");
        });
    });
    ui.add_enabled_ui(alarm.on, |ui| {
        ui.horizontal(|ui| {
            ui.add_space(20.0);
            ui.label(tx.alarm_length);
            number(ui, &mut alarm.seconds, 1, 60, " s");
        });
        laser_sound(ui, &mut alarm.volume);
    });
    ui.add_space(4.0);
    let hourly = &mut new.hourly;
    ui.horizontal(|ui| {
        ui.checkbox(&mut hourly.on, tx.hourly);
        ui.add_enabled_ui(hourly.on, |ui| {
            ui.radio_value(&mut hourly.base, Base::Lmst, "LMST");
            ui.radio_value(&mut hourly.base, Base::Utc, "UTC");
        });
    });
    ui.add_enabled_ui(hourly.on, |ui| laser_sound(ui, &mut hourly.volume));
    if new != now {
        act.animation = Some(new);
    }
}

/// Niveau du bruit du laser (0 : muet), avec un bouton pour l'écouter.
fn laser_sound(ui: &mut egui::Ui, volume: &mut u32) {
    ui.horizontal(|ui| {
        ui.add_space(20.0);
        ui.label(tr().sound);
        ui.add(egui::Slider::new(volume, 0..=100).show_value(false));
        number(ui, volume, 0, 100, " %");
        if ui.add_enabled(*volume > 0, egui::Button::new(tr().sound_listen).small()).clicked() {
            sound::laser(3, *volume);
        }
    });
}

/// Nombre à glisser, ou à taper après un clic : chiffres seulement, les touches
/// + et − (ou les flèches) le changent d'une unité. Sans unité, il a deux chiffres.
fn number(ui: &mut egui::Ui, n: &mut u32, min: u32, max: u32, unit: &str) {
    // Le champ prendra cet identifiant.
    let id = ui.next_auto_id();
    if ui.memory(|m| m.has_focus(id)) {
        let step = digits_only(ui);
        if step != 0 {
            *n = (i64::from(*n) + step).clamp(min.into(), max.into()) as u32;
            // Oublie le texte en cours de saisie : le champ affiche la nouvelle valeur.
            ui.data_mut(|d| d.remove::<String>(id));
        }
    }
    let width = if unit.is_empty() { 2 } else { 1 };
    let field = egui::DragValue::new(n).range(min..=max).speed(0.1).suffix(unit);
    ui.add(field.custom_formatter(move |n, _| format!("{n:0width$}")));
}

/// Retire des événements tout texte autre que des chiffres ; rend le nombre de
/// « + » moins le nombre de « − ».
fn digits_only(ui: &egui::Ui) -> i64 {
    ui.input_mut(|input| {
        let none = egui::Modifiers::NONE;
        let mut step = input.count_and_consume_key(none, Key::ArrowUp) as i64
            - input.count_and_consume_key(none, Key::ArrowDown) as i64;
        input.events.retain(|e| match e {
            egui::Event::Text(t) | egui::Event::Paste(t) => {
                step += i64::from(t == "+") - i64::from(t == "-" || t == "−");
                !t.is_empty() && t.chars().all(|c| c.is_ascii_digit())
            }
            _ => true,
        });
        step
    })
}

/// Longitude utilisée pour l'heure LMST.
fn longitude(ui: &mut egui::Ui, view: &View<'_>, act: &mut Actions) {
    let tx = tr();
    ui.label(tx.lmst_for);
    for (mode, text) in [(LonMode::Landing, tx.lmst_landing), (LonMode::Current, tx.lmst_current)] {
        if ui.radio(view.lon_mode == mode, text).clicked() {
            act.lon_mode = Some(mode);
        }
    }
    ui.add_enabled_ui(view.lon_mode == LonMode::Current, |ui| {
        egui::Grid::new("positions").spacing([12.0, 4.0]).show(ui, |ui| {
            for rover in RoverId::ALL {
                let p = view.positions[rover as usize];
                ui.label(format!("      {}", rover.data().name));
                let mut lon = p.lon;
                ui.add(
                    egui::DragValue::new(&mut lon)
                        .range(-180.0..=360.0)
                        .speed(0.001)
                        .fixed_decimals(5)
                        .suffix("° E")
                        .custom_parser(position::parse_longitude),
                );
                // Entrer dans le champ sans rien changer arrondit la valeur.
                if (lon - p.lon).abs() > 6e-6 {
                    act.position = Some((rover, lon));
                }
                let source = match p.sol {
                    Some(n) => tx.lmst_jpl.replace("{n}", &n.to_string()),
                    None => tx.lmst_manual.to_string(),
                };
                ui.label(RichText::new(source).size(11.0).color(DIM));
                ui.end_row();
            }
        });
        ui.horizontal(|ui| {
            ui.add_space(20.0);
            let running = position::is_running();
            act.fetch = ui.add_enabled(!running, egui::Button::new(tx.lmst_fetch)).clicked();
            if running {
                ui.label(RichText::new(tx.checking).size(11.0).color(DIM));
            }
        });
        if let Some(e) = view.positions_error {
            let text = tx.lmst_error.replace("{e}", e);
            ui.label(RichText::new(text).size(11.0).color(ui.visuals().error_fg_color));
        }
    });
}

/// Pastille de couleur cliquable.
fn swatch(ui: &mut egui::Ui, rgb: [u8; 3], selected: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(26.0, 20.0), egui::Sense::click());
    let border = if selected || response.hovered() { ACCENT } else { DIM };
    let width = if selected { 2.0 } else { 1.0_f32 };
    ui.painter().rect(rect, 4.0, theme::color(rgb), egui::Stroke::new(width, border));
    response
}

/// Contenu de la palette, appliqué aussitôt à l'horloge ; `true` pour fermer.
fn palette(ui: &mut egui::Ui, background: &mut [u8; 3]) -> bool {
    let tx = tr();
    for row in theme::PRESETS.chunks(8) {
        ui.horizontal(|ui| {
            for &rgb in row {
                if swatch(ui, rgb, rgb == *background).clicked() {
                    *background = rgb;
                }
            }
        });
    }
    ui.add_space(8.0);
    ui.spacing_mut().slider_width = 262.0;
    let mut color = theme::color(*background);
    if color_picker_color32(ui, &mut color, Alpha::Opaque) {
        *background = [color.r(), color.g(), color.b()];
    }
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        if ui.button(tx.shortcut_default).clicked() {
            *background = theme::DEFAULT_BACKGROUND;
        }
        ui.button(tx.close).clicked()
    })
    .inner
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_fits_in_the_window() {
        let _lock = crate::i18n::TEST_LOCK.lock();
        let st = State { recording: false, refused: None, autostart: false, focus_in: 0, palette: None };
        let shortcut = Shortcut::default();
        let view = View {
            shortcut: &shortcut,
            background: theme::DEFAULT_BACKGROUND,
            animation: rover::Settings::default(),
            on_top: true,
            lon_mode: LonMode::Current,
            positions: &position::LAST_KNOWN,
            positions_error: None,
        };
        for lang in crate::i18n::Lang::ALL {
            crate::i18n::set(lang);
            let ctx = egui::Context::default();
            let mut used = egui::Vec2::ZERO;
            for _ in 0..2 {
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, SIZE.into())),
                    ..Default::default()
                };
                let _ = ctx.run(input, |ctx| {
                    egui::CentralPanel::default().frame(egui::Frame::none().inner_margin(18.0)).show(ctx, |ui| {
                        let place = ui.scope(|ui| contents(ui, &st, &view, &mut Actions::default()));
                        used = place.response.rect.max.to_vec2() + egui::Vec2::splat(18.0);
                    });
                });
            }
            println!("réglages {lang:?} {used}");
            // Une ligne de plus peut s'ajouter sous la version.
            assert!(used.x <= SIZE[0] + 0.5 && used.y + 20.0 <= SIZE[1], "{lang:?} {used}");
        }
        crate::i18n::set(crate::i18n::Lang::ALL[0]);
    }

    /// Champ seul dans une fenêtre, avec le focus : tape `texts`, un par image.
    fn type_in(start: u32, (min, max): (u32, u32), texts: &[&str]) -> u32 {
        let ctx = egui::Context::default();
        let mut n = start;
        let mut id = None;
        let mut frame = |events| {
            let _ = ctx.run(egui::RawInput { events, ..Default::default() }, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    id = Some(ui.next_auto_id());
                    number(ui, &mut n, min, max, "");
                });
            });
            ctx.memory_mut(|m| m.request_focus(id.unwrap()));
        };
        frame(vec![]);
        frame(vec![]);
        for text in texts {
            frame(vec![egui::Event::Text(text.to_string())]);
        }
        frame(vec![]);
        n
    }

    #[test]
    fn numbers_take_digits_and_plus_minus_only() {
        assert_eq!(type_in(15, (1, 60), &["a", "é", ".", "x"]), 15);
        assert_eq!(type_in(15, (1, 60), &["+", "+", "+", "-"]), 17);
        assert_eq!(type_in(59, (0, 59), &["+"]), 59);
        assert_eq!(type_in(1, (1, 60), &["−"]), 1);
        // Un chiffre s'ajoute, même après + ; le résultat reste dans les bornes.
        assert_eq!(type_in(1, (1, 60), &["+", "a", "3"]), 23);
        assert_eq!(type_in(9, (0, 23), &["9"]), 23);
    }

    #[test]
    fn default_animation() {
        let s = rover::Settings::default();
        assert!(s.on && s.random && !s.alarm.on);
        assert_eq!((s.minutes, s.base, s.alarm.seconds), (10, Base::Local, 15));
        assert!(s.volume == 0 && s.alarm.volume > 0);
    }
}
