//! Détection d'un code de vérification dans un mail.
//!
//! Fonction pure : aucun accès réseau, disque ou presse-papiers, et aucune
//! dépendance au fournisseur de mail.
//!
//! Principe : on repère des candidats (formats de codes), on rejette ceux qui
//! ressemblent à autre chose (année, montant, téléphone, commande, code postal,
//! code promo…), puis on note ceux qui restent selon la proximité d'un mot-clé.
//! En cas de doute (score trop bas ou deux codes différents trop proches), on
//! ne renvoie rien.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use regex::Regex;
use unicode_normalization::UnicodeNormalization;

/// Code trouvé.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodeMatch {
    /// Le code tel qu'il doit être copié (sans espaces ni tirets de présentation).
    pub code: String,
    /// Confiance, de 0 à 100.
    pub score: u32,
}

/// Score minimal pour copier un code.
pub const THRESHOLD: i32 = 60;
/// Écart minimal entre le meilleur code et un second code différent.
const AMBIGUITY_MARGIN: i32 = 15;
/// Au-delà de cette distance (en caractères), un mot-clé ne compte plus.
const MAX_KEYWORD_DISTANCE: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Digits,
    Grouped,
    Prefixed,
    Alnum,
}

/// Intervalle en indices de caractères.
#[derive(Debug, Clone, Copy)]
struct Range {
    start: usize,
    end: usize,
}

impl Range {
    fn overlaps(self, other: Range) -> bool {
        self.start < other.end && other.start < self.end
    }
}

#[derive(Debug)]
struct Candidate {
    code: String,
    range: Range,
    kind: Kind,
}

fn re(pattern: &str) -> Regex {
    Regex::new(pattern).expect("expression régulière valide")
}

// --- Mots-clés (cherchés dans un texte en minuscules et sans accents) --------

static POSITIVE: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"\b(?:codes?|passcode|verification|verifier|verify|otp|connexion|connecter|sign[ -]?in|log[ -]?in|login|security|securite|authentification|authentication|authentifier|2fa|one[ -]time|usage unique)\b",
    )
});

/// Contexte qui disqualifie tout code de la même phrase (promotions).
static STRONG_NEGATIVE: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"\b(?:promo|promos|promotion|promotions|promotionnel\w*|reductions?|remises?|discounts?|coupons?|vouchers?|soldes|offres?|offers?|gift|cadeaux?|parrainage|referral|bon d'achat|livraison gratuite|free shipping|checkout)\b|%",
    )
});

/// Contexte qui disqualifie un code s'il est sur la même ligne, à moins de
/// 30 caractères, et plus proche que le mot-clé positif le plus proche.
/// Certaines expressions contiennent un mot-clé positif (« code postal »,
/// « identifiant de connexion ») : le mot-clé positif est alors ignoré.
static WEAK_NEGATIVE: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?:\b(?:code postal|postal code|zip code|code client|code de suivi|tracking code|code article|code produit|product code|code secret|code de retrait|code wi-?fi|code de reservation|booking code|reservations?|booking|identifiant de connexion|commandes?|orders?|factures?|invoices?|references?|ref|suivi|tracking|colis|parcels?|clients?|customer|membre|member|adherent|dossier|contrat|ticket|billet|licen[cs]e|serial|siret|siren|tva|vat|iban|bic|se terminant par|ending in|ends in|tel|telephone|phone|fax|appelez|call|rue|avenue|bd|boulevard|cedex|postal|zip|adresse|address|lieu|location|localisation|ville|city|ip|prix|price|montant|amount|total|solde|balance|identifiant|username|user id|id|reunion|meeting|conference|rang|place|porte)\b|\bn°|#)",
    )
});

// --- Formats de codes (cherchés dans le texte d'origine) ---------------------

