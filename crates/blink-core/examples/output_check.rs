//! Vérifie copie, effacement et notification sur le système réel.
use std::time::{Duration, Instant};

use blink_core::output::TemporaryClipboard;
use blink_core::output::notify::{CodeNotification, notify};

fn main() {
    let mut raw = arboard::Clipboard::new().expect("presse-papiers");
    let saved = raw.get_text().unwrap_or_default();

    let clipboard = TemporaryClipboard::system().expect("presse-papiers");
    let start = Instant::now();
    let copied = clipboard.copy("482913", Some(Duration::from_secs(2)));
    println!(
        "copié : {copied} en {} ms, lu = {}",
        start.elapsed().as_millis(),
        raw.get_text().unwrap_or_default() == "482913"
    );

    let start = Instant::now();
    let shown = notify(&CodeNotification {
        code: "482913".into(),
        from: "Test Blink".into(),
        account: "test@example.com".into(),
        copied: true,
    });
    println!(
        "notification envoyée : {shown} en {} ms",
        start.elapsed().as_millis()
    );

    std::thread::sleep(Duration::from_millis(2500));
    println!(
        "effacé après 2 s : {}",
        raw.get_text().unwrap_or_default().is_empty()
    );

    clipboard.copy("771204", Some(Duration::from_secs(1)));
    raw.set_text("autre chose").unwrap();
    std::thread::sleep(Duration::from_millis(1500));
    println!(
        "contenu changé préservé : {}",
        raw.get_text().unwrap_or_default() == "autre chose"
    );

    raw.set_text(saved).unwrap();
    println!("presse-papiers restauré");
}
