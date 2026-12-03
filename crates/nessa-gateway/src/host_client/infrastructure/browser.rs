//! [`BrowserOpener`]: the process adapter that hands a sign-in link to the
//! person's browser. The link holds a one-time code, so it never goes on a
//! command line: the browser opens a 0600 page in a 0700 directory that
//! redirects to it.
#![allow(clippy::disallowed_types)]
use crate::host_client::application::BrowserOpener;
use std::ffi::OsString;
use std::path::PathBuf;
use std::process::{Command, Stdio};

pub struct SystemBrowser {
    /// `open` on macOS, `xdg-open` elsewhere, unless the person named one.
    pub program: OsString,
    /// A private directory for the redirect page.
    pub directory: PathBuf,
}

fn html_attribute(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

impl BrowserOpener for SystemBrowser {
    fn open(&self, link: &str) -> Result<(), String> {
        use std::io::Write;
        use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&self.directory)
            .map_err(|error| format!("{} could not be made: {error}", self.directory.display()))?;
        let page = self
            .directory
            .join(format!("open-{}.html", std::process::id()));
        let _ = std::fs::remove_file(&page);
        let target = html_attribute(link);
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&page)
            .map_err(|error| format!("{} could not be written: {error}", page.display()))?;
        write!(
            file,
            "<!doctype html><meta charset=\"utf-8\"><meta name=\"referrer\" content=\"no-referrer\">\
             <meta http-equiv=\"refresh\" content=\"0;url={target}\"><a href=\"{target}\">Open Nessa</a>"
        )
        .map_err(|error| format!("{} could not be written: {error}", page.display()))?;
        let status = Command::new(&self.program)
            .arg(&page)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map_err(|error| format!("{:?} could not be started: {error}", self.program))?;
        if !status.success() {
            return Err(format!("{:?} could not open the browser", self.program));
        }
        Ok(())
    }
}

impl SystemBrowser {
    /// Remove the redirect page once the browser has read it.
    pub fn forget(&self) {
        let _ = std::fs::remove_file(
            self.directory
                .join(format!("open-{}.html", std::process::id())),
        );
    }
}
