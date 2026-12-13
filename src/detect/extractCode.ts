/**
 * Détection d'un code de vérification dans un mail.
 *
 * Fonction pure : aucun accès réseau, disque ou presse-papiers. Elle ne dépend
 * pas du fournisseur de mail.
 *
 * Principe : on repère des candidats (formats de codes), on rejette ceux qui
 * ressemblent à autre chose (année, montant, téléphone, commande, code postal,
 * code promo…), puis on note ceux qui restent selon la proximité d'un mot-clé.
 * En cas de doute (score trop bas ou deux codes différents trop proches), on
 * ne renvoie rien.
 */

export interface CodeMatch {
  /** Le code tel qu'il doit être copié (sans espaces ni tirets de présentation). */
  code: string;
  /** Confiance, de 0 à 100. */
  score: number;
}

type Kind = 'digits' | 'grouped' | 'prefixed' | 'alnum';

interface Candidate {
  code: string;
  raw: string;
  start: number;
  end: number;
  kind: Kind;
}

interface Range {
  start: number;
  end: number;
}

/** Score minimal pour copier un code. */
export const THRESHOLD = 60;
/** Écart minimal entre le meilleur code et un second code différent. */
const AMBIGUITY_MARGIN = 15;
/** Au-delà de cette distance (en caractères), un mot-clé ne compte plus. */
const MAX_KEYWORD_DISTANCE = 200;

// --- Mots-clés (cherchés dans un texte en minuscules et sans accents) --------

const POSITIVE =
  /\b(?:codes?|passcode|verification|verifier|verify|otp|connexion|connecter|sign[ -]?in|log[ -]?in|login|security|securite|authentification|authentication|authentifier|2fa|one[ -]time|usage unique)\b/g;

