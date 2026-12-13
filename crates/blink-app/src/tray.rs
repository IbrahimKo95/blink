//! Icône de la zone de notification : couleur selon l'état, infobulle, menu.

use std::sync::Arc;
use std::time::{Duration, SystemTime};

use blink_core::engine::{AccountState, Engine, Overall, Snapshot};
use blink_core::icon;
use blink_core::output::notify::notify_text;
use tauri::image::Image;
use tauri::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};

use crate::windows::Window;
use crate::{AppState, open_window};

const TRAY_ID: &str = "blink";
const ICON_SIZE: u32 = 64;
/// Le clic gauche ne recopie qu'un code récent.
const RECENT: Duration = Duration::from_secs(5 * 60);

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
                copy_last(tray.app_handle());
            }
        })
        .build(app)?;

    // Met à jour l'icône, l'infobulle, le menu et les fenêtres à chaque changement.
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
        state.windows.state_changed();
    }
}

fn icon_for(overall: Overall) -> Image<'static> {
    let color = match overall {
        Overall::Ok => icon::NORMAL,
        Overall::Reconnecting => icon::RECONNECTING,
        Overall::Error => icon::ERROR,
        Overall::Paused => icon::PAUSED,
    };
    Image::new_owned(icon::draw(ICON_SIZE, color), ICON_SIZE, ICON_SIZE)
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
        "history",
        "Derniers codes…",
        true,
        None::<&str>,
    )?)?;
    menu.append(&MenuItem::with_id(
        app,
        "settings",
        "Paramètres…",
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
        "history" => open_window(app, Window::History),
        "settings" => open_window(app, Window::Settings),
        "quit" => app.exit(0),
        _ => {}
    }
}

/// Clic gauche : recopie le dernier code s'il a moins de 5 minutes.
fn copy_last(app: &AppHandle) {
    let state = app.state::<AppState>();
    let recent = state
        .engine
        .snapshot()
        .history
        .first()
        .is_some_and(|last| last.received_at.elapsed().unwrap_or(Duration::MAX) < RECENT);
    if recent && state.engine.copy_again(0) {
        notify_text(
            "Code recopié",
            "Il sera effacé du presse-papiers comme d'habitude.",
        );
    } else {
        open_window(app, Window::History);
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
