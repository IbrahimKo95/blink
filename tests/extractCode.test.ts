import { describe, expect, it } from 'vitest';
import { extractCode, THRESHOLD } from '../src/detect/extractCode.js';

const code = (subject: string, text: string): string | null => extractCode(subject, text)?.code ?? null;

describe('formats reconnus', () => {
  it.each([
    ['Votre code : 4821', '4821'],
    ['Votre code : 48213', '48213'],
    ['Votre code : 482913', '482913'],
    ['Votre code : 4829137', '4829137'],
    ['Votre code : 48291374', '48291374'],
    ['Your verification code is 123 456', '123456'],
    ['Your verification code is 123-456', '123456'],
    ['Code de vérification : G-123456', '123456'],
    ['Your sign-in code: AB12CD', 'AB12CD'],
    ['Code OTP : 019284', '019284'],
  ])('%s', (text, expected) => {
    expect(code('', text)).toBe(expected);
  });

  it('lit un code présent uniquement dans le sujet', () => {
    expect(code('482913 est votre code de connexion', 'Bonjour, voir le sujet.')).toBe('482913');
  });

  it('tolère les espaces insécables et les caractères invisibles', () => {
    expect(code('', 'Votre code : 482 913​')).toBe('482913');
  });

  it('accepte un code alphanumérique seul sur sa ligne sous le mot-clé', () => {
    expect(code('', 'Here is the code you need to log in:\n\nF7K2Q\n\nThanks')).toBe('F7K2Q');
  });

  it('renvoie un score entre le seuil et 100', () => {
    const result = extractCode('Code de vérification', 'Votre code : 482913');
    expect(result?.score).toBeGreaterThanOrEqual(THRESHOLD);
    expect(result?.score).toBeLessThanOrEqual(100);
  });
});

describe('mot-clé obligatoire', () => {
  it('ignore un nombre sans mot-clé', () => {
    expect(code('Bonjour', 'Nous sommes 482913 à avoir répondu.')).toBeNull();
  });

  it('ignore un nombre trop loin du mot-clé', () => {
    const filler = 'Lorem ipsum dolor sit amet. '.repeat(10);
    expect(code('', `Votre code arrive.\n${filler}\n482913`)).toBeNull();
  });

  it('ignore un mot-clé placé sous le nombre', () => {
    expect(code('', 'Ref interne\n482913\n\nCode de sécurité de la salle')).toBeNull();
  });
});

describe('exclusions', () => {
  it.each([
    ['année', 'Code de vérification envoyé en 2026'],
    ['montant en euros', 'Code : paiement de 1520 € validé'],
    ['montant en dollars', 'Security code charge: $4821'],
    ['montant décimal', 'Code : 1520,30'],
    ['pourcentage', 'Code de sécurité : 2500 %'],
    ['téléphone français', 'Code de vérification ? Appelez le 01 23 45 67 89'],
    ['téléphone américain', 'Verification code help: (555) 123-4567'],
    ['numéro vert', 'Code de connexion perdu ? 0800 123 456'],
    ['numéro de commande', 'Code de connexion pour la commande n° 40291837'],
    ['code postal', 'Code de connexion envoyé depuis 75011 Paris'],
    ['code postal (mot-clé)', 'Code postal : 75011'],
    ['zip américain', 'Security code sent from Austin, TX 78701'],
    ['code promo', 'Profitez de -20% avec le code NOEL26'],
    ['code promo (mot-clé)', 'Votre code promo : 482913'],
    ['date', 'Code envoyé le 13/12/2026'],
    ['heure', 'Code envoyé à 20:53'],
    ['carte', 'Code envoyé à la carte se terminant par 4821'],
    ['identifiant', 'Votre identifiant de connexion : 58204913'],
    ['lien', 'Connexion : https://example.com/login?code=482913'],
    ['adresse mail', 'Code envoyé à 482913@example.com'],
    ['durée', 'Ce code expire dans 1440 minutes'],
    ['minuscules', 'Code secret : ab12cd'],
  ])('%s', (_label, text) => {
    expect(code('', text)).toBeNull();
  });

  it('préfère le code à une référence voisine', () => {
    expect(code('', 'Votre code de vérification : 671209\nRéférence : 99812734')).toBe('671209');
  });

  it('ne copie rien si deux codes différents sont aussi plausibles', () => {
    expect(code('', 'Code A : 482913\nCode B : 771204')).toBeNull();
  });

  it('ne copie rien sur un texte vide', () => {
    expect(extractCode('', '')).toBeNull();
  });
});
