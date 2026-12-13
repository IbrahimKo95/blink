//! Dessin de l'icône de Blink (un œil sur fond arrondi), sans dépendance :
//! sert à l'icône de la zone de notification (une couleur par état) et au
//! générateur des fichiers d'icône.

/// Couleurs de fond selon l'état.
pub const NORMAL: [u8; 3] = [79, 70, 229];
pub const RECONNECTING: [u8; 3] = [234, 138, 24];
pub const ERROR: [u8; 3] = [220, 38, 38];
pub const PAUSED: [u8; 3] = [120, 120, 128];

/// Image RGBA de `size` × `size` pixels, lissée par suréchantillonnage.
pub fn draw(size: u32, background: [u8; 3]) -> Vec<u8> {
    const SAMPLES: u32 = 4;
    let mut rgba = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let (mut bg, mut eye, mut pupil) = (0u32, 0u32, 0u32);
            for sy in 0..SAMPLES {
                for sx in 0..SAMPLES {
                    let u = (x as f64 + (sx as f64 + 0.5) / SAMPLES as f64) / size as f64;
                    let v = (y as f64 + (sy as f64 + 0.5) / SAMPLES as f64) / size as f64;
                    if in_rounded_square(u, v) {
                        bg += 1;
                        if in_pupil(u, v) {
                            pupil += 1;
                        } else if in_eye(u, v) {
                            eye += 1;
                        }
                    }
                }
            }
            let total = (SAMPLES * SAMPLES) as f64;
            let alpha = bg as f64 / total;
            if bg == 0 {
                rgba.extend_from_slice(&[0, 0, 0, 0]);
                continue;
            }
            // Blanc pour l'œil, couleur de fond ailleurs (pupille comprise).
            let white = eye as f64 / bg as f64;
            let _ = pupil;
            let channel = |c: u8| (c as f64 * (1.0 - white) + 255.0 * white).round() as u8;
            rgba.extend_from_slice(&[
                channel(background[0]),
                channel(background[1]),
                channel(background[2]),
                (alpha * 255.0).round() as u8,
            ]);
        }
    }
    rgba
}

fn in_rounded_square(u: f64, v: f64) -> bool {
    let (margin, radius) = (0.04, 0.24);
    let (lo, hi) = (margin + radius, 1.0 - margin - radius);
    let dx = (u.clamp(lo, hi) - u).abs();
    let dy = (v.clamp(lo, hi) - v).abs();
    u >= margin
        && u <= 1.0 - margin
        && v >= margin
        && v <= 1.0 - margin
        && dx * dx + dy * dy <= radius * radius
}

/// Œil en amande : intersection de deux disques décalés verticalement.
fn in_eye(u: f64, v: f64) -> bool {
    let (r, d) = (0.46, 0.27);
    let in_disc = |cy: f64| (u - 0.5).powi(2) + (v - cy).powi(2) <= r * r;
    in_disc(0.5 + d) && in_disc(0.5 - d)
}

fn in_pupil(u: f64, v: f64) -> bool {
    (u - 0.5).powi(2) + (v - 0.5).powi(2) <= 0.115 * 0.115
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn taille_et_transparence() {
        let image = draw(32, NORMAL);
        assert_eq!(image.len(), 32 * 32 * 4);
        assert_eq!(image[3], 0, "coin transparent");
        let center = ((16 * 32 + 16) * 4) as usize;
        assert_eq!(
            &image[center..center + 4],
            &[79, 70, 229, 255],
            "pupille de la couleur du fond"
        );
    }
}
