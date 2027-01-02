#[cfg(target_os = "macos")]
#[allow(dead_code)]
#[path = "../src/platform/macos/main_thread.rs"]
mod main_thread;

fn main() {
    #[cfg(target_os = "macos")]
    on_a_real_loop::run();
    #[cfg(not(target_os = "macos"))]
    println!("main_thread: requires macOS; not run");
}

#[cfg(target_os = "macos")]
mod on_a_real_loop {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{mpsc, Arc};
    use std::thread;
    use std::time::{Duration, Instant};

    use block2::RcBlock;
    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2::{class, msg_send};
    use objc2_core_foundation::{kCFRunLoopCommonModes, CFRunLoop};
    use objc2_foundation::{NSPoint, NSString};
    use tauri::{AppHandle, Builder, RunEvent, Wry};

    use super::main_thread::after_this_event;

    const MENU_STAYS_OPEN: Duration = Duration::from_millis(1_500);
    const SOON: Duration = Duration::from_millis(500);
    const SETTLE: Duration = Duration::from_secs(1);
    const GIVE_UP: Duration = Duration::from_secs(5);
    const WHOLE_RUN: Duration = Duration::from_secs(60);

    static MENUS_SHOWN: AtomicUsize = AtomicUsize::new(0);

    struct Queue {
        app: AppHandle,
        asks: mpsc::Sender<mpsc::Sender<Instant>>,
    }

    impl Queue {
        fn ask(&self, wakes: bool) -> Option<Duration> {
            let (answer, answered) = mpsc::channel();
            let asked = Instant::now();
            self.asks.send(answer).unwrap();
            if wakes {
                self.app.run_on_main_thread(|| {}).unwrap();
            }
            answered
                .recv_timeout(GIVE_UP)
                .ok()
                .map(|at| at.duration_since(asked))
        }

        fn ask_while_a_menu_is_open(&self, show: fn()) -> Option<Duration> {
            let before = MENUS_SHOWN.load(Ordering::SeqCst);
            self.app.run_on_main_thread(show).unwrap();
            let started = Instant::now();
            while MENUS_SHOWN.load(Ordering::SeqCst) == before {
                assert!(started.elapsed() < GIVE_UP, "the menu did not open");
                thread::sleep(Duration::from_millis(10));
            }
            thread::sleep(Duration::from_millis(200));
            let waited = self.ask(true);
            thread::sleep(MENU_STAYS_OPEN + SETTLE);
            waited
        }
    }

    fn open_menu() {
        let menu: Retained<AnyObject> = unsafe { msg_send![class!(NSMenu), new] };
        let title = NSString::from_str("Reload");
        let key = NSString::from_str("");
        let item: *mut AnyObject = unsafe {
            msg_send![&*menu, addItemWithTitle: &*title, action: None::<objc2::runtime::Sel>, keyEquivalent: &*key]
        };
        assert!(!item.is_null());
        let address = Retained::as_ptr(&menu) as usize;
        thread::spawn(move || {
            thread::sleep(MENU_STAYS_OPEN);
            let close = RcBlock::new(move || {
                let menu = address as *const AnyObject;
                let _: () = unsafe { msg_send![menu, cancelTrackingWithoutAnimation] };
            });
            let run_loop = CFRunLoop::main().unwrap();
            unsafe {
                run_loop.perform_block(
                    kCFRunLoopCommonModes.map(|mode| mode.as_ref()),
                    Some(&close),
                );
            }
            run_loop.wake_up();
        });
        let opened = Instant::now();
        MENUS_SHOWN.fetch_add(1, Ordering::SeqCst);
        let _: bool = unsafe {
            msg_send![
                &*menu,
                popUpMenuPositioningItem: None::<&AnyObject>,
                atLocation: NSPoint::new(300.0, 300.0),
                inView: None::<&AnyObject>
            ]
        };
        assert!(
            opened.elapsed() >= MENU_STAYS_OPEN,
            "the menu closed by itself after {:?}",
            opened.elapsed()
        );
    }

    fn check(queue: &Queue) {
        thread::sleep(SETTLE);
        let asleep = queue.ask(false);
        thread::sleep(SETTLE);
        let woken = queue.ask(true);
        let held = queue.ask_while_a_menu_is_open(open_menu);
        let free = queue.ask_while_a_menu_is_open(|| after_this_event(Box::new(open_menu)));
        println!("main_thread: without a wake {asleep:?}, with a wake {woken:?}");
        println!("main_thread: menu inside the event {held:?}, menu after the event {free:?}");
        assert!(woken.is_some_and(|waited| waited < SOON));
        assert!(held.is_none_or(|waited| waited > SOON));
        assert!(free.is_some_and(|waited| waited < SOON));
    }

    pub fn run() {
        let app = Builder::<Wry>::default()
            .build(tauri::generate_context!(
                "examples/page_load_acceptance/tauri.conf.json"
            ))
            .unwrap();
        let (asks, asked) = mpsc::channel::<mpsc::Sender<Instant>>();
        let queue = Queue {
            app: app.handle().clone(),
            asks,
        };
        let finished = Arc::new(AtomicUsize::new(0));
        let done = Arc::clone(&finished);
        thread::spawn(move || {
            thread::sleep(WHOLE_RUN);
            if done.load(Ordering::SeqCst) == 0 {
                eprintln!("main_thread: did not finish in {WHOLE_RUN:?}");
                std::process::exit(1);
            }
        });
        let mut waiting = Some(queue);
        let handle = app.handle().clone();
        app.run_return(move |_, event| {
            if matches!(event, RunEvent::Ready) {
                let queue = waiting.take().unwrap();
                let handle = handle.clone();
                let finished = Arc::clone(&finished);
                thread::spawn(move || {
                    let passed =
                        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| check(&queue)))
                            .is_ok();
                    finished.store(1, Ordering::SeqCst);
                    if !passed {
                        std::process::exit(1);
                    }
                    handle.exit(0);
                });
            }
            if matches!(event, RunEvent::MainEventsCleared) {
                while let Ok(answer) = asked.try_recv() {
                    let _ = answer.send(Instant::now());
                }
            }
        });
        println!("main_thread: ok");
    }
}
