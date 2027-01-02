#[cfg(target_os = "macos")]
#[path = "../src/preview_pane/pointer.rs"]
mod pointer;

fn main() {
    #[cfg(target_os = "macos")]
    if std::env::var("RUNNER_ENVIRONMENT").as_deref() == Ok("github-hosted") {
        return on_a_real_window::run();
    }
    println!("page_pointer: moves the real pointer, so it runs on GitHub's Mac only; not run");
}

#[cfg(target_os = "macos")]
mod on_a_real_window {
    use std::time::{Duration, Instant};

    use objc2::rc::Retained;
    use objc2::{msg_send, MainThreadOnly};
    use objc2_app_kit::{
        NSApplication, NSApplicationActivationPolicy, NSCursor, NSEventMask, NSScreen, NSView,
        NSWindow,
    };
    use objc2_core_foundation::{CGPoint, CGRect, CGSize};
    use objc2_core_graphics::{CGEvent, CGEventTapLocation, CGEventType, CGMouseButton};
    use objc2_foundation::{MainThreadMarker, NSDate, NSDefaultRunLoopMode, NSString};
    use objc2_web_kit::{WKWebView, WKWebViewConfiguration};

    use super::pointer::only_top_page_hears;

    const TITLED: usize = 1;
    const BUFFERED: usize = 2;
    const SIZE: CGSize = CGSize::new(800.0, 560.0);
    const PAGE: CGRect = CGRect::new(CGPoint::new(200.0, 0.0), CGSize::new(600.0, 560.0));
    const SHELL: &str =
        "<body style='margin:0;cursor:crosshair'><div style='height:560px'></div></body>";
    const SITE: &str =
        "<style>*{margin:0;font:20px Arial}a,p,div{display:block;height:100px}</style>\
        <a href='https://example.com'>a link a link a link a link a link</a>\
        <p>some text some text some text some text some text</p>\
        <div style='cursor:col-resize'></div>";

    pub fn run() {
        let main = MainThreadMarker::new().expect("the test runs on the main thread");
        let app = NSApplication::sharedApplication(main);
        app.setActivationPolicy(NSApplicationActivationPolicy::Regular);
        app.finishLaunching();
        let window: Retained<NSWindow> = unsafe {
            msg_send![
                NSWindow::alloc(main),
                initWithContentRect: CGRect::new(CGPoint::new(100.0, 100.0), SIZE),
                styleMask: TITLED,
                backing: BUFFERED,
                defer: false
            ]
        };
        unsafe {
            let _: () = msg_send![&window, setReleasedWhenClosed: false];
        }
        let content = NSView::new(main);
        window.setContentView(Some(&content));
        add(
            &content,
            CGRect::new(CGPoint::new(0.0, 0.0), SIZE),
            SHELL,
            main,
        );
        let page = add(&content, PAGE, SITE, main);
        only_top_page_hears(&page);
        only_top_page_hears(&page);
        window.makeKeyAndOrderFront(None);
        unsafe {
            let _: () = msg_send![&app, activateIgnoringOtherApps: true];
        }
        spin(&app, Duration::from_secs(3));

        let hand = NSCursor::pointingHandCursor();
        let text = NSCursor::IBeamCursor();
        let cross = NSCursor::crosshairCursor();
        expect(&app, &window, (40.0, 300.0), &cross, "Nessa's own window");
        expect(&app, &window, (210.0, 12.0), &hand, "a link");
        expect(&app, &window, (210.0, 112.0), &text, "text");
        expect(&app, &window, (210.0, 12.0), &hand, "the link again");
        expect(
            &app,
            &window,
            (40.0, 300.0),
            &cross,
            "Nessa's own window again",
        );
        expect(&app, &window, (210.0, 12.0), &hand, "the link once more");
        page.setHidden(true);
        expect(
            &app,
            &window,
            (210.0, 12.0),
            &cross,
            "Nessa's own window once the page is hidden",
        );
        println!("page_pointer: ok");
    }

    fn add(
        content: &NSView,
        frame: CGRect,
        html: &str,
        main: MainThreadMarker,
    ) -> Retained<WKWebView> {
        let view = unsafe {
            WKWebView::initWithFrame_configuration(
                WKWebView::alloc(main),
                frame,
                &WKWebViewConfiguration::new(main),
            )
        };
        content.addSubview(&view);
        unsafe { view.loadHTMLString_baseURL(&NSString::from_str(html), None) };
        view
    }

    fn expect(
        app: &NSApplication,
        window: &NSWindow,
        (x, down): (f64, f64),
        wanted: &NSCursor,
        over: &str,
    ) {
        for step in 0..12 {
            move_to(window, x + f64::from(step) * 4.0, down);
            spin(app, Duration::from_millis(30));
        }
        let mut right = 0;
        for _ in 0..10 {
            spin(app, Duration::from_millis(40));
            right += usize::from(*NSCursor::currentCursor() == *wanted);
        }
        assert_eq!(
            right, 10,
            "the pointer over {over} stays the one it asks for"
        );
    }

    fn move_to(window: &NSWindow, x: f64, down: f64) {
        let main = MainThreadMarker::from(window);
        let at = window.convertPointToScreen(CGPoint::new(x, SIZE.height - down));
        let top = NSScreen::screens(main)
            .firstObject()
            .expect("a screen")
            .frame()
            .size
            .height;
        let moved = CGEvent::new_mouse_event(
            None,
            CGEventType::MouseMoved,
            CGPoint::new(at.x, top - at.y),
            CGMouseButton::Left,
        );
        CGEvent::post(CGEventTapLocation::HIDEventTap, moved.as_deref());
    }

    fn spin(app: &NSApplication, length: Duration) {
        let end = Instant::now() + length;
        while Instant::now() < end {
            let until = NSDate::dateWithTimeIntervalSinceNow(0.01);
            let event = app.nextEventMatchingMask_untilDate_inMode_dequeue(
                NSEventMask::Any,
                Some(&until),
                unsafe { NSDefaultRunLoopMode },
                true,
            );
            if let Some(event) = event {
                app.sendEvent(&event);
            }
        }
    }
}
