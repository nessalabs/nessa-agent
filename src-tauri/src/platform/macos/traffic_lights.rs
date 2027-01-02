use std::cell::Cell;
use std::sync::atomic::{AtomicU64, Ordering};

use objc2::msg_send;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_app_kit::{
    NSView, NSViewFrameDidChangeNotification, NSWindow, NSWindowDidBecomeKeyNotification,
    NSWindowDidBecomeMainNotification, NSWindowDidChangeBackingPropertiesNotification,
    NSWindowDidChangeScreenNotification, NSWindowDidDeminiaturizeNotification,
    NSWindowDidEndLiveResizeNotification, NSWindowDidExitFullScreenNotification,
    NSWindowDidResignKeyNotification, NSWindowDidResizeNotification,
};
use objc2_core_foundation::{
    kCFRunLoopCommonModes, CFRunLoop, CFRunLoopActivity, CFRunLoopObserver,
};
use objc2_foundation::{
    MainThreadMarker, NSNotification, NSNotificationCenter, NSNotificationName, NSOperationQueue,
    NSPoint, NSRect, NSSize,
};

include!(concat!(env!("OUT_DIR"), "/titlebar.rs"));

pub const ROW_CENTRE: f64 = TITLEBAR_HEIGHT / 2.0;

static ZOOM: AtomicU64 = AtomicU64::new(0x3FF0_0000_0000_0000);

pub fn set_zoom(zoom: f64) {
    ZOOM.store(zoom.to_bits(), Ordering::SeqCst);
}

pub fn row_centre() -> f64 {
    ROW_CENTRE * f64::from_bits(ZOOM.load(Ordering::SeqCst))
}

pub const LEFT: f64 = 16.0;

const BUTTONS: [usize; 3] = [0, 1, 2];
const FULL_SCREEN: usize = 1 << 14;
const SAME: f64 = 0.01;

const BEFORE_COMMIT: isize = 1_999_999;

thread_local! {
    static PLACING: Cell<bool> = const { Cell::new(false) };
    static SPACING: Cell<Option<f64>> = const { Cell::new(None) };
    static REPORTED: Cell<Option<String>> = const { Cell::new(None) };
}

pub fn buttons(window: &NSWindow) -> Vec<Retained<NSView>> {
    BUTTONS
        .iter()
        .filter_map(|&kind| unsafe { msg_send![window, standardWindowButton: kind] })
        .collect()
}

pub fn place(window: &NSWindow, _main: MainThreadMarker) -> Result<(), String> {
    if PLACING.get() {
        return Ok(());
    }
    PLACING.set(true);
    let placed = place_now(window);
    PLACING.set(false);
    placed
}

fn place_now(window: &NSWindow) -> Result<(), String> {
    let style: usize = unsafe { msg_send![window, styleMask] };
    if style & FULL_SCREEN != 0 || !window.isVisible() || window.isMiniaturized() {
        return Ok(());
    }
    let buttons = buttons(window);
    let [close, minimize, _] = buttons.as_slice() else {
        return Err(String::from("the window has no traffic lights"));
    };
    let (row, container) = titlebar_views(close)?;

    let row_centre = row_centre();
    let height = 2.0 * row_centre;
    let frame = container.frame();
    set_frame(
        &container,
        NSRect::new(
            NSPoint::new(frame.origin.x, window.frame().size.height - height),
            NSSize::new(frame.size.width, height),
        ),
    );

    let centre_y = if container.isFlipped() {
        row_centre
    } else {
        height - row_centre
    };
    let centre_in_row = || row.convertPoint_fromView(NSPoint::new(0.0, centre_y), Some(&container));
    let tallest = buttons
        .iter()
        .map(|button| button.frame().size.height)
        .fold(0.0, f64::max);
    let centre = centre_in_row();
    let bounds = row.bounds();
    if centre.y - tallest / 2.0 < bounds.origin.y
        || centre.y + tallest / 2.0 > bounds.origin.y + bounds.size.height
    {
        set_frame(&row, container.bounds());
    }
    let centre = centre_in_row();

    let spacing = match SPACING.get() {
        Some(spacing) => spacing,
        None => {
            let width = close.frame().size.width;
            let spacing = minimize.frame().origin.x - close.frame().origin.x;
            if spacing > width && spacing < 3.0 * width {
                SPACING.set(Some(spacing));
                spacing
            } else {
                width + 9.0
            }
        }
    };
    for (index, button) in buttons.iter().enumerate() {
        let origin = NSPoint::new(
            LEFT + index as f64 * spacing,
            centre.y - button.frame().size.height / 2.0,
        );
        let now = button.frame().origin;
        if (now.x - origin.x).abs() > SAME || (now.y - origin.y).abs() > SAME {
            button.setFrameOrigin(origin);
        }
    }
    Ok(())
}

