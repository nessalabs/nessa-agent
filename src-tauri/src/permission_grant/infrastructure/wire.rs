use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use serde::{Deserialize, Serialize};

use crate::permission_grant::application::{DragPicture, ShownView};

use crate::permission_grant::domain::{GuideView, Permission, Point, Rect, Stage, Target};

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
struct WireRect {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
struct WireGuideView {
    attempt: u64,
    permission: WirePermission,
    stage: WireStage,
    target: WireTarget,
    card: Option<WireRect>,
    target_area: Option<WireRect>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub(crate) struct WireShownView {
    revision: u64,
    view: Option<WireGuideView>,
}

impl From<ShownView> for WireShownView {
    fn from(shown: ShownView) -> Self {
        WireShownView {
            revision: shown.revision,
            view: shown.view.map(WireGuideView::from),
        }
    }
}

fn rect(rect: Rect) -> WireRect {
    WireRect {
        x: rect.x,
        y: rect.y,
        width: rect.width,
        height: rect.height,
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
            card: view.card.map(rect),
            target_area: view.target_area.map(rect),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{WireDragPicture, WirePermission, WireShownView};
    use crate::permission_grant::application::ShownView;
    use crate::permission_grant::domain::{
        samples, GuideView, Permission, Point, Rect, Stage, Target,
    };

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
                "card": {"x": 1.0, "y": 2.0, "width": 3.0, "height": 4.0},
                "targetArea": null
            })
        );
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
