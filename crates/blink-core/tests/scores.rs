//! `cargo test -p blink-core --release --test scores -- --ignored --nocapture`
//! affiche le score et le temps de détection de chaque mail de test.

use std::fs;
use std::path::PathBuf;
use std::time::Instant;

use blink_core::detect::{detect_in_message, parse_message};

#[test]
#[ignore]
fn scores() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures");
    for dir in ["with-code", "without-code"] {
        let mut files: Vec<_> = fs::read_dir(root.join(dir))
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        files.sort();
        for path in files
            .into_iter()
            .filter(|p| p.extension().is_some_and(|e| e == "eml"))
        {
            let source = fs::read(&path).unwrap();
            let start = Instant::now();
            let message = parse_message(&source).unwrap();
            let found = detect_in_message(&message);
            let elapsed = start.elapsed();
            println!(
                "{dir:13} {:40} {:16} {:>6.2} ms",
                path.file_name().unwrap().to_string_lossy(),
                found
                    .map(|m| format!("{} {}", m.code, m.score))
                    .unwrap_or("-".into()),
                elapsed.as_secs_f64() * 1000.0
            );
        }
    }
}
