//! Petits drapeaux des langues, dessinés à la volée (pas de fichier image).
//!
//! Chaque drapeau est une fonction (u, v) ∈ [0, 1]² → couleur, rendue dans une
//! icône carrée avec sur-échantillonnage pour lisser les bords.

use crate::i18n::Lang;

type Rgb = [u8; 3];

const WHITE: Rgb = [255, 255, 255];
const BORDER: Rgb = [140, 140, 140];

/// Couleur du drapeau de `lang` au point (u, v), u vers la droite, v vers le bas.
fn flag_color(lang: Lang, u: f32, v: f32) -> Rgb {
    let thirds = |x: f32, a: Rgb, b: Rgb, c: Rgb| {
        if x < 1.0 / 3.0 {
            a
        } else if x < 2.0 / 3.0 {
            b
        } else {
            c
        }
    };
    match lang {
        Lang::Fr => thirds(u, [0, 85, 164], WHITE, [239, 65, 53]),
        Lang::It => thirds(u, [0, 146, 70], WHITE, [206, 43, 55]),
        Lang::De => thirds(v, [0, 0, 0], [221, 0, 0], [255, 206, 0]),
        Lang::Ru => thirds(v, WHITE, [0, 57, 166], [213, 43, 30]),
        // Espagne : bandes 1/4, 1/2, 1/4 (sans les armoiries, illisibles à cette taille).
        Lang::Es => {
            if (0.25..0.75).contains(&v) {
                [241, 191, 0]
            } else {
                [170, 21, 27]
            }
        }
        Lang::En => union_jack(u * 60.0, v * 30.0),
    }
}

/// Union Jack simplifié, en coordonnées 60 × 30.
fn union_jack(x: f32, y: f32) -> Rgb {
    const BLUE: Rgb = [1, 33, 105];
    const RED: Rgb = [200, 16, 46];
    // Distances aux deux diagonales.
    let norm = (30.0f32 * 30.0 + 60.0 * 60.0).sqrt();
    let d1 = (30.0 * x - 60.0 * y).abs() / norm;
    let d2 = (30.0 * x + 60.0 * y - 1800.0).abs() / norm;
    let (cx, cy) = ((x - 30.0).abs(), (y - 15.0).abs());
    if cx < 3.0 || cy < 3.0 {
        RED
    } else if cx < 5.0 || cy < 5.0 {
        WHITE
    } else if d1.min(d2) < 1.2 {
        RED
    } else if d1.min(d2) < 3.0 {
        WHITE
    } else {
        BLUE
    }
}

/// Icône RGBA carrée `size` × `size` : drapeau au format 3:2 centré
/// verticalement, avec un fin liseré gris (les bandes blanches restent
/// visibles sur un menu blanc) et un fond transparent.
pub fn flag_rgba(lang: Lang, size: u32) -> Vec<u8> {
    const SS: u32 = 4; // sur-échantillonnage 4 × 4
    let s = size as f32;
    let (w, h) = (s, s * 2.0 / 3.0);
    let top = (s - h) / 2.0;
    let border = (s / 16.0).max(0.6);
    let mut rgba = Vec::with_capacity((size * size * 4) as usize);
    for py in 0..size {
        for px in 0..size {
            let (mut acc, mut hits) = ([0u32; 3], 0u32);
            for sy in 0..SS {
                for sx in 0..SS {
                    let x = px as f32 + (sx as f32 + 0.5) / SS as f32;
                    let y = py as f32 + (sy as f32 + 0.5) / SS as f32 - top;
                    if !(0.0..w).contains(&x) || !(0.0..h).contains(&y) {
                        continue;
                    }
                    let edge = x < border || y < border || x > w - border || y > h - border;
                    let c = if edge { BORDER } else { flag_color(lang, x / w, y / h) };
                    for (a, c) in acc.iter_mut().zip(c) {
                        *a += c as u32;
                    }
                    hits += 1;
                }
            }
            if hits == 0 {
                rgba.extend_from_slice(&[0, 0, 0, 0]);
            } else {
                let alpha = (hits * 255 / (SS * SS)) as u8;
                rgba.extend(acc.iter().map(|a| (a / hits) as u8));
                rgba.push(alpha);
            }
        }
    }
    rgba
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flags_have_expected_colours() {
        // Centre de chaque bande.
        assert_eq!(flag_color(Lang::Fr, 0.1, 0.5), [0, 85, 164]);
        assert_eq!(flag_color(Lang::De, 0.5, 0.9), [255, 206, 0]);
        assert_eq!(flag_color(Lang::Es, 0.5, 0.5), [241, 191, 0]);
        assert_eq!(flag_color(Lang::Ru, 0.5, 0.5), [0, 57, 166]);
        assert_eq!(flag_color(Lang::En, 0.5, 0.5), [200, 16, 46]); // croix rouge
        assert_eq!(flag_color(Lang::En, 0.4, 0.1), [1, 33, 105]); // fond bleu
        let icon = flag_rgba(Lang::It, 16);
        assert_eq!(icon.len(), 16 * 16 * 4);
        assert_eq!(icon[3], 0); // coin haut-gauche transparent
    }
}
