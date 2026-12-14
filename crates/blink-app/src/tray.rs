//! Icône de la zone de notification : couleur selon l'état, infobulle, menu.
//! Clic gauche : le panneau. Clic droit : le menu.

use std::sync::Arc;
use std::time::SystemTime;

use blink_core::engine::{AccountState, Engine, Overall, Snapshot};
use blink_core::output::notify::notify_text;
use tauri::image::Image;
use tauri::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};

use crate::windows::View;
use crate::{AppState, show_panel};

const TRAY_ID: &str = "blink";

/// Pictogrammes monochromes générés par `tools/gen-icons` depuis le logo.
macro_rules! tray_icons {
    ($theme:literal) => {
        [
            include_bytes!(concat!("../icons/tray/", $theme, "-ok.png")).as_slice(),
            include_bytes!(concat!("../icons/tray/", $theme, "-reconnecting.png")).as_slice(),
            include_bytes!(concat!("../icons/tray/", $theme, "-error.png")).as_slice(),
            include_bytes!(concat!("../icons/tray/", $theme, "-paused.png")).as_slice(),
        ]
    };
}
const ON_DARK: [&[u8]; 4] = tray_icons!("on-dark");
const ON_LIGHT: [&[u8]; 4] = tray_icons!("on-light");

pub fn install(app: &AppHandle, engine: &Arc<Engine>) -> tauri::Result<()> {
    let snapshot = engine.snapshot();
    let tray = TrayIconBuilder::with_id(TRAY_ID)
        .icon(icon_for(snapshot.overall()))
        .tooltip(tooltip(&snapshot))
        .menu(&build_menu(app, &snapshot)?)
        .show_menu_on_left_click(false)
        .on_menu_event(on_menu)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let app = tray.app_handle();
                if let Some(state) = app.try_state::<AppState>() {
                    state.panel.toggle(app);
                }
            }
        })
        .build(app)?;

    // Met à jour l'icône, l'infobulle, le menu et le panneau à chaque changement.
    let mut changes = engine.subscribe();
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        while changes.changed().await.is_ok() {
            let snapshot = changes.borrow_and_update().clone();
            refresh(&app, &tray, &snapshot);
        }
    });
    Ok(())
}

fn refresh(app: &AppHandle, tray: &TrayIcon, snapshot: &Snapshot) {
    let _ = tray.set_icon(Some(icon_for(snapshot.overall())));
    let _ = tray.set_tooltip(Some(tooltip(snapshot)));
    if let Ok(menu) = build_menu(app, snapshot) {
        let _ = tray.set_menu(Some(menu));
    }
    if let Some(state) = app.try_state::<AppState>() {
        state.panel.state_changed();
    }
}

fn icon_for(overall: Overall) -> Image<'static> {
    let set = if taskbar_is_light() {
        &ON_LIGHT
    } else {
        &ON_DARK
    };
    let index = match overall {
        Overall::Ok => 0,
        Overall::Reconnecting => 1,
        Overall::Error => 2,
        Overall::Paused => 3,
    };
    Image::from_bytes(set[index]).expect("pictogramme intégré")
}

/// Barre des tâches claire (Windows) : pictogramme foncé. Ailleurs, les barres
/// sont presque toujours sombres.
#[cfg(windows)]
fn taskbar_is_light() -> bool {
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
    use windows_sys::core::w;

    let mut value: u32 = 0;
    let mut size = size_of::<u32>() as u32;
    // SAFETY : chaînes constantes terminées par zéro, tampon de la taille annoncée.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("SystemUsesLightTheme"),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            (&raw mut value).cast(),
            &mut size,
        )
    };
    status == 0 && value == 1
}

#[cfg(not(windows))]
fn taskbar_is_light() -> bool {
    false
}

fn tooltip(snapshot: &Snapshot) -> String {
    let mut lines = vec![if snapshot.paused {
        "Blink (en pause)".to_owned()
    } else {
        "Blink".to_owned()
    }];
    if snapshot.accounts.is_empty() {
        lines.push("Aucun compte".into());
    }
    for account in &snapshot.accounts {
        lines.push(format!("{} : {}", account.email, describe(&account.state)));
    }
    lines.join("\n")
}

