use super::guide::{Guide, Hand, Permission};
use super::placement::{card_frame, target_area, Rect};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Waiting,
    Dragging,
    Dropped,
    Granted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Hidden,
    Ready,
    Hot,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GuideView {
    pub attempt: u64,
    pub permission: Permission,
    pub stage: Stage,
    pub target: Target,
    pub card: Option<Rect>,
    pub target_area: Option<Rect>,
}

pub fn view(guide: Guide) -> Option<GuideView> {
    match guide {
        Guide::Closed => None,
        Guide::Granted {
            attempt,
            permission,
            card,
        } => Some(GuideView {
            attempt: attempt.get(),
            permission,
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
                stage,
                target,
                card: Some(card_frame(settings, guiding.card_screen())),
                target_area: area.filter(|_| target != Target::Hidden),
            })
        }
    }
}
