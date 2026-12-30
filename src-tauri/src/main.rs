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
            commands::read_shutter,
            commands::list_photos,
            commands::thumbnail,
            commands::shooting_info,
            commands::attached_camera,
            commands::identify_camera,
            commands::preview,
            commands::save_csv,
            commands::cancel,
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
