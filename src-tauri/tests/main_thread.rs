#[cfg(target_os = "macos")]
#[allow(dead_code)]
#[path = "../src/platform/macos/main_thread.rs"]
mod main_thread;
#[cfg(unix)]
#[path = "../src/preview_pane/waker.rs"]
mod waker;

fn main() {
    #[cfg(unix)]
    if cfg!(target_os = "macos") || std::env::var_os("DISPLAY").is_some() {
        return on_a_real_loop::run();
    }
    println!("main_thread: needs a screen; not run");
}

#[cfg(unix)]
mod on_a_real_loop {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{mpsc, Arc};
    use std::thread;
    use std::time::{Duration, Instant};

    #[cfg(target_os = "macos")]
    use tauri::AppHandle;
    use tauri::{Builder, RunEvent, Wry};

    #[cfg(target_os = "macos")]
    use super::main_thread::after_this_event;
    use super::waker;

    const SOON: Duration = Duration::from_millis(500);
    const SETTLE: Duration = Duration::from_secs(1);
    const GIVE_UP: Duration = Duration::from_secs(5);
    const WHOLE_RUN: Duration = Duration::from_secs(120);

    type Wake = Arc<dyn Fn() + Send + Sync>;

    struct Queue {
        #[cfg(target_os = "macos")]
        app: AppHandle,
        wake: Wake,
        asks: mpsc::Sender<mpsc::Sender<Instant>>,
    }

    impl Queue {
        fn ask(&self, wakes: bool) -> Option<Duration> {
            let (answer, answered) = mpsc::channel();
            let asked = Instant::now();
            self.asks.send(answer).unwrap();
            if wakes {
                (self.wake)();
            }
            answered
                .recv_timeout(GIVE_UP)
                .ok()
                .map(|at| at.duration_since(asked))
        }

        fn ask_from_the_main_thread(&self) -> Option<Duration> {
            let (answer, answered) = mpsc::channel();
            let (asks, wake) = (self.asks.clone(), Arc::clone(&self.wake));
            let asked = Instant::now();
            on_the_main_thread_outside_the_loops_events(Box::new(move || {
                asks.send(answer).unwrap();
                wake();
            }));
            answered
                .recv_timeout(GIVE_UP)
                .ok()
                .map(|at| at.duration_since(asked))
        }
    }

    #[cfg(target_os = "linux")]
    fn on_the_main_thread_outside_the_loops_events(work: Box<dyn FnOnce() + Send>) {
        gtk::glib::idle_add_once(work);
    }

    #[cfg(target_os = "macos")]
    use on_a_mac::{on_the_main_thread_outside_the_loops_events, open_menu};

    #[cfg(target_os = "macos")]
    mod on_a_mac {
        use std::cell::Cell;
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::sync::Mutex;
        use std::thread;
        use std::time::{Duration, Instant};

        use block2::RcBlock;
        use objc2::rc::Retained;
        use objc2::runtime::AnyObject;
        use objc2::{class, msg_send};
        use objc2_core_foundation::{kCFRunLoopCommonModes, CFRunLoop};
        use objc2_foundation::{NSPoint, NSString};

        use super::{Queue, GIVE_UP, SETTLE, SOON};

        const MENU_STAYS_OPEN: Duration = Duration::from_millis(1_500);

        const TRIES: usize = 6;

        static MENUS_SHOWN: AtomicUsize = AtomicUsize::new(0);
        static MENUS_CLOSED: Mutex<Vec<Instant>> = Mutex::new(Vec::new());

        pub fn on_the_main_thread_outside_the_loops_events(work: Box<dyn FnOnce() + Send>) {
            let work = Cell::new(Some(work));
            let block = RcBlock::new(move || {
                if let Some(work) = work.take() {
                    work();
                }
            });
            let run_loop = CFRunLoop::main().unwrap();
            unsafe {
                run_loop.perform_block(
                    kCFRunLoopCommonModes.map(|mode| mode.as_ref()),
                    Some(&block),
                );
            }
            run_loop.wake_up();
        }

