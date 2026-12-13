use blink_core::detect::{THRESHOLD, extract_code};

fn code(subject: &str, text: &str) -> Option<String> {
    extract_code(subject, text).map(|m| m.code)
}

#[test]
fn formats_reconnus() {
    for (text, expected) in [
        ("Votre code : 4821", "4821"),
        ("Votre code : 48213", "48213"),
        ("Votre code : 482913", "482913"),
        ("Votre code : 4829137", "4829137"),
        ("Votre code : 48291374", "48291374"),
        ("Your verification code is 123 456", "123456"),
        ("Your verification code is 123-456", "123456"),
        ("Code de vérification : G-123456", "123456"),
        ("Your sign-in code: AB12CD", "AB12CD"),
        ("Code OTP : 019284", "019284"),
    ] {
        assert_eq!(code("", text).as_deref(), Some(expected), "{text}");
    }
}

#[test]
fn code_dans_le_sujet() {
    assert_eq!(
        code(
            "482913 est votre code de connexion",
            "Bonjour, voir le sujet."
        )
        .as_deref(),
        Some("482913")
    );
}

#[test]
fn espaces_insecables_et_invisibles() {
    assert_eq!(
        code("", "Votre code\u{a0}:\u{202f}482\u{a0}913\u{200b}").as_deref(),
        Some("482913")
    );
}

#[test]
fn alphanumerique_seul_sur_sa_ligne() {
    assert_eq!(
        code(
            "",
            "Here is the code you need to log in:\n\nF7K2Q\n\nThanks"
        )
        .as_deref(),
        Some("F7K2Q")
    );
}

#[test]
fn score_entre_seuil_et_100() {
    let m = extract_code("Code de vérification", "Votre code : 482913").expect("code");
    assert!(m.score as i32 >= THRESHOLD && m.score <= 100);
}

#[test]
fn mot_cle_obligatoire() {
    assert_eq!(code("Bonjour", "Nous sommes 482913 à avoir répondu."), None);
    let filler = "Lorem ipsum dolor sit amet. ".repeat(10);
    assert_eq!(
        code("", &format!("Votre code arrive.\n{filler}\n482913")),
        None
    );
    assert_eq!(
        code("", "Ref interne\n482913\n\nCode de sécurité de la salle"),
        None
    );
}

#[test]
fn exclusions() {
    for (label, text) in [
        ("année", "Code de vérification envoyé en 2026"),
        ("montant en euros", "Code : paiement de 1520 € validé"),
        ("montant en dollars", "Security code charge: $4821"),
        ("montant décimal", "Code : 1520,30"),
        ("pourcentage", "Code de sécurité : 2500 %"),
        (
            "téléphone français",
            "Code de vérification ? Appelez le 01 23 45 67 89",
        ),
        (
            "téléphone américain",
            "Verification code help: (555) 123-4567",
        ),
        ("numéro vert", "Code de connexion perdu ? 0800 123 456"),
        (
            "numéro de commande",
            "Code de connexion pour la commande n° 40291837",
        ),
        ("code postal", "Code de connexion envoyé depuis 75011 Paris"),
        ("code postal (mot-clé)", "Code postal : 75011"),
        ("zip américain", "Security code sent from Austin, TX 78701"),
        ("code promo", "Profitez de -20% avec le code NOEL26"),
        ("code promo (mot-clé)", "Votre code promo : 482913"),
        ("date", "Code envoyé le 13/12/2026"),
        ("heure", "Code envoyé à 20:53"),
        ("carte", "Code envoyé à la carte se terminant par 4821"),
        ("identifiant", "Votre identifiant de connexion : 58204913"),
        ("lien", "Connexion : https://example.com/login?code=482913"),
        ("adresse mail", "Code envoyé à 482913@example.com"),
        ("durée", "Ce code expire dans 1440 minutes"),
        ("minuscules", "Code secret : ab12cd"),
    ] {
        assert_eq!(code("", text), None, "{label} : {text}");
    }
}

#[test]
fn prefere_le_code_a_une_reference() {
    assert_eq!(
        code(
            "",
            "Votre code de vérification : 671209\nRéférence : 99812734"
        )
        .as_deref(),
        Some("671209")
    );
}

#[test]
fn doute_entre_deux_codes() {
    assert_eq!(code("", "Code A : 482913\nCode B : 771204"), None);
}

#[test]
fn texte_vide() {
    assert_eq!(extract_code("", ""), None);
}
