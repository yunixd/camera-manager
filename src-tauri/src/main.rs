mod commands;

use std::sync::Arc;

use commands::AppState;
use tauri::{Manager, RunEvent};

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
            commands::save_csv,
        ])
        .setup(|app| {
            // Ctrl-C and termination go through the normal exit below
            let handle = app.handle().clone();
            ctrlc::set_handler(move || handle.exit(0))?;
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
