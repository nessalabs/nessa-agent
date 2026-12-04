use std::sync::{mpsc, Mutex};
use std::time::Duration;

use tauri::WebviewWindow;

use super::dispatch::{on_view, post_action, Failure};
use super::{
    check, driver, evaluate, evaluate_native, with_state, Result, Routes, HANDLER_PRESENT,
};
use super::{INSTALLED, LIMIT, READY_STATE_PROBE};
use crate::gate::Sender;

#[derive(Clone, Copy)]
pub(crate) enum Control {
    LateDispatch,
    MainUnwind,
}

impl Control {
    pub(crate) const CASES: [Self; 2] = [Self::LateDispatch, Self::MainUnwind];

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::LateDispatch => "late-dispatch",
            Self::MainUnwind => "main-unwind",
        }
    }

    pub(crate) fn code(self) -> u8 {
        match self {
            Self::LateDispatch => 21,
            Self::MainUnwind => 22,
        }
    }

    pub(crate) fn receipt(self) -> &'static str {
        match self {
            Self::LateDispatch => "packaged_dictation_close: deadline-refused-at-native-callback",
            Self::MainUnwind => "packaged_dictation_close: unwind-caught-in-native-callback",
        }
    }

    pub(crate) fn exit_receipt(self) -> String {
        format!(
            "packaged_dictation_close: CONTROL {} exit-observed",
            self.name()
        )
    }

    pub(super) fn exercise(self, window: &WebviewWindow, routes: &Mutex<Routes>) -> Result<()> {
        driver::setup(window, routes)?;
        let sender = Sender(1);
        let marker = driver::park_ready(window, sender)?;
        check(
            evaluate(window, READY_STATE_PROBE.as_str())? == "pending",
            "control Ready promise was not pending",
        )?;
        confirm_live_handlers(window)?;
        match self {
            Self::LateDispatch => {
                let (release, held) = mpsc::sync_channel(1);
                let pending = post_action(
                    window,
                    Duration::from_millis(100),
                    move || {
                        held.recv_timeout(LIMIT)
                            .map_err(|_| "bind barrier did not open".into())
                    },
                    move |view| driver::bind_ready(view, sender, &marker, || {}),
                )?;
                let timed_out = pending.receive();
                release
                    .send(())
                    .map_err(|_| "bind barrier was not reached")?;
                check(
                    timed_out == Err(Failure::WaitExpired),
                    "worker did not time out while bind was queued",
                )?;
                check(
                    pending.reply.recv_timeout(LIMIT) == Ok(Err(Failure::Expired)),
                    "the queued callback did not report main-thread deadline refusal",
                )?;
                check_ready_still_parked(window)?;
            }
            Self::MainUnwind => {
                let outcome = post_action(
                    window,
                    LIMIT,
                    || Ok(()),
                    move |view| {
                        driver::bind_ready(view, sender, &marker, || {
                            panic!("injected before Ready extraction")
                        })
                    },
                )?
                .receive();
                check(
                    outcome == Err(Failure::Panicked),
                    "missing typed native unwind",
                )?;
            }
        }
        println!("{}", self.receipt());
        Ok(())
    }
}

fn confirm_live_handlers(window: &WebviewWindow) -> Result<()> {
    let (tx, rx) = mpsc::channel();
    let count = on_view(window, move |view| {
        INSTALLED.with_borrow(|slot| {
            let installed = slot.as_ref().ok_or("missing installed content worlds")?;
            for world in &installed.worlds {
                let tx = tx.clone();
                evaluate_native(view, world, HANDLER_PRESENT.as_str(), false, move |value| {
                    let _ = tx.send(value.as_deref() == Some("object"));
                });
            }
            Ok(installed.worlds.len())
        })
    })?;
    check(
        count == 2,
        "expected subframe and first document content worlds",
    )?;
    for _ in 0..count {
        check(
            rx.recv_timeout(LIMIT)
                .map_err(|_| "live handler probe timed out")?,
            "expected an installed handler in each content world before injection",
        )?;
    }
    Ok(())
}

fn check_ready_still_parked(window: &WebviewWindow) -> Result<()> {
    on_view(window, |_| {
        with_state(|state| {
            let state = state.borrow();
            check(
                state.document.bound.is_none() && state.document.ready.is_some(),
                "expired native dispatch changed the held Ready or binding",
            )
        })
    })?;
    check(
        evaluate(window, READY_STATE_PROBE.as_str())? == "pending",
        "expired native dispatch settled the JS Ready",
    )
}
