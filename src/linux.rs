//! Particularités de Linux : mode X11, une seule horloge à la fois (avec
//! `--toggle`), menu du clic droit et fenêtre d'aide dessinés par egui.

use crate::i18n::{self, tr, Lang};
use crate::settings::dialog;
use crate::{window, IRect, MarsClockApp, RoverId, View, EARTH_SITES};
use eframe::egui::{self, pos2, vec2, Key, Pos2, Vec2, ViewportCommand, ViewportId};

/// Session Wayland : l'horloge y tourne par XWayland, et le raccourci global
/// n'est reçu que si une fenêtre X11 est active.
pub fn is_wayland() -> bool {
    is_set("WAYLAND_DISPLAY") || std::env::var("XDG_SESSION_TYPE").is_ok_and(|t| t == "wayland")
}

fn is_set(var: &str) -> bool {
    std::env::var_os(var).is_some_and(|v| !v.is_empty())
}

/// Wayland interdit à une fenêtre de se placer et de rester au premier plan :
/// on passe par X11 (ou XWayland) dès qu'il est disponible.
pub fn configure(options: &mut eframe::NativeOptions) {
    // « Utility » : pas de bouton dans la barre des tâches.
    options.viewport = std::mem::take(&mut options.viewport)
        .with_app_id("mars-clock")
        .with_window_type(egui::X11WindowType::Utility);
    if is_set("DISPLAY") {
        options.event_loop_builder = Some(Box::new(|builder| {
            use winit::platform::x11::EventLoopBuilderExtX11;
            builder.with_x11();
        }));
    }
}

/// Écrans du bureau X11, en pixels.
fn screens() -> Option<Vec<IRect>> {
    use x11rb::connection::Connection;
    use x11rb::protocol::randr::ConnectionExt;
    let (conn, screen) = x11rb::connect(None).ok()?;
    let root = conn.setup().roots.get(screen)?;
    let monitors = conn.randr_get_monitors(root.root, true).ok()?.reply().ok()?.monitors;
    let mut screens: Vec<IRect> = monitors
        .iter()
        .map(|m| {
            let (l, t) = (i32::from(m.x), i32::from(m.y));
            IRect { l, t, r: l + i32::from(m.width), b: t + i32::from(m.height) }
        })
        .collect();
    if screens.is_empty() {
        let (r, b) = (root.width_in_pixels.into(), root.height_in_pixels.into());
        screens.push(IRect { l: 0, t: 0, r, b });
    }
    Some(screens)
}

/// Écran qui contient le point, sinon le premier.
fn screen_at(screens: &[IRect], (x, y): (i32, i32)) -> Option<IRect> {
    let inside = |s: &&IRect| (s.l..s.r).contains(&x) && (s.t..s.b).contains(&y);
    screens.iter().find(inside).or(screens.first()).copied()
}

/// Place de l'horloge, son écran et tous les écrans, en pixels.
pub fn placement(ctx: &egui::Context) -> Option<(IRect, IRect, Vec<IRect>)> {
    let win = ctx.input(|i| i.viewport().outer_rect)? * ctx.pixels_per_point();
    let px = |v: f32| v.round() as i32;
    let win = IRect { l: px(win.min.x), t: px(win.min.y), r: px(win.max.x), b: px(win.max.y) };
    let screens = screens()?;
    let current = screen_at(&screens, ((win.l + win.r) / 2, (win.t + win.b) / 2))?;
    Some((win, current, screens))
}

/// Place l'horloge en (x, y), en pixels.
pub fn move_to(ctx: &egui::Context, (x, y): (i32, i32)) {
    let pos = pos2(x as f32, y as f32) / ctx.pixels_per_point();
    ctx.send_viewport_cmd(ViewportCommand::OuterPosition(pos));
}

