use std::sync::Mutex;
use std::time::Duration;

use nessa_timer::clock;
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy, NSWindow};
use objc2_foundation::{ns_string, MainThreadMarker, NSURLRequest, NSURL};
use objc2_web_kit::WKWebView;
use tauri::{ActivationPolicy, Manager, WebviewWindow};

use super::{
    address, assign_channel, check, encode, evaluate, evaluate_in_world, install, on_view, send,
    until, with_state, Result, Retired, Routes, CLOSE_WAIT,
};
use crate::gate::{Flight, Gate, Sender, Settlement};

fn navigate(window: &WebviewWindow, reload: bool) -> Result<()> {
    on_view(window, move |view| {
        let request = NSURL::URLWithString(ns_string!("tauri://localhost/desktop.html"))
            .ok_or("invalid packaged URL")?;
        let navigation = unsafe {
            if reload {
                view.reload()
            } else {
                view.loadRequest(&NSURLRequest::requestWithURL(&request))
            }
        }
        .ok_or("missing native navigation object")?;
        with_state(|state| {
            state.borrow_mut().document.expected = Some(navigation);
            Ok(())
        })
    })
}

pub(super) fn park_ready(window: &WebviewWindow, sender: Sender) -> Result<String> {
    until(
        || {
            on_view(window, |_| {
                with_state(|state| {
                    let document = &state.borrow().document;
                    Ok(document.committed)
                })
            })
        },
        "packaged navigation did not commit",
    )?;
    on_view(window, move |view| assign_channel(view, sender))?;
    check(
        evaluate(window, include_str!("../assets/close.js"))? == "injected",
        "main-document bridge injection did not finish",
    )?;
    until(
        || {
            on_view(window, |_| {
                with_state(|state| Ok(state.borrow().document.ready.is_some()))
            })
        },
        "committed document did not register its reply channel",
    )?;
    evaluate(window, "window.fixtureMarker()")
}

pub(super) fn bind_ready(
    view: &WKWebView,
    sender: Sender,
    given: &str,
    before_bind: impl FnOnce(),
) -> Result<()> {
    with_state(|state| {
        let held = {
            let mut state = state.borrow_mut();
            let (reported, _) = state.document.ready.as_ref().ok_or("missing Ready")?;
            let expected = state.document.expected.as_deref().map(address);
            check(
                state.view == address(view)
                    && state.document.committed
                    && state.document.source == Some(sender)
                    && given == reported
                    && expected == state.document.provisional
                    && state.retired.as_ref().is_none_or(|retired| {
                        retired.binding.0 != given
                            && expected != Some(address(&*retired.navigation))
                    }),
                "marker, navigation or native sender did not identify the committed document",
            )?;
            before_bind();
            check(
                state.gate.bind(sender),
                "outgoing adapter work was not proved clear",
            )?;
            let (reported, held) = state.document.ready.take().ok_or("missing Ready")?;
            state.document.bound = Some((reported, sender));
            held
        };
        send(held, "bound");
        Ok(())
    })
}

fn bind(window: &WebviewWindow, sender: Sender) -> Result<String> {
    let marker = park_ready(window, sender)?;
    let given = marker.clone();
    on_view(window, move |view| bind_ready(view, sender, &given, || {}))?;
    wait_for_listener(window)?;
    Ok(marker)
}

fn wait_for_listener(window: &WebviewWindow) -> Result<()> {
    until(
        || {
            on_view(window, |_| {
                with_state(|state| {
                    let document = &state.borrow().document;
                    Ok(document.child_refused && document.listening.is_some())
                })
            })
        },
        "packaged document did not confirm child refusal and park for Prepare",
    )
}

fn reopen(window: &WebviewWindow) -> Result<()> {
    let native = window.clone();
    on_view(window, move |_| {
        with_state(|state| {
            state.borrow_mut().gate.start_show();
            Ok(())
        })?;
        native
            .app_handle()
            .set_activation_policy(ActivationPolicy::Regular)
            .map_err(|error| format!("request the regular AppKit activation policy: {error}"))?;
        native
            .show()
            .map_err(|error| format!("request fixture window show through Tauri: {error}"))
    })?;
    until(
        || {
            on_view(window, |view| {
                with_state(|state| {
                    let mut state = state.borrow_mut();
                    let native = state
                        .window
                        .load()
                        .ok_or("Tauri's AppKit window vanished at show")?;
                    let app = NSApplication::sharedApplication(MainThreadMarker::from(view));
                    if !native.isVisible()
                        || app.activationPolicy() != NSApplicationActivationPolicy::Regular
                    {
                        return Ok(false);
                    }
                    state.gate.confirm_show();
                    Ok(true)
                })
            })
        },
        "Tauri show did not produce both visible AppKit window and regular activation policy",
    )
}

