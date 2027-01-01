use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use serde::{Deserialize, Serialize};

use crate::permission_grant::application::ShownView;

use nessa_permission_grant_core::{DragPicture, GuideView, Permission, Point, Stage, Target};

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WireDragPicture {
    png: String,
    width: f64,
    height: f64,
    grab_x: f64,
    grab_y: f64,
}

impl WireDragPicture {
    pub(crate) fn picture(self) -> Option<DragPicture> {
        if self.png.len() > DragPicture::LARGEST_PNG.div_ceil(3) * 4 {
            return None;
        }
        let png = BASE64.decode(self.png).ok()?;
        DragPicture::new(
            png,
            self.width,
            self.height,
            Point {
                x: self.grab_x,
                y: self.grab_y,
            },
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(try_from = "String", into = "&'static str")]
pub(crate) struct WirePermission(Permission);

impl TryFrom<String> for WirePermission {
    type Error = String;

    fn try_from(id: String) -> Result<Self, Self::Error> {
        crate::permission_grant::infrastructure::catalog::permission(&id)
            .map(WirePermission)
            .ok_or_else(|| format!("unknown permission {id}"))
    }
}

impl From<WirePermission> for &'static str {
    fn from(permission: WirePermission) -> Self {
        permission.0.id()
    }
}

impl From<WirePermission> for Permission {
    fn from(permission: WirePermission) -> Self {
        permission.0
    }
}

impl From<Permission> for WirePermission {
    fn from(permission: Permission) -> Self {
        WirePermission(permission)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
enum WireStage {
    Waiting,
    Dragging,
    Dropped,
    Granted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
enum WireTarget {
    Hidden,
    Ready,
    Hot,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WireGuideView {
    attempt: u64,
    permission: WirePermission,
    stage: WireStage,
    target: WireTarget,
    is_placed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub(crate) struct WireShownView {
    revision: u64,
    view: Option<WireGuideView>,
}

impl WireShownView {
    pub(crate) fn told_apart_from(self, told: Option<WireGuideView>) -> Option<Self> {
        (self.view != told).then_some(self)
    }

    pub(crate) fn view(self) -> Option<WireGuideView> {
        self.view
    }
}

impl From<ShownView> for WireShownView {
    fn from(shown: ShownView) -> Self {
        WireShownView {
            revision: shown.revision,
            view: shown.view.map(WireGuideView::from),
        }
    }
}

impl From<GuideView> for WireGuideView {
    fn from(view: GuideView) -> Self {
        WireGuideView {
            attempt: view.attempt,
            permission: view.permission.into(),
            stage: match view.stage {
                Stage::Waiting => WireStage::Waiting,
                Stage::Dragging => WireStage::Dragging,
                Stage::Dropped => WireStage::Dropped,
                Stage::Granted => WireStage::Granted,
            },
            target: match view.target {
                Target::Hidden => WireTarget::Hidden,
                Target::Ready => WireTarget::Ready,
                Target::Hot => WireTarget::Hot,
            },
            is_placed: view.card.is_some(),
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/permission_grant/wire.rs"]
mod tests;
