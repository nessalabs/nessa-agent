use serde::Serialize;

use super::guide::{Guide, Hand, Permission, TakesEffect};
use super::placement::{card_frame, target_area, Rect};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Stage {
    Waiting,
    Dragging,
    Dropped,
    Granted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Target {
    Hidden,
    Ready,
    Hot,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GuideView {
    pub(crate) attempt: u64,
    pub(crate) permission: Permission,
    pub(crate) takes_effect: TakesEffect,
    pub(crate) stage: Stage,
    pub(crate) target: Target,
    pub(crate) card: Option<Rect>,
    pub(crate) target_area: Option<Rect>,
}

pub(crate) fn view(guide: Guide) -> Option<GuideView> {
    match guide {
        Guide::Closed => None,
        Guide::Granted {
            attempt,
            permission,
            card,
        } => Some(GuideView {
            attempt: attempt.get(),
            permission,
            takes_effect: permission.takes_effect(),
            stage: Stage::Granted,
            target: Target::Hidden,
            card,
            target_area: None,
        }),
        Guide::Guiding(guiding) => {
            let settings = guiding.settings.map(|window| window.frame);
            let area = settings.and_then(target_area);
            let (stage, target) = match guiding.hand {
                Hand::Resting => (Stage::Waiting, Target::Hidden),
                Hand::Dropped => (Stage::Dropped, Target::Hidden),
                Hand::Dragging { over_target } => (
                    Stage::Dragging,
                    match (area, over_target) {
                        (None, _) => Target::Hidden,
                        (Some(_), false) => Target::Ready,
                        (Some(_), true) => Target::Hot,
                    },
                ),
            };
            Some(GuideView {
                attempt: guiding.attempt.get(),
                permission: guiding.permission,
                takes_effect: guiding.permission.takes_effect(),
                stage,
                target,
                card: Some(card_frame(settings, guiding.screen)),
                target_area: area.filter(|_| target != Target::Hidden),
            })
        }
    }
}