/// Une seule horloge à la fois : un second lancement réaffiche la première, ou
/// la bascule avec `--toggle` (à associer à une touche dans les réglages du
/// bureau, seul raccourci fiable sous Wayland).
pub mod instance {
    use super::window;
    use eframe::egui;
    use std::io::{ErrorKind, Read, Write};
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::path::{Path, PathBuf};
    use std::sync::Mutex;
    use std::time::Duration;

    static LISTENER: Mutex<Option<UnixListener>> = Mutex::new(None);

    const SHOW: u8 = b's';
    const TOGGLE: u8 = b't';

    /// Dossier privé de la session, sinon le cache de l'utilisateur.
    fn socket_path() -> Option<PathBuf> {
        let dir = |var| std::env::var_os(var).filter(|v| !v.is_empty()).map(PathBuf::from);
        let folder = match dir("XDG_RUNTIME_DIR") {
            Some(d) => d,
            None => {
                let cache = dir("HOME")?.join(".cache");
                std::fs::create_dir_all(&cache).ok()?;
                cache
            }
        };
        Some(folder.join("mars-clock.sock"))
    }

    /// `false` si une horloge tourne déjà : elle a reçu la demande.
    pub fn start() -> bool {
        let request = if std::env::args().any(|a| a == "--toggle") { TOGGLE } else { SHOW };
        match socket_path() {
            Some(path) => start_at(&path, request),
            None => true,
        }
    }

    pub(super) fn start_at(path: &Path, request: u8) -> bool {
        match UnixStream::connect(path) {
            Ok(mut other) => return other.write_all(&[request]).is_err(),
            // Reste d'une horloge arrêtée brutalement.
            Err(e) if e.kind() == ErrorKind::ConnectionRefused => {
                let _ = std::fs::remove_file(path);
            }
            Err(_) => {}
        }
        if let (Ok(listener), Ok(mut slot)) = (UnixListener::bind(path), LISTENER.lock()) {
            *slot = Some(listener);
        }
        true
    }

    pub fn stop() {
        if let Some(path) = socket_path() {
            let _ = std::fs::remove_file(path);
        }
    }

