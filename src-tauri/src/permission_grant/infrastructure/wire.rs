use serde::{Deserialize, Serialize};

use crate::permission_grant::domain::{GuideView, Permission, Rect, Stage, TakesEffect, Target};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum WirePermission {
    ScreenRecording,
    Accessibility,
}

impl From<WirePermission> for Permission {
    fn from(permission: WirePermission) -> Self {
        match permission {
            WirePermission::ScreenRecording => Permission::ScreenRecording,
            WirePermission::Accessibility => Permission::Accessibility,
        }
    }
}

impl From<Permission> for WirePermission {
    fn from(permission: Permission) -> Self {
        match permission {
            Permission::ScreenRecording => WirePermission::ScreenRecording,
            Permission::Accessibility => WirePermission::Accessibility,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
enum WireTakesEffect {
    Immediately,
    AfterRelaunch,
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
pub(crate) struct WireGuideView {
    attempt: u64,
    permission: WirePermission,
    takes_effect: WireTakesEffect,
    stage: WireStage,
    target: WireTarget,
    card: Option<WireRect>,
    target_area: Option<WireRect>,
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
            takes_effect: match view.takes_effect {
                TakesEffect::Immediately => WireTakesEffect::Immediately,
                TakesEffect::AfterRelaunch => WireTakesEffect::AfterRelaunch,
            },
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
    use super::{WireGuideView, WirePermission};
    use crate::permission_grant::domain::{
        GuideView, Permission, Rect, Stage, TakesEffect, Target,
    };

    #[test]
    fn spec_permgrant_005_view_reaches_the_page_in_its_wire_shape() {
        let view = GuideView {
            attempt: 2,
            permission: Permission::ScreenRecording,
            takes_effect: TakesEffect::AfterRelaunch,
            stage: Stage::Dragging,
            target: Target::Hot,
            card: Some(Rect::new(1.0, 2.0, 3.0, 4.0)),
            target_area: None,
        };
        let wire = serde_json::to_value(WireGuideView::from(view)).unwrap();
        assert_eq!(
            wire,
            serde_json::json!({
                "attempt": 2,
                "permission": "screen-recording",
                "takesEffect": "after-relaunch",
                "stage": "dragging",
                "target": "hot",
                "card": {"x": 1.0, "y": 2.0, "width": 3.0, "height": 4.0},
                "targetArea": null
            })
        );
    }

    #[test]
    fn spec_permgrant_005_permission_names_round_trip() {
        for permission in Permission::ALL {
            let name = serde_json::to_value(WirePermission::from(permission)).unwrap();
            let back: WirePermission = serde_json::from_value(name).unwrap();
            assert_eq!(Permission::from(back), permission);
        }
    }
}
