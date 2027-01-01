use std::collections::{HashSet, VecDeque};

use super::*;

const SCREEN: Rect = Rect {
    x: 0.0,
    y: 25.0,
    width: 1512.0,
    height: 920.0,
};
const WINDOW: SettingsWindow = SettingsWindow {
    frame: Rect {
        x: 300.0,
        y: 100.0,
        width: 715.0,
        height: 600.0,
    },
    screen: Some(SCREEN),
};
const SECOND_SCREEN: Rect = Rect {
    x: 1512.0,
    y: 0.0,
    width: 1920.0,
    height: 1080.0,
};
const WINDOW_ON_SECOND: SettingsWindow = SettingsWindow {
    frame: Rect {
        x: 2000.0,
        y: 200.0,
        width: 715.0,
        height: 600.0,
    },
    screen: Some(SECOND_SCREEN),
};
const ON_LIST: Point = Point { x: 700.0, y: 400.0 };
const OFF_LIST: Point = Point { x: 310.0, y: 400.0 };

fn open(permission: Permission, already_granted: bool) -> Event {
    Event::Open {
        permission,
        already_granted,
        screen: SCREEN,
    }
}

fn run(events: &[Event]) -> (GrantGuide, Vec<Effect>) {
    events
        .iter()
        .fold((GrantGuide::default(), Vec::new()), |(guide, _), event| {
            guide.apply(*event)
        })
}

fn attempt(raw: u64) -> Attempt {
    Attempt::from_raw(raw)
}

fn hand(guide: GrantGuide) -> Option<Hand> {
    match guide.guide() {
        Guide::Guiding(guiding) => Some(guiding.hand),
        Guide::Closed | Guide::Granted { .. } => None,
    }
}

fn alphabet() -> Vec<Event> {
    let mut events = Vec::new();
    for permission in samples::ALL {
        for already_granted in [false, true] {
            events.push(open(permission, already_granted));
        }
    }
    for raw in 0..=3 {
        let attempt = attempt(raw);
        for window in [None, Some(WINDOW), Some(WINDOW_ON_SECOND)] {
            events.push(Event::SettingsSeen { attempt, window });
        }
        events.push(Event::DragBegan { attempt });
        events.push(Event::LetGo { attempt });
        for at in [ON_LIST, OFF_LIST] {
            events.push(Event::DragMoved { attempt, at });
        }
        for accepted_at in [None, Some(ON_LIST), Some(OFF_LIST)] {
            events.push(Event::DragEnded {
                attempt,
                accepted_at,
            });
        }
        for granted in [false, true] {
            events.push(Event::Probed { attempt, granted });
        }
        events.push(Event::Settle { attempt });
    }
    events.push(Event::Close);
    events
}

fn key(guide: GrantGuide) -> String {
    format!("{guide:?}")
}

fn reachable() -> Vec<GrantGuide> {
    let events = alphabet();
    let mut seen = HashSet::new();
    let mut states = Vec::new();
    let mut queue = VecDeque::from([GrantGuide::default()]);
    while let Some(state) = queue.pop_front() {
        if !seen.insert(key(state)) {
            continue;
        }
        states.push(state);
        for event in &events {
            let (next, _) = state.apply(*event);
            if next.latest().get() <= 3 {
                queue.push_back(next);
            }
        }
    }
    states
}

fn event_attempt(event: Event) -> Option<Attempt> {
    match event {
        Event::SettingsSeen { attempt, .. }
        | Event::DragBegan { attempt }
        | Event::DragMoved { attempt, .. }
        | Event::LetGo { attempt }
        | Event::DragEnded { attempt, .. }
        | Event::Probed { attempt, .. }
        | Event::Settle { attempt } => Some(attempt),
        Event::Open { .. } | Event::Close => None,
    }
}

