<div align="center">

<img src="crates/blink-app/icons/src/logo.svg" width="96" alt="Logo Blink">

# Blink

**Le code de vérification reçu par mail est déjà dans ton presse-papiers.**

Blink surveille tes boîtes Gmail en arrière-plan. Quand un mail contient un code de connexion, de
vérification ou d'authentification, le code est copié en quelques secondes et une notification
te dit d'où il vient. Tu n'as plus qu'à coller.

[![Release](https://img.shields.io/github/v/release/IbrahimKo95/blink?label=version&color=5b4cf0)](https://github.com/IbrahimKo95/blink/releases/latest)
[![Build](https://img.shields.io/github/actions/workflow/status/IbrahimKo95/blink/release.yml?branch=main&label=build)](https://github.com/IbrahimKo95/blink/actions/workflows/release.yml)
![Windows 10/11 · Arch Linux](https://img.shields.io/badge/Windows%2010%2F11%20%C2%B7%20Arch%20Linux-0078d4)
![Rust](https://img.shields.io/badge/c%C5%93ur-Rust-dea584)
![Tauri](https://img.shields.io/badge/interface-Tauri%202-24c8db)

[**Télécharger pour Windows**](https://github.com/IbrahimKo95/blink/releases/latest) ·
[Fonctionnalités](#fonctionnalités) · [Installer](#installer) · [Architecture](#architecture) ·
[Développer](#développer)

<br>

<img src="docs/panel.jpg" alt="Le panneau de Blink : codes récents masqués et comptes connectés" width="360">

</div>

---

## Pourquoi Blink

Recevoir un code par mail, c'est ouvrir Gmail, trouver le mail, sélectionner six chiffres et
revenir. Plusieurs fois par jour. Blink fait ce trajet à ta place, sans rien envoyer ailleurs.

- **Local.** Pas de serveur, pas de compte, pas de service payant. Le seul échange réseau est la
  connexion IMAP chiffrée à `imap.gmail.com`.
- **Instantané.** Une connexion IMAP IDLE par compte : Gmail prévient Blink dès qu'un mail arrive,
  sans interrogation régulière.
- **Prudent.** Un mot-clé proche du code est exigé, et les années, montants, numéros de téléphone,
  de commande ou de réservation, codes postaux et codes promo sont écartés. **En cas de doute,
  rien n'est copié.**
- **Léger.** Écrit en Rust : environ 20 Mo de mémoire au repos, démarrage en moins d'une seconde,
  moins d'une milliseconde pour analyser un mail. Aucun navigateur intégré ne reste en mémoire
  quand le panneau est fermé.

## Fonctionnalités

| | |
|---|---|
| **Copie automatique** | Le code est copié sans espaces ni tirets, puis effacé du presse-papiers après 60 s s'il y est encore (délai réglable, ou jamais). |
| **Notification** | Le code, l'expéditeur et le compte concerné. Sans copie automatique, la notification seule. |
| **Formats reconnus** | `482913`, `482 913`, `482-913`, `G-482913`, `K7P2QX`… dans le sujet, le texte ou le HTML du mail, en français comme en anglais. |
| **Plusieurs comptes** | Autant de comptes Gmail que tu veux, chacun surveillé à part : la panne de l'un n'arrête pas les autres. |
| **Panneau** | Un clic sur l'icône : les 10 derniers codes (masqués, à recopier d'un clic), l'état de chaque compte, la pause, les paramètres. |
| **Icône d'état** | Un pictogramme discret dans la zone de notification, avec une pastille orange pendant une reconnexion et rouge quand un compte demande ton attention. |
| **Toujours connecté** | Reconnexion automatique après une coupure réseau ou une mise en veille, avec un délai croissant. |
| **Sans trace** | Les mails ne sont jamais marqués comme lus, déplacés ni supprimés : la boîte est ouverte en lecture seule. |
| **Ligne de commande** | `blink` fait la même chose dans un terminal, sans icône : pratique sur un serveur ou pour tester un mail. |

<table>
  <tr>
    <td><img src="docs/add-account.jpg" alt="Ajout d'un compte Gmail" width="360"></td>
    <td><img src="docs/settings.jpg" alt="Paramètres de Blink" width="360"></td>
  </tr>
  <tr>
    <td align="center"><sub>Ajout d'un compte : la connexion est testée avant tout enregistrement</sub></td>
    <td align="center"><sub>Paramètres : copie, effacement, lancement à l'ouverture de session</sub></td>
  </tr>
</table>

Non pris en charge pour l'instant : Outlook, liens de connexion (« magic links »), remplissage
automatique dans le navigateur, mails classés en spam.

## Installer

### Windows

1. Télécharge `Blink_<version>_x64-setup.exe` depuis la
   [dernière release](https://github.com/IbrahimKo95/blink/releases/latest).
2. Lance-le. L'installation se fait pour ton utilisateur, sans droits administrateur.
3. Au premier lancement, Blink ouvre son panneau pour ajouter un compte.

> [!NOTE]
> L'installateur n'est pas encore signé : Windows SmartScreen peut afficher un avertissement.
> Clique sur « Informations complémentaires » puis « Exécuter quand même ».

### Arch Linux (Hyprland)

```bash
git clone https://github.com/IbrahimKo95/blink.git
cd blink/packaging/arch
makepkg -si
```

Le paquet installe l'application `blink-app` et la commande `blink`.

- Les mots de passe sont rangés via **Secret Service** : installe et lance `gnome-keyring`, ou
  KeePassXC avec l'intégration Secret Service.
- Les notifications demandent un démon (mako, dunst, swaync…).
- L'icône demande une barre avec zone de notification, par exemple le module `tray` de Waybar.
- Le presse-papiers Wayland est géré directement, sans `wl-clipboard`.
- Hyprland ne lit pas les lanceurs automatiques XDG : ajoute `exec-once = blink-app` à
  `~/.config/hypr/hyprland.conf`, et `windowrulev2 = float, title:^(Blink)$` pour que le panneau
  flotte.

### Ligne de commande seule

Avec [Rust](https://rustup.rs) :

```powershell
cargo install --git https://github.com/IbrahimKo95/blink blink --locked
```

## Ajouter un compte Gmail

Blink se connecte avec un **mot de passe d'application**, jamais avec ton mot de passe Google.

1. Active la [validation en deux étapes](https://myaccount.google.com/signinoptions/twosv) sur ton
   compte Google (obligatoire pour les mots de passe d'application).
2. Ouvre [myaccount.google.com/apppasswords](https://myaccount.google.com/apppasswords) (lien
   aussi présent dans le panneau), donne un nom comme « Blink », puis **Créer**.
3. Colle les 16 lettres dans le panneau de Blink, ou dans `blink add <email>`. Blink teste la
   connexion avant d'enregistrer quoi que ce soit.

L'accès IMAP est activé par défaut sur Gmail. Sur un compte Google Workspace, l'administrateur
peut avoir désactivé les mots de passe d'application. Pour révoquer l'accès de Blink, supprime le
mot de passe sur la même page Google.

## Utiliser

**L'application.** Blink se loge dans la zone de notification, sans fenêtre. Clic gauche sur
l'icône : le panneau. Clic droit : le menu (recopier le dernier code, état des comptes, pause,
paramètres, quitter). Le panneau se ferme quand tu cliques ailleurs, ou avec `Échap`.

| Icône | Signification |
|---|---|
| Pictogramme seul | Tous les comptes sont connectés |
| Pastille orange | Connexion ou reconnexion en cours |
| Pastille rouge | Un compte demande ton attention (mot de passe refusé ou absent) |
| Pictogramme estompé | Surveillance en pause |

**La commande.**

```text
blink add <email>          Ajoute un compte Gmail (mot de passe d'application)
blink list                 Liste les comptes
blink remove <email>       Supprime le compte et son secret
blink start                Surveille tous les comptes, sans icône
blink test <fichier.eml>   Affiche le code détecté dans un mail enregistré
```

L'application et la commande partagent les mêmes comptes et options. Une seule surveillance tourne
à la fois : `blink start` refuse de démarrer si l'application est ouverte, et inversement. Pour
lancer `blink start` à l'ouverture de session sous Hyprland :
`exec-once = blink start >> ~/.local/state/blink.log 2>&1`.

**Où sont mes réglages ?** Dans `%APPDATA%\blink` (Windows) ou `~/.config/blink` (Linux) :

```json
{
  "accounts": [{ "email": "alice@gmail.com" }, { "email": "bob@gmail.com" }],
  "autoCopy": true,
  "clearAfterSeconds": 60
}
```

Le même dossier contient `state.json`, le dernier numéro de mail traité par compte, pour ne pas
retraiter un mail après un redémarrage. Au démarrage et à chaque reconnexion, seuls les mails de
moins de 5 minutes sont traités.

## Confidentialité et sécurité

- Les mots de passe d'application sont uniquement dans le trousseau du système (Gestionnaire
  d'identification Windows, Secret Service sous Linux). `config.json` ne contient que les adresses
  et les options.
- Aucun contenu de mail n'est écrit sur le disque : les mails sont lus en mémoire. Les journaux ne
  contiennent ni code, ni sujet, ni secret.
- Aucun appel réseau autre que vers `imap.gmail.com` (port 993, TLS).
- Le panneau ne charge aucune ressource distante. Un mot de passe saisi part directement au
  trousseau et n'est jamais renvoyé au panneau ; les codes y sont affichés masqués (`48••13`), et
  l'historique disparaît quand Blink s'arrête.
- Le presse-papiers est vidé après le délai choisi, et à l'arrêt de Blink.

> [!TIP]
> Sous Windows, si l'historique du presse-papiers (`Win+V`) ou sa synchronisation entre appareils
> est activé, Windows peut y conserver le code. Tu peux les désactiver dans **Paramètres >
> Système > Presse-papiers**.

## Architecture

Un cœur en Rust sans interface, utilisé par deux programmes : l'application avec icône et la
commande. Le panneau tourne dans un processus à part, arrêté à sa fermeture :

```mermaid
flowchart LR
    G[("Gmail · IMAP IDLE")] -->|"TLS, lecture seule"| S
    subgraph CORE["blink-core · Rust"]
        S["Sources · une connexion par compte"] --> E["Moteur · reconnexion, veille, pause, anti-doublon"]
        E --> D["Détection · fonction pure, testée sur des mails réels anonymisés"]
        D --> O["Sortie · presse-papiers, notification"]
    end
    CORE --- A["blink-app · icône et menu"]
    CORE --- C["blink · ligne de commande"]
    A <-->|"JSON sur stdin/stdout"| P["Panneau · processus à part, webview du système"]
```

- **[`crates/blink-core`](crates/blink-core)** : détection des codes, lecture des mails,
  configuration, trousseau, connexion Gmail (`async-imap` + `rustls`), presse-papiers
  (`arboard`), notifications (`notify-rust`) et moteur de supervision. Aucune dépendance à
  l'interface.
- **[`crates/blink-app`](crates/blink-app)** : l'application Tauri 2. Le processus principal ne
  crée jamais de navigateur intégré ; le panneau (`blink-app --panel <vue>`) en ouvre un, relaie
  ses demandes par un tube local et s'arrête à la fermeture, ce qui rend toute sa mémoire.
- **[`crates/blink-cli`](crates/blink-cli)** : la commande `blink`.

```
crates/
  blink-core/           bibliothèque, sans interface
    src/detect/         extract_code (fonction pure), lecture des mails
    src/sources/        trait MailSource, gmail_imap.rs
    src/output/         presse-papiers temporaire, notifications
    src/engine.rs       supervision des comptes, états, pause, historique
  blink-app/            application Tauri 2
    src/                icône, menu, panneau en processus séparé, commandes
    ui/                 panneau : HTML, CSS, JavaScript typé (@ts-check), sans framework
    icons/src/logo.svg  logo, source de toutes les icônes
  blink-cli/            binaire `blink`
tools/gen-icons/        génère les icônes de l'application et de la zone de notification
packaging/arch/         PKGBUILD
tests/fixtures/         mails .eml anonymisés, avec et sans code
```

Le cahier des charges complet est dans [`CDC.md`](CDC.md).

## Développer

**Prérequis** : [Rust](https://rustup.rs) stable. Sous Windows, les outils de compilation C++ de
Visual Studio et WebView2 (présent sur Windows 10/11). Sous Linux, `webkit2gtk-4.1`,
`libayatana-appindicator` et `librsvg`.

```powershell
git clone https://github.com/IbrahimKo95/blink.git
cd blink
cargo run -p blink-app
```

**Tests et vérifications** (les mêmes que la CI) :

```powershell
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

**Outils** :

| Commande | Rôle |
|---|---|
| `cargo test -p blink-core --release --test scores -- --ignored --nocapture` | Score et temps de détection de chaque mail de test |
| `cargo run -p blink -- test mail.eml` | Code détecté dans un mail enregistré |
| `cargo run -p gen-icons` | Régénère toutes les icônes depuis `logo.svg` |
| `$env:BLINK_PANEL_STAY=1; cargo run -p blink-app` | Le panneau ne se ferme plus quand il perd le focus (inspection, captures) |

**Installateur local** :

```powershell
cargo install tauri-cli --version "^2" --locked
cd crates/blink-app
cargo tauri build --bundles nsis
```

L'installateur sort dans `target/release/bundle/nsis/`.

**Un code mal détecté ?** Enregistre le mail (`.eml`), vérifie avec `blink test mail.eml`, puis
ajoute-le **anonymisé** dans `tests/fixtures/` (voir
[`tests/fixtures/README.md`](tests/fixtures/README.md)).

## Workflow Git

`main` est toujours publiable : chaque push dessus produit un installateur.

1. Crée une branche par fonctionnalité ou correction : `git switch -c feature/ma-fonction`.
2. Pousse-la et ouvre une pull request vers `main`. La CI vérifie le formatage, clippy et les
   tests sous Windows, et la compilation sous Linux.
3. Monte la version si la fonctionnalité doit sortir : champ `version` de
   `crates/blink-app/tauri.conf.json` et de `Cargo.toml`.
4. Merge. Le workflow **Release** construit l'installateur et publie la release `v<version>`. Si
   la version existe déjà, l'installateur reste téléchargeable dans les artefacts du run.

| Workflow | Quand | Ce qu'il fait |
|---|---|---|
| [`ci.yml`](.github/workflows/ci.yml) | Push sur une branche, pull request vers `main` | Formatage, clippy, tests sous Windows ; clippy et tests sous Linux |
| [`release.yml`](.github/workflows/release.yml) | Push sur `main` | Tests, installateur NSIS, release GitHub |

## Licence

Code source visible, **tous droits réservés**. Aucune licence de réutilisation n'est accordée pour
l'instant.
