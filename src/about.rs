//! Fenêtre « À propos » : icône, version, liens, changelog et licences.

use crate::i18n::tr;
use crate::settings::dialog;
use crate::theme::{ACCENT, DIM};
use crate::{window, MarsClockApp};
use eframe::egui::{self, Key, RichText, ViewportCommand};

const SIZE: [f32; 2] = [460.0, 560.0];
const LICENCES_SIZE: [f32; 2] = [640.0, 480.0];
const CHANGELOG_SIZE: [f32; 2] = [560.0, 480.0];
const ICON_POINTS: f32 = 72.0;
/// Place réservée à la photo de la version (proportions conservées).
const PHOTO_SIZE: egui::Vec2 = egui::vec2(332.0, 249.0);

/// Licence de Mars Clock, puis avis des bibliothèques et polices embarquées.
/// Inclus dans l'exécutable : ces avis doivent accompagner chaque copie.
const LICENCES: [&str; 2] =
    [include_str!("../LICENSE"), include_str!("../THIRD-PARTY-LICENSES.txt")];

const CHANGELOG: &str = include_str!("../CHANGELOG.md");

/// Mots du texte affichés comme des liens.
const LINKS: [(&str, &str); 9] = [
    ("Curiosity", "https://science.nasa.gov/mission/msl-curiosity/"),
    ("Perseverance", "https://science.nasa.gov/mission/mars-2020-perseverance/"),
    ("CCAM", "https://cnes.fr/en/projects/chemcam"),
    ("SCAM", "https://cnes.fr/projets/supercam/en-details"),
    ("CNES", "https://cnes.fr/"),
    ("Mars24", "https://www.giss.nasa.gov/tools/mars24/help/algorithm.html"),
    ("NASA GISS", "https://www.giss.nasa.gov/"),
    ("MIT", "https://opensource.org/license/mit"),
    ("LJR", "https://github.com/loll31/mars-clock"),
];

pub struct State {
    icon: egui::TextureHandle,
    photo: Option<egui::TextureHandle>,
    /// Images à attendre avant de prendre le focus.
    focus_in: u8,
    /// Texte des licences affiché : lignes à dessiner.
    licences: Option<Vec<&'static str>>,
    /// Changelog affiché.
    changelog: Option<Vec<Block>>,
}

/// Élément du changelog mis en forme.
#[derive(Debug, PartialEq)]
enum Block {
    Version(String),
    Section(String),
    Item(String),
    Text(String),
}

fn viewport_id() -> egui::ViewportId {
    egui::ViewportId::from_hash_of("about")
}

fn licences_id() -> egui::ViewportId {
    egui::ViewportId::from_hash_of("licences")
}

fn changelog_id() -> egui::ViewportId {
    egui::ViewportId::from_hash_of("changelog")
}

fn close_asked(ctx: &egui::Context) -> bool {
    ctx.input(|i| i.viewport().close_requested() || i.key_pressed(Key::Escape))
}

impl MarsClockApp {
    pub fn open_about(&mut self, ctx: &egui::Context) {
        if let Some(st) = &mut self.about {
            st.focus_in = 2;
            return;
        }
        let px = 256;
        let image = egui::ColorImage::from_rgba_unmultiplied(
            [px, px],
            &crate::icon::mars_rgba(px as u32),
        );
        self.about = Some(State {
            icon: ctx.load_texture("icon", image, egui::TextureOptions::LINEAR),
            photo: decode_jpeg(crate::VERSION_PHOTO)
                .map(|image| ctx.load_texture("version", image, egui::TextureOptions::LINEAR)),
            focus_in: 2,
            licences: None,
            changelog: None,
        });
    }

