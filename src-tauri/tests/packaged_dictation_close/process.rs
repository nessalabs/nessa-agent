use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

use nessa_timer::clock;

use crate::native::controls::Control;

pub(super) fn verify_control(executable: &Path, control: Control) -> Result<(), String> {
    let mut output = tempfile::tempfile().map_err(|error| error.to_string())?;
    let stdout = output.try_clone().map_err(|error| error.to_string())?;
    let stderr = output.try_clone().map_err(|error| error.to_string())?;
    let mut child = Command::new(executable)
        .arg(control.name())
        .stdin(Stdio::null())
        .stdout(stdout)
        .stderr(stderr)
        .spawn()
        .map_err(|error| format!("start packaged control {}: {error}", control.name()))?;
    let deadline = clock::os::now() + Duration::from_secs(60);
    let status = loop {
        if let Some(status) = child.try_wait().map_err(|error| error.to_string())? {
            break status;
        }
        if clock::os::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!("packaged control {} did not exit", control.name()));
        }
        clock::os::sleep(Duration::from_millis(20));
    };
    output
        .seek(SeekFrom::Start(0))
        .map_err(|error| error.to_string())?;
    let mut log = String::new();
    output
        .read_to_string(&mut log)
        .map_err(|error| error.to_string())?;
    print!("{log}");
    let fault = log.lines().position(|line| line == control.receipt());
    let clean = log
        .lines()
        .position(|line| line == "packaged_dictation_close: live-cleanup delegate-restored handlers-absent ready-rejected=true");
    let exit = log.lines().position(|line| {
        line == format!(
            "packaged_dictation_close: CONTROL {} exit-observed",
            control.name()
        )
    });
    if status.code() != Some(i32::from(control.code()))
        || !matches!((fault, clean, exit), (Some(fault), Some(clean), Some(exit)) if fault < clean && clean < exit)
        || log.contains("packaged_dictation_close: PASS")
    {
        return Err(format!(
            "packaged control {} lacked its typed failure and cleanup receipts ({status})",
            control.name()
        ));
    }
    Ok(())
}