/// `G-123456` : lettre de préfixe, on ne copie que les chiffres.
static PREFIXED: LazyLock<Regex> = LazyLock::new(|| re(r"[A-Z]-([0-9]{4,8})"));
/// `123 456`, `123-456`.
static GROUPED: LazyLock<Regex> = LazyLock::new(|| re(r"([0-9]{3,4})[ -]([0-9]{3,4})"));
/// `123456`.
static DIGITS: LazyLock<Regex> = LazyLock::new(|| re(r"[0-9]{4,8}"));
/// Suite de majuscules et chiffres (filtrée ensuite : 4 à 8, au moins un de chaque).
static ALNUM_RUN: LazyLock<Regex> = LazyLock::new(|| re(r"[A-Z0-9]+"));

static CURRENCY_AFTER: LazyLock<Regex> =
    LazyLock::new(|| re(r"(?i)^ ?(?:€|\$|£|eur\b|euros?\b|usd\b|chf\b|k€|%)"));
static CURRENCY_BEFORE: LazyLock<Regex> =
    LazyLock::new(|| re(r"(?i)(?:€|\$|£|\beur|\busd|\bchf) ?$"));
static UNIT_AFTER: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?i)^ ?(?:h\b|min\b|mn\b|sec\b|s\b|ms\b|km\b|m\b|kg\b|g\b|go\b|gb\b|mo\b|mb\b|px\b|ans?\b|years?\b|jours?\b|days?\b|heures?\b|hours?\b|minutes?\b|secondes?\b|seconds?\b|°)",
    )
});
static US_STATE_BEFORE: LazyLock<Regex> = LazyLock::new(|| re(r"\b[A-Z]{2} $"));
static CITY_LINE: LazyLock<Regex> = LazyLock::new(|| re(r"^ ([^,]{2,40}?) *(?:,|$)"));
static PART_OF_NUMBER_BEFORE: LazyLock<Regex> = LazyLock::new(|| re(r"[0-9][ .-]$"));
static PART_OF_NUMBER_AFTER: LazyLock<Regex> = LazyLock::new(|| re(r"^[ .-][0-9]"));
static PHONE_PAREN_BEFORE: LazyLock<Regex> = LazyLock::new(|| re(r"\) ?$"));
static LINKS: LazyLock<Regex> = LazyLock::new(|| {
    re(r"\bhttps?://\S+|\bwww\.\S+|[A-Za-z0-9_.+-]+@[A-Za-z0-9_-]+(?:\.[A-Za-z0-9_-]+)+")
});

// -----------------------------------------------------------------------------

/// Cherche un code de vérification dans le sujet et le texte d'un mail.
pub fn extract_code(subject: &str, text: &str) -> Option<CodeMatch> {
    let subject = normalize(subject);
    let body = normalize(text);

    let subject_result = score_segment(&subject);
    let body_result = score_segment(&body);
    let subject_has_keyword = POSITIVE.is_match(&fold(&subject));

    let rejected: HashSet<&String> = subject_result
        .rejected
        .iter()
        .chain(&body_result.rejected)
        .collect();
    let mut scores: HashMap<String, i32> = HashMap::new();

    for (code, score) in &body_result.scores {
        scores.insert(
            code.clone(),
            score + if subject_has_keyword { 10 } else { 0 },
        );
    }
    for (code, score) in &subject_result.scores {
        let merged = match scores.get(code) {
            Some(in_body) => (*score).max(*in_body) + 10,
            None => *score,
        };
        scores.insert(code.clone(), merged);
    }

    let mut ranked: Vec<(String, i32)> = scores
        .into_iter()
        .filter(|(code, _)| !rejected.contains(code))
        .map(|(code, score)| (code, score.min(100)))
        .collect();
    // Tri stable et déterministe : score décroissant, puis code.
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

    let (best_code, best_score) = ranked.first()?.clone();
    if best_score < THRESHOLD {
        return None;
    }
    if let Some((_, second)) = ranked.get(1)
        && *second >= THRESHOLD
        && best_score - second < AMBIGUITY_MARGIN
    {
        return None;
    }
    Some(CodeMatch {
        code: best_code,
        score: best_score.max(0) as u32,
    })
}