    pub fn show_about(&mut self, ctx: &egui::Context) {
        // Horloge cachée, egui ne dessine plus : la fenêtre se ferme avec elle.
        if !window::is_wanted() {
            self.about = None;
        }
        let level = self.window_level();
        let Some(st) = &mut self.about else { return };

        let (mut close, mut show_licences, mut show_changelog) = (false, false, false);
        let builder = dialog(tr().about_title, SIZE, level);
        ctx.show_viewport_immediate(viewport_id(), builder, |ctx, _| {
            close = close_asked(ctx);
            egui::CentralPanel::default()
                .frame(egui::Frame::central_panel(&ctx.style()).inner_margin(18.0))
                .show(ctx, |ui| {
                    ui.horizontal_top(|ui| {
                        ui.image((st.icon.id(), egui::Vec2::splat(ICON_POINTS)));
                        ui.add_space(12.0);
                        ui.vertical(|ui| {
                            let text = crate::about_text();
                            let (title, body) = text.split_once('\n').unwrap_or((&text, ""));
                            ui.label(RichText::new(title).size(17.0).strong());
                            if let Some(photo) = &st.photo {
                                ui.add(egui::Image::new(photo).fit_to_exact_size(PHOTO_SIZE));
                                let credit = format!("{} — © {}", crate::VERSION_NAME, crate::VERSION_PHOTO_AUTHOR);
                                ui.label(RichText::new(credit).size(10.0).color(DIM));
                            }
                            linked_text(ui, body);
                        });
                    });
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        ui.add_space(ICON_POINTS + 20.0);
                        show_changelog = ui.button("Changelog…").clicked();
                        show_licences = ui.button(tr().licences).clicked();
                        close |= ui.button(tr().close).clicked();
                    });
                });
        });
        if st.focus_in > 0 {
            st.focus_in -= 1;
            if st.focus_in == 0 {
                ctx.send_viewport_cmd_to(viewport_id(), ViewportCommand::Focus);
            }
            ctx.request_repaint();
        }

        if show_licences {
            st.licences = Some(LICENCES.iter().flat_map(|t| t.lines().chain(["", ""])).collect());
        }
        if let Some(lines) = &st.licences {
            let builder = dialog(tr().licences.trim_end_matches('…'), LICENCES_SIZE, level);
            let done = ctx.show_viewport_immediate(licences_id(), builder, |ctx, _| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let row = ui.text_style_height(&egui::TextStyle::Monospace);
                    // Seules les lignes visibles sont mises en page.
                    egui::ScrollArea::both().auto_shrink(false).show_rows(
                        ui,
                        row,
                        lines.len(),
                        |ui, range| {
                            for line in &lines[range] {
                                ui.add(egui::Label::new(RichText::new(*line).monospace()).extend());
                            }
                        },
                    );
                });
                close_asked(ctx)
            });
            if done {
                st.licences = None;
            }
        }
        if show_changelog {
            st.changelog = Some(parse_changelog(CHANGELOG));
        }
        if let Some(blocks) = &st.changelog {
            let builder = dialog("Mars Clock — Changelog", CHANGELOG_SIZE, level);
            let done = ctx.show_viewport_immediate(changelog_id(), builder, |ctx, _| {
                egui::CentralPanel::default()
                    .frame(egui::Frame::central_panel(&ctx.style()).inner_margin(18.0))
                    .show(ctx, |ui| {
                        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                            for block in blocks {
                                changelog_block(ui, block);
                            }
                        });
                    });
                close_asked(ctx)
            });
            if done {
                st.changelog = None;
            }
        }
        if close {
            self.about = None;
        }
    }
}

/// Texte où les mots de `LINKS` sont cliquables.
fn linked_text(ui: &mut egui::Ui, text: &str) {
    for line in text.lines() {
        if line.is_empty() {
            ui.add_space(4.0);
        } else {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                for (part, url) in split_links(line) {
                    match url {
                        Some(url) => {
                            if ui.link(part).on_hover_text(url).clicked() {
                                crate::open_url(url);
                            }
                        }
                        None => {
                            ui.label(part);
                        }
                    }
                }
            });
        }
    }
}

/// Lit le Markdown de `CHANGELOG.md` : titres, listes et paragraphes. L'en-tête
/// (avant la première version) et les adresses de fin sont laissés de côté.
fn parse_changelog(text: &str) -> Vec<Block> {
    let mut blocks = Vec::new();
    let mut joining = false; // la ligne suivante continue le bloc précédent
    for line in text.lines().skip_while(|l| !l.starts_with("## ")) {
        let mut line = line.trim().replace('`', "");
        // La police d'egui n'a pas les symboles ⌃ et ⌥.
        for (symbol, name) in [("⌃", "Ctrl+"), ("⌥", "Option+"), ("⇧", "Maj+"), ("⌘", "Cmd+")] {
            line = line.replace(symbol, name);
        }
        if line.is_empty() || (line.starts_with('[') && line.contains("]: ")) {
            joining = false;
        } else if let Some(t) = line.strip_prefix("### ") {
            blocks.push(Block::Section(t.into()));
            joining = false;
        } else if let Some(t) = line.strip_prefix("## ") {
            blocks.push(Block::Version(t.replace(['[', ']'], "")));
            joining = false;
        } else if let Some(t) = line.strip_prefix("- ") {
            blocks.push(Block::Item(t.into()));
            joining = true;
        } else if let (true, Some(Block::Item(s) | Block::Text(s))) = (joining, blocks.last_mut()) {
            s.push(' ');
            s.push_str(&line);
        } else {
            blocks.push(Block::Text(line));
            joining = true;
        }
    }
    blocks
}

