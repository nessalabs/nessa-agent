#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() -> std::process::ExitCode {
    #[cfg(target_os = "macos")]
    if let Some(done) = nessa_app::run_if_asked_for_messages() {
        return done;
    }
    nessa_app::run(nessa_app::app_link::Role::Nessa, tauri::generate_context!());
    std::process::ExitCode::SUCCESS
}
