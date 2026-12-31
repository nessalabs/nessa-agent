#![allow(clippy::disallowed_types)]

use std::process::Command;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use block2::RcBlock;
use objc2::runtime::{AnyClass, Bool};
use objc2::{class, msg_send};
use objc2_foundation::NSString;

use crate::permission_grant::application::{Prompted, SystemRecords};
use crate::permission_grant::domain::{Permission, Probe};

const TCCUTIL: &str = "/usr/bin/tccutil";
const AUDIO: &str = "soun";
const NOT_DETERMINED: isize = 0;
const AUTHORIZED: isize = 3;
const CLEAR_WAIT: Duration = Duration::from_secs(5);
const ANSWER_WAIT: Duration = Duration::from_secs(120);

#[link(name = "AVFoundation", kind = "framework")]
extern "C" {}

fn capture_device() -> &'static AnyClass {
    class!(AVCaptureDevice)
}

fn microphone() -> isize {
    let audio = NSString::from_str(AUDIO);
    unsafe { msg_send![capture_device(), authorizationStatusForMediaType: &*audio] }
}

pub(super) fn may_hear() -> bool {
    microphone() == AUTHORIZED
}

fn ask_for_microphone() -> Prompted {
    if microphone() != NOT_DETERMINED {
        return Prompted::NotAsked;
    }
    let (answer, answered) = mpsc::channel();
    let told = RcBlock::new(move |allowed: Bool| {
        let _ = answer.send(allowed.as_bool());
    });
    let audio = NSString::from_str(AUDIO);
    let _: () = unsafe {
        msg_send![capture_device(), requestAccessForMediaType: &*audio, completionHandler: &*told]
    };
    match answered.recv_timeout(ANSWER_WAIT) {
        Ok(true) => Prompted::Allowed,
        Ok(false) | Err(_) => Prompted::Refused,
    }
}

fn service(permission: Permission) -> &'static str {
    match permission.probe() {
        Probe::ScreenCapture => "ScreenCapture",
        Probe::Accessibility => "Accessibility",
        Probe::Microphone => "Microphone",
    }
}

pub(crate) struct Records {
    identifier: Option<String>,
}

impl Records {
    pub(crate) fn new(identifier: Option<String>) -> Self {
        Self { identifier }
    }
}

impl SystemRecords for Records {
    fn forget(&self, permission: Permission) {
        let Some(identifier) = &self.identifier else {
            return;
        };
        let mut clear = Command::new(TCCUTIL);
        clear.args(["reset", service(permission), identifier]);
        let (done, cleared) = mpsc::channel();
        thread::spawn(move || {
            let _ = done.send(clear.output());
        });
        let failure = match cleared.recv_timeout(CLEAR_WAIT) {
            Ok(Ok(output)) if output.status.success() => return,
            Ok(Ok(output)) => String::from_utf8_lossy(&output.stderr).trim().to_owned(),
            Ok(Err(error)) => error.to_string(),
            Err(_) => "no answer in time".to_owned(),
        };
        tracing::warn!(
            target: "nessa.permission_grant",
            permission = permission.id(),
            %failure,
            "could not clear the old entry; the person may have to switch it off and on"
        );
    }

    fn prompt(&self, permission: Permission) -> Prompted {
        match permission.probe() {
            Probe::Microphone => ask_for_microphone(),
            Probe::ScreenCapture | Probe::Accessibility => Prompted::NotAsked,
        }
    }
}
