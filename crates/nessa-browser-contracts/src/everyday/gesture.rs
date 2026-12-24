//! Who has a trackpad gesture over a native page: the page, or the window.
//!
//! ```text
//! trackpad ──Stroke──▶ GestureDesk ──passes──▶ the page
//!                        │   ▲
//!                        ask │ PageAnswer
//!                        ▼   │
//!                       the page's isolated script
//!                        │
//!                        └──Told──▶ the window
//! ```

/// Movement, in points, before a gesture is sideways or not.
const LEAST: f64 = 3.0;
/// How much further sideways than up or down a sideways gesture goes.
const SIDEWAYS: f64 = 1.2;

/// Which way through a tab's pages a sideways gesture goes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SwipeWay {
    /// Fingers move right, toward the page before.
    Back,
    /// Fingers move left, toward the page after.
    Forward,
}

/// Where the fingers are in one trackpad movement.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Fingers {
    /// They rest on the trackpad and may start to scroll.
    Resting,
    /// They just started to scroll.
    Began,
    /// They are down and moving.
    Moved,
    /// They left the trackpad.
    Lifted,
    /// The system took the gesture away.
    Cancelled,
    /// They left, and the scroll glides on without them.
    Gliding,
}

/// One trackpad movement: positive `dx` is to the right, positive `dy` down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stroke {
    /// Where the fingers are.
    pub fingers: Fingers,
    /// Points moved sideways.
    pub dx: f64,
    /// Points moved up or down.
    pub dy: f64,
    /// When, in milliseconds of the event's own clock.
    pub at: f64,
}

/// What a page says about a sideways gesture over it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PageAnswer {
    /// Nothing there scrolls that way, and the page did not handle it.
    Free,
    /// The page scrolls that way, or handled the movement itself.
    Taken,
    /// The page has not heard this gesture.
    Unheard,
}

/// A question for the page under a gesture.
#[derive(Clone, Debug, PartialEq)]
pub struct Ask {
    /// The gesture it is about. An answer names it again.
    pub gesture: u64,
    /// The page's view.
    pub key: String,
    /// Which way the gesture goes.
    pub way: SwipeWay,
    /// How long ago the gesture began, in milliseconds.
    pub since: f64,
}

/// What the window hears of a gesture it has.
#[derive(Clone, Debug, PartialEq)]
pub struct Told {
    /// The page's view the gesture is over.
    pub key: String,
    /// Where the fingers are.
    pub fingers: Fingers,
    /// Points moved sideways since it was last told.
    pub dx: f64,
    /// Points moved up or down since it was last told.
    pub dy: f64,
}

/// What to do with one trackpad movement.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Judged {
    /// The page must not hear it.
    pub swallow: bool,
    /// Ask the page this.
    pub ask: Option<Ask>,
    /// Tell the window this.
    pub tell: Option<Told>,
}

/// What the window draws over a page, and so which gestures there are its own.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Hold {
    /// The arrow, still or on its way out: every sideways gesture.
    Arrow,
    /// The list: every gesture.
    List,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Has {
    Undecided { asked: bool },
    Page,
    Window,
}

#[derive(Clone, Debug, PartialEq)]
struct Gesture {
    number: u64,
    key: String,
    has: Has,
    dx: f64,
    dy: f64,
    began: f64,
    lifted: bool,
}

/// The one gesture on the trackpad, and the page the window draws over.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GestureDesk {
    now: Option<Gesture>,
    held: Option<(String, Hold)>,
    last: u64,
}

impl GestureDesk {
    /// One movement of the trackpad. `over` is the page's view under the
    /// pointer, and matters only as a gesture begins.
    pub fn stroke(&mut self, over: Option<&str>, stroke: Stroke) -> Judged {
        let resting = stroke.fingers == Fingers::Resting;
        if resting && over.and_then(|key| self.hold_on(key)) != Some(Hold::List) {
            return Judged::default();
        }
        let stroke = Stroke {
            fingers: if resting {
                Fingers::Began
            } else {
                stroke.fingers
            },
            ..stroke
        };
        if stroke.fingers == Fingers::Began {
            self.last += 1;
            self.now = over.map(|key| Gesture {
                number: self.last,
                key: key.to_owned(),
                has: if self.hold_on(key) == Some(Hold::List) {
                    Has::Window
                } else {
                    Has::Undecided { asked: false }
                },
                dx: 0.0,
                dy: 0.0,
                began: stroke.at,
                lifted: false,
            });
        }
        let Some(now) = &mut self.now else {
            return Judged::default();
        };
        match now.has {
            Has::Page => Judged::default(),
            Has::Window => now.for_window(stroke),
            Has::Undecided { asked } => {
                let drawn = matches!(&self.held, Some((key, _)) if *key == now.key);
                now.undecided(asked, drawn, stroke)
            }
        }
    }