fn perform_close(window: &WebviewWindow) -> Result<Flight> {
    on_view(window, |_| {
        with_state(|state| {
            state.borrow_mut().close = None;
            let native = state
                .borrow()
                .window
                .load()
                .ok_or("missing desktop AppKit window")?;
            check(
                native.isVisible(),
                "desktop not visible before native Close",
            )?;
            native.performClose(None);
            Ok(())
        })
    })?;
    let mut flight = None;
    until(
        || {
            on_view(window, |_| with_state(|state| Ok(state.borrow().close))).map(|observed| {
                flight = observed;
                flight.is_some()
            })
        },
        "native Close did not reach the host",
    )?;
    flight.ok_or_else(|| "native Close did not mint a flight".into())
}

fn assert_window(window: &WebviewWindow, visible: bool, dock: bool) -> Result<()> {
    on_view(window, move |view| {
        with_state(|state| {
            let native = state
                .borrow()
                .window
                .load()
                .ok_or("missing desktop AppKit window")?;
            let policy =
                NSApplication::sharedApplication(MainThreadMarker::from(view)).activationPolicy();
            let expected_policy = if dock {
                NSApplicationActivationPolicy::Regular
            } else {
                NSApplicationActivationPolicy::Accessory
            };
            check(
                native.isVisible() == visible && policy == expected_policy,
                "unexpected native visibility or Dock policy",
            )
        })
    })
}

fn dispatch(window: &WebviewWindow, flight: Flight, expected: Settlement) -> Result<()> {
    wait_for_listener(window)?;
    on_view(window, move |_| {
        with_state(|state| {
            let held = {
                let mut state = state.borrow_mut();
                state.settlement = None;
                state
                    .document
                    .listening
                    .take()
                    .ok_or("missing current Prepare receiver")?
            };
            send(held, &encode(flight));
            Ok(())
        })
    })?;
    until(
        || {
            on_view(window, move |_| {
                with_state(|state| {
                    let result = state.borrow().settlement;
                    if let Some(result) = result {
                        check(
                            result == expected,
                            &format!(
                                "unexpected Close ACK result: {result:?}, expected {expected:?}"
                            ),
                        )?;
                    }
                    Ok(result.is_some())
                })
            })
        },
        "current native Close ACK was not observed",
    )
}

fn capture(
    window: &WebviewWindow,
    activity: impl FnOnce(&mut Gate) -> Result<()> + Send + 'static,
) -> Result<()> {
    on_view(window, move |_| {
        with_state(|state| activity(&mut state.borrow_mut().gate))
    })
}

fn prepare_replacement(window: &WebviewWindow, flight: Flight) -> Result<()> {
    on_view(window, move |_| {
        with_state(|state| {
            let reply = state
                .borrow_mut()
                .document
                .listening
                .take()
                .ok_or("missing old Prepare receiver")?;
            send(reply, &format!("hold:{}", encode(flight)));
            Ok(())
        })
    })?;
    until(
        || {
            on_view(window, move |_| {
                with_state(|state| {
                    Ok(state
                        .borrow()
                        .document
                        .parked_ack
                        .as_ref()
                        .is_some_and(|(held, _)| *held == flight))
                })
            })
        },
        "old document did not prepare and park its exact Ack before navigation",
    )?;
    on_view(window, move |_| {
        with_state(|state| {
            let mut state = state.borrow_mut();
            let old = &state.document;
            let binding = old.bound.clone().ok_or("missing old document binding")?;
            let navigation = old
                .expected
                .clone()
                .ok_or("missing old native navigation")?;
            check(
                old.parked_ack
                    .as_ref()
                    .is_some_and(|(parked, _)| *parked == flight)
                    && state.retired.is_none(),
                "missing exact old parked Ack or retired slot already occupied",
            )?;
            let old = std::mem::take(&mut state.document);
            state.gate.revoke();
            state.retired = Some(Retired {
                binding,
                navigation,
                waiting: old.parked_ack.map(|(_, held)| held),
                flight,
                observed: Vec::new(),
            });
            Ok(())
        })
    })
}

fn deliver_outgoing_replies(window: &WebviewWindow, current: Flight, marker: &str) -> Result<()> {
    let replacement = format!("{},{}", encode(current), marker);
    on_view(window, move |_| {
        with_state(|state| {
            let reply = {
                let mut state = state.borrow_mut();
                let retired = state.retired.as_mut().ok_or("missing retired document")?;
                retired.waiting.take().ok_or("missing old native reply")?
            };
            send(reply, &replacement);
            Ok(())
        })
    })?;
    until(
        || {
            on_view(window, move |_| {
                with_state(|state| {
                    let state = state.borrow();
                    let retired = state
                        .retired
                        .as_ref()
                        .ok_or("missing retired receipt owner")?;
                    let current_marker = &state
                        .document
                        .bound
                        .as_ref()
                        .ok_or("missing current binding")?
                        .0;
                    Ok(retired.observed
                        == [
                            (retired.flight, retired.binding.0.clone()),
                            (current, current_marker.clone()),
                        ]
                        && state.settlement.is_none())
                })
            })
        },
        "the original document did not deliver both late ACKs on the native handler",
    )?;
    check(
        evaluate(window, "window.fixtureWaiting()")? == marker,
        "old native reply settled replacement listener",
    )?;
    assert_window(window, true, true)
}

