//! Génère les fichiers d'icône de l'application :
//! `cargo run -p blink-core --example gen_icons -- crates/blink-app/icons`
use std::fs;
use std::path::PathBuf;

use blink_core::icon::{NORMAL, draw};

fn png(size: u32) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, size, size);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().expect("en-tête PNG");
        writer
            .write_image_data(&draw(size, NORMAL))
            .expect("image PNG");
    }
    out
}

/// ICO contenant des images PNG (accepté par Windows depuis Vista).
fn ico(sizes: &[u32]) -> Vec<u8> {
    let images: Vec<Vec<u8>> = sizes.iter().map(|&s| png(s)).collect();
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

fn main() {
    let dir = PathBuf::from(std::env::args().nth(1).expect("dossier de sortie"));
    fs::create_dir_all(&dir).unwrap();
    for (name, size) in [
        ("32x32.png", 32),
        ("128x128.png", 128),
        ("128x128@2x.png", 256),
        ("icon.png", 512),
    ] {
        fs::write(dir.join(name), png(size)).unwrap();
    }
    fs::write(dir.join("icon.ico"), ico(&[16, 24, 32, 48, 64, 256])).unwrap();
    println!("icônes écrites dans {}", dir.display());
}
