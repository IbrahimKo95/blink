# Blink : cahier des charges V1

## 1. Objectif

Quand un mail contenant un code de vérification arrive, le code est dans le presse-papiers en quelques secondes, sans ouvrir Gmail.

Outil personnel, en local, sans serveur ni service payant.

## 2. Périmètre

**Dans la V1**
- Plusieurs comptes Gmail
- Ligne de commande
- Windows (priorité) et Arch Linux (Hyprland, Wayland)

**Hors V1**
- Icône et interface graphique (V2)
- Outlook (V3, via Microsoft Graph)
- Liens de connexion (magic links)
- Remplissage automatique des champs dans le navigateur
- Mails classés en spam

## 3. Stack

- Node.js (version LTS), TypeScript en mode strict
- `imapflow` (IMAP), `mailparser` (lecture des mails)
- `clipboardy` (presse-papiers), `node-notifier` (notifications)
- `@napi-rs/keyring` (secrets)
- `vitest` (tests)

## 4. Commandes

| Commande | Effet |
|---|---|
| `blink add <email>` | Demande le mot de passe d'application (saisie masquée), teste la connexion, l'enregistre |
| `blink list` | Liste les comptes |
| `blink remove <email>` | Supprime le compte et son secret |
| `blink start` | Surveille tous les comptes |
| `blink test <fichier.eml>` | Affiche le code détecté dans un mail enregistré |

## 5. Fonctionnement

### Réception
- `imap.gmail.com`, port 993, TLS
- Une connexion IDLE par compte, sur `INBOX`
- Ne jamais marquer un mail comme lu, ni le déplacer ou le supprimer
- Reconnexion automatique après veille ou coupure réseau, avec délai croissant
- Au démarrage et à la reconnexion, traiter seulement les mails de moins de 5 minutes
- Ne jamais traiter deux fois le même mail
- La panne d'un compte n'arrête pas les autres

### Détection
- Fonction pure : `(sujet, texte) => { code, score } | null`
- Lire le sujet, le texte brut, et le HTML converti en texte si besoin
- Formats : 4 à 8 chiffres, `123 456`, `123-456`, `G-123456`, alphanumérique en majuscules
- Exiger un mot-clé proche (français et anglais) : code, vérification, verification, OTP, connexion, sign in, security
- Exclure : années, montants, numéros de téléphone, numéros de commande, codes postaux, codes promo
- En cas de doute, ne rien copier

### Copie et notification
- Copier le code, sans espaces ni tirets de présentation
- Notification : code, expéditeur, compte destinataire
- Effacer le presse-papiers après 60 s, seulement s'il contient encore ce code
- Option `autoCopy: false` : notification seule
- Sur Arch, vérifier la présence de `wl-clipboard` et `libnotify`

## 6. Sécurité

- Mots de passe d'application uniquement dans le trousseau du système
- Le fichier de configuration ne contient que les adresses et les options
- Aucun code, sujet, contenu de mail ou secret dans les logs
- Aucun contenu de mail écrit sur le disque
- Aucun appel réseau autre que vers les serveurs de mail
- Les mails de test du dépôt sont anonymisés

## 7. Architecture

```
src/
  cli.ts            commandes
  config.ts         comptes et options
  secrets.ts        trousseau
  sources/
    MailSource.ts   interface commune (Gmail maintenant, Outlook en V3)
    GmailImap.ts
  detect/
    extractCode.ts
  output/
    clipboard.ts
    notify.ts
tests/
  fixtures/         mails .eml anonymisés
```

La détection et la sortie ne dépendent jamais du fournisseur de mail.

## 8. Étapes

1. `extractCode` et ses tests, avec au moins 15 mails avec code et 10 sans code
2. Gestion des comptes et du trousseau
3. `GmailImap` avec un seul compte
4. Copie et notification
5. Multi-comptes et reconnexion
6. README : création d'un mot de passe d'application, installation, lancement au démarrage sur Windows et Arch

## 9. Critères de validation

- Un code reçu est copié en moins de 10 s
- Tous les mails de test passent, sans aucun faux positif
- Deux comptes fonctionnent en même temps
- Après une mise en veille, la surveillance reprend seule
- Aucun secret ni code dans les logs et les fichiers
