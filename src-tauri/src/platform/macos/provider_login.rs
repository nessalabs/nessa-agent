#![allow(clippy::disallowed_types)]
use std::{process::Child, time::Duration};

use crate::provider_authentication::{CheckedSignIn, LoginFailure, ProviderLogin};

pub struct MacosProviderLogin;

impl ProviderLogin for MacosProviderLogin {
    fn available(&self) -> bool {
        true
    }
    fn open(&self, sign_in: &CheckedSignIn) -> Result<(), LoginFailure> {
        open(sign_in)
    }
}

fn script(sign_in: &CheckedSignIn) -> String {
    let command = sign_in
        .shell_line()
        .replace('\\', "\\\\")
        .replace('"', "\\\"");
    format!("tell application \"Terminal\"\nactivate\ndo script \"{command}\"\nend tell")
}

const LOGIN_TIMEOUT: Duration = Duration::from_secs(120);

fn open(sign_in: &CheckedSignIn) -> Result<(), LoginFailure> {
    use std::process::{Command, Stdio};
    let mut child = Command::new("/usr/bin/osascript")
        .args(["-e", &script(sign_in)])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| match error.kind() {
            std::io::ErrorKind::NotFound => LoginFailure::Unavailable,
            _ => LoginFailure::LaunchFailed,
        })?;
    wait_for_login(&mut child, LOGIN_TIMEOUT)
}

fn wait_for_login(child: &mut Child, timeout: Duration) -> Result<(), LoginFailure> {
    let deadline = nessa_timer::clock::os::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                return if status.success() {
                    Ok(())
                } else {
                    Err(LoginFailure::LaunchFailed)
                }
            }
            Ok(None) if nessa_timer::clock::os::now() < deadline => {
                nessa_timer::clock::os::sleep(Duration::from_millis(20))
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(LoginFailure::LaunchFailed);
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/platform/macos/provider_login.rs"]
mod tests;