    /// The page's answer about `gesture`. Returns what the window hears, in order.
    pub fn answered(&mut self, gesture: u64, answer: PageAnswer) -> Vec<Told> {
        let Some(now) = &mut self.now else {
            return Vec::new();
        };
        if now.number != gesture || now.has != (Has::Undecided { asked: true }) {
            return Vec::new();
        }
        match answer {
            PageAnswer::Unheard if !now.lifted => now.has = Has::Undecided { asked: false },
            PageAnswer::Unheard | PageAnswer::Taken => now.has = Has::Page,
            PageAnswer::Free => {
                now.has = Has::Window;
                let mut told = vec![now.tell(Fingers::Began, now.dx, now.dy)];
                if now.lifted {
                    told.push(now.tell(Fingers::Lifted, 0.0, 0.0));
                }
                return told;
            }
        }
        Vec::new()
    }

    /// What the window draws over `key`, or nothing.
    pub fn hold(&mut self, key: &str, hold: Option<Hold>) {
        if let Some(hold) = hold {
            self.held = Some((key.to_owned(), hold));
        } else if self.hold_on(key).is_some() {
            self.held = None;
        }
    }

    /// What the window draws over `key`, or nothing.
    pub fn hold_on(&self, key: &str) -> Option<Hold> {
        self.held
            .as_ref()
            .filter(|(held, _)| held == key)
            .map(|(_, hold)| *hold)
    }

    /// The view closed. Returns what ends the window's gesture there. Nothing
    /// more is told of it.
    pub fn closed(&mut self, key: &str) -> Option<Told> {
        self.hold(key, None);
        let now = self.now.as_mut().filter(|now| now.key == key)?;
        if now.has != Has::Window {
            now.has = Has::Page;
            return None;
        }
        let told = (!now.lifted).then(|| now.tell(Fingers::Cancelled, 0.0, 0.0));
        now.lifted = true;
        told
    }
}

impl Gesture {
    fn tell(&self, fingers: Fingers, dx: f64, dy: f64) -> Told {
        Told {
            key: self.key.clone(),
            fingers,
            dx,
            dy,
        }
    }

    fn for_window(&mut self, stroke: Stroke) -> Judged {
        let over = matches!(stroke.fingers, Fingers::Lifted | Fingers::Cancelled);
        let tell = (stroke.fingers != Fingers::Gliding && !self.lifted)
            .then(|| self.tell(stroke.fingers, stroke.dx, stroke.dy));
        self.lifted |= over;
        Judged {
            swallow: !over,
            ask: None,
            tell,
        }
    }

    fn undecided(&mut self, asked: bool, drawn: bool, stroke: Stroke) -> Judged {
        if stroke.fingers == Fingers::Cancelled {
            self.has = Has::Page;
            return Judged::default();
        }
        if stroke.fingers == Fingers::Lifted {
            self.lifted = true;
        }
        if !self.lifted {
            self.dx += stroke.dx;
            self.dy += stroke.dy;
        }
        let far = self.dx.abs() + self.dy.abs() >= LEAST;
        if far && self.dx.abs() <= self.dy.abs() * SIDEWAYS || self.lifted && !far {
            self.has = Has::Page;
            return Judged::default();
        }
        if !far || asked {
            return Judged::default();
        }
        if drawn && !self.lifted {
            self.has = Has::Window;
            return Judged {
                swallow: true,
                ask: None,
                tell: Some(self.tell(Fingers::Began, self.dx, self.dy)),
            };
        }
        self.has = Has::Undecided { asked: true };
        Judged {
            swallow: false,
            ask: Some(Ask {
                gesture: self.number,
                key: self.key.clone(),
                way: if self.dx > 0.0 {
                    SwipeWay::Back
                } else {
                    SwipeWay::Forward
                },
                since: (stroke.at - self.began).max(0.0),
            }),
            tell: None,
        }
    }
}
