use super::placement::{card_frame, target_area, Point, Rect};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Probe {
    ScreenCapture,
    Accessibility,
    Microphone,
    MessagesHelper,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Holder {
    Nessa,
    MessagesHelper,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AllowedBy {
    Dragging,
    Prompt,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TakesEffect {
    Immediately,
    AfterRelaunch,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Permission {
    id: &'static str,
    settings_pane: &'static str,
    probe: Probe,
    allowed_by: AllowedBy,
    takes_effect: TakesEffect,
}

impl Permission {
    pub const fn new(
        id: &'static str,
        settings_pane: &'static str,
        probe: Probe,
        allowed_by: AllowedBy,
        takes_effect: TakesEffect,
    ) -> Self {
        Self {
            id,
            settings_pane,
            probe,
            allowed_by,
            takes_effect,
        }
    }

    pub fn id(self) -> &'static str {
        self.id
    }

    pub fn settings_pane(self) -> &'static str {
        self.settings_pane
    }

    pub fn probe(self) -> Probe {
        self.probe
    }

    pub fn holder(self) -> Holder {
        match self.probe {
            Probe::ScreenCapture | Probe::Accessibility | Probe::Microphone => Holder::Nessa,
            Probe::MessagesHelper => Holder::MessagesHelper,
        }
    }

    pub fn allowed_by(self) -> AllowedBy {
        self.allowed_by
    }

    pub fn takes_effect(self) -> TakesEffect {
        self.takes_effect
    }
}

#[cfg(any(test, feature = "test-support"))]
pub mod samples {
    use super::{AllowedBy, Permission, Probe, TakesEffect};

    pub const SCREEN_RECORDING: Permission = Permission::new(
        "screen-recording",
        "Privacy_ScreenCapture",
        Probe::ScreenCapture,
        AllowedBy::Dragging,
        TakesEffect::AfterRelaunch,
    );

    pub const ACCESSIBILITY: Permission = Permission::new(
        "accessibility",
        "Privacy_Accessibility",
        Probe::Accessibility,
        AllowedBy::Dragging,
        TakesEffect::Immediately,
    );

    pub const MESSAGES: Permission = Permission::new(
        "messages",
        "Privacy_AllFiles",
        Probe::MessagesHelper,
        AllowedBy::Dragging,
        TakesEffect::Immediately,
    );

    pub const MICROPHONE: Permission = Permission::new(
        "microphone",
        "Privacy_Microphone",
        Probe::Microphone,
        AllowedBy::Prompt,
        TakesEffect::Immediately,
    );

    pub const ALL: [Permission; 2] = [SCREEN_RECORDING, ACCESSIBILITY];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Attempt(u64);

impl Attempt {
    pub fn get(self) -> u64 {
        self.0
    }

    fn next(self) -> Self {
        Self(self.0 + 1)
    }
}

#[cfg(any(test, feature = "test-support"))]
impl Attempt {
    pub fn from_raw(raw: u64) -> Self {
        Self(raw)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SettingsWindow {
    pub frame: Rect,
    pub screen: Option<Rect>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hand {
    Resting,
    Dragging { over_target: bool },
    Dropped,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Guiding {
    pub attempt: Attempt,
    pub permission: Permission,
    pub screen: Rect,
    pub settings: Option<SettingsWindow>,
    pub has_looked: bool,
    pub hand: Hand,
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum Guide {
    #[default]
    Closed,
    Guiding(Guiding),
    Granted {
        attempt: Attempt,
        permission: Permission,
        card: Option<Rect>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Open {
        permission: Permission,
        already_granted: bool,
        screen: Rect,
    },
    SettingsSeen {
        attempt: Attempt,
        window: Option<SettingsWindow>,
    },
    DragBegan {
        attempt: Attempt,
    },
    DragMoved {
        attempt: Attempt,
        at: Point,
    },
    LetGo {
        attempt: Attempt,
    },
    DragEnded {
        attempt: Attempt,
        accepted_at: Option<Point>,
    },
    Probed {
        attempt: Attempt,
        granted: bool,
    },
    Settle {
        attempt: Attempt,
    },
    Close,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    OpenSettings {
        attempt: Attempt,
        permission: Permission,
    },
    Watch {
        attempt: Attempt,
    },
    SettleLater {
        attempt: Attempt,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct GrantGuide {
    latest: Attempt,
    guide: Guide,
}

fn over(window: Option<SettingsWindow>, at: Point) -> bool {
    window
        .and_then(|window| target_area(window.frame))
        .is_some_and(|target| target.contains(at))
}

impl Guiding {
    fn with_hand(self, hand: Hand) -> Self {
        Self { hand, ..self }
    }

    pub fn card_screen(&self) -> Rect {
        self.settings
            .and_then(|window| window.screen)
            .unwrap_or(self.screen)
    }

    pub(super) fn card(&self) -> Option<Rect> {
        let settings = self.settings.map(|window| window.frame);
        self.has_looked
            .then(|| card_frame(settings, self.card_screen()))
    }
}

impl GrantGuide {
    pub fn guide(&self) -> Guide {
        self.guide
    }

    #[cfg(test)]
    pub fn latest(&self) -> Attempt {
        self.latest
    }

    #[cfg(test)]
    pub fn current(&self) -> Option<Attempt> {
        match self.guide {
            Guide::Closed => None,
            Guide::Guiding(guiding) => Some(guiding.attempt),
            Guide::Granted { attempt, .. } => Some(attempt),
        }
    }

    fn guiding(&self, attempt: Attempt) -> Option<Guiding> {
        match self.guide {
            Guide::Guiding(guiding) if guiding.attempt == attempt => Some(guiding),
            Guide::Closed | Guide::Guiding(_) | Guide::Granted { .. } => None,
        }
    }

    fn to(self, guide: Guide) -> Self {
        Self { guide, ..self }
    }

    #[must_use]
    pub fn apply(self, event: Event) -> (Self, Vec<Effect>) {
        match event {
            Event::Open {
                permission,
                already_granted,
                screen,
            } => {
                let attempt = self.latest.next();
                let opened = Self {
                    latest: attempt,
                    guide: self.guide,
                };
                if already_granted {
                    (
                        opened.to(Guide::Granted {
                            attempt,
                            permission,
                            card: None,
                        }),
                        vec![Effect::SettleLater { attempt }],
                    )
                } else {
                    (
                        opened.to(Guide::Guiding(Guiding {
                            attempt,
                            permission,
                            screen,
                            settings: None,
                            has_looked: false,
                            hand: Hand::Resting,
                        })),
                        vec![
                            Effect::OpenSettings {
                                attempt,
                                permission,
                            },
                            Effect::Watch { attempt },
                        ],
                    )
                }
            }
            Event::SettingsSeen { attempt, window } => match self.guiding(attempt) {
                Some(guiding) => {
                    let hand = match guiding.hand {
                        Hand::Dragging { over_target } => Hand::Dragging {
                            over_target: over_target && window.is_some(),
                        },
                        Hand::Resting | Hand::Dropped => guiding.hand,
                    };
                    let remembered = guiding.settings.and_then(|known| known.screen);
                    let window = window.map(|seen| SettingsWindow {
                        screen: seen.screen.or(remembered),
                        ..seen
                    });
                    (
                        self.to(Guide::Guiding(Guiding {
                            settings: window,
                            has_looked: true,
                            hand,
                            ..guiding
                        })),
                        Vec::new(),
                    )
                }
                None => (self, Vec::new()),
            },
            Event::DragBegan { attempt } => match self.guiding(attempt) {
                Some(guiding) if !matches!(guiding.hand, Hand::Dragging { .. }) => (
                    self.to(Guide::Guiding(
                        guiding.with_hand(Hand::Dragging { over_target: false }),
                    )),
                    Vec::new(),
                ),
                Some(_) | None => (self, Vec::new()),
            },
            Event::DragMoved { attempt, at } => match self.guiding(attempt) {
                Some(guiding) if matches!(guiding.hand, Hand::Dragging { .. }) => (
                    self.to(Guide::Guiding(guiding.with_hand(Hand::Dragging {
                        over_target: over(guiding.settings, at),
                    }))),
                    Vec::new(),
                ),
                Some(_) | None => (self, Vec::new()),
            },
            Event::LetGo { attempt } => match self.guiding(attempt) {
                Some(guiding) if matches!(guiding.hand, Hand::Dragging { .. }) => (
                    self.to(Guide::Guiding(guiding.with_hand(Hand::Resting))),
                    Vec::new(),
                ),
                Some(_) | None => (self, Vec::new()),
            },
            Event::DragEnded {
                attempt,
                accepted_at,
            } => match self.guiding(attempt) {
                Some(guiding) if guiding.hand != Hand::Dropped => {
                    if accepted_at.is_some_and(|at| over(guiding.settings, at)) {
                        (
                            self.to(Guide::Guiding(guiding.with_hand(Hand::Dropped))),
                            vec![Effect::SettleLater { attempt }],
                        )
                    } else {
                        (
                            self.to(Guide::Guiding(guiding.with_hand(Hand::Resting))),
                            Vec::new(),
                        )
                    }
                }
                Some(_) | None => (self, Vec::new()),
            },
            Event::Probed { attempt, granted } => match self.guiding(attempt) {
                Some(guiding) if granted => (
                    self.to(Guide::Granted {
                        attempt,
                        permission: guiding.permission,
                        card: guiding.card(),
                    }),
                    vec![Effect::SettleLater { attempt }],
                ),
                Some(_) | None => (self, Vec::new()),
            },
            Event::Settle { attempt } => match self.guide {
                Guide::Granted {
                    attempt: granted, ..
                } if granted == attempt => (self.to(Guide::Closed), Vec::new()),
                Guide::Guiding(Guiding {
                    attempt: dropped,
                    hand: Hand::Dropped,
                    ..
                }) if dropped == attempt => (self.to(Guide::Closed), Vec::new()),
                Guide::Closed | Guide::Guiding(_) | Guide::Granted { .. } => (self, Vec::new()),
            },
            Event::Close => (self.to(Guide::Closed), Vec::new()),
        }
    }
}

#[cfg(test)]
#[path = "../tests/guide.rs"]
mod tests;
