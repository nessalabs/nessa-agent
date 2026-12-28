use std::collections::{BTreeMap, VecDeque};

use super::gesture::{Fingers, GestureDesk, Hold, PageAnswer, Stroke, Told};
use super::trail::SwipeWay;

const PAGE: &str = "page";

fn stroke(fingers: Fingers, dx: f64, dy: f64, at: f64) -> Stroke {
    Stroke {
        fingers,
        dx,
        dy,
        at,
    }
}

fn swiping(desk: &mut GestureDesk, dx: f64) -> u64 {
    desk.stroke(Some(PAGE), stroke(Fingers::Began, 0.0, 0.0, 100.0));
    let judged = desk.stroke(Some(PAGE), stroke(Fingers::Moved, dx, 0.0, 108.0));
    let ask = judged.ask.expect("the page is asked");
    assert_eq!((ask.key.as_str(), ask.since), (PAGE, 8.0));
    ask.gesture
}

fn told(fingers: Fingers, dx: f64, dy: f64) -> Told {
    Told {
        key: PAGE.to_owned(),
        fingers,
        dx,
        dy,
    }
}

#[test]
fn spec_pageswipe_001_a_free_sideways_gesture_is_the_windows_to_the_end() {
    let mut desk = GestureDesk::default();
    let gesture = swiping(&mut desk, 4.0);
    let waiting = desk.stroke(Some(PAGE), stroke(Fingers::Moved, 6.0, 1.0, 116.0));
    assert_eq!(
        (waiting.swallow, waiting.ask, waiting.tell),
        (false, None, None)
    );
    assert_eq!(
        desk.answered(gesture, PageAnswer::Free),
        [told(Fingers::Began, 10.0, 1.0)]
    );
    let moved = desk.stroke(None, stroke(Fingers::Moved, -2.0, 5.0, 124.0));
    assert_eq!(moved.tell, Some(told(Fingers::Moved, -2.0, 5.0)));
    assert!(moved.swallow);
    let lifted = desk.stroke(None, stroke(Fingers::Lifted, 0.0, 0.0, 132.0));
    assert_eq!(lifted.tell, Some(told(Fingers::Lifted, 0.0, 0.0)));
    assert!(!lifted.swallow, "the page hears that the fingers lifted");
    let glide = desk.stroke(None, stroke(Fingers::Gliding, 30.0, 0.0, 140.0));
    assert_eq!((glide.swallow, glide.tell), (true, None));
}

#[test]
fn spec_pageswipe_001_the_way_is_the_way_the_fingers_went() {
    for (dx, way) in [(4.0, SwipeWay::Back), (-4.0, SwipeWay::Forward)] {
        let mut desk = GestureDesk::default();
        desk.stroke(Some(PAGE), stroke(Fingers::Began, 0.0, 0.0, 0.0));
        let ask = desk.stroke(None, stroke(Fingers::Moved, dx, 0.0, 1.0)).ask;
        assert_eq!(ask.map(|ask| ask.way), Some(way));
    }
}

#[test]
fn spec_pageswipe_001_a_quick_flick_answered_after_the_lift_still_counts() {
    let mut desk = GestureDesk::default();
    let gesture = swiping(&mut desk, 80.0);
    desk.stroke(None, stroke(Fingers::Lifted, 0.0, 0.0, 120.0));
    desk.stroke(None, stroke(Fingers::Gliding, 40.0, 0.0, 130.0));
    assert_eq!(
        desk.answered(gesture, PageAnswer::Free),
        [
            told(Fingers::Began, 80.0, 0.0),
            told(Fingers::Lifted, 0.0, 0.0)
        ]
    );
}

#[test]
fn spec_pageswipe_001_a_page_that_has_not_heard_is_asked_again_and_keeps_a_lifted_gesture() {
    let mut desk = GestureDesk::default();
    let gesture = swiping(&mut desk, 4.0);
    assert_eq!(desk.answered(gesture, PageAnswer::Unheard), []);
    let again = desk.stroke(None, stroke(Fingers::Lifted, 0.0, 0.0, 120.0));
    assert_eq!(again.ask.map(|ask| ask.gesture), Some(gesture));
    assert_eq!(desk.answered(gesture, PageAnswer::Unheard), []);
    assert_eq!(desk.answered(gesture, PageAnswer::Free), []);
}

#[test]
fn spec_pageswipe_001_an_older_gestures_answer_changes_nothing() {
    let mut desk = GestureDesk::default();
    let older = swiping(&mut desk, 4.0);
    let newer = swiping(&mut desk, 4.0);
    assert_eq!(desk.answered(older, PageAnswer::Free), []);
    assert_eq!(desk.answered(newer, PageAnswer::Free).len(), 1);
}