/** Contexte qui disqualifie tout code de la même phrase (promotions). */
const STRONG_NEGATIVE =
  /\b(?:promo|promos|promotion|promotions|promotionnel\w*|reductions?|remises?|discounts?|coupons?|vouchers?|soldes|offres?|offers?|gift|cadeaux?|parrainage|referral|bon d'achat|livraison gratuite|free shipping|checkout)\b|%/g;

/**
 * Contexte qui disqualifie un code s'il est sur la même ligne, à moins de
 * 30 caractères, et plus proche que le mot-clé positif le plus proche.
 * Certaines expressions contiennent un mot-clé positif (« code postal »,
 * « identifiant de connexion ») : le mot-clé positif est alors ignoré.
 */
const WEAK_NEGATIVE =
  /(?:\b(?:code postal|postal code|zip code|code client|code de suivi|tracking code|code article|code produit|product code|code secret|code de retrait|code wi-?fi|code de reservation|booking code|reservations?|booking|identifiant de connexion|commandes?|orders?|factures?|invoices?|references?|ref|suivi|tracking|colis|parcels?|clients?|customer|membre|member|adherent|dossier|contrat|ticket|billet|licen[cs]e|serial|siret|siren|tva|vat|iban|bic|se terminant par|ending in|ends in|tel|telephone|phone|fax|appelez|call|rue|avenue|bd|boulevard|cedex|postal|zip|adresse|address|lieu|location|localisation|ville|city|ip|prix|price|montant|amount|total|solde|balance|identifiant|username|user id|id|reunion|meeting|conference|rang|place|porte)\b|\bn°|#)/g;

// --- Formats de codes (cherchés dans le texte d'origine) ---------------------

/** `G-123456` : lettre de préfixe, on ne copie que les chiffres. */
const PREFIXED = /(?<![\p{L}\p{N}-])[A-Z]-(\d{4,8})(?!\p{N}|[.,:]\p{N}|-)/gu;
/** `123 456`, `123-456`. */
const GROUPED = /(?<![\p{L}\p{N}.,/:+#€$£-])(\d{3,4})[ -](\d{3,4})(?![\p{L}\p{N}/]|[.,:]\p{N})/gu;
/** `123456`. */
const DIGITS = /(?<![\p{L}\p{N}.,/:+#€$£-])\d{4,8}(?![\p{L}\p{N}/]|[.,:]\p{N})/gu;
/** `K7P2QX` : majuscules et chiffres, au moins un de chaque. */
const ALNUM = /(?<![\p{L}\p{N}-])(?=[A-Z0-9]*\d)(?=[A-Z0-9]*[A-Z])[A-Z0-9]{4,8}(?![\p{L}\p{N}-])/gu;

const CURRENCY_AFTER = /^ ?(?:€|\$|£|eur\b|euros?\b|usd\b|chf\b|k€|%)/i;
const CURRENCY_BEFORE = /(?:€|\$|£|\beur|\busd|\bchf) ?$/i;
const UNIT_AFTER =
  /^ ?(?:h\b|min\b|mn\b|sec\b|s\b|ms\b|km\b|m\b|kg\b|g\b|go\b|gb\b|mo\b|mb\b|px\b|ans?\b|years?\b|jours?\b|days?\b|heures?\b|hours?\b|minutes?\b|secondes?\b|seconds?\b|°)/i;
const US_STATE_BEFORE = /\b[A-Z]{2} $/;

// -----------------------------------------------------------------------------

export function extractCode(subject: string, text: string): CodeMatch | null {
  const subjectScores = scoreSegment(normalize(subject));
  const bodyScores = scoreSegment(normalize(text));

  const subjectHasKeyword = findRanges(POSITIVE, fold(normalize(subject))).length > 0;

  const rejected = new Set<string>([...subjectScores.rejected, ...bodyScores.rejected]);
  const final = new Map<string, number>();

  for (const [code, score] of bodyScores.scores) {
    final.set(code, score + (subjectHasKeyword ? 10 : 0));
  }
  for (const [code, score] of subjectScores.scores) {
    const inBody = final.get(code);
    final.set(code, inBody === undefined ? score : Math.max(score, inBody) + 10);
  }

  const ranked = [...final.entries()]
    .filter(([code]) => !rejected.has(code))
    .map(([code, score]) => ({ code, score: Math.min(100, score) }))
    .sort((a, b) => b.score - a.score);

  const best = ranked[0];
  if (!best || best.score < THRESHOLD) return null;

  const second = ranked[1];
  if (second && second.score >= THRESHOLD && best.score - second.score < AMBIGUITY_MARGIN) {
    return null;
  }

  return best;
}

interface SegmentResult {
  /** Meilleur score par code. */
  scores: Map<string, number>;
  /** Codes vus dans un contexte promotionnel : rejetés partout. */
  rejected: Set<string>;
}

function scoreSegment(text: string): SegmentResult {
  const scores = new Map<string, number>();
  const rejected = new Set<string>();
  if (!text) return { scores, rejected };

  const masked = maskLinks(text);
  const folded = fold(masked);

  const weak = findRanges(WEAK_NEGATIVE, folded);
  const strong = findRanges(STRONG_NEGATIVE, folded);
  const positive = findRanges(POSITIVE, folded).filter(
    (p) => !weak.some((n) => overlaps(p, n)) && !strong.some((n) => overlaps(p, n)),
  );

  for (const candidate of findCandidates(masked)) {
    if (isExcludedByShape(candidate, text)) continue;

    const sentence = sentenceAround(masked, candidate);
    if (strong.some((n) => n.start >= sentence.start && n.end <= sentence.end)) {
      rejected.add(candidate.code);
      continue;
    }

    const dPos = minDistance(candidate, positive, masked, 'positive');
    if (dPos > MAX_KEYWORD_DISTANCE) continue;

    const dNeg = minDistance(candidate, weak, masked, 'negative');
    if (dNeg <= 30 && dNeg < dPos) continue;

    let score = dPos <= 40 ? 60 : dPos <= 100 ? 45 : 30;
    if (isDirect(candidate, positive, masked)) score += 15;
    if (isAloneOnLine(candidate, masked)) score += 20;
    score += formatBonus(candidate);

    const previous = scores.get(candidate.code);
    if (previous === undefined || score > previous) scores.set(candidate.code, score);
  }

  return { scores, rejected };
}

function findCandidates(text: string): Candidate[] {
  const out: Candidate[] = [];
  const taken: Range[] = [];
  const push = (c: Candidate): void => {
    if (taken.some((r) => overlaps(r, c))) return;
    taken.push(c);
    out.push(c);
  };

  for (const m of text.matchAll(PREFIXED)) {
    push(candidate(m, m[1] ?? '', 'prefixed'));
  }
  for (const m of text.matchAll(GROUPED)) {
    push(candidate(m, `${m[1] ?? ''}${m[2] ?? ''}`, 'grouped'));
  }
  for (const m of text.matchAll(DIGITS)) {
    push(candidate(m, m[0], 'digits'));
  }
  for (const m of text.matchAll(ALNUM)) {
    push(candidate(m, m[0], 'alnum'));
  }
  return out;
}

function candidate(m: RegExpExecArray | RegExpMatchArray, code: string, kind: Kind): Candidate {
  const start = m.index ?? 0;
  return { code, raw: m[0], start, end: start + m[0].length, kind };
}

/** Rejets qui ne dépendent que de la forme du candidat et de ses voisins immédiats. */
function isExcludedByShape(c: Candidate, text: string): boolean {
  const before = text.slice(Math.max(0, c.start - 6), c.start);
  const after = text.slice(c.end, c.end + 60);

  if (c.kind === 'alnum') return false;

  // Morceau d'un nombre plus long : téléphone, IBAN, identifiant…
  if (/\d[ .-]$/.test(before) || /^[ .-]\d/.test(after)) return true;
  // Téléphone américain : (555) 123-4567
  if (/\) ?$/.test(before)) return true;
  // Montants et unités
  if (CURRENCY_AFTER.test(after) || CURRENCY_BEFORE.test(before)) return true;
  if (UNIT_AFTER.test(after)) return true;

  const digits = c.code;
  // Années
  if (c.kind === 'digits' && isYear(digits)) return true;
  if (c.kind === 'grouped') {
    const groups = c.raw.split(/[ -]/);
    if (groups.every((g) => g.length === 4 && isYear(g))) return true;
  }
  // Codes postaux
  if (c.kind === 'digits' && digits.length === 5) {
    if (US_STATE_BEFORE.test(before)) return true;
    if (looksLikeCity(text, c.end)) return true;
  }
  return false;
}

/**
 * Ville après un code postal : « 75011 Paris », « 69003 LYON »,
 * « 92100 Boulogne-Billancourt », « 75008 Paris Cedex 08 ». Les villes n'ont
 * pas de mot en minuscules : « 48291 Ne le partagez pas » n'en est pas une.
 */
function looksLikeCity(text: string, end: number): boolean {
  const nl = text.indexOf('\n', end);
  const rest = text.slice(end, nl === -1 ? text.length : nl);
  const m = /^ ([^,]{2,40}?) *(?:,|$)/.exec(rest);
  if (!m?.[1]) return false;
  const words = m[1].split(' ').filter(Boolean);
  return (
    words.length <= 4 &&
    words.every((w) => /^[A-ZÀ-Ý]/u.test(w) || /^cedex$/i.test(w) || /^\d{1,2}$/.test(w))
  );
}

function isYear(digits: string): boolean {
  if (digits.length !== 4) return false;
  const n = Number(digits);
  return n >= 1900 && n <= 2099;
}

function formatBonus(c: Candidate): number {
  switch (c.kind) {
    case 'prefixed':
      return 15;
    case 'grouped':
      return 10;
    case 'alnum':
      return -10;
    case 'digits':
      return c.code.length === 6 ? 10 : c.code.length === 4 ? 0 : 5;
  }
}

/**
 * Le mot-clé précède directement le code : « Code : 123456 »,
 * « Your verification code is 123456 ».
 */
function isDirect(c: Candidate, positive: Range[], text: string): boolean {
  let nearest: Range | undefined;
  for (const p of positive) {
    if (p.end <= c.start && (!nearest || p.end > nearest.end)) nearest = p;
  }
  if (!nearest) return false;
  const gap = text.slice(nearest.end, c.start);
  return gap.length <= 30 && !/[\d.!?]/.test(gap);
}

function isAloneOnLine(c: Candidate, text: string): boolean {
  const lineStart = text.lastIndexOf('\n', c.start - 1) + 1;
  const nl = text.indexOf('\n', c.end);
  const lineEnd = nl === -1 ? text.length : nl;
  return text.slice(lineStart, lineEnd).trim() === c.raw;
}

/** Délimite la phrase qui contient le candidat (ligne, ou ponctuation finale). */
function sentenceAround(text: string, c: Range): Range {
  let start = c.start;
  while (start > 0) {
    const ch = text[start - 1];
    if (ch === '\n' || ch === '!' || ch === '?') break;
    if (ch === '.' && /\s/.test(text[start] ?? '')) break;
    start--;
  }
  let end = c.end;
  while (end < text.length) {
    const ch = text[end];
    if (ch === '\n' || ch === '!' || ch === '?') break;
    if (ch === '.' && /\s|$/.test(text[end + 1] ?? '')) break;
    end++;
  }
  return { start, end };
}

/**
 * Distance au mot-clé le plus proche.
 * - positive : avant le code (même plusieurs lignes plus haut), ou après sur la même ligne.
 *   Un mot-clé situé sous le code n'en parle presque jamais.
 * - negative : sur la même ligne uniquement.
 */
function minDistance(c: Range, ranges: Range[], text: string, mode: 'positive' | 'negative'): number {
  let best = Number.POSITIVE_INFINITY;
  for (const r of ranges) {
    let d: number;
    let between: string;
    if (r.end <= c.start) {
      d = c.start - r.end;
      between = text.slice(r.end, c.start);
    } else if (r.start >= c.end) {
      d = r.start - c.end;
      between = text.slice(c.end, r.start);
    } else {
      d = 0;
      between = '';
    }
    const after = r.start >= c.end;
    if (between.includes('\n') && (mode === 'negative' || after)) continue;
    if (d < best) best = d;
  }
  return best;
}

function findRanges(re: RegExp, text: string): Range[] {
  const out: Range[] = [];
  for (const m of text.matchAll(re)) {
    const start = m.index ?? 0;
    out.push({ start, end: start + m[0].length });
  }
  return out;
}

function overlaps(a: Range, b: Range): boolean {
  return a.start < b.end && b.start < a.end;
}

/** Espaces et retours à la ligne homogènes ; caractères invisibles retirés. */
export function normalize(text: string): string {
  return text
    .replace(/\r\n?/g, '\n')
    .replace(/[    \t]/g, ' ')
    .replace(/[​-‍⁠﻿­]/g, '')
    .replace(/[‐-–]/g, '-')
    .split('\n')
    .map((line) => line.replace(/ {2,}/g, ' ').trim())
    .join('\n')
    .replace(/\n{3,}/g, '\n\n')
    .trim();
}

/** Remplace liens et adresses mail par des espaces (même longueur). */
function maskLinks(text: string): string {
  return text.replace(/\bhttps?:\/\/\S+|\bwww\.\S+|[\w.+-]+@[\w-]+(?:\.[\w-]+)+/g, (m) =>
    ' '.repeat(m.length),
  );
}

/**
 * Minuscules sans accents, en conservant exactement la longueur du texte pour
 * que les positions restent valables.
 */
function fold(text: string): string {
  let out = '';
  for (let i = 0; i < text.length; i++) {
    const ch = text[i] ?? '';
    if (ch === '’') {
      out += "'";
      continue;
    }
    const base = (ch.normalize('NFD')[0] ?? ch).toLowerCase();
    out += base.length === 1 ? base : ch;
  }
  return out;
}
