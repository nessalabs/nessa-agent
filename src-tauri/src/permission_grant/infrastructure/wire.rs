use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use serde::{Deserialize, Serialize};

use crate::permission_grant::application::{DragPicture, ShownView};

use nessa_permission_grant_core::{GuideView, Permission, Point, Stage, Target};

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
        super::catalog::permission(&id)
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
mod tests {
    use super::{WireDragPicture, WirePermission, WireShownView};
    use crate::permission_grant::application::ShownView;
    use nessa_permission_grant_core::{samples, GuideView, Permission, Point, Rect, Stage, Target};

    #[test]
    fn spec_permgrant_005_view_reaches_the_page_in_its_wire_shape() {
        let view = GuideView {
            attempt: 2,
            permission: samples::SCREEN_RECORDING,
            stage: Stage::Dragging,
            target: Target::Hot,
            card: Some(Rect::new(1.0, 2.0, 3.0, 4.0)),
            target_area: None,
        };
        let wire = serde_json::to_value(WireShownView::from(ShownView {
            revision: 7,
            view: Some(view),
        }))
        .unwrap();
        assert_eq!(wire["revision"], serde_json::json!(7));
        assert_eq!(
            wire["view"],
            serde_json::json!({
                "attempt": 2,
                "permission": "screen-recording",
                "stage": "dragging",
                "target": "hot",
                "isPlaced": true
            })
        );
    }

    #[test]
    fn spec_permgrant_015_pages_hear_what_changed_for_them_and_not_each_place() {
        let at = |x, stage| {
            WireShownView::from(ShownView {
                revision: 1,
                view: Some(GuideView {
                    attempt: 1,
                    permission: samples::ACCESSIBILITY,
                    stage,
                    target: Target::Hidden,
                    card: Some(Rect::new(x, 2.0, 3.0, 4.0)),
                    target_area: None,
                }),
            })
        };
        let told = at(1.0, Stage::Waiting).view();
        assert!(at(9.0, Stage::Waiting).told_apart_from(told).is_none());
        assert!(at(9.0, Stage::Dragging).told_apart_from(told).is_some());
    }

    #[test]
    fn spec_permgrant_005_permission_names_round_trip() {
        for &permission in super::super::catalog::permissions() {
            let name = serde_json::to_value(WirePermission::from(permission)).unwrap();
            let back: WirePermission = serde_json::from_value(name).unwrap();
            assert_eq!(Permission::from(back), permission);
        }
        let unknown: Result<WirePermission, _> =
            serde_json::from_value(serde_json::json!("camera"));
        assert!(unknown.is_err());
    }

    #[test]
    fn spec_permgrant_003_the_page_hands_over_its_drag_picture() {
        let wire: WireDragPicture = serde_json::from_value(serde_json::json!({
            "png": "iVBORw0K",
            "width": 118.0,
            "height": 44.0,
            "grabX": 20.0,
            "grabY": 22.0
        }))
        .unwrap();
        let picture = wire.picture().unwrap();
        assert_eq!(picture.png[..4], [0x89, b'P', b'N', b'G']);
        assert_eq!(picture.grab, Point { x: 20.0, y: 22.0 });
        let broken: WireDragPicture = serde_json::from_value(serde_json::json!({
            "png": "not base64!",
            "width": 118.0,
            "height": 44.0,
            "grabX": 20.0,
            "grabY": 22.0
        }))
        .unwrap();
        assert!(broken.picture().is_none());
        let huge: WireDragPicture = serde_json::from_value(serde_json::json!({
            "png": "A".repeat(800 * 1024),
            "width": 118.0,
            "height": 44.0,
            "grabX": 20.0,
            "grabY": 22.0
        }))
        .unwrap();
        assert!(huge.picture().is_none());
    }
}