/// État lisible d'un compte.
pub fn describe(state: &AccountState) -> String {
    match state {
        AccountState::Connecting => "connexion…".into(),
        AccountState::Connected => "connecté".into(),
        AccountState::Retrying { at, .. } => format!("reconnexion à {}", clock(*at)),
        AccountState::Error(reason) => reason.clone(),
        AccountState::Paused => "en pause".into(),
    }
}

fn build_menu(app: &AppHandle, snapshot: &Snapshot) -> tauri::Result<Menu<Wry>> {
    let menu = Menu::new(app)?;

    match snapshot.history.first() {
        Some(last) => {
            let label = format!(
                "Recopier {} · {} · {}",
                mask(&last.code),
                last.from,
                clock(last.received_at)
            );
            menu.append(&MenuItem::with_id(
                app,
                "copy-last",
                label,
                true,
                None::<&str>,
            )?)?;
        }
        None => menu.append(&MenuItem::with_id(
            app,
            "no-code",
            "Aucun code reçu",
            false,
            None::<&str>,
        )?)?,
    }
    menu.append(&PredefinedMenuItem::separator(app)?)?;

    if snapshot.accounts.is_empty() {
        menu.append(&MenuItem::with_id(
            app,
            "no-account",
            "Aucun compte",
            false,
            None::<&str>,
        )?)?;
    }
    for (index, account) in snapshot.accounts.iter().enumerate() {
        let mark = match account.state {
            AccountState::Connected => "●",
            AccountState::Error(_) => "✕",
            _ => "○",
        };
        let label = format!("{mark} {} : {}", account.email, describe(&account.state));
        menu.append(&MenuItem::with_id(
            app,
            format!("account-{index}"),
            label,
            false,
            None::<&str>,
        )?)?;
    }
    menu.append(&PredefinedMenuItem::separator(app)?)?;

    let (pause_id, pause_label) = if snapshot.paused {
        ("resume", "Reprendre la surveillance")
    } else {
        ("pause", "Mettre en pause")
    };
    menu.append(&MenuItem::with_id(
        app,
        pause_id,
        pause_label,
        true,
        None::<&str>,
    )?)?;
    menu.append(&MenuItem::with_id(
        app,
        "open",
        "Ouvrir Blink",
        true,
        None::<&str>,
    )?)?;
    menu.append(&MenuItem::with_id(
        app,
        "settings",
        "Paramètres",
        true,
        None::<&str>,
    )?)?;
    menu.append(&PredefinedMenuItem::separator(app)?)?;
    menu.append(&MenuItem::with_id(
        app,
        "quit",
        "Quitter Blink",
        true,
        None::<&str>,
    )?)?;
    Ok(menu)
}

fn on_menu(app: &AppHandle, event: MenuEvent) {
    let state = app.state::<AppState>();
    match event.id().as_ref() {
        "copy-last" => {
            if state.engine.copy_again(0) {
                notify_text(
                    "Code recopié",
                    "Il sera effacé du presse-papiers comme d'habitude.",
                );
            }
        }
        "pause" => state.engine.pause(),
        "resume" => state.engine.resume(),
        "open" => show_panel(app, View::Home),
        "settings" => show_panel(app, View::Settings),
        "quit" => app.exit(0),
        _ => {}
    }
}

/// `482913` → `48••13` : de quoi reconnaître le code sans l'afficher.
pub fn mask(code: &str) -> String {
    let chars: Vec<char> = code.chars().collect();
    let keep = if chars.len() >= 6 { 2 } else { 1 };
    if chars.len() <= keep * 2 {
        return "•".repeat(chars.len());
    }
    let start: String = chars[..keep].iter().collect();
    let end: String = chars[chars.len() - keep..].iter().collect();
    format!("{start}{}{end}", "•".repeat(chars.len() - keep * 2))
}

/// Heure locale `22:31`.
pub fn clock(time: SystemTime) -> String {
    let secs = time
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    blink_core::log::local_time(secs, "%H:%M")
}

#[cfg(test)]
mod tests {
    use super::mask;

    #[test]
    fn code_masque() {
        assert_eq!(mask("482913"), "48••13");
        assert_eq!(mask("48291374"), "48••••74");
        assert_eq!(mask("4821"), "4••1");
        assert_eq!(mask("F7K2Q"), "F•••Q");
    }
}