fn holds(state: GrantGuide) -> Result<(), String> {
    if let Some(current) = state.current() {
        if current != state.latest() {
            return Err(format!("shows {current:?} after {:?}", state.latest()));
        }
    }
    if let Guide::Guiding(guiding) = state.guide() {
        if let Hand::Dragging { over_target: true } = guiding.hand {
            if guiding
                .settings
                .and_then(|window| target_area(window.frame))
                .is_none()
            {
                return Err("hot with no target".into());
            }
        }
    }
    Ok(())
}

#[test]
fn prop_permgrant_002() {
    let states = reachable();
    assert!(states.len() > 50, "{}", states.len());
    let events = alphabet();
    for state in &states {
        holds(*state).unwrap();
        for event in &events {
            let (next, effects) = state.apply(*event);
            holds(next).unwrap_or_else(|error| panic!("{state:?} + {event:?}: {error}"));
            if let Some(attempt) = event_attempt(*event) {
                if state.current() != Some(attempt) {
                    assert_eq!(next, *state, "stale {event:?} moved {state:?}");
                    assert!(effects.is_empty());
                }
            }
            let granted_now = matches!(next.guide(), Guide::Granted { .. })
                && !matches!(state.guide(), Guide::Granted { .. })
                || matches!(next.guide(), Guide::Granted { attempt, .. } if Some(attempt) != state.current());
            if granted_now {
                let evidence = match *event {
                    Event::Open {
                        already_granted, ..
                    } => already_granted,
                    Event::Probed { attempt, granted } => {
                        granted && state.current() == Some(attempt)
                    }
                    _ => false,
                };
                assert!(evidence, "{state:?} granted on {event:?}");
                assert!(effects
                    .iter()
                    .any(|effect| matches!(effect, Effect::SettleLater { .. })));
            }
            if let Some(Hand::Dropped) = hand(next) {
                let dropped_here = matches!(hand(*state), Some(Hand::Dropped))
                    && state.current() == next.current()
                    || matches!(*event, Event::DragEnded { attempt, accepted_at: Some(at) }
                        if state.current() == Some(attempt)
                            && matches!(state.guide(), Guide::Guiding(guiding) if over(guiding.settings, at)));
                assert!(dropped_here, "{state:?} dropped on {event:?}");
            }
        }
    }
}

#[test]
fn spec_permgrant_003_open_guides() {
    let (guide, effects) = run(&[open(samples::SCREEN_RECORDING, false)]);
    assert_eq!(
        effects,
        vec![
            Effect::OpenSettings {
                attempt: attempt(1),
                permission: samples::SCREEN_RECORDING
            },
            Effect::Watch {
                attempt: attempt(1)
            }
        ]
    );
    assert_eq!(hand(guide), Some(Hand::Resting));
}

#[test]
fn spec_permgrant_003_drag_over_list() {
    let (guide, _) = run(&[
        open(samples::ACCESSIBILITY, false),
        Event::SettingsSeen {
            attempt: attempt(1),
            window: Some(WINDOW),
        },
        Event::DragBegan {
            attempt: attempt(1),
        },
        Event::DragMoved {
            attempt: attempt(1),
            at: ON_LIST,
        },
    ]);
    assert_eq!(hand(guide), Some(Hand::Dragging { over_target: true }));
}

#[test]
fn spec_permgrant_003_drag_off_list() {
    let (guide, _) = run(&[
        open(samples::ACCESSIBILITY, false),
        Event::SettingsSeen {
            attempt: attempt(1),
            window: Some(WINDOW),
        },
        Event::DragBegan {
            attempt: attempt(1),
        },
        Event::DragMoved {
            attempt: attempt(1),
            at: ON_LIST,
        },
        Event::DragMoved {
            attempt: attempt(1),
            at: OFF_LIST,
        },
    ]);
    assert_eq!(hand(guide), Some(Hand::Dragging { over_target: false }));
}

