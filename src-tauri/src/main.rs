mod commands;

use std::sync::Arc;

use commands::AppState;
use tauri::menu::{Menu, MenuItem, MenuItemKind, PredefinedMenuItem};
use tauri::{
    AppHandle, Manager, RunEvent, TitleBarStyle, WebviewUrl, WebviewWindowBuilder, WindowEvent,
};

/// Shows the settings window, creating it the first time.
fn open_settings(app: &AppHandle) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window("settings") {
        window.show()?;
        return window.set_focus();
    }
    // The window's label tells the page to show the settings
    WebviewWindowBuilder::new(app, "settings", WebviewUrl::App("index.html".into()))
        .title("Settings")
        .inner_size(700.0, 440.0)
        .min_inner_size(600.0, 360.0)
        .maximizable(false)
        .title_bar_style(TitleBarStyle::Overlay)
        .hidden_title(true)
        .build()?;
    Ok(())
}

fn main() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Arc::new(AppState::new()))
        .invoke_handler(tauri::generate_handler![
            commands::get_history,
            commands::get_maintenance,
            commands::add_maintenance,
            commands::update_maintenance,
            commands::remove_maintenance,
            commands::read_shutter,
            commands::attached_camera,
            commands::identify_camera,
            commands::read_owner,
            commands::write_owner,
            commands::save_csv,
        ])
        .on_window_event(|window, event| {
            // The settings window must not keep the app running on its own
            if window.label() == "main" && matches!(event, WindowEvent::Destroyed) {
                window.app_handle().exit(0);
            }
        })
        .setup(|app| {
            // Ctrl-C and termination go through the normal exit below
            let handle = app.handle().clone();
            ctrlc::set_handler(move || handle.exit(0))?;
            // The standard menu (copy, paste, quit and so on) plus Settings
            let menu = Menu::default(app.handle())?;
            let settings =
                MenuItem::with_id(app, "settings", "Settings…", true, Some("CmdOrCtrl+,"))?;
            if let Some(MenuItemKind::Submenu(first)) = menu.items()?.first() {
                let separator = PredefinedMenuItem::separator(app)?;
                // Below "About Camera Manager" and its separator
                first.insert_items(&[&settings, &separator], 2)?;
            }
            app.set_menu(menu)?;
            app.on_menu_event(|handle, event| {
                if event.id() == "settings"
                    && let Err(e) = open_settings(handle)
                {
                    eprintln!("Cannot open the settings window: {e}");
                }
            });
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("failed to start Camera Manager");

    app.run(|handle, event| {
        if let RunEvent::Exit = event {
            handle.state::<Arc<AppState>>().shutdown();
        }
    });
}
