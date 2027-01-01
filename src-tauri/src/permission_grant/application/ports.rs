use std::time::Duration;

use serde::Serialize;

use nessa_permission_grant_core::{GuideView, Holder, Permission, Point, Rect, SettingsWindow};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum GrantStatus {
    Granted,
    NotGranted,
    AfterReopening,
    NotApplicable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct Opened {
    pub(crate) status: GrantStatus,
    pub(crate) attempt: Option<u64>,
}

impl Opened {
    pub(crate) fn unguided(status: GrantStatus) -> Self {
        Self {
            status,
            attempt: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SettingsFailure {
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    NotApplicable,
    Refused,
}

pub(crate) trait PermissionProbe: Send + Sync {
    fn status(&self, permission: Permission) -> GrantStatus;
    fn watched(&self, permission: Permission) -> GrantStatus {
        self.status(permission)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct FoundWindow {
    pub(crate) id: u32,
    pub(crate) window: SettingsWindow,
}

pub(crate) trait SystemSettings: Send + Sync {
    fn open(&self, permission: Permission) -> Result<(), SettingsFailure>;
    fn quit(&self);
    fn window(&self) -> Option<FoundWindow>;
    fn frame(&self, id: u32) -> Option<Rect>;
    fn home_screen(&self) -> Rect;
}

pub(crate) trait Pointer: Send + Sync {
    fn is_pressed(&self) -> bool;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Prompted {
    Allowed,
    Refused,
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    NotAsked,
}

pub(crate) trait SystemRecords: Send + Sync {
    fn forget(&self, permission: Permission);
    fn prompt(&self, permission: Permission) -> Prompted;
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ShownView {
    pub(crate) revision: u64,
    pub(crate) view: Option<GuideView>,
}

impl ShownView {
    pub(crate) fn newer_than(self, drawn: u64) -> bool {
        self.revision > drawn
    }
}

pub(crate) trait GuideSurface: Send + Sync {
    fn prepare(&self);
    fn show(&self, shown: ShownView);
}

pub(crate) trait Scheduler: Send + Sync {
    fn every(&self, period: Duration, task: Box<dyn FnMut() -> bool + Send>);
    fn after(&self, delay: Duration, task: Box<dyn FnOnce() + Send>);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum DragFailure {
    NotGuiding,
    NoAppBundle,
    NoGuideWindow,
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    EarlierDragUnfinished,
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    NotApplicable,
}

pub(crate) trait DragListener: Send + Sync {
    fn moved(&self, at: Point);
    fn ended(&self, accepted_at: Option<Point>);
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct DragPicture {
    pub(crate) png: Vec<u8>,
    pub(crate) width: f64,
    pub(crate) height: f64,
    pub(crate) grab: Point,
}

impl DragPicture {
    const LARGEST_SIDE: f64 = 400.0;
    pub(crate) const LARGEST_PNG: usize = 512 * 1024;

    pub(crate) fn new(png: Vec<u8>, width: f64, height: f64, grab: Point) -> Option<Self> {
        let side = 1.0..=Self::LARGEST_SIDE;
        let fits = side.contains(&width)
            && side.contains(&height)
            && (0.0..=width).contains(&grab.x)
            && (0.0..=height).contains(&grab.y)
            && !png.is_empty()
            && png.len() <= Self::LARGEST_PNG;
        fits.then_some(Self {
            png,
            width,
            height,
            grab,
        })
    }
}

pub(crate) trait GuideDrag: Send + Sync {
    fn start(
        &self,
        holder: Holder,
        listener: Box<dyn DragListener>,
        picture: Option<&DragPicture>,
    ) -> Result<(), DragFailure>;
}