struct SegmentResult {
    /// Meilleur score par code.
    scores: HashMap<String, i32>,
    /// Codes vus dans un contexte promotionnel : rejetés partout.
    rejected: HashSet<String>,
}

/// Texte indexé par caractère : les positions sont des indices de caractères.
struct Indexed {
    text: String,
    chars: Vec<char>,
    /// Indice de caractère pour chaque octet (et la fin).
    byte_to_char: Vec<usize>,
}

impl Indexed {
    fn new(text: String) -> Self {
        let chars: Vec<char> = text.chars().collect();
        let mut byte_to_char = vec![0; text.len() + 1];
        for (char_index, (byte, ch)) in text.char_indices().enumerate() {
            for offset in 0..ch.len_utf8() {
                byte_to_char[byte + offset] = char_index;
            }
        }
        byte_to_char[text.len()] = chars.len();
        Self {
            text,
            chars,
            byte_to_char,
        }
    }

    fn char_at(&self, byte: usize) -> usize {
        self.byte_to_char[byte]
    }

    fn get(&self, index: usize) -> Option<char> {
        self.chars.get(index).copied()
    }

    fn slice(&self, start: usize, end: usize) -> String {
        let end = end.min(self.chars.len());
        let start = start.min(end);
        self.chars[start..end].iter().collect()
    }

    fn ranges(&self, regex: &Regex) -> Vec<Range> {
        regex
            .find_iter(&self.text)
            .map(|m| Range {
                start: self.char_at(m.start()),
                end: self.char_at(m.end()),
            })
            .collect()
    }
}

fn score_segment(text: &str) -> SegmentResult {
    let mut scores: HashMap<String, i32> = HashMap::new();
    let mut rejected: HashSet<String> = HashSet::new();
    if text.is_empty() {
        return SegmentResult { scores, rejected };
    }

    let original = Indexed::new(text.to_owned());
    let masked = Indexed::new(mask_links(text));
    let folded = Indexed::new(fold(&masked.text));

    let weak = folded.ranges(&WEAK_NEGATIVE);
    let strong = folded.ranges(&STRONG_NEGATIVE);
    let positive: Vec<Range> = folded
        .ranges(&POSITIVE)
        .into_iter()
        .filter(|p| !weak.iter().any(|n| p.overlaps(*n)) && !strong.iter().any(|n| p.overlaps(*n)))
        .collect();

    for candidate in find_candidates(&masked) {
        if is_excluded_by_shape(&candidate, &original) {
            continue;
        }

        let sentence = sentence_around(&masked, candidate.range);
        if strong
            .iter()
            .any(|n| n.start >= sentence.start && n.end <= sentence.end)
        {
            rejected.insert(candidate.code);
            continue;
        }

        let d_pos = min_distance(candidate.range, &positive, &masked, Mode::Positive);
        if d_pos > MAX_KEYWORD_DISTANCE {
            continue;
        }
        let d_neg = min_distance(candidate.range, &weak, &masked, Mode::Negative);
        if d_neg <= 30 && d_neg < d_pos {
            continue;
        }

        let mut score: i32 = if d_pos <= 40 {
            60
        } else if d_pos <= 100 {
            45
        } else {
            30
        };
        if is_direct(candidate.range, &positive, &masked) {
            score += 15;
        }
        if is_alone_on_line(candidate.range, &masked) {
            score += 20;
        }
        score += format_bonus(&candidate);

        let entry = scores.entry(candidate.code).or_insert(score);
        if score > *entry {
            *entry = score;
        }
    }

    SegmentResult { scores, rejected }
}

