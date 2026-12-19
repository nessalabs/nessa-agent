use std::time::Duration;

use serde::Serialize;

use crate::permission_grant::domain::{GuideView, Permission, Point, Rect, SettingsWindow};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum GrantStatus {
    Granted,
    NotGranted,
    NotApplicable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SettingsFailure {
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    NotApplicable,
    Refused,
}

pub(crate) trait PermissionProbe: Send + Sync {
    fn status(&self, permission: Permission) -> GrantStatus;
}

pub(crate) trait SystemSettings: Send + Sync {
    fn open(&self, permission: Permission) -> Result<(), SettingsFailure>;
    fn window(&self) -> Option<SettingsWindow>;
    fn home_screen(&self) -> Rect;
}

pub(crate) trait GuideSurface: Send + Sync {
    fn show(&self, view: Option<GuideView>);
}

pub(crate) trait Scheduler: Send + Sync {
    fn every(&self, period: Duration, task: Box<dyn Fn() -> bool + Send + Sync>);
    fn after(&self, delay: Duration, task: Box<dyn FnOnce() + Send>);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum DragFailure {
    NotGuiding,
    NoAppBundle,
    NoGuideWindow,
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    NotApplicable,
}

pub(crate) trait DragListener: Send + Sync {
    fn moved(&self, at: Point);
    fn ended(&self, accepted: bool);
}

pub(crate) trait GuideDrag: Send + Sync {
    fn start(&self, listener: Box<dyn DragListener>) -> Result<(), DragFailure>;
}
