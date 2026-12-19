use crate::permission_grant::application::{GrantStatus, PermissionProbe};
use crate::permission_grant::domain::Permission;

#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn AXIsProcessTrusted() -> u8;
}

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGPreflightScreenCaptureAccess() -> bool;
}

pub(crate) struct SystemProbe;

impl PermissionProbe for SystemProbe {
    fn status(&self, permission: Permission) -> GrantStatus {
        let granted = match permission {
            Permission::ScreenRecording => unsafe { CGPreflightScreenCaptureAccess() },
            Permission::Accessibility => unsafe { AXIsProcessTrusted() != 0 },
        };
        if granted {
            GrantStatus::Granted
        } else {
            GrantStatus::NotGranted
        }
    }
}