fn find_candidates(text: &Indexed) -> Vec<Candidate> {
    let mut out: Vec<Candidate> = Vec::new();
    let mut push = |candidate: Candidate| {
        if out.iter().any(|c| c.range.overlaps(candidate.range)) {
            return;
        }
        out.push(candidate);
    };

    let is_word = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
    let is_numeric = |c: Option<char>| c.is_some_and(char::is_numeric);
    // Après un candidat numérique : ni chiffre, ni « / », ni « .5 », « ,5 », « :5 ».
    let numeric_tail_ok = |text: &Indexed, end: usize, allow_letter: bool| {
        let next = text.get(end);
        if is_numeric(next) || next == Some('/') {
            return false;
        }
        if !allow_letter && is_word(next) {
            return false;
        }
        !(matches!(next, Some('.' | ',' | ':')) && is_numeric(text.get(end + 1)))
    };
    const NUMBER_BEFORE: &[char] = &['.', ',', '/', ':', '+', '#', '€', '$', '£', '-'];

    for_each_match(text, &PREFIXED, |range, caps| {
        let before = range.start.checked_sub(1).and_then(|i| text.get(i));
        let next = text.get(range.end);
        let ok = !is_word(before)
            && before != Some('-')
            && !is_numeric(next)
            && next != Some('-')
            && !(matches!(next, Some('.' | ',' | ':')) && is_numeric(text.get(range.end + 1)));
        if ok {
            push(Candidate {
                code: caps[1].to_owned(),
                range,
                kind: Kind::Prefixed,
            });
        }
        ok
    });

    for_each_match(text, &GROUPED, |range, caps| {
        let before = range.start.checked_sub(1).and_then(|i| text.get(i));
        let ok = !is_word(before)
            && !before.is_some_and(|c| NUMBER_BEFORE.contains(&c))
            && numeric_tail_ok(text, range.end, false);
        if ok {
            push(Candidate {
                code: format!("{}{}", &caps[1], &caps[2]),
                range,
                kind: Kind::Grouped,
            });
        }
        ok
    });

    for_each_match(text, &DIGITS, |range, caps| {
        let before = range.start.checked_sub(1).and_then(|i| text.get(i));
        let ok = !is_word(before)
            && !before.is_some_and(|c| NUMBER_BEFORE.contains(&c))
            && numeric_tail_ok(text, range.end, false);
        if ok {
            push(Candidate {
                code: caps[0].to_owned(),
                range,
                kind: Kind::Digits,
            });
        }
        ok
    });

    for m in ALNUM_RUN.find_iter(&text.text) {
        let range = Range {
            start: text.char_at(m.start()),
            end: text.char_at(m.end()),
        };
        let run = m.as_str();
        let before = range.start.checked_sub(1).and_then(|i| text.get(i));
        let after = text.get(range.end);
        if (4..=8).contains(&run.len())
            && run.bytes().any(|b| b.is_ascii_digit())
            && run.bytes().any(|b| b.is_ascii_uppercase())
            && !is_word(before)
            && before != Some('-')
            && !is_word(after)
            && after != Some('-')
        {
            push(Candidate {
                code: run.to_owned(),
                range,
                kind: Kind::Alnum,
            });
        }
    }

    out
}

/// Parcourt les correspondances d'une expression en réessayant un caractère
/// plus loin quand la vérification des bords échoue (équivalent d'un
/// lookbehind/lookahead, que le moteur `regex` n'a pas).
fn for_each_match(
    text: &Indexed,
    regex: &Regex,
    mut accept: impl FnMut(Range, &regex::Captures) -> bool,
) {
    let mut from = 0;
    while from <= text.text.len() {
        let Some(caps) = regex.captures_at(&text.text, from) else {
            break;
        };
        let m = caps.get(0).expect("correspondance complète");
        let range = Range {
            start: text.char_at(m.start()),
            end: text.char_at(m.end()),
        };
        if accept(range, &caps) {
            from = m.end();
        } else {
            from = m.start()
                + text.text[m.start()..]
                    .chars()
                    .next()
                    .map_or(1, char::len_utf8);
        }
    }
}