fn changelog_block(ui: &mut egui::Ui, block: &Block) {
    match block {
        Block::Version(t) => {
            ui.add_space(10.0);
            ui.label(RichText::new(t).size(16.0).strong().color(ACCENT));
            ui.separator();
        }
        Block::Section(t) => {
            ui.add_space(4.0);
            ui.label(RichText::new(t).strong());
        }
        Block::Item(t) => {
            ui.horizontal_top(|ui| {
                ui.label("  •");
                ui.add(egui::Label::new(t).wrap());
            });
        }
        Block::Text(t) => {
            ui.label(t);
        }
    }
}

fn decode_jpeg(bytes: &[u8]) -> Option<egui::ColorImage> {
    use zune_jpeg::zune_core::{bytestream::ZCursor, colorspace::ColorSpace, options::DecoderOptions};
    let options = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGB);
    let mut decoder = zune_jpeg::JpegDecoder::new_with_options(ZCursor::new(bytes), options);
    let rgb = decoder.decode().ok()?;
    let (w, h) = decoder.dimensions()?;
    Some(egui::ColorImage::from_rgb([w, h], &rgb))
}

/// Découpe une ligne en morceaux, avec leur adresse pour les liens.
fn split_links(mut line: &str) -> Vec<(&str, Option<&'static str>)> {
    let mut parts = Vec::new();
    while let Some((at, word, url)) = LINKS
        .iter()
        .filter_map(|&(word, url)| line.find(word).map(|at| (at, word, url)))
        .min_by_key(|&(at, ..)| at)
    {
        if at > 0 {
            parts.push((&line[..at], None));
        }
        parts.push((&line[at..at + word.len()], Some(url)));
        line = &line[at + word.len()..];
    }
    if !line.is_empty() {
        parts.push((line, None));
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::Lang;

    #[test]
    fn every_link_is_in_every_language() {
        for lang in Lang::ALL {
            let text = format!("{}\n\n{}", lang.texts().about_text, crate::COPYRIGHT);
            let found: Vec<_> = text.lines().flat_map(split_links).filter_map(|p| p.1).collect();
            for (word, url) in LINKS {
                assert_eq!(found.iter().filter(|u| **u == url).count(), 1, "{word} {lang:?}");
            }
            let joined: String = text.lines().flat_map(split_links).map(|p| p.0).collect();
            assert_eq!(joined, text.replace('\n', ""));
        }
    }

    #[test]
    fn changelog_starts_with_this_version() {
        let blocks = parse_changelog(CHANGELOG);
        let Block::Version(v) = &blocks[0] else { panic!("{:?}", blocks[0]) };
        assert!(v.starts_with(env!("CARGO_PKG_VERSION")), "compléter CHANGELOG.md : {v}");
        assert!(!format!("{blocks:?}").contains("https://"));
    }

    #[test]
    fn changelog_joins_wrapped_lines() {
        let md = "# Titre\nintro\n\n## [1.0] — x\n\nUn\ndeux.\n\n- a `b`\n  ⌃⌥⌘R\n- d\n\n[1.0]: https://x\n";
        let expected = [
            Block::Version("1.0 — x".into()),
            Block::Text("Un deux.".into()),
            Block::Item("a b Ctrl+Option+Cmd+R".into()),
            Block::Item("d".into()),
        ];
        assert_eq!(parse_changelog(md), expected);
    }

    #[test]
    fn version_photo_is_readable() {
        let image = decode_jpeg(crate::VERSION_PHOTO).unwrap();
        assert!(image.width() >= 300 && image.height() >= 200);
        // Ni position GPS ni autres métadonnées publiées avec l'application.
        assert!(!crate::VERSION_PHOTO.windows(6).any(|w| w == b"Exif\0\0"));
        assert!(!crate::VERSION_PHOTO.windows(10).any(|w| w == b"/xap/1.0/\0"));
    }

    /// Les avis obligatoires accompagnent l'application.
    #[test]
    fn licences_cover_direct_dependencies() {
        assert!(LICENCES[0].contains("Copyright (c) 2026 Laurent JR"));
        let toml = include_str!("../Cargo.toml");
        let deps = toml.split("[dependencies]").nth(1).unwrap().split("\n[").next().unwrap();
        for name in deps.lines().filter_map(|l| l.split_once(" = ")).map(|(n, _)| n) {
            assert!(LICENCES[1].contains(&format!("\n{name} ")), "{name} : relancer packaging/licences.py");
        }
    }
}