fn titlebar_views(close: &NSView) -> Result<(Retained<NSView>, Retained<NSView>), String> {
    // SAFETY: on the main thread (`place` takes its marker), where AppKit owns these views.
    let Some(row) = (unsafe { close.superview() }) else {
        return Err(String::from("the traffic lights have no titlebar view"));
    };
    let Some(container) = (unsafe { row.superview() }) else {
        return Err(String::from("the titlebar view has no container"));
    };
    Ok((row, container))
}

fn set_frame(view: &NSView, frame: NSRect) {
    let now = view.frame();
    let moved = (now.origin.x - frame.origin.x).abs() > SAME
        || (now.origin.y - frame.origin.y).abs() > SAME
        || (now.size.width - frame.size.width).abs() > SAME
        || (now.size.height - frame.size.height).abs() > SAME;
    if moved {
        view.setFrame(frame);
    }
}

pub fn watch(window: Retained<NSWindow>, main: MainThreadMarker) -> Result<(), String> {
    check_before_each_sleep(window.clone(), main)?;
    let events = unsafe {
        [
            NSWindowDidResizeNotification,
            NSWindowDidEndLiveResizeNotification,
            NSWindowDidBecomeKeyNotification,
            NSWindowDidResignKeyNotification,
            NSWindowDidBecomeMainNotification,
            NSWindowDidDeminiaturizeNotification,
            NSWindowDidExitFullScreenNotification,
            NSWindowDidChangeScreenNotification,
            NSWindowDidChangeBackingPropertiesNotification,
        ]
    };
    for event in events {
        let target = window.clone();
        observe(event, &window, move || {
            report(place(&target, main));
            let later = target.clone();
            let again = block2::RcBlock::new(move || report(place(&later, main)));
            unsafe { NSOperationQueue::mainQueue().addOperationWithBlock(&again) };
        });
    }
    report(place(&window, main));

    let buttons = buttons(&window);
    if let Some((close, (row, container))) = buttons
        .first()
        .and_then(|close| titlebar_views(close).ok().map(|views| (close, views)))
    {
        let views: [&NSView; 3] = [&container, &row, close];
        for view in views {
            view.setPostsFrameChangedNotifications(true);
            let target = window.clone();
            observe(
                unsafe { NSViewFrameDidChangeNotification },
                view,
                move || report(place(&target, main)),
            );
        }
    }
    Ok(())
}

fn check_before_each_sleep(
    window: Retained<NSWindow>,
    main: MainThreadMarker,
) -> Result<(), String> {
    let check = block2::RcBlock::new(move |_: *mut CFRunLoopObserver, _: CFRunLoopActivity| {
        report(place(&window, main));
    });
    // SAFETY: the default allocator, and a block that lives as long as the
    let observer = unsafe {
        CFRunLoopObserver::with_handler(
            None,
            CFRunLoopActivity::BeforeWaiting.0,
            true,
            BEFORE_COMMIT,
            Some(&check),
        )
    }
    .ok_or_else(|| String::from("the run loop observer could not be made"))?;
    let run_loop = CFRunLoop::main().ok_or_else(|| String::from("there is no main run loop"))?;
    run_loop.add_observer(Some(&observer), unsafe { kCFRunLoopCommonModes });
    Ok(())
}

fn observe(name: &NSNotificationName, object: &AnyObject, then: impl Fn() + 'static) {
    let block = block2::RcBlock::new(move |_: core::ptr::NonNull<NSNotification>| then());
    let token = unsafe {
        NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(
            Some(name),
            Some(object),
            None,
            &block,
        )
    };
    core::mem::forget(token);
}

fn report(placed: Result<(), String>) {
    let error = placed.err();
    if error.is_some() && error != REPORTED.take() {
        tracing::warn!(
            target: "nessa",
            "could not place the traffic lights: {}",
            error.as_deref().unwrap_or_default()
        );
    }
    REPORTED.set(error);
}
