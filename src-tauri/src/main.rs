#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            commands::get_bootstrap_state,
            commands::detect_port,
            commands::collect_status,
            commands::apply_config,
            commands::rollback_config,
            commands::launch_target,
            commands::save_settings,
            commands::pick_executable_path,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Google AI Proxy Helper");
}
