//! Icône de l'application : Mars éclairée par le haut à gauche, avec deux
//! cratères. Dessinée par calcul à n'importe quelle taille, elle sert à la fois
//! à l'icône de notification, à la fenêtre et à l'exécutable (via build.rs,
//! qui inclut ce fichier : il ne doit dépendre que de la bibliothèque standard).

/// Sous-échantillonnage par axe, pour adoucir les bords aux petites tailles.
const SS: u32 = 4;

/// Couleur (RGB, 0–1) et opacité d'un point, en coordonnées d'une icône de
/// 32 px centrée sur (0, 0).
fn sample(dx: f32, dy: f32) -> Option<[f32; 3]> {
    let radius = 14.5;
    if (dx * dx + dy * dy).sqrt() > radius {
        return None;
    }
    let light = ((dx + 6.0).powi(2) + (dy + 6.0).powi(2)).sqrt() / (2.0 * radius);
    let mut k = (1.0 - light).clamp(0.35, 1.0);
    if ((dx - 4.0).powi(2) + (dy - 3.0).powi(2)).sqrt() < 3.5
        || ((dx + 5.0).powi(2) + (dy - 6.0).powi(2)).sqrt() < 2.0
    {
        k *= 0.75;
    }
    Some([232.0 / 255.0 * k, 110.0 / 255.0 * k, 52.0 / 255.0 * k])
}

/// Pixels RGBA (ligne par ligne, du haut vers le bas) d'une icône carrée de
/// `n` pixels de côté.
pub fn mars_rgba(n: u32) -> Vec<u8> {
    let scale = 32.0 / n as f32;
    let mut out = Vec::with_capacity((n * n * 4) as usize);
    for y in 0..n {
        for x in 0..n {
            let (mut acc, mut cover) = ([0.0f32; 3], 0.0f32);
            for sy in 0..SS {
                for sx in 0..SS {
                    let px = (x as f32 + (sx as f32 + 0.5) / SS as f32) * scale - 16.0;
                    let py = (y as f32 + (sy as f32 + 0.5) / SS as f32) * scale - 16.0;
                    if let Some(c) = sample(px, py) {
                        for i in 0..3 {
                            acc[i] += c[i];
                        }
                        cover += 1.0;
                    }
                }
            }
            if cover == 0.0 {
                out.extend_from_slice(&[0, 0, 0, 0]);
            } else {
                let alpha = cover / (SS * SS) as f32;
                out.extend_from_slice(&[
                    (acc[0] / cover * 255.0).round() as u8,
                    (acc[1] / cover * 255.0).round() as u8,
                    (acc[2] / cover * 255.0).round() as u8,
                    (alpha * 255.0).round() as u8,
                ]);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_sizes() {
        for n in [16, 32, 256] {
            let px = mars_rgba(n);
            assert_eq!(px.len(), (n * n * 4) as usize);
            // Coin transparent, centre opaque.
            assert_eq!(px[3], 0);
            let c = ((n / 2 * n + n / 2) * 4) as usize;
            assert_eq!(px[c + 3], 255);
        }
    }
}
