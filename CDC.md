# Blink : cahier des charges

## 1. Objectif

Quand un mail contenant un code de vérification arrive, le code est dans le
presse-papiers en quelques secondes, sans ouvrir sa boîte mail.

Blink tourne en arrière-plan avec une icône : on voit d'un coup d'œil s'il
surveille bien les comptes, et on gère tout sans terminal.

Outil personnel, en local, sans serveur ni service payant. Priorité à la
performance : démarrage instantané, mémoire et processeur au plus bas.

## 2. Périmètre

**Inclus**
- Plusieurs comptes Gmail
- Icône dans la zone de notification (Windows) et dans la barre Waybar
  (Hyprland, via StatusNotifierItem)
- Panneau ouvert depuis l'icône : derniers codes, comptes, options
- Historique des derniers codes, en mémoire uniquement
- Ligne de commande
- Windows (priorité) et Arch Linux (Hyprland, Wayland)

**Exclu**
- Outlook (plus tard, via Microsoft Graph)
- Liens de connexion (magic links)
- Remplissage automatique des champs dans le navigateur
- Mails classés en spam
- macOS
- Mise à jour automatique

## 3. Stack

- Rust (édition 2024), un seul workspace Cargo
- `tokio` (asynchrone), `async-imap` + `tokio-rustls` (IMAP TLS)
- `mail-parser` (lecture des mails), `html2text` (HTML en texte)
- `arboard` (presse-papiers, Wayland compris), `notify-rust` (notifications)
- `keyring-core` + magasins natifs (secrets)
- Tauri 2 pour l'icône et le panneau : webview du système (WebView2,
  WebKitGTK). Le panneau tourne dans un processus à part
  (`blink-app --panel <vue>`) qui relaie ses demandes au processus principal
  par stdin/stdout et s'arrête à la fermeture : le navigateur intégré, qui
  garde sinon ses processus tant que l'application tourne, ne reste jamais en
  mémoire
- Panneau en HTML/CSS/JavaScript sans framework ni étape de build, typé par
  TypeScript via JSDoc (`// @ts-check`)
- Icônes générées depuis un seul SVG (`icons/src/logo.svg`) par `tools/gen-icons`
  (`resvg`)
- Paquets : installateur Windows (NSIS), PKGBUILD pour Arch

### Objectifs de performance
- Au repos, panneau fermé : moins de 30 Mo de mémoire, processeur à 0 %
- Démarrage jusqu'à l'icône : moins de 1 s
- Détection d'un code : moins de 5 ms par mail
- Exécutable de l'application : moins de 15 Mo

## 4. Commandes

| Commande | Effet |
|---|---|
| `blink add <email>` | Demande le mot de passe d'application (saisie masquée), teste la connexion, l'enregistre |
| `blink list` | Liste les comptes |
| `blink remove <email>` | Supprime le compte et son secret |
| `blink start` | Surveille tous les comptes, sans icône |
| `blink test <fichier.eml>` | Affiche le code détecté dans un mail enregistré |

## 5. Fonctionnement

### Réception
- `imap.gmail.com`, port 993, TLS
- Une connexion IDLE par compte, sur `INBOX`, ouverte en lecture seule
- Ne jamais marquer un mail comme lu, ni le déplacer ou le supprimer
- Reconnexion automatique après veille ou coupure réseau, avec délai croissant
  (1 s à 5 min) ; délai maximal si le mot de passe est refusé
- Au démarrage et à la reconnexion, traiter seulement les mails de moins de 5 minutes
- Ne jamais traiter deux fois le même mail, y compris après un redémarrage
  (dernier UID traité par compte)
- La panne d'un compte n'arrête pas les autres

### Détection
- Fonction pure : `(sujet, texte) -> Option<{ code, score }>`
- Lire le sujet, le texte brut, et le HTML converti en texte si besoin
- Formats : 4 à 8 chiffres, `123 456`, `123-456`, `G-123456`, alphanumérique en majuscules
- Exiger un mot-clé proche (français et anglais) : code, vérification, verification, OTP, connexion, sign in, security
- Exclure : années, montants, numéros de téléphone, numéros de commande, codes postaux, codes promo
- En cas de doute, ne rien copier

### Copie et notification
- Copier le code, sans espaces ni tirets de présentation
- Notification : code, expéditeur, compte destinataire
- Effacer le presse-papiers après 60 s, seulement s'il contient encore ce code, et à la fermeture
- Option `autoCopy: false` : notification seule
- Sur Arch, vérifier la présence d'un démon de notifications et de Secret Service