#[test]
fn spec_pageswipe_001_an_open_list_has_every_gesture_over_its_page_alone() {
    let mut desk = GestureDesk::default();
    desk.hold(PAGE, Some(Hold::List));
    let began = desk.stroke(Some(PAGE), stroke(Fingers::Began, 0.0, 2.0, 0.0));
    assert_eq!(began.tell, Some(told(Fingers::Began, 0.0, 2.0)));
    assert!(began.swallow);
    let elsewhere = desk.stroke(Some("other"), stroke(Fingers::Began, 0.0, 2.0, 0.0));
    assert_eq!((elsewhere.swallow, elsewhere.tell), (false, None));
    desk.hold("other", None);
    assert!(
        desk.stroke(Some(PAGE), stroke(Fingers::Began, 0.0, 2.0, 0.0))
            .swallow
    );
    desk.hold(PAGE, None);
    let rest = desk.stroke(None, stroke(Fingers::Moved, 0.0, 2.0, 8.0));
    assert!(
        rest.swallow,
        "the gesture that closed the list never reaches the page"
    );
    assert!(
        !desk
            .stroke(Some(PAGE), stroke(Fingers::Began, 0.0, 2.0, 0.0))
            .swallow
    );
}

#[test]
fn spec_pageswipe_001_a_swipe_caught_as_the_arrow_leaves_is_the_windows_at_once() {
    let mut desk = GestureDesk::default();
    desk.hold(PAGE, Some(Hold::Arrow));
    desk.stroke(Some(PAGE), stroke(Fingers::Began, 0.0, 0.0, 0.0));
    let swiped = desk.stroke(None, stroke(Fingers::Moved, 5.0, 0.0, 8.0));
    assert_eq!(
        (swiped.swallow, swiped.ask, swiped.tell),
        (true, None, Some(told(Fingers::Began, 5.0, 0.0)))
    );
    desk.stroke(Some(PAGE), stroke(Fingers::Began, 0.0, 0.0, 0.0));
    let scrolled = desk.stroke(None, stroke(Fingers::Moved, 0.0, 5.0, 8.0));
    assert_eq!((scrolled.swallow, scrolled.tell), (false, None));
}

#[test]
fn spec_pageswipe_005_fingers_at_rest_are_down_for_an_open_list_only() {
    let mut desk = GestureDesk::default();
    let resting = stroke(Fingers::Resting, 0.0, 0.0, 0.0);
    desk.hold(PAGE, Some(Hold::Arrow));
    assert_eq!(desk.stroke(Some(PAGE), resting).tell, None);
    desk.hold(PAGE, Some(Hold::List));
    assert_eq!(
        desk.stroke(Some(PAGE), resting).tell,
        Some(told(Fingers::Began, 0.0, 0.0))
    );
    let gone = desk.stroke(None, stroke(Fingers::Cancelled, 0.0, 0.0, 8.0));
    assert_eq!(gone.tell, Some(told(Fingers::Cancelled, 0.0, 0.0)));
}

#[test]
fn spec_pageswipe_006_a_view_that_closes_ends_the_windows_gesture() {
    let mut desk = GestureDesk::default();
    let gesture = swiping(&mut desk, 4.0);
    desk.answered(gesture, PageAnswer::Free);
    assert_eq!(desk.closed(PAGE), Some(told(Fingers::Cancelled, 0.0, 0.0)));
    assert_eq!(desk.closed(PAGE), None);
}

#[test]
fn spec_pageswipe_001_a_closed_view_is_never_told_of() {
    let mut desk = GestureDesk::default();
    let gesture = swiping(&mut desk, 4.0);
    desk.hold(PAGE, Some(Hold::List));
    desk.closed(PAGE);
    assert_eq!(desk.answered(gesture, PageAnswer::Free), []);
    assert!(
        !desk
            .stroke(Some(PAGE), stroke(Fingers::Began, 0.0, 2.0, 0.0))
            .swallow
    );
}

#[derive(Clone, Copy, Debug)]
enum Act {
    Stroke(Fingers, f64, f64, bool),
    Answer(bool, PageAnswer),
    Hold(Option<Hold>),
    Close,
}

#[derive(Clone, Debug, Default)]
struct World {
    desk: GestureDesk,
    gesture: u64,
    asked: Option<u64>,
    owner: &'static str,
    told_up: bool,
    closed: bool,
    down: bool,
    sum: (f64, f64),
}

impl World {
    fn key(&self) -> String {
        format!("{self:?}")
    }

