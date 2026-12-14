//! Génère toutes les icônes de Blink à partir du logo source :
//!
//! ```text
//! cargo run -p gen-icons
//! ```
//!
//! - icônes de l'application (PNG, ICO) depuis `crates/blink-app/icons/src/logo.svg` ;
//! - pictogrammes de la zone de notification, monochromes, pour barre des
//!   tâches sombre ou claire, avec une pastille selon l'état.

use std::fs;
use std::path::{Path, PathBuf};

use resvg::{tiny_skia, usvg};

/// Pupille du logo (étoile à quatre branches), dans son repère 1024 × 1024.
/// Pour le pictogramme, un œil un peu plus ouvert : l'étoile garde une marge
/// lisible même en 16 px.
const GLYPH_LENS: &str = "M188 512 C 310 250, 714 250, 836 512 C 714 774, 310 774, 188 512 Z";
const STAR: &str = "M512 380 C 521 466, 558 503, 644 512 C 558 521, 521 558, 512 644 C 503 558, 466 521, 380 512 C 466 503, 503 466, 512 380 Z";

/// L'œil occupe la largeur du pictogramme 32 × 32 (1 px de marge).
const TO_GLYPH: &str = "translate(-7.7037 -7.7037) scale(0.0462963)";

const TRAY_SIZE: u32 = 32;

struct State {
    name: &'static str,
    badge: Option<&'static str>,
    opacity: f32,
}

const STATES: [State; 4] = [
    State {
        name: "ok",
        badge: None,
        opacity: 1.0,
    },
    State {
        name: "reconnecting",
        badge: Some("#F5A524"),
        opacity: 1.0,
    },
    State {
        name: "error",
        badge: Some("#EF4444"),
        opacity: 1.0,
    },
    State {
        name: "paused",
        badge: None,
        opacity: 0.45,
    },
];

/// Couleur du pictogramme selon la barre des tâches.
const THEMES: [(&str, &str); 2] = [("on-dark", "#FFFFFF"), ("on-light", "#1C1C21")];

fn tray_svg(color: &str, state: &State) -> String {
    tray_svg_with_id(color, state, "m")
}

fn tray_svg_with_id(color: &str, state: &State, id: &str) -> String {
    let (cut, badge) = match state.badge {
        Some(fill) => (
            r#"<circle cx="25.5" cy="25" r="7" fill="black"/>"#.to_owned(),
            format!(r#"<circle cx="25.5" cy="25" r="5" fill="{fill}"/>"#),
        ),
        None => (String::new(), String::new()),
    };
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32">
  <defs>
    <mask id="{id}" maskUnits="userSpaceOnUse" x="0" y="0" width="32" height="32">
      <rect width="32" height="32" fill="white"/>
      <g transform="{TO_GLYPH}">
        <path fill="black" transform="translate(512 512) scale(1.12) translate(-512 -512)" d="{STAR}"/>
      </g>
      {cut}
    </mask>
  </defs>
  <g mask="url(#{id})" opacity="{opacity}">
    <path fill="{color}" transform="{TO_GLYPH}" d="{GLYPH_LENS}"/>
  </g>
  {badge}
</svg>"#,
        opacity = state.opacity,
    )
}

fn render(svg: &str, size: u32) -> Vec<u8> {
    let tree = usvg::Tree::from_str(svg, &usvg::Options::default(), &usvg::Resolvers::default())
        .expect("SVG invalide");
    let mut pixmap = tiny_skia::Pixmap::new(size, size).expect("taille");
    let scale = size as f32 / tree.size().width();
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    pixmap.encode_png().expect("PNG")
}

/// ICO contenant des images PNG (accepté par Windows depuis Vista).
fn ico(svg: &str, sizes: &[u32]) -> Vec<u8> {
    let images: Vec<Vec<u8>> = sizes.iter().map(|&s| render(svg, s)).collect();
    let mut out = vec![0, 0, 1, 0];
    out.extend_from_slice(&(sizes.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * sizes.len() as u32;
    for (size, image) in sizes.iter().zip(&images) {
        let dim = if *size >= 256 { 0 } else { *size as u8 };
        out.extend_from_slice(&[dim, dim, 0, 0, 1, 0, 32, 0]);
        out.extend_from_slice(&(image.len() as u32).to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += image.len() as u32;
    }
    for image in images {
        out.extend_from_slice(&image);
    }
    out
}

fn write(path: &Path, bytes: &[u8]) {
    fs::write(path, bytes).unwrap_or_else(|e| panic!("{} : {e}", path.display()));
}

fn main() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../crates/blink-app/icons");
    let logo = fs::read_to_string(root.join("src/logo.svg")).expect("logo.svg");

    for (name, size) in [
        ("32x32.png", 32),
        ("128x128.png", 128),
        ("128x128@2x.png", 256),
        ("icon.png", 512),
    ] {
        write(&root.join(name), &render(&logo, size));
    }
    write(
        &root.join("icon.ico"),
        &ico(&logo, &[16, 20, 24, 32, 40, 48, 64, 256]),
    );

    let tray = root.join("tray");
    fs::create_dir_all(&tray).expect("dossier tray");
    for (theme, color) in THEMES {
        for state in &STATES {
            let svg = tray_svg(color, state);
            write(
                &tray.join(format!("{theme}-{}.png", state.name)),
                &render(&svg, TRAY_SIZE),
            );
        }
    }
    println!("icônes écrites dans {}", root.display());

    // Aperçu (non versionné) : pictogrammes agrandis sur fond sombre et clair,
    // et le logo aux petites tailles.
    if let Some(out) = std::env::args().nth(1) {
        let mut sheet = String::from(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 560 300"><rect width="560" height="150" fill="#1f1f23"/><rect y="150" width="560" height="150" fill="#f3f3f3"/>"##,
        );
        for (row, (theme, color)) in THEMES.iter().enumerate() {
            for (col, state) in STATES.iter().enumerate() {
                let svg = tray_svg_with_id(color, state, &format!("m{theme}{col}"));
                let inner = svg.replacen(
                    "<svg ",
                    &format!(
                        r#"<svg x="{}" y="{}" width="96" height="96" "#,
                        24 + col as u32 * 136,
                        27 + row as u32 * 150
                    ),
                    1,
                );
                sheet.push_str(&inner);
            }
        }
        sheet.push_str("</svg>");
        write(Path::new(&out), &render(&sheet, 1120));
        let small = render(&logo, 32);
        write(&Path::new(&out).with_extension("logo32.png"), &small);
        println!("aperçu : {out}");
    }
}