#[test]
fn spec_permgrant_003_drag_without_settings_has_no_hot_target() {
    let (guide, _) = run(&[
        open(samples::ACCESSIBILITY, false),
        Event::DragBegan {
            attempt: attempt(1),
        },
        Event::DragMoved {
            attempt: attempt(1),
            at: ON_LIST,
        },
    ]);
    assert_eq!(hand(guide), Some(Hand::Dragging { over_target: false }));
}

fn drag_onto_list(permission: Permission) -> Vec<Event> {
    vec![
        open(permission, false),
        Event::SettingsSeen {
            attempt: attempt(1),
            window: Some(WINDOW),
        },
        Event::DragBegan {
            attempt: attempt(1),
        },
        Event::DragMoved {
            attempt: attempt(1),
            at: ON_LIST,
        },
    ]
}

#[test]
fn spec_permgrant_003_drop_hands_over_to_macos_and_leaves() {
    let mut events = drag_onto_list(samples::SCREEN_RECORDING);
    events.push(Event::DragEnded {
        attempt: attempt(1),
        accepted_at: Some(ON_LIST),
    });
    let (guide, effects) = run(&events);
    assert_eq!(hand(guide), Some(Hand::Dropped));
    assert_eq!(
        effects,
        vec![Effect::SettleLater {
            attempt: attempt(1)
        }]
    );
    let (still, _) = guide.apply(Event::Probed {
        attempt: attempt(1),
        granted: false,
    });
    assert_eq!(hand(still), Some(Hand::Dropped));
    let (left, _) = still.apply(Event::Settle {
        attempt: attempt(1),
    });
    assert_eq!(left.guide(), Guide::Closed);
    let mut reopening = drag_onto_list(samples::SCREEN_RECORDING);
    reopening.extend([
        Event::DragEnded {
            attempt: attempt(1),
            accepted_at: Some(ON_LIST),
        },
        open(samples::ACCESSIBILITY, false),
        Event::Settle {
            attempt: attempt(1),
        },
    ]);
    let (reopened, _) = run(&reopening);
    assert!(matches!(reopened.guide(), Guide::Guiding(_)));
}

#[test]
fn spec_permgrant_012_letting_go_rests_until_macos_says_where_it_landed() {
    let mut events = drag_onto_list(samples::SCREEN_RECORDING);
    events.push(Event::LetGo {
        attempt: attempt(1),
    });
    let (let_go, effects) = run(&events);
    assert_eq!(hand(let_go), Some(Hand::Resting));
    assert!(effects.is_empty());
    for (accepted_at, expected) in [
        (Some(ON_LIST), Hand::Dropped),
        (Some(OFF_LIST), Hand::Resting),
        (None, Hand::Resting),
    ] {
        let (ended, _) = let_go.apply(Event::DragEnded {
            attempt: attempt(1),
            accepted_at,
        });
        assert_eq!(hand(ended), Some(expected));
    }
}

#[test]
fn spec_permgrant_003_a_drop_taken_somewhere_else_rests() {
    let mut off_list = drag_onto_list(samples::SCREEN_RECORDING);
    off_list.push(Event::DragEnded {
        attempt: attempt(1),
        accepted_at: Some(OFF_LIST),
    });
    let mut settings_moved = drag_onto_list(samples::SCREEN_RECORDING);
    settings_moved.extend([
        Event::SettingsSeen {
            attempt: attempt(1),
            window: Some(WINDOW_ON_SECOND),
        },
        Event::DragEnded {
            attempt: attempt(1),
            accepted_at: Some(ON_LIST),
        },
    ]);
    let without_settings = [
        open(samples::SCREEN_RECORDING, false),
        Event::DragBegan {
            attempt: attempt(1),
        },
        Event::DragEnded {
            attempt: attempt(1),
            accepted_at: Some(ON_LIST),
        },
    ];
    for events in [
        off_list.as_slice(),
        settings_moved.as_slice(),
        without_settings.as_slice(),
    ] {
        let (guide, effects) = run(events);
        assert_eq!(hand(guide), Some(Hand::Resting));
        assert!(effects.is_empty());
    }
}