    fn step(&self, act: Act) -> Option<Self> {
        let mut next = self.clone();
        match act {
            Act::Stroke(fingers, dx, dy, over) => {
                if fingers == Fingers::Began {
                    if self.gesture == 2 {
                        return None;
                    }
                    next.gesture += 1;
                    next.owner = "";
                    next.told_up = false;
                    next.down = true;
                    next.closed = false;
                    next.sum = (0.0, 0.0);
                } else if matches!(fingers, Fingers::Gliding) == self.down {
                    return None;
                }
                if self.sum.0.abs() + self.sum.1.abs() > 12.0 && dx + dy != 0.0 {
                    return None;
                }
                next.sum = (next.sum.0 + dx, next.sum.1 + dy);
                next.down &= !matches!(fingers, Fingers::Lifted | Fingers::Cancelled);
                let key = over.then_some(PAGE);
                let judged = next.desk.stroke(key, stroke(fingers, dx, dy, 0.0));
                if let Some(ask) = judged.ask {
                    assert!(
                        next.sum.0.abs() > next.sum.1.abs(),
                        "only sideways is asked about"
                    );
                    next.asked = Some(ask.gesture);
                }
                if next.closed {
                    assert_eq!(judged.tell, None, "nothing is told of a closed view");
                }
                next.hear(judged.tell.as_slice());
                if judged.swallow {
                    assert_eq!(
                        next.owner, "window",
                        "only the window's gesture is swallowed"
                    );
                }
                if next.owner == "window" && self.owner == "window" {
                    assert_eq!(
                        judged.swallow,
                        !matches!(fingers, Fingers::Lifted | Fingers::Cancelled)
                    );
                }
            }
            Act::Answer(latest, answer) => {
                let gesture = if latest {
                    self.asked?
                } else {
                    self.gesture.checked_sub(1)?
                };
                let told = next.desk.answered(gesture, answer);
                if gesture != self.gesture || answer != PageAnswer::Free {
                    assert_eq!(told, [], "only a free answer about this gesture moves it");
                }
                if self.closed {
                    assert_eq!(told, [], "a closed view gets no gesture");
                }
                next.hear(&told);
                if latest {
                    next.asked = None;
                }
            }
            Act::Hold(hold) => next.desk.hold(PAGE, hold),
            Act::Close => {
                let told = next.desk.closed(PAGE);
                if self.owner == "window" && !self.told_up {
                    assert_eq!(told.map(|told| told.fingers), Some(Fingers::Cancelled));
                    next.told_up = true;
                } else {
                    assert_eq!(told, None);
                }
                next.closed = true;
            }
        }
        Some(next)
    }

    fn hear(&mut self, told: &[Told]) {
        for one in told {
            match one.fingers {
                Fingers::Began => {
                    assert_ne!(self.owner, "window", "a gesture begins once");
                    self.owner = "window";
                }
                Fingers::Moved => assert_eq!((self.owner, self.told_up), ("window", false)),
                Fingers::Lifted | Fingers::Cancelled => {
                    assert_eq!((self.owner, self.told_up), ("window", false));
                    assert!(!self.down, "a lift is told only after one");
                    self.told_up = true;
                }
                Fingers::Gliding | Fingers::Resting => panic!("never told"),
            }
        }
    }
}

#[test]
fn spec_pageswipe_001_every_reachable_order_keeps_one_owner() {
    use Fingers::{Began, Cancelled, Gliding, Lifted, Moved};
    let acts = [
        Act::Stroke(Began, 0.0, 0.0, true),
        Act::Stroke(Began, 0.0, 0.0, false),
        Act::Stroke(Moved, 5.0, 0.0, true),
        Act::Stroke(Moved, 0.0, 5.0, true),
        Act::Stroke(Lifted, 0.0, 0.0, true),
        Act::Stroke(Cancelled, 0.0, 0.0, true),
        Act::Stroke(Gliding, 0.0, 0.0, true),
        Act::Answer(true, PageAnswer::Free),
        Act::Answer(true, PageAnswer::Taken),
        Act::Answer(true, PageAnswer::Unheard),
        Act::Answer(false, PageAnswer::Free),
        Act::Hold(Some(Hold::Arrow)),
        Act::Hold(Some(Hold::List)),
        Act::Hold(None),
        Act::Close,
    ];
    let start = World::default();
    let mut seen = BTreeMap::from([(start.key(), ())]);
    let mut queue = VecDeque::from([start]);
    let mut owned = 0;
    while let Some(world) = queue.pop_front() {
        assert!(seen.len() < 200_000, "the reachable orders are bounded");
        owned += usize::from(world.owner == "window");
        for act in acts {
            let Some(next) = world.step(act) else {
                continue;
            };
            if seen.insert(next.key(), ()).is_none() {
                queue.push_back(next);
            }
        }
    }
    assert!(owned > 100, "the window owned a gesture in {owned} orders");
}
