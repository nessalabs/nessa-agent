use std::ptr::NonNull;
use std::rc::Weak;

use block2::RcBlock;
use nessa_browser_contracts::everyday::{Fingers, Stroke};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::MainThreadMarker;
use objc2_app_kit::{NSEvent, NSEventMask, NSEventPhase, NSView};
use wry::WebViewExtMacOS;

use super::{Browser, Shared};

pub(super) struct Place(Retained<NSView>);

impl Place {
    pub(super) fn of(view: &Browser) -> Self {
        Self(Retained::into_super(Retained::into_super(view.webview())))
    }

    fn under(&self, event: &NSEvent, main: MainThreadMarker, held: bool) -> bool {
        if self.0.isHiddenOrHasHiddenAncestor() && !held {
            return false;
        }
        let (Some(own), Some(there)) = (self.0.window(), event.window(main)) else {
            return false;
        };
        if own != there {
            return false;
        }
        let at = self.0.convertPoint_fromView(event.locationInWindow(), None);
        let size = self.0.bounds().size;
        (0.0..size.width).contains(&at.x) && (0.0..size.height).contains(&at.y)
    }
}

pub(super) struct Trackpad(Option<Retained<AnyObject>>);

impl Trackpad {
    pub(super) fn listen(shared: Weak<Shared>) -> Self {
        let block = RcBlock::new(move |event: NonNull<NSEvent>| -> *mut NSEvent {
            let swallow = shared
                .upgrade()
                .zip(MainThreadMarker::new())
                .is_some_and(|(shared, main)| heard(&shared, unsafe { event.as_ref() }, main));
            if swallow {
                std::ptr::null_mut()
            } else {
                event.as_ptr()
            }
        });
        Self(unsafe {
            NSEvent::addLocalMonitorForEventsMatchingMask_handler(NSEventMask::ScrollWheel, &block)
        })
    }
}

impl Drop for Trackpad {
    fn drop(&mut self) {
        if let Some(monitor) = &self.0 {
            unsafe { NSEvent::removeMonitor(monitor) };
        }
    }
}

fn heard(shared: &Shared, event: &NSEvent, main: MainThreadMarker) -> bool {
    let Some(fingers) = fingers_of(event) else {
        return false;
    };
    let wanted = NSEvent::isSwipeTrackingFromScrollEventsEnabled();
    let stroke = Stroke {
        fingers,
        dx: event.scrollingDeltaX(),
        dy: event.scrollingDeltaY(),
        at: event.timestamp() * 1_000.0,
    };
    shared.moved(stroke, |place, held| {
        (wanted || held) && place.under(event, main, held)
    })
}

fn fingers_of(event: &NSEvent) -> Option<Fingers> {
    let phase = event.phase();
    [
        (NSEventPhase::MayBegin, Fingers::Resting),
        (NSEventPhase::Began, Fingers::Began),
        (NSEventPhase::Changed, Fingers::Moved),
        (NSEventPhase::Ended, Fingers::Lifted),
        (NSEventPhase::Cancelled, Fingers::Cancelled),
    ]
    .into_iter()
    .find_map(|(named, fingers)| phase.contains(named).then_some(fingers))
    .or_else(|| (!event.momentumPhase().is_empty()).then_some(Fingers::Gliding))
}
