use super::records::may_hear;
use crate::permission_grant::application::{GrantStatus, PermissionProbe};
use crate::permission_grant::domain::{Permission, Probe};

#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn AXIsProcessTrusted() -> u8;
}

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGPreflightScreenCaptureAccess() -> bool;
}

pub(crate) fn may_use_accessibility() -> bool {
    unsafe { AXIsProcessTrusted() != 0 }
}

pub(crate) struct SystemProbe;

impl PermissionProbe for SystemProbe {
    fn status(&self, permission: Permission) -> GrantStatus {
        let granted = match permission.probe() {
            Probe::ScreenCapture => unsafe { CGPreflightScreenCaptureAccess() },
            Probe::Accessibility => may_use_accessibility(),
            Probe::Microphone => may_hear(),
        };
        if granted {
            GrantStatus::Granted
        } else {
            GrantStatus::NotGranted
        }
    }
}
