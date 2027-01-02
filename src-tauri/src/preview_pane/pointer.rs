use std::cell::RefCell;

use objc2::rc::{Retained, Weak};
use objc2::runtime::{AnyClass, AnyObject, NSObject, NSObjectProtocol};
use objc2::{
    define_class, msg_send, sel, AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly,
};
use objc2_app_kit::{NSEvent, NSTrackingArea, NSTrackingAreaOptions, NSView};
use objc2_foundation::{NSDictionary, NSRect, NSString};

struct Covered {
    view: Weak<NSView>,
    areas: Vec<Retained<NSTrackingArea>>,
}

define_class!(
    // SAFETY: NSObject has no subclassing rules, and nothing here implements Drop.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "NessaTopPagePointer"]
    #[ivars = RefCell<Vec<Covered>>]
    struct TopPagePointer;

    impl TopPagePointer {
        #[unsafe(method(mouseMoved:))]
        fn mouse_moved(&self, event: &NSEvent) {
            self.settle(event);
        }
    }

    unsafe impl NSObjectProtocol for TopPagePointer {}
);

pub(super) fn only_top_page_hears(page: &NSView) {
    // SAFETY: the superview is read on the main thread and retained at once.
    let Some(content) = (unsafe { page.superview() }) else {
        return;
    };
    let watched = content.trackingAreas().iter().any(|area| {
        area.owner()
            .is_some_and(|owner| owner.downcast_ref::<TopPagePointer>().is_some())
    });
    if watched {
        return;
    }
    let owner = TopPagePointer::alloc(page.mtm()).set_ivars(RefCell::default());
    // SAFETY: `init` of NSObject takes nothing and returns the object.
    let owner: Retained<TopPagePointer> = unsafe { msg_send![super(owner), init] };
    let kept: Retained<NSDictionary<NSString, AnyObject>> =
        NSDictionary::from_slices(&[&*NSString::from_str("owner")], &[owner.as_ref()]);
    // SAFETY: the owner answers `mouseMoved:`, and the user info keeps it alive.
    let area = unsafe {
        NSTrackingArea::initWithRect_options_owner_userInfo(
            NSTrackingArea::alloc(),
            NSRect::ZERO,
            NSTrackingAreaOptions::MouseMoved
                | NSTrackingAreaOptions::ActiveInKeyWindow
                | NSTrackingAreaOptions::InVisibleRect,
            Some(owner.as_ref()),
            Some(kept.cast_unchecked()),
        )
    };
    content.addTrackingArea(&area);
}

impl TopPagePointer {
    fn settle(&self, event: &NSEvent) {
        let Some((pages, top)) = pages_at(event, self.mtm()) else {
            return;
        };
        let mut covered = self.ivars().borrow_mut();
        covered.retain(|each| each.view.load().is_some());
        let mut told = Vec::new();
        for page in &pages {
            let held = covered
                .iter()
                .position(|each| each.view.load().is_some_and(|view| view == *page));
            if *page == top {
                let Some(at) = held else { continue };
                for area in covered.swap_remove(at).areas {
                    page.addTrackingArea(&area);
                    told.push(area);
                }
                continue;
            }
            let areas = hearing(page);
            if areas.is_empty() {
                continue;
            }
            if let Some(at) = held {
                covered.swap_remove(at);
            }
            for area in &areas {
                page.removeTrackingArea(area);
            }
            told.extend(areas.iter().cloned());
            covered.push(Covered {
                view: Weak::from_retained(page),
                areas,
            });
        }
        drop(covered);
        for area in told {
            tell(&area, event);
        }
    }
}

fn pages_at(
    event: &NSEvent,
    main: MainThreadMarker,
) -> Option<(Vec<Retained<NSView>>, Retained<NSView>)> {
    let content = event.window(main)?.contentView()?;
    // SAFETY: the superview is read on the main thread and retained at once.
    let frame = unsafe { content.superview() }?;
    let hit = content.hitTest(frame.convertPoint_fromView(event.locationInWindow(), None))?;
    let class = AnyClass::get(c"WKWebView")?;
    let pages: Vec<_> = content
        .subviews()
        .iter()
        .filter(|view| view.isKindOfClass(class))
        .collect();
    let top = pages.iter().find(|page| hit.isDescendantOf(page))?.clone();
    Some((pages, top))
}

fn hearing(page: &NSView) -> Vec<Retained<NSTrackingArea>> {
    page.trackingAreas()
        .iter()
        .filter(|area| {
            area.options().contains(NSTrackingAreaOptions::MouseMoved)
                && area
                    .owner()
                    .is_some_and(|owner| !std::ptr::addr_eq(&*owner, page))
        })
        .collect()
}

fn tell(area: &NSTrackingArea, event: &NSEvent) {
    let Some(owner) = area.owner() else { return };
    // SAFETY: a tracking area owner is an NSObject, and the call is checked first.
    unsafe {
        let answers: bool = msg_send![&*owner, respondsToSelector: sel!(mouseMoved:)];
        if answers {
            let _: () = msg_send![&*owner, mouseMoved: event];
        }
    }
}