pub(super) fn setup(window: &WebviewWindow, routes: &Mutex<Routes>) -> Result<()> {
    until(
        || Ok(routes.lock().map_err(|_| "routes lock poisoned")?.booted),
        "bootstrap page did not finish",
    )?;
    let native = window
        .ns_window()
        .map_err(|error| format!("read Tauri AppKit window: {error}"))? as usize;
    on_view(window, move |view| {
        let native = unsafe { (native as *const NSWindow).as_ref() }
            .ok_or("Tauri returned no AppKit window during setup")?;
        install(view, native)
    })?;
    navigate(window, false)
}

pub(super) fn exercise(
    window: &WebviewWindow,
    pill: &WebviewWindow,
    routes: &Mutex<Routes>,
) -> Result<()> {
    setup(window, routes)?;
    bind(window, Sender(1))?;
    println!("packaged_dictation_close: first embedded document bound");
    reopen(window)?;
    let original = perform_close(window)?;
    prepare_replacement(window, original)?;
    navigate(window, true)?;
    let marker = bind(window, Sender(2))?;
    check(
        evaluate_in_world(window, "typeof window.fixtureMarker + ':' + typeof window.webkit?.messageHandlers?.nessaPackagedCloseFixture", false)? == "undefined:undefined",
        "packaged page world could inspect the fixture marker or handler",
    )?;
    until(
        || {
            let routes = routes.lock().map_err(|_| "routes lock poisoned")?;
            Ok(routes.started == 2 && routes.finished == 2)
        },
        "Wry did not forward both Started and Finished receipts",
    )?;
    on_view(window, |view| {
        let url = NSURL::URLWithString(ns_string!("tauri://localhost/blocked.html"))
            .ok_or("invalid refusal URL")?;
        unsafe { view.loadRequest(&NSURLRequest::requestWithURL(&url)) };
        Ok(())
    })?;
    until(
        || Ok(routes.lock().map_err(|_| "routes lock poisoned")?.denied),
        "Wry navigation policy did not refuse the fixture URL",
    )?;
    check(
        evaluate(window, "window.fixtureMarker()")? == marker,
        "policy refusal replaced the document",
    )?;

    capture(window, |gate| {
        check(gate.permission(7), "synthetic permission was not admitted")
    })?;
    let current = perform_close(window)?;
    deliver_outgoing_replies(window, current, &marker)?;
    dispatch(window, current, Settlement::Unconfirmed)?;
    assert_window(window, true, true)?;
    capture(window, |gate| {
        check(
            gate.late_grant(7, 9) && !gate.stopped(10),
            "wrong handle discharged synthetic capture",
        )
    })?;
    dispatch(window, current, Settlement::Unconfirmed)?;
    assert_window(window, true, true)?;
    capture(window, |gate| {
        check(gate.stopped(9), "exact synthetic handle did not stop")
    })?;
    dispatch(window, current, Settlement::Hidden)?;
    assert_window(window, false, true)?;
    println!("packaged_dictation_close: old-sender-old-and-current-ack-refused exact-stop-before-synchronous-hide dock-retained");

    reopen(window)?;
    assert_window(window, true, true)?;
    on_view(window, |_| {
        with_state(|state| {
            state.borrow_mut().tray = true;
            Ok(())
        })
    })?;
    capture(window, |gate| {
        check(gate.permission(11), "terminal permission case not admitted")
    })?;
    let tray = perform_close(window)?;
    capture(window, |gate| {
        check(gate.no_grant(11), "terminal no-grant not accepted")
    })?;
    dispatch(window, tray, Settlement::Hidden)?;
    assert_window(window, false, false)?;
    reopen(window)?;
    assert_window(window, true, true)?;
    on_view(window, |_| {
        with_state(|state| {
            state.borrow_mut().tray = false;
            Ok(())
        })
    })?;
    check(
        pill.is_visible().map_err(|error| error.to_string())?,
        "Talk pill fixture was not visible",
    )?;
    let while_talking = perform_close(window)?;
    dispatch(window, while_talking, Settlement::Hidden)?;
    check(
        pill.is_visible().map_err(|error| error.to_string())?,
        "desktop hide affected the independent Talk pill fixture",
    )?;
    reopen(window)?;
    assert_window(window, true, true)?;
    println!("packaged_dictation_close: terminal-no-grant tray-dismiss dock-retained shared-show synthetic-talk-pill-unaffected");

    capture(window, |gate| {
        check(gate.permission(13), "timeout permission case not admitted")
    })?;
    let expiring = perform_close(window)?;
    clock::os::sleep(CLOSE_WAIT + Duration::from_millis(25));
    capture(window, move |gate| {
        check(
            gate.expire(expiring, clock::os::now()),
            "silent Close did not expire",
        )
    })?;
    assert_window(window, true, true)?;
    capture(window, |gate| {
        check(
            !gate.permission(14) && gate.no_grant(13),
            "Close timeout discharged synthetic permission",
        )
    })?;
    dispatch(window, expiring, Settlement::Ignored)?;
    assert_window(window, true, true)?;
    check(
        evaluate(window, "window.fixtureMarker()")? == marker,
        "shared show changed the document unexpectedly",
    )?;
    Ok(())
}
