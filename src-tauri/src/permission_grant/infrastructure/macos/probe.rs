use super::super::accessibility;
use super::full_disk::FullDisk;
use super::records::may_hear;
use crate::app_link::{infrastructure::process, read_arguments, Launch, Role};
use crate::permission_grant::application::{GrantStatus, PermissionProbe, Pointer};
use nessa_permission_grant_core::{Permission, Probe};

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

pub(crate) struct Mouse;

impl Pointer for Mouse {
    fn is_pressed(&self) -> bool {
        crate::ask::infrastructure::macos::is_pressed()
    }
}

pub(crate) struct SystemProbe {
    role: Role,
    launch: Launch,
    full_disk: Option<FullDisk>,
}

impl SystemProbe {
    pub(crate) fn new(role: Role, full_disk: Option<FullDisk>) -> Self {
        let arguments: Vec<String> = std::env::args().skip(1).collect();
        Self {
            role,
            launch: read_arguments(role, &arguments).unwrap_or(Launch::Plain),
            full_disk,
        }
    }

    fn is_answered_for_nessa(&self) -> bool {
        process::lineage().counts_as_nessa(self.role, self.launch)
    }

    fn reads(
        &self,
        permission: Permission,
        may_read: impl FnOnce(&FullDisk) -> bool,
    ) -> GrantStatus {
        let granted = match permission.probe() {
            Probe::ScreenCapture => unsafe { CGPreflightScreenCaptureAccess() },
            Probe::Accessibility => {
                return accessibility(may_use_accessibility(), || self.is_answered_for_nessa())
            }
            Probe::Microphone => may_hear(),
            Probe::FullDiskAccess => match &self.full_disk {
                Some(full_disk) => may_read(full_disk),
                None => return GrantStatus::NotApplicable,
            },
        };
        if granted {
            GrantStatus::Granted
        } else {
            GrantStatus::NotGranted
        }
    }
}

impl PermissionProbe for SystemProbe {
    fn status(&self, permission: Permission) -> GrantStatus {
        self.reads(permission, FullDisk::may_read)
    }

    fn watched(&self, permission: Permission) -> GrantStatus {
        self.reads(permission, FullDisk::may_read_lately)
    }
}
