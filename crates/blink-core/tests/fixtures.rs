//! Chaque mail de tests/fixtures porte l'en-tête `X-Blink-Expected` : le code
//! attendu, ou `none` s'il ne faut rien copier.

use std::fs;
use std::path::PathBuf;

use blink_core::detect::{detect_in_message, parse_message};

fn fixtures(dir: &str) -> Vec<(String, Vec<u8>, Option<String>)> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(dir);
    let mut files: Vec<_> = fs::read_dir(&root)
        .expect("dossier de fixtures")
        .map(|e| e.expect("entrée").path())
        .filter(|p| p.extension().is_some_and(|e| e == "eml"))
        .collect();
    files.sort();
    files
        .into_iter()
        .map(|path| {
            let source = fs::read(&path).expect("lecture");
            let text = String::from_utf8_lossy(&source);
            let expected = text
                .lines()
                .find_map(|l| l.strip_prefix("X-Blink-Expected:"))
                .map(|v| v.trim().to_owned())
                .unwrap_or_else(|| {
                    panic!("{} : en-tête X-Blink-Expected manquant", path.display())
                });
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            (name, source, (expected != "none").then_some(expected))
        })
        .collect()
}

#[test]
fn mails_avec_code() {
    let all = fixtures("with-code");
    assert!(all.len() >= 15, "au moins 15 mails avec code");
    let mut failures = Vec::new();
    for (name, source, expected) in &all {
        let message = parse_message(source).expect("mail lisible");
        let found = detect_in_message(&message).map(|m| m.code);
        if found != *expected {
            failures.push(format!("{name} : attendu {expected:?}, trouvé {found:?}"));
        }
    }
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

#[test]
fn mails_sans_code() {
    let all = fixtures("without-code");
    assert!(all.len() >= 10, "au moins 10 mails sans code");
    let mut failures = Vec::new();
    for (name, source, _) in &all {
        let message = parse_message(source).expect("mail lisible");
        if let Some(found) = detect_in_message(&message) {
            failures.push(format!(
                "{name} : faux positif {} (score {})",
                found.code, found.score
            ));
        }
    }
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}
