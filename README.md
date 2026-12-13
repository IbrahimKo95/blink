# Blink

Quand un mail contenant un code de vérification arrive, le code est dans le
presse-papiers en quelques secondes, sans ouvrir Gmail.

Outil personnel écrit en Rust, qui tourne en local : pas de serveur, pas de
service payant, aucun appel réseau autre que vers `imap.gmail.com`.
Windows et Arch Linux (Hyprland, Wayland).

Deux façons de le lancer :

- **l'application** `blink-app` : une icône dans la zone de notification
  (couleur selon l'état), un menu, une fenêtre de paramètres pour gérer les
  comptes et les options, l'historique des derniers codes ;
- **la commande** `blink` : la même surveillance dans un terminal, sans icône.

## Ce que fait Blink

- Une connexion IMAP IDLE par compte Gmail, sur la boîte de réception : un
  nouveau mail est vu dès son arrivée.
- Le code est cherché dans le sujet, le texte et le HTML du mail : `482913`,
  `482 913`, `482-913`, `G-482913`, `K7P2QX`… Un mot-clé proche est exigé
  (code, vérification, OTP, connexion, sign in, security…), et les années,
  montants, numéros de téléphone, de commande, codes postaux et codes promo
  sont écartés. **En cas de doute, rien n'est copié.**
- Le code est copié sans espaces ni tirets, une notification indique le code,
  l'expéditeur et le compte, puis le presse-papiers est vidé au bout de 60 s
  s'il contient encore ce code.
- Les mails ne sont jamais marqués comme lus, déplacés ni supprimés (boîte
  ouverte en lecture seule).
- Reconnexion automatique après une coupure réseau ou une mise en veille.

Non pris en charge : Outlook, liens de connexion (magic links), remplissage
automatique dans le navigateur, mails classés en spam.

## 1. Créer un mot de passe d'application Gmail

Blink se connecte avec un **mot de passe d'application**, jamais avec ton mot de
passe Google.

1. Active la [validation en deux étapes](https://myaccount.google.com/signinoptions/twosv)
   sur ton compte Google (obligatoire pour les mots de passe d'application).
2. Ouvre [myaccount.google.com/apppasswords](https://myaccount.google.com/apppasswords).
3. Donne un nom (par exemple « Blink »), puis **Créer**.
4. Google affiche un mot de passe de 16 lettres (`abcd efgh ijkl mnop`). Garde la
   page ouverte : il ne sera plus affiché ensuite.

L'accès IMAP est activé par défaut sur Gmail. Sur un compte Google Workspace,
l'administrateur peut avoir désactivé les mots de passe d'application.

Pour révoquer l'accès de Blink, supprime le mot de passe sur la même page.

## 2. Installer

### Windows

Télécharge l'installateur `Blink_x.y.z_x64-setup.exe` depuis les
[versions publiées](https://github.com/IbrahimKo95/blink/releases), ou
construis-le (voir [Développement](#développement)). Il installe Blink pour ton
utilisateur, sans droits d'administrateur.

La commande `blink` s'installe à part, avec [Rust](https://rustup.rs) :

```powershell
cargo install --git https://github.com/IbrahimKo95/blink blink --locked
```

### Arch Linux (Hyprland)

```bash
git clone https://github.com/IbrahimKo95/blink.git
cd blink/packaging/arch
makepkg -si
```

Le paquet installe `blink-app` et `blink`.

- Les mots de passe sont rangés via **Secret Service** : installe et lance
  `gnome-keyring` (ou KeePassXC avec l'intégration Secret Service). Sans lui,
  l'ajout d'un compte échoue avec un message explicite.
- Les notifications demandent un démon (mako, dunst, swaync…).
- L'icône demande une barre avec zone de notification, par exemple le module
  `tray` de Waybar.
- Le presse-papiers Wayland est géré directement, sans `wl-clipboard`.

## 3. Utiliser

### L'application

Lance **Blink** (menu Démarrer, ou `blink-app`). Aucune fenêtre ne s'ouvre :
Blink se loge dans la zone de notification. La première fois, ouvre
**Paramètres…** depuis le menu de l'icône et ajoute ton compte : Blink teste la
connexion avant d'enregistrer quoi que ce soit.

| Couleur de l'icône | Signification |
|---|---|
| Violet | Tous les comptes sont connectés |
| Orange | Connexion ou reconnexion en cours |
| Rouge | Un compte demande ton attention (mot de passe refusé ou absent) |
| Gris | Surveillance en pause |

- **Clic gauche** : recopie le dernier code s'il a moins de 5 minutes, sinon
  ouvre l'historique.
- **Clic droit** : le menu. Dernier code (masqué : `48••13`), état de chaque
  compte, pause, derniers codes, paramètres, quitter.

L'historique garde les 10 derniers codes **en mémoire seulement** ; il disparaît
quand Blink s'arrête. Les fenêtres ne sont créées qu'à l'ouverture et libérées à
la fermeture : chaque fenêtre est un processus à part, arrêté quand tu la
fermes. Au repos, Blink n'a donc aucun navigateur intégré en mémoire (environ
20 Mo).

### La commande

```text
blink add <email>          Ajoute un compte Gmail (mot de passe d'application)
blink list                 Liste les comptes
blink remove <email>       Supprime le compte et son secret
blink start                Surveille tous les comptes, sans icône
blink test <fichier.eml>   Affiche le code détecté dans un mail enregistré
```

```powershell
blink add alice@gmail.com
```

Le mot de passe d'application est demandé sans être affiché (rien ne s'écrit
pendant la saisie, c'est normal ; les espaces sont acceptés). Blink teste la
connexion avant d'enregistrer quoi que ce soit.

L'application et la commande partagent les mêmes comptes et options. Une seule
surveillance tourne à la fois : `blink start` refuse de démarrer si
l'application est ouverte, et inversement.

Au démarrage et à chaque reconnexion, seuls les mails de moins de 5 minutes sont
traités, et un mail n'est jamais traité deux fois.

### Configuration

| Système | Fichier |
|---|---|
| Windows | `%APPDATA%\blink\config.json` |
| Linux | `~/.config/blink/config.json` |

```json
{
  "accounts": [{ "email": "alice@gmail.com" }, { "email": "bob@gmail.com" }],
  "autoCopy": true,
  "clearAfterSeconds": 60
}
```

- `autoCopy: false` : notification seule, rien n'est copié.
- `clearAfterSeconds` : délai avant de vider le presse-papiers (`0` : jamais).

Le même dossier contient `state.json` : le dernier numéro de mail traité par
compte, pour ne pas retraiter un mail après un redémarrage. Il ne contient aucun
contenu de mail.

## 4. Lancer Blink au démarrage

Dans l'application : **Paramètres > Lancer Blink à l'ouverture de session**.

Sous Hyprland, qui ne lit pas les lanceurs automatiques XDG, ajoute plutôt à
`~/.config/hypr/hyprland.conf` :

```ini
exec-once = blink-app
```

Pour la commande seule, sans icône :

- Windows : tâche planifiée à l'ouverture de session.

  ```powershell
  $blink = (Get-Command blink).Source
  $action = New-ScheduledTaskAction -Execute 'conhost.exe' -Argument "--headless `"$blink`" start"
  $trigger = New-ScheduledTaskTrigger -AtLogOn -User $env:USERNAME
  $settings = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit ([TimeSpan]::Zero) -RestartCount 3 -RestartInterval (New-TimeSpan -Minutes 1)
  Register-ScheduledTask -TaskName 'Blink' -Action $action -Trigger $trigger -Settings $settings -Description 'Copie les codes de vérification reçus par mail'
  ```

- Hyprland :

  ```ini
  exec-once = mkdir -p ~/.local/state && blink start >> ~/.local/state/blink.log 2>&1
  ```

Le journal ne contient ni code, ni sujet, ni secret.

## Sécurité

- Les mots de passe d'application sont uniquement dans le trousseau du système
  (Gestionnaire d'identification Windows, Secret Service sur Linux).
- `config.json` ne contient que les adresses et les options.
- Aucun code, sujet, contenu de mail ou secret dans les journaux ; aucun contenu
  de mail écrit sur le disque (les mails sont lus en mémoire).
- Aucun appel réseau autre que vers `imap.gmail.com` (port 993, TLS).
- Le presse-papiers est vidé après 60 s, et à l'arrêt de Blink.
- Les fenêtres ne chargent aucune ressource distante. Un mot de passe saisi part
  directement au trousseau et n'est jamais renvoyé à la fenêtre ; les codes y
  sont affichés masqués.

À savoir sur Windows : si l'historique du presse-papiers (Win+V) ou sa
synchronisation entre appareils est activé, Windows peut y conserver le code.
Tu peux les désactiver dans **Paramètres > Système > Presse-papiers**.

## Développement

```powershell
cargo test --workspace
```

```powershell
cargo clippy --workspace --all-targets -- -D warnings
```

Application en mode développement, puis installateur (Windows : NSIS) :

```powershell
cargo run -p blink-app
```

```powershell
cargo install tauri-cli --version "^2" --locked
```

```powershell
cd crates/blink-app; cargo tauri build
```

Score et temps de détection de chaque mail de test :

```powershell
cargo test -p blink-core --release --test scores -- --ignored --nocapture
```

```text
crates/
  blink-core/           bibliothèque, sans interface
    detect/             extract_code (fonction pure), message (lecture des mails)
    config.rs           comptes et options
    secrets.rs          trousseau
    state.rs            dernier UID par compte
    sources/            trait MailSource, gmail_imap.rs
    output/             presse-papiers, notifications
    engine.rs           supervision des comptes, états, pause, derniers codes
    icon.rs             dessin de l'icône (une couleur par état)
  blink-cli/            binaire `blink`
  blink-app/            application Tauri 2 : icône, menu, fenêtres (ui/)
packaging/arch/         PKGBUILD
tests/
  fixtures/             mails .eml anonymisés (avec et sans code)
```

La détection et la sortie ne dépendent jamais du fournisseur de mail.

Un code mal détecté ? Enregistre le mail (`.eml`), vérifie avec
`blink test mail.eml`, puis ajoute-le **anonymisé** dans `tests/fixtures/`
(voir [tests/fixtures/README.md](tests/fixtures/README.md)).
