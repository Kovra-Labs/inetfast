use crate::i18n::{tr, Key};
use crate::state::AppState;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{App, AppHandle, Manager, Runtime};

static QUITTING: AtomicBool = AtomicBool::new(false);

pub fn is_quitting() -> bool {
    QUITTING.load(Ordering::Relaxed)
}

fn build_menu<R: Runtime, M: Manager<R>>(app: &M, lang: &str) -> tauri::Result<Menu<R>> {
    let item = |id: &str, key| MenuItem::with_id(app, id, tr(lang, key), true, None::<&str>);
    let show = item("show", Key::TrayShow)?;
    let resume = item("resume_all", Key::TrayResumeAll)?;
    let pause = item("pause_all", Key::TrayPauseAll)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let quit = item("quit", Key::TrayQuit)?;
    Menu::with_items(app, &[&show, &resume, &pause, &sep, &quit])
}

/// Rebuild the tray menu after a language change.
pub fn refresh_menu(app: &AppHandle) {
    let lang = app.state::<AppState>().settings().language;
    if let (Some(tray), Ok(menu)) = (app.tray_by_id("main"), build_menu(app, &lang)) {
        let _ = tray.set_menu(Some(menu));
    }
}

pub fn create(app: &App) -> tauri::Result<()> {
    let lang = app.state::<AppState>().settings().language;
    let menu = build_menu(app, &lang)?;

    let icon = tauri::image::Image::from_bytes(include_bytes!("../icons/tray.png"))?;
    TrayIconBuilder::with_id("main")
        .icon(icon)
        .tooltip("iNetFast")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => crate::show_main_window(app),
            "resume_all" => app.state::<AppState>().manager.resume_all(),
            "pause_all" => app.state::<AppState>().manager.pause_all(),
            "quit" => {
                QUITTING.store(true, Ordering::Relaxed);
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::DoubleClick {
                button: MouseButton::Left, ..
            }
            | TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                crate::show_main_window(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}