#[test]
fn spec_permgrant_003_the_card_follows_settings_to_another_display() {
    let (guide, _) = run(&[
        open(samples::ACCESSIBILITY, false),
        Event::SettingsSeen {
            attempt: attempt(1),
            window: Some(WINDOW_ON_SECOND),
        },
    ]);
    let Guide::Guiding(guiding) = guide.guide() else {
        panic!("{guide:?}");
    };
    assert_eq!(guiding.card_screen(), SECOND_SCREEN);
    let (granted, _) = guide.apply(Event::Probed {
        attempt: attempt(1),
        granted: true,
    });
    let Guide::Granted {
        card: Some(card), ..
    } = granted.guide()
    else {
        panic!("{granted:?}");
    };
    assert!(card.x >= SECOND_SCREEN.x && card.right() <= SECOND_SCREEN.right());
    let (lost, _) = guide.apply(Event::SettingsSeen {
        attempt: attempt(1),
        window: None,
    });
    let Guide::Guiding(home) = lost.guide() else {
        panic!("{lost:?}");
    };
    assert_eq!(home.card_screen(), SCREEN);
    let (unasked, _) = guide.apply(Event::SettingsSeen {
        attempt: attempt(1),
        window: Some(SettingsWindow {
            screen: None,
            ..WINDOW_ON_SECOND
        }),
    });
    let Guide::Guiding(kept) = unasked.guide() else {
        panic!("{unasked:?}");
    };
    assert_eq!(kept.card_screen(), SECOND_SCREEN);
}

#[test]
fn spec_permgrant_003_refused_drop_rests() {
    let (guide, _) = run(&[
        open(samples::SCREEN_RECORDING, false),
        Event::DragBegan {
            attempt: attempt(1),
        },
        Event::DragEnded {
            attempt: attempt(1),
            accepted_at: None,
        },
    ]);
    assert_eq!(hand(guide), Some(Hand::Resting));
}

#[test]
fn spec_permgrant_004_grant_observed_closes_guide() {
    let (granted, effects) = run(&[
        open(samples::ACCESSIBILITY, false),
        Event::SettingsSeen {
            attempt: attempt(1),
            window: Some(WINDOW),
        },
        Event::Probed {
            attempt: attempt(1),
            granted: true,
        },
    ]);
    assert!(matches!(
        granted.guide(),
        Guide::Granted { card: Some(_), .. }
    ));
    assert_eq!(
        effects,
        vec![Effect::SettleLater {
            attempt: attempt(1)
        }]
    );
    let (closed, _) = granted.apply(Event::Settle {
        attempt: attempt(1),
    });
    assert_eq!(closed.guide(), Guide::Closed);
}

#[test]
fn spec_permgrant_004_already_granted_opens_nothing() {
    let (guide, effects) = run(&[open(samples::ACCESSIBILITY, true)]);
    assert!(matches!(guide.guide(), Guide::Granted { card: None, .. }));
    assert_eq!(
        effects,
        vec![Effect::SettleLater {
            attempt: attempt(1)
        }]
    );
}

#[test]
fn spec_permgrant_004_stale_probe_never_grants_the_next_permission() {
    let (guide, _) = run(&[
        open(samples::ACCESSIBILITY, false),
        open(samples::SCREEN_RECORDING, false),
        Event::Probed {
            attempt: attempt(1),
            granted: true,
        },
    ]);
    assert_eq!(hand(guide), Some(Hand::Resting));
}

#[test]
fn spec_permgrant_004_stale_settle_keeps_the_newer_grant() {
    let (guide, _) = run(&[
        open(samples::ACCESSIBILITY, true),
        open(samples::SCREEN_RECORDING, true),
        Event::Settle {
            attempt: attempt(1),
        },
    ]);
    assert!(matches!(
        guide.guide(),
        Guide::Granted {
            permission: samples::SCREEN_RECORDING,
            ..
        }
    ));
}
