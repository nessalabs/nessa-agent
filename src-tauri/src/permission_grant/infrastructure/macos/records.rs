#![allow(clippy::disallowed_types)]

use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

use block2::RcBlock;
use objc2::runtime::{AnyClass, Bool};
use objc2::{class, msg_send};
use objc2_foundation::NSString;

use crate::permission_grant::application::{Prompted, SystemRecords};
use nessa_permission_grant_core::{Holder, Permission, Probe};

const TCCUTIL: &str = "/usr/bin/tccutil";
const AUDIO: &str = "soun";
const NOT_DETERMINED: isize = 0;
const AUTHORIZED: isize = 3;
const CLEAR_LOOK_EVERY: Duration = Duration::from_millis(20);
const CLEAR_LOOKS: u32 = 250;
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

pub(super) fn finish(clear: Child) -> Result<(), String> {
    let mut looks_left = CLEAR_LOOKS;
    finish_within(&mut looks_left, clear)
}

fn finish_within(looks_left: &mut u32, mut clear: Child) -> Result<(), String> {
    loop {
        match clear.try_wait() {
            Ok(Some(status)) if status.success() => return Ok(()),
            Ok(Some(_)) => {
                let mut said = String::new();
                if let Some(mut errors) = clear.stderr.take() {
                    let _ = errors.read_to_string(&mut said);
                }
                return Err(said.trim().to_owned());
            }
            Ok(None) if *looks_left == 0 => break,
            Ok(None) => {
                *looks_left -= 1;
                nessa_timer::clock::os::sleep(CLEAR_LOOK_EVERY);
            }
            Err(error) => return Err(error.to_string()),
        }
    }
    let stopped = clear.kill().and_then(|()| clear.wait());
    Err(match stopped {
        Ok(_) => "no answer in time".to_owned(),
        Err(error) => format!("no answer in time, and it did not stop: {error}"),
    })
}

fn service(permission: Permission) -> &'static str {
    match permission.probe() {
        Probe::ScreenCapture => "ScreenCapture",
        Probe::Accessibility => "Accessibility",
        Probe::Microphone => "Microphone",
        Probe::MessagesHelper => "SystemPolicyAllFiles",
    }
}

pub(crate) struct Records {
    nessa: Vec<String>,
    messages_helper: Vec<String>,
}

impl Records {
    pub(crate) fn new(nessa: Vec<String>, messages_helper: Vec<String>) -> Self {
        Self {
            nessa,
            messages_helper,
        }
    }
}

impl SystemRecords for Records {
    fn forget(&self, permission: Permission) {
        let identifiers = match permission.holder() {
            Holder::Nessa => &self.nessa,
            Holder::MessagesHelper => &self.messages_helper,
        };
        let clearing: Vec<_> = identifiers
            .iter()
            .map(|identifier| {
                let clear = Command::new(TCCUTIL)
                    .args(["reset", service(permission), identifier])
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::piped())
                    .spawn()
                    .map_err(|error| error.to_string());
                (identifier, clear)
            })
            .collect();
        let mut looks_left = CLEAR_LOOKS;
        for (identifier, clear) in clearing {
            let cleared = clear.and_then(|clear| finish_within(&mut looks_left, clear));
            if let Err(failure) = cleared {
                tracing::warn!(
                    target: "nessa.permission_grant",
                    permission = permission.id(),
                    %identifier,
                    %failure,
                    "could not clear the old entry; the person may have to switch it off and on"
                );
            }
        }
    }

    fn prompt(&self, permission: Permission) -> Prompted {
        match permission.probe() {
            Probe::Microphone => ask_for_microphone(),
            Probe::ScreenCapture | Probe::Accessibility | Probe::MessagesHelper => {
                Prompted::NotAsked
            }
        }
    }
}
