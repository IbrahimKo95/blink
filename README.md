# Blink

Quand un mail contenant un code de vérification arrive, le code est dans le
presse-papiers en quelques secondes, sans ouvrir Gmail.

Outil personnel écrit en Rust, qui tourne en local : pas de serveur, pas de
service payant, aucun appel réseau autre que vers `imap.gmail.com`.
Windows et Arch Linux (Hyprland, Wayland). Un exécutable de 4 Mo, environ 15 Mo
de mémoire pour surveiller deux comptes.

```text
[20:53:12] surveillance de 2 compte(s), Ctrl+C pour arrêter
[20:53:12] alice@gmail.com : connexion…
[20:53:13] bob@gmail.com : connexion…
[20:54:40] alice@gmail.com : code détecté
```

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
automatique dans le navigateur, mails classés en spam. L'icône et la fenêtre de
paramètres arrivent (voir [CDC.md](CDC.md)).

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

Il faut [Rust](https://rustup.rs) (stable) et git.

### Windows

Rust a besoin des outils de compilation C++ de Visual Studio (« Build Tools »,
charge de travail « Développement Desktop en C++ »), proposés par `rustup`.

```powershell
git clone https://github.com/IbrahimKo95/blink.git
cd blink
cargo install --path crates/blink-cli --locked
```

La commande `blink` est installée dans `%USERPROFILE%\.cargo\bin`.

### Arch Linux (Hyprland)

```bash
sudo pacman -S rust git gnome-keyring
git clone https://github.com/IbrahimKo95/blink.git
cd blink
cargo install --path crates/blink-cli --locked
```

- Les mots de passe sont rangés via **Secret Service** : `gnome-keyring` ou
  KeePassXC (intégration Secret Service activée). Sans lui, `blink add` échoue
  avec un message explicite.
- Les notifications demandent un démon (mako, dunst, swaync…) ; `blink start`
  prévient s'il n'y en a pas. Le presse-papiers Wayland est géré directement,
  sans `wl-clipboard`.
- `~/.cargo/bin` doit être dans le `PATH`.

## 3. Utiliser

```text
blink add <email>          Ajoute un compte Gmail (mot de passe d'application)
blink list                 Liste les comptes
blink remove <email>       Supprime le compte et son secret
blink start                Surveille tous les comptes
blink test <fichier.eml>   Affiche le code détecté dans un mail enregistré
```

```powershell
blink add alice@gmail.com
```

Le mot de passe d'application est demandé sans être affiché (rien ne s'écrit
pendant la saisie, c'est normal ; les espaces sont acceptés). Blink teste la connexion avant d'enregistrer quoi que ce soit. Ajoute
autant de comptes que tu veux, puis :

```powershell
blink start
```

Au démarrage et à chaque reconnexion, seuls les mails de moins de 5 minutes sont
traités, et un mail n'est jamais traité deux fois. Une seule instance de Blink
tourne à la fois.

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

### Windows : tâche planifiée à l'ouverture de session

Dans PowerShell :

```powershell
$blink = (Get-Command blink).Source
$action = New-ScheduledTaskAction -Execute 'conhost.exe' -Argument "--headless `"$blink`" start"
$trigger = New-ScheduledTaskTrigger -AtLogOn -User $env:USERNAME
$settings = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit ([TimeSpan]::Zero) -RestartCount 3 -RestartInterval (New-TimeSpan -Minutes 1)
Register-ScheduledTask -TaskName 'Blink' -Action $action -Trigger $trigger -Settings $settings -Description 'Copie les codes de vérification reçus par mail'
```

`conhost --headless` lance Blink sans fenêtre. La tâche tourne dans ta session
(nécessaire pour le presse-papiers et les notifications). Pour la démarrer tout
de suite, l'arrêter ou la supprimer :

```powershell
Start-ScheduledTask -TaskName 'Blink'
```

```powershell
Stop-ScheduledTask -TaskName 'Blink'
```

```powershell
Unregister-ScheduledTask -TaskName 'Blink' -Confirm:$false
```

### Arch Linux : Hyprland

Le plus simple, dans `~/.config/hypr/hyprland.conf` :

```ini
exec-once = mkdir -p ~/.local/state && blink start >> ~/.local/state/blink.log 2>&1
```

Blink hérite ainsi de `WAYLAND_DISPLAY` et de la session D-Bus. Le journal ne
contient ni code, ni sujet, ni secret.

Variante avec un service systemd utilisateur (`~/.config/systemd/user/blink.service`) :

```ini
[Unit]
Description=Blink : codes de vérification dans le presse-papiers
After=graphical-session.target
PartOf=graphical-session.target

[Service]
ExecStart=%h/.cargo/bin/blink start
Restart=on-failure
RestartSec=10

[Install]
WantedBy=graphical-session.target
```

Le service a besoin des variables de la session graphique : ajoute
`exec-once = dbus-update-activation-environment --systemd WAYLAND_DISPLAY XDG_CURRENT_DESKTOP`
à `hyprland.conf` (inutile avec uwsm), puis :

```bash
systemctl --user enable --now blink.service
journalctl --user -u blink -f
```

## Sécurité

- Les mots de passe d'application sont uniquement dans le trousseau du système
  (Gestionnaire d'identification Windows, Secret Service sur Linux).
- `config.json` ne contient que les adresses et les options.
- Aucun code, sujet, contenu de mail ou secret dans les journaux ; aucun contenu
  de mail écrit sur le disque (les mails sont lus en mémoire).
- Aucun appel réseau autre que vers `imap.gmail.com` (port 993, TLS).
- Le presse-papiers est vidé après 60 s, et à l'arrêt de Blink (Ctrl+C).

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
  blink-cli/            binaire `blink`
tests/
  fixtures/             mails .eml anonymisés (avec et sans code)
```

La détection et la sortie ne dépendent jamais du fournisseur de mail.

Un code mal détecté ? Enregistre le mail (`.eml`), vérifie avec
`blink test mail.eml`, puis ajoute-le **anonymisé** dans `tests/fixtures/`
(voir [tests/fixtures/README.md](tests/fixtures/README.md)).
