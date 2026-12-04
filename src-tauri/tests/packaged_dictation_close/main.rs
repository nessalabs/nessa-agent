use std::process::ExitCode;

#[cfg(target_os = "macos")]
mod gate;
#[cfg(target_os = "macos")]
mod native;
#[cfg(target_os = "macos")]
mod navigation;
#[cfg(target_os = "macos")]
mod process;

#[cfg(target_os = "macos")]
fn exercise() -> Result<ExitCode, String> {
    use native::controls::Control;

    if let Some(case) = std::env::args().nth(1) {
        let control = Control::CASES
            .into_iter()
            .find(|control| control.name() == case)
            .ok_or("unknown packaged Close control")?;
        native::run(Some(control))?;
        return Ok(ExitCode::from(control.code()));
    }
    let executable = std::env::current_exe().map_err(|error| error.to_string())?;
    for control in Control::CASES {
        process::verify_control(&executable, control)?;
    }
    native::run(None)?;
    Ok(ExitCode::SUCCESS)
}

#[cfg(target_os = "macos")]
fn main() -> ExitCode {
    match exercise() {
        Ok(status) => status,
        Err(reason) => {
            eprintln!("packaged_dictation_close: FAIL: {reason}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(not(target_os = "macos"))]
fn main() -> ExitCode {
    eprintln!("packaged_dictation_close: NOT RUN: requires macOS Tauri/Wry");
    ExitCode::SUCCESS
}