        impl Queue {
            pub fn answered_while_a_menu_is_open(&self, show: fn()) -> bool {
                for _ in 0..TRIES {
                    let before = MENUS_SHOWN.load(Ordering::SeqCst);
                    self.app.run_on_main_thread(show).unwrap();
                    wait_until("the menu did not open", || {
                        MENUS_SHOWN.load(Ordering::SeqCst) > before
                    });
                    thread::sleep(Duration::from_millis(100));
                    let asked = Instant::now();
                    let answered = self.ask(true).map(|waited| asked + waited);
                    wait_until("the menu did not close", || {
                        MENUS_CLOSED.lock().unwrap().len() > before
                    });
                    let closed = MENUS_CLOSED.lock().unwrap()[before];
                    thread::sleep(SETTLE);
                    println!(
                        "main_thread: menu open for {:?} after the request, answered after {:?}",
                        closed.checked_duration_since(asked),
                        answered.map(|at| at.duration_since(asked))
                    );
                    if closed > asked + SOON {
                        return answered.is_some_and(|at| at < closed);
                    }
                }
                panic!("the menu closed by itself {TRIES} times");
            }
        }

        fn wait_until(otherwise: &str, done: impl Fn() -> bool) {
            let started = Instant::now();
            while !done() {
                assert!(started.elapsed() < GIVE_UP, "{otherwise}");
                thread::sleep(Duration::from_millis(5));
            }
        }

        pub fn open_menu() {
            let menu: Retained<AnyObject> = unsafe { msg_send![class!(NSMenu), new] };
            let title = NSString::from_str("Reload");
            let key = NSString::from_str("");
            let item: *mut AnyObject = unsafe {
                msg_send![&*menu, addItemWithTitle: &*title, action: None::<objc2::runtime::Sel>, keyEquivalent: &*key]
            };
            assert!(!item.is_null());
            let address = Retained::as_ptr(&menu) as usize;
            let number = MENUS_SHOWN.load(Ordering::SeqCst);
            thread::spawn(move || {
                thread::sleep(MENU_STAYS_OPEN);
                let close = move || {
                    if MENUS_CLOSED.lock().unwrap().len() > number {
                        return;
                    }
                    let menu = address as *const AnyObject;
                    let _: () = unsafe { msg_send![menu, cancelTrackingWithoutAnimation] };
                };
                on_the_main_thread_outside_the_loops_events(Box::new(close));
            });
            MENUS_SHOWN.fetch_add(1, Ordering::SeqCst);
            let _: bool = unsafe {
                msg_send![
                    &*menu,
                    popUpMenuPositioningItem: None::<&AnyObject>,
                    atLocation: NSPoint::new(300.0, 300.0),
                    inView: None::<&AnyObject>
                ]
            };
            MENUS_CLOSED.lock().unwrap().push(Instant::now());
        }
    }

    fn check(queue: &Queue) {
        thread::sleep(SETTLE);
        let asleep = [(); 3].map(|()| {
            let waited = queue.ask(false);
            thread::sleep(SETTLE);
            waited
        });
        let woken = queue.ask(true);
        thread::sleep(SETTLE);
        let inside = queue.ask_from_the_main_thread();
        println!("main_thread: without a wake {asleep:?}, with a wake {woken:?}, from the main thread {inside:?}");
        assert!(woken.is_some_and(|waited| waited < SOON));
        assert!(inside.is_some_and(|waited| waited < SOON));
        #[cfg(target_os = "macos")]
        {
            println!("main_thread: menus opened inside the event");
            assert!(!queue.answered_while_a_menu_is_open(open_menu));
            println!("main_thread: menus opened after the event");
            assert!(queue.answered_while_a_menu_is_open(|| after_this_event(Box::new(open_menu))));
        }
    }

    pub fn run() {
        let app = Builder::<Wry>::default()
            .build(tauri::generate_context!(
                "examples/page_load_acceptance/tauri.conf.json"
            ))
            .unwrap();
        let (asks, asked) = mpsc::channel::<mpsc::Sender<Instant>>();
        let queue = Queue {
            #[cfg(target_os = "macos")]
            app: app.handle().clone(),
            wake: Arc::new(waker::from_any_thread(app.handle().clone()).unwrap()),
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