    /// Exécute les demandes des lancements suivants.
    pub fn listen(ctx: &egui::Context) {
        let Some(listener) = LISTENER.lock().ok().and_then(|mut l| l.take()) else { return };
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                let _ = stream.set_read_timeout(Some(Duration::from_secs(1)));
                let mut request = [0];
                if stream.read_exact(&mut request).is_ok() {
                    match request[0] {
                        TOGGLE => window::toggle(&ctx),
                        _ => window::show(&ctx),
                    }
                }
            }
        });
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn second_start_is_forwarded() {
            let path = std::env::temp_dir().join(format!("mars-clock-{}.sock", std::process::id()));
            // Socket abandonné : repris.
            drop(UnixListener::bind(&path).unwrap());
            assert!(start_at(&path, SHOW));
            assert!(!start_at(&path, TOGGLE));
            let listener = LISTENER.lock().unwrap().take().unwrap();
            let mut got = [0];
            listener.accept().unwrap().0.read_exact(&mut got).unwrap();
            assert_eq!(got[0], TOGGLE);
            let _ = std::fs::remove_file(&path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screen_under_a_point() {
        let left = IRect { l: 0, t: 0, r: 1920, b: 1080 };
        let right = IRect { l: 1920, t: 0, r: 3840, b: 1080 };
        assert_eq!(screen_at(&[left, right], (1919, 5)), Some(left));
        assert_eq!(screen_at(&[left, right], (1920, 5)), Some(right));
        assert_eq!(screen_at(&[left, right], (-50, 5)), Some(left));
        assert_eq!(screen_at(&[], (0, 0)), None);
    }

    #[test]
    fn help_arrows_are_replaced() {
        for lang in Lang::ALL {
            assert!(lang.texts().help_text("").contains("← ↑ → ↓"));
        }
    }
}

/// Fenêtres propres à Linux.
#[derive(Default)]
pub struct State {
    menu: Option<Menu>,
    /// Aide ouverte.
    help: bool,
}

/// Menu du clic droit : une petite fenêtre, car l'horloge le couperait.
struct Menu {
    /// Position de la souris, en points du bureau.
    at: Pos2,
    /// Écran où il s'ouvre, en pixels.
    screen: Option<IRect>,
    size: Vec2,
    /// Images avant de demander le focus.
    focus_in: u8,
    /// Le menu a eu le focus : il se ferme dès qu'il le perd.
    focused: bool,
    languages: bool,
}

enum Choice {
    Rover(RoverId),
    View(View),
    Language(Lang),
    Toggle,
    Convert,
    Settings,
    Help,
    About,
    Quit,
}

const MENU_WIDTH: f32 = 250.0;
const HELP_SIZE: [f32; 2] = [620.0, 560.0];

impl State {
    /// Ouvre le menu à la position `pointer` de la souris dans l'horloge.
    pub fn open_menu(&mut self, ctx: &egui::Context, pointer: Option<Pos2>) {
        let corner = ctx.input(|i| i.viewport().outer_rect).map_or(Pos2::ZERO, |r| r.min);
        self.menu = Some(Menu {
            at: corner + pointer.unwrap_or_default().to_vec2(),
            screen: None,
            size: vec2(MENU_WIDTH, 380.0),
            focus_in: 2,
            focused: false,
            languages: false,
        });
        ctx.request_repaint();
    }

    pub fn open_help(&mut self) {
        self.help = true;
    }
}

impl MarsClockApp {
    pub fn show_linux(&mut self, ctx: &egui::Context) {
        if !window::is_wanted() {
            self.linux = State::default();
            return;
        }
        self.show_help(ctx);
        self.show_menu(ctx);
    }

    fn show_help(&mut self, ctx: &egui::Context) {
        if !self.linux.help {
            return;
        }
        let key = if self.has_hotkey() { self.shortcut.spelled() } else { "—".into() };
        // Flèches présentes dans la police d'egui.
        let text = tr().help_text(&key).replace("← ↑ → ↓", "⬅ ⬆ ➡ ⬇");
        let builder = dialog(tr().help_title, HELP_SIZE, self.window_level());
        let id = ViewportId::from_hash_of("help");
        self.linux.help = !ctx.show_viewport_immediate(id, builder, |ctx, _| {
            egui::CentralPanel::default()
                .frame(egui::Frame::central_panel(&ctx.style()).inner_margin(18.0))
                .show(ctx, |ui| {
                    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| ui.label(&text));
                });
            ctx.input(|i| i.viewport().close_requested() || i.key_pressed(Key::Escape))
        });
    }

    fn show_menu(&mut self, ctx: &egui::Context) {
        let Some(mut menu) = self.linux.menu.take() else { return };
        // Le menu reste entier sur l'écran où il s'ouvre.
        let ppp = ctx.pixels_per_point();
        let at = ((menu.at.x * ppp) as i32, (menu.at.y * ppp) as i32);
        if menu.screen.is_none() {
            menu.screen = screens().and_then(|s| screen_at(&s, at));
        }
        let at = menu.screen.map_or(menu.at, |s| {
            let min = pos2(s.l as f32, s.t as f32) / ppp;
            let max = pos2(s.r as f32, s.b as f32) / ppp - menu.size;
            menu.at.min(max).max(min)
        });
        let builder = egui::ViewportBuilder::default()
            .with_title("Mars Clock")
            .with_inner_size(menu.size)
            .with_position(at)
            .with_decorations(false)
            .with_resizable(false)
            .with_window_type(egui::X11WindowType::PopupMenu)
            .with_window_level(egui::WindowLevel::AlwaysOnTop);
        let id = ViewportId::from_hash_of("menu");
        let (choice, height, close, focused) = ctx.show_viewport_immediate(id, builder, |ctx, _| {
            let shown = egui::CentralPanel::default()
                .frame(egui::Frame::menu(&ctx.style()).rounding(0.0))
                .show(ctx, |ui| {
                    let choice = ui
                        .with_layout(egui::Layout::top_down_justified(egui::Align::LEFT), |ui| {
                            self.menu_items(ui, &mut menu.languages)
                        });
                    (choice.inner, choice.response.rect.bottom())
                })
                .inner;
            let margin = ctx.style().spacing.menu_margin.bottom + 1.0;
            let (close, focused) = ctx.input(|i| {
                let v = i.viewport();
                (v.close_requested() || i.key_pressed(Key::Escape), v.focused)
            });
            (shown.0, shown.1 + margin, close, focused)
        });
        menu.size.y = height.ceil();
        if menu.focus_in > 0 {
            menu.focus_in -= 1;
            if menu.focus_in == 0 {
                ctx.send_viewport_cmd_to(id, ViewportCommand::Focus);
            }
        }
        menu.focused |= focused == Some(true);
        let lost = menu.focused && focused == Some(false);
        // Clic sur l'horloge pendant que le menu est ouvert.
        let outside = menu.focus_in == 0 && ctx.input(|i| i.pointer.primary_pressed());
        if choice.is_none() && !close && !lost && !outside {
            self.linux.menu = Some(menu);
        }
        ctx.request_repaint();
        if let Some(choice) = choice {
            self.apply_choice(ctx, choice);
        }
    }

    /// Mêmes entrées que le menu de l'icône.
    fn menu_items(&self, ui: &mut egui::Ui, languages: &mut bool) -> Option<Choice> {
        let tx = tr();
        let mut choice = None;
        ui.style_mut().spacing.button_padding = vec2(8.0, 3.0);
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
        let mut item = |ui: &mut egui::Ui, on: bool, text: &str, c: Choice| {
            if ui.selectable_label(on, text).clicked() {
                choice = Some(c);
            }
        };
        for r in RoverId::ALL {
            item(ui, self.view == View::Rover && self.rover == r, &r.label(), Choice::Rover(r));
        }
        ui.separator();
        ui.weak(tx.earth_time);
        let now = chrono::Utc::now();
        for (site, view) in EARTH_SITES.iter().zip(View::SITES) {
            let label = crate::earth_clock_label(site, now).replace('\t', "  ");
            item(ui, self.view == view, &label, Choice::View(view));
        }
        ui.weak(crate::doy_week_label(chrono::Local::now().date_naive()));
        ui.separator();
        item(ui, false, tx.show_hide, Choice::Toggle);
        item(ui, false, &format!("{} (X)", tx.convert), Choice::Convert);
        let arrow = if *languages { "⏷" } else { "⏵" };
        if ui.selectable_label(false, format!("{} {arrow}", tx.language)).clicked() {
            *languages = !*languages;
        }
        if *languages {
            for l in Lang::ALL {
                let text = format!("    {}", l.native_name());
                item(ui, l == i18n::current(), &text, Choice::Language(l));
            }
        }
        item(ui, false, tx.settings, Choice::Settings);
        ui.separator();
        item(ui, false, &format!("{} (H)", tx.help), Choice::Help);
        item(ui, false, tx.about, Choice::About);
        ui.separator();
        item(ui, false, tx.quit, Choice::Quit);
        choice
    }

    fn apply_choice(&mut self, ctx: &egui::Context, choice: Choice) {
        match choice {
            Choice::Rover(r) => self.select_rover(r),
            Choice::View(v) => self.view = v,
            Choice::Language(l) => {
                i18n::set(l);
                self.language = Some(l);
            }
            Choice::Toggle => window::toggle(ctx),
            Choice::Convert => self.open_convert(),
            Choice::Settings => self.open_settings(),
            Choice::Help => self.linux.open_help(),
            Choice::About => self.open_about(ctx),
            Choice::Quit => window::close(ctx),
        }
    }
}