## 6. Icône et panneau

### Icône
Pictogramme monochrome (blanc sur une barre des tâches sombre, presque noir sur
une claire), avec une pastille d'état :

| État | Icône |
|---|---|
| Tous les comptes connectés | pictogramme seul |
| Au moins un compte en reconnexion | pastille orange |
| Au moins un compte en erreur (mot de passe refusé, trousseau illisible) | pastille rouge |
| Surveillance en pause | pictogramme estompé |

- Infobulle : état de chaque compte
- Clic gauche : ouvre ou ferme le panneau

### Menu (clic droit)
- Dernier code : expéditeur et heure, code masqué (`48••13`) ; clic : le recopier
- État de chaque compte (connecté, reconnexion dans 30 s, erreur…)
- Mettre en pause / Reprendre (coupe les connexions IMAP)
- Ouvrir Blink, Paramètres, Quitter

### Panneau
Fenêtre sans bordure de 360 × 540, posée près de la zone de notification, qui se
ferme quand elle perd le focus ou avec Échap.
- Accueil : état général, les 10 derniers codes (code masqué, expéditeur,
  heure ; clic pour recopier), les comptes avec leur état, pause
- Compte : état, remplacer le mot de passe, supprimer avec confirmation
- Ajout : adresse, mot de passe d'application masqué, test de connexion avant
  l'enregistrement, lien vers la page Google ; ouvert seul au premier lancement
- Paramètres : copie automatique, délai d'effacement, lancement à l'ouverture
  de session, version, quitter
- L'historique reste en mémoire seulement, vidé à la fermeture

## 7. Sécurité

- Mots de passe d'application uniquement dans le trousseau du système
- Le fichier de configuration ne contient que les adresses et les options
- Aucun code, sujet, contenu de mail ou secret dans les logs
- Aucun contenu de mail écrit sur le disque
- Aucun appel réseau autre que vers les serveurs de mail
- Le panneau ne charge aucune ressource distante ; un mot de passe saisi part
  directement au trousseau et n'est jamais renvoyé au panneau ; les codes y
  sont affichés masqués
- Une seule instance de Blink à la fois
- Les mails de test du dépôt sont anonymisés

## 8. Architecture

```
Cargo.toml                workspace
crates/
  blink-core/             bibliothèque, sans interface
    detect/               extract_code (fonction pure), message (lecture des mails)
    config.rs             comptes et options
    secrets.rs            trousseau
    state.rs              dernier UID par compte
    sources/
      mod.rs              trait MailSource (Gmail maintenant, Outlook plus tard)
      gmail_imap.rs
    output/
      clipboard.rs
      notify.rs
    engine.rs             supervision des comptes, états, pause, derniers codes
  blink-cli/              binaire `blink`
  blink-app/              application Tauri : icône, menu, panneau
    ui/                   HTML, CSS, JavaScript (@ts-check)
    icons/src/logo.svg    source de toutes les icônes
tools/
  gen-icons/              génère les PNG et l'ICO depuis le SVG
tests/
  fixtures/               mails .eml anonymisés
```

La détection et la sortie ne dépendent jamais du fournisseur de mail. La ligne
de commande et l'application partagent `blink-core`, le même `config.json` et le
même trousseau.

## 9. Étapes

1. `blink-core` : `extract_code` et ses tests, sur les mails de `tests/fixtures`
   (au moins 15 avec code, 10 sans)
2. Configuration, trousseau, ligne de commande (`add`, `list`, `remove`, `test`)
3. `GmailImap` avec un seul compte
4. Copie et notification
5. Moteur : multi-comptes, reconnexion, veille, pause ; `blink start`
6. Application : icône, états, menu, pause, quitter, instance unique
7. Dernier code et historique
8. Panneau : comptes et options
9. Lancement à l'ouverture de session, paquets Windows et Arch
10. README : création d'un mot de passe d'application, installation, lancement au démarrage

## 10. Critères de validation

- Un code reçu est copié en moins de 10 s
- Tous les mails de test passent, sans aucun faux positif
- Deux comptes fonctionnent en même temps
- Après une mise en veille, la surveillance reprend seule et l'icône redevient normale
- L'icône change d'état en moins de 5 s après une coupure ou une reconnexion
- Un compte peut être ajouté, testé et supprimé sans terminal
- Aucun secret ni code dans les logs et les fichiers
- Objectifs de performance de la section 3 atteints
