#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    nessa_app::run(
        nessa_app::app_link::Role::Panel,
        tauri::generate_context!("panel/tauri.conf.json"),
    );
}