/// Rejets qui ne dépendent que de la forme du candidat et de ses voisins immédiats.
fn is_excluded_by_shape(candidate: &Candidate, text: &Indexed) -> bool {
    if candidate.kind == Kind::Alnum {
        return false;
    }
    let range = candidate.range;
    let before = text.slice(range.start.saturating_sub(6), range.start);
    let after = text.slice(range.end, range.end + 60);

    // Morceau d'un nombre plus long : téléphone, IBAN, identifiant…
    if PART_OF_NUMBER_BEFORE.is_match(&before) || PART_OF_NUMBER_AFTER.is_match(&after) {
        return true;
    }
    // Téléphone américain : (555) 123-4567
    if PHONE_PAREN_BEFORE.is_match(&before) {
        return true;
    }
    // Montants et unités
    if CURRENCY_AFTER.is_match(&after)
        || CURRENCY_BEFORE.is_match(&before)
        || UNIT_AFTER.is_match(&after)
    {
        return true;
    }

    let digits = &candidate.code;
    match candidate.kind {
        Kind::Digits if is_year(digits) => return true,
        Kind::Grouped => {
            let raw = text.slice(range.start, range.end);
            if raw.split([' ', '-']).all(|g| g.len() == 4 && is_year(g)) {
                return true;
            }
        }
        _ => {}
    }
    // Codes postaux
    if candidate.kind == Kind::Digits && digits.len() == 5 {
        if US_STATE_BEFORE.is_match(&before) {
            return true;
        }
        if looks_like_city(text, range.end) {
            return true;
        }
    }
    false
}

/// Ville après un code postal : « 75011 Paris », « 69003 LYON »,
/// « 92100 Boulogne-Billancourt », « 75008 Paris Cedex 08 ». Les villes n'ont
/// pas de mot en minuscules : « 48291 Ne le partagez pas » n'en est pas une.
fn looks_like_city(text: &Indexed, end: usize) -> bool {
    let line_end = (end..text.chars.len())
        .find(|&i| text.chars[i] == '\n')
        .unwrap_or(text.chars.len());
    let rest = text.slice(end, line_end);
    let Some(caps) = CITY_LINE.captures(&rest) else {
        return false;
    };
    let words: Vec<&str> = caps[1].split(' ').filter(|w| !w.is_empty()).collect();
    words.len() <= 4
        && words.iter().all(|w| {
            let first = w.chars().next();
            first.is_some_and(|c| c.is_ascii_uppercase() || ('À'..='Ý').contains(&c))
                || w.eq_ignore_ascii_case("cedex")
                || (w.len() <= 2 && w.bytes().all(|b| b.is_ascii_digit()))
        })
}

fn is_year(digits: &str) -> bool {
    digits.len() == 4
        && digits
            .parse::<u32>()
            .is_ok_and(|n| (1900..=2099).contains(&n))
}

fn format_bonus(candidate: &Candidate) -> i32 {
    match candidate.kind {
        Kind::Prefixed => 15,
        Kind::Grouped => 10,
        Kind::Alnum => -10,
        Kind::Digits => match candidate.code.len() {
            6 => 10,
            4 => 0,
            _ => 5,
        },
    }
}

/// Le mot-clé précède directement le code : « Code : 123456 »,
/// « Your verification code is 123456 ».
fn is_direct(candidate: Range, positive: &[Range], text: &Indexed) -> bool {
    let Some(nearest) = positive
        .iter()
        .filter(|p| p.end <= candidate.start)
        .max_by_key(|p| p.end)
    else {
        return false;
    };
    let gap = &text.chars[nearest.end..candidate.start];
    gap.len() <= 30
        && !gap
            .iter()
            .any(|c| c.is_ascii_digit() || matches!(c, '.' | '!' | '?'))
}

fn is_alone_on_line(candidate: Range, text: &Indexed) -> bool {
    let line_start = text.chars[..candidate.start]
        .iter()
        .rposition(|&c| c == '\n')
        .map_or(0, |i| i + 1);
    let line_end = (candidate.end..text.chars.len())
        .find(|&i| text.chars[i] == '\n')
        .unwrap_or(text.chars.len());
    text.slice(line_start, line_end).trim() == text.slice(candidate.start, candidate.end)
}

/// Délimite la phrase qui contient le candidat (ligne, ou ponctuation finale).
fn sentence_around(text: &Indexed, candidate: Range) -> Range {
    let chars = &text.chars;
    let mut start = candidate.start;
    while start > 0 {
        let ch = chars[start - 1];
        if ch == '\n' || ch == '!' || ch == '?' {
            break;
        }
        if ch == '.' && chars.get(start).is_some_and(|c| c.is_whitespace()) {
            break;
        }
        start -= 1;
    }
    let mut end = candidate.end;
    while end < chars.len() {
        let ch = chars[end];
        if ch == '\n' || ch == '!' || ch == '?' {
            break;
        }
        if ch == '.' && chars.get(end + 1).is_none_or(|c| c.is_whitespace()) {
            break;
        }
        end += 1;
    }
    Range { start, end }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    /// Avant le code (même plusieurs lignes plus haut), ou après sur la même
    /// ligne : un mot-clé situé sous le code n'en parle presque jamais.
    Positive,
    /// Sur la même ligne uniquement.
    Negative,
}

/// Distance au mot-clé le plus proche.
fn min_distance(candidate: Range, ranges: &[Range], text: &Indexed, mode: Mode) -> usize {
    let mut best = usize::MAX;
    for r in ranges {
        let (distance, between, after) = if r.end <= candidate.start {
            (
                candidate.start - r.end,
                &text.chars[r.end..candidate.start],
                false,
            )
        } else if r.start >= candidate.end {
            (
                r.start - candidate.end,
                &text.chars[candidate.end..r.start],
                true,
            )
        } else {
            (0, &text.chars[0..0], false)
        };
        if between.contains(&'\n') && (mode == Mode::Negative || after) {
            continue;
        }
        best = best.min(distance);
    }
    best
}

/// Espaces et retours à la ligne homogènes ; caractères invisibles retirés.
pub fn normalize(text: &str) -> String {
    let cleaned: String = text
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .chars()
        .filter_map(|c| match c {
            '\u{00a0}' | '\u{2007}' | '\u{2009}' | '\u{202f}' | '\t' => Some(' '),
            '\u{200b}'..='\u{200d}' | '\u{2060}' | '\u{feff}' | '\u{00ad}' => None,
            '\u{2010}'..='\u{2013}' => Some('-'),
            other => Some(other),
        })
        .collect();

    let mut lines: Vec<String> = Vec::new();
    for line in cleaned.split('\n') {
        let mut collapsed = String::with_capacity(line.len());
        let mut previous_space = false;
        for c in line.chars() {
            if c == ' ' {
                if !previous_space {
                    collapsed.push(' ');
                }
                previous_space = true;
            } else {
                collapsed.push(c);
                previous_space = false;
            }
        }
        lines.push(collapsed.trim().to_owned());
    }

    // Au plus une ligne vide d'affilée.
    let mut out = String::with_capacity(cleaned.len());
    let mut blank_run = 0;
    for line in lines {
        if line.is_empty() {
            blank_run += 1;
            if blank_run > 1 {
                continue;
            }
        } else {
            blank_run = 0;
        }
        out.push_str(&line);
        out.push('\n');
    }
    out.trim().to_owned()
}

/// Remplace liens et adresses mail par autant d'espaces que de caractères.
fn mask_links(text: &str) -> String {
    LINKS
        .replace_all(text, |caps: &regex::Captures| {
            " ".repeat(caps[0].chars().count())
        })
        .into_owned()
}

/// Minuscules sans accents, un caractère pour un caractère : les indices de
/// caractères restent valables entre le texte et sa version pliée.
fn fold(text: &str) -> String {
    text.chars()
        .map(|c| {
            if c == '\u{2019}' {
                return '\'';
            }
            let base = c.nfd().next().unwrap_or(c);
            let mut lower = base.to_lowercase();
            match (lower.next(), lower.next()) {
                (Some(l), None) => l,
                _ => c,
            }
        })
        .collect()
}
