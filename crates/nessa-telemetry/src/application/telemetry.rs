//! The one place events are emitted: [`Telemetry`] hands each to every sink
//! that is turned on and wants its shape.
//!
//! ```text
//! caller ──emit(event)──▶ bounded queue ──worker thread──▶ sink A (wants?) ─▶ emit
//!                              │ full: dropped, counted        └▶ sink B (wants?) ─▶ emit
//! ```
//!
//! Emitting never waits: the queue is bounded, and an event that finds it
//! full is dropped and counted (`a_full_queue_drops_and_counts`). With no
//! sink turned on there is no queue and no thread, and an emit does nothing
//! (`off_does_nothing`), so a caller can emit unconditionally. Telemetry is
//! lossy by design; anything that must not be lost is an audit record, which
//! never goes through here.
use super::Sink;
use crate::domain::{Event, Shape, SpanRef};
use nessa_timer::clock;
use std::{
    panic::{catch_unwind, AssertUnwindSafe},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc::{self, Receiver, SyncSender, TrySendError},
        Arc, Mutex, PoisonError, RwLock,
    },
    thread::JoinHandle,
    time::Duration,
};

/// Events held while the worker catches up, by default.
pub const DEFAULT_CAPACITY: usize = 4096;

enum Work {
    Event(Box<Event>),
    /// Flush every sink, then say so.
    Flush(mpsc::Sender<()>),
}

type Sinks = Arc<[Box<dyn Sink>]>;

struct Dispatcher {
    queue: Mutex<Option<SyncSender<Work>>>,
    sinks: RwLock<Option<Sinks>>,
    dropped: AtomicU64,
    closed: AtomicBool,
    worker: Mutex<Option<JoinHandle<()>>>,
}

/// Emits events to the sinks that are turned on. Cheap to clone; every clone
/// shares one queue and one worker.
#[derive(Clone, Default)]
pub struct Telemetry {
    dispatcher: Option<Arc<Dispatcher>>,
}

impl std::fmt::Debug for Telemetry {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Telemetry")
            .field("on", &self.dispatcher.is_some())
            .finish()
    }
}

impl Telemetry {
    /// Telemetry with no sink: every emit does nothing.
    pub fn off() -> Self {
        Self::default()
    }

    /// Send events to `sinks`, holding up to `capacity` (at least one) while
    /// the worker catches up. No sinks is [`Self::off`].
    ///
    /// # Errors
    /// The worker thread could not be started; the caller decides whether to
    /// run without telemetry.
    pub fn new(sinks: Vec<Box<dyn Sink>>, capacity: usize) -> std::io::Result<Self> {
        if sinks.is_empty() {
            return Ok(Self::off());
        }
        let (queue, work) = mpsc::sync_channel(capacity.max(1));
        let sinks: Arc<[Box<dyn Sink>]> = sinks.into();
        let told = Arc::clone(&sinks);
        let worker = std::thread::Builder::new()
            .name("nessa-telemetry".into())
            .spawn(move || run(work, told))?;
        Ok(Self {
            dispatcher: Some(Arc::new(Dispatcher {
                queue: Mutex::new(Some(queue)),
                sinks: RwLock::new(Some(sinks)),
                dropped: AtomicU64::new(0),
                closed: AtomicBool::new(false),
                worker: Mutex::new(Some(worker)),
            })),
        })
    }

    /// Whether any sink keeps spans. A caller with spans that are costly to
    /// build asks first.
    pub fn keeps_spans(&self) -> bool {
        self.wants(&Shape::SpanEnd {
            span: SpanRef::new("", ""),
        })
    }

    fn wants(&self, shape: &Shape) -> bool {
        let Some(dispatcher) = self.dispatcher.as_ref() else {
            return false;
        };
        let sinks = dispatcher
            .sinks
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        sinks.is_some_and(|sinks| {
            sinks
                .iter()
                .any(|sink| catch_unwind(AssertUnwindSafe(|| sink.wants(shape))).unwrap_or(false))
        })
    }

    /// Hand `event` to the sinks, unless none wants its shape. Never waits: a
    /// full or closed queue drops it.
    pub fn emit(&self, event: Event) {
        let Some(dispatcher) = &self.dispatcher else {
            return;
        };
        if dispatcher.closed.load(Ordering::Acquire) {
            dispatcher.dropped.fetch_add(1, Ordering::Relaxed);
            return;
        }
        if !self.wants(event.shape()) {
            return;
        }
        let sender = dispatcher
            .queue
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let Some(sender) = sender else {
            dispatcher.dropped.fetch_add(1, Ordering::Relaxed);
            return;
        };
        match sender.try_send(Work::Event(Box::new(event))) {
            Ok(()) => {}
            Err(TrySendError::Full(_) | TrySendError::Disconnected(_)) => {
                dispatcher.dropped.fetch_add(1, Ordering::Relaxed);
            }
        }
    }

    /// Build an event and emit it, only when telemetry is on.
    pub fn emit_with(&self, event: impl FnOnce() -> Event) {
        if let Some(dispatcher) = &self.dispatcher {
            if !dispatcher.closed.load(Ordering::Acquire) {
                self.emit(event());
            }
        }
    }

    /// How many events were dropped because the queue was full or closed.
    pub fn dropped(&self) -> u64 {
        self.dispatcher
            .as_ref()
            .map_or(0, |dispatcher| dispatcher.dropped.load(Ordering::Relaxed))
    }

    /// Wait up to `wait` for every event emitted so far to reach its sinks
    /// and for each sink to flush. Whether it finished in time.
    pub fn flush(&self, wait: Duration) -> bool {
        let Some(dispatcher) = &self.dispatcher else {
            return true;
        };
        let sender = dispatcher
            .queue
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let Some(sender) = sender else {
            return false;
        };
        let deadline = clock::os::now() + wait;
        let (done, flushed) = mpsc::channel();
        let mut flush = Work::Flush(done);
        loop {
            match sender.try_send(flush) {
                Ok(()) => break,
                Err(TrySendError::Disconnected(_)) => return false,
                Err(TrySendError::Full(again)) => {
                    if clock::os::now() >= deadline {
                        return false;
                    }
                    flush = again;
                    clock::os::sleep(Duration::from_millis(1));
                }
            }
        }
        flushed
            .recv_timeout(deadline.saturating_duration_since(clock::os::now()))
            .is_ok()
    }

    /// Reject further emits, flush queued events up to `wait`, close the queue,
    /// and stop the worker so sinks can shut down cleanly.
    pub fn shutdown(&self, wait: Duration) -> bool {
        let Some(dispatcher) = &self.dispatcher else {
            return true;
        };
        dispatcher.closed.store(true, Ordering::Release);
        let flushed = self.flush(wait);
        // Dropping the sender closes the channel so the worker exits even if clones remain.
        dispatcher
            .queue
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        let worker = dispatcher
            .worker
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        if flushed {
            if let Some(worker) = worker {
                let _ = worker.join();
            }
        }
        dispatcher
            .sinks
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        flushed
    }
}

fn run(work: Receiver<Work>, sinks: Arc<[Box<dyn Sink>]>) {
    for item in work {
        match item {
            Work::Event(event) => {
                for sink in sinks.iter() {
                    if sink.wants(event.shape()) {
                        let _ = catch_unwind(AssertUnwindSafe(|| sink.emit(&event)));
                    }
                }
            }
            Work::Flush(done) => {
                for sink in sinks.iter() {
                    let _ = catch_unwind(AssertUnwindSafe(|| sink.flush()));
                }
                let _ = done.send(());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{MeasureKind, Shape};
    use std::{sync::Mutex, time::SystemTime};

    #[derive(Clone, Default)]
    struct Kept(Arc<Mutex<Vec<String>>>);
    impl Kept {
        fn names(&self) -> Vec<String> {
            self.0.lock().unwrap().clone()
        }
    }
    struct Recording {
        kept: Kept,
        points_only: bool,
    }
    impl Sink for Recording {
        fn wants(&self, shape: &Shape) -> bool {
            !self.points_only || matches!(shape, Shape::Point { .. })
        }
        fn emit(&self, event: &Event) {
            self.kept.0.lock().unwrap().push(event.name().to_owned());
        }
    }
    struct Panicking;
    impl Sink for Panicking {
        fn emit(&self, event: &Event) {
            if event.name() == "boom" {
                panic!("a sink failed");
            }
        }
    }
    struct Blocking(Arc<Mutex<()>>);
    impl Sink for Blocking {
        fn emit(&self, _: &Event) {
            drop(self.0.lock().unwrap());
        }
    }

    fn point(name: &'static str) -> Event {
        Event::point(name, SystemTime::UNIX_EPOCH)
    }

    #[test]
    fn off_does_nothing() {
        let telemetry = Telemetry::off();
        assert!(!telemetry.keeps_spans());
        let mut built = false;
        telemetry.emit_with(|| {
            built = true;
            point("never")
        });
        telemetry.emit(point("dropped"));
        assert!(!built, "an event is not built while telemetry is off");
        assert_eq!(telemetry.dropped(), 0);
        assert!(telemetry.flush(Duration::from_millis(1)));
        assert!(!Telemetry::new(Vec::new(), 8).unwrap().keeps_spans());
    }

    #[test]
    fn each_sink_gets_the_shapes_it_wants_in_order() {
        let all = Kept::default();
        let points = Kept::default();
        let telemetry = Telemetry::new(
            vec![
                Box::new(Recording {
                    kept: all.clone(),
                    points_only: false,
                }),
                Box::new(Recording {
                    kept: points.clone(),
                    points_only: true,
                }),
            ],
            8,
        )
        .unwrap();
        telemetry.emit(point("first"));
        telemetry.emit(Event::measure(
            "count",
            1.0,
            MeasureKind::Counter,
            SystemTime::UNIX_EPOCH,
        ));
        telemetry.emit(point("second"));
        assert!(telemetry.shutdown(Duration::from_secs(5)));
        assert_eq!(all.names(), ["first", "count", "second"]);
        assert_eq!(points.names(), ["first", "second"]);
    }

    #[test]
    fn a_panicking_sink_loses_one_event_and_keeps_the_rest() {
        let kept = Kept::default();
        let telemetry = Telemetry::new(
            vec![
                Box::new(Panicking),
                Box::new(Recording {
                    kept: kept.clone(),
                    points_only: false,
                }),
            ],
            8,
        )
        .unwrap();
        telemetry.emit(point("boom"));
        telemetry.emit(point("after"));
        assert!(telemetry.flush(Duration::from_secs(5)));
        assert_eq!(kept.names(), ["boom", "after"]);
    }

    #[test]
    fn a_full_queue_drops_and_counts() {
        let gate = Arc::new(Mutex::new(()));
        let held = gate.lock().unwrap();
        let telemetry = Telemetry::new(vec![Box::new(Blocking(gate.clone()))], 1).unwrap();
        for _ in 0..10 {
            telemetry.emit(point("p"));
        }
        assert!(telemetry.dropped() >= 8, "{}", telemetry.dropped());
        drop(held);
        assert!(telemetry.flush(Duration::from_secs(5)));
    }

    #[test]
    fn a_flush_behind_a_stuck_sink_keeps_its_deadline() {
        let gate = Arc::new(Mutex::new(()));
        let held = gate.lock().unwrap();
        let telemetry = Telemetry::new(vec![Box::new(Blocking(gate.clone()))], 1).unwrap();
        telemetry.emit(point("p"));
        telemetry.emit(point("p"));
        telemetry.emit(point("p"));
        let started = clock::os::now();
        assert!(!telemetry.flush(Duration::from_millis(20)));
        assert!(!telemetry.shutdown(Duration::from_millis(20)));
        assert!(
            started.elapsed() < Duration::from_secs(2),
            "{:?}",
            started.elapsed()
        );
        drop(held);
        assert!(!telemetry.flush(Duration::from_millis(20)));
    }

    #[test]
    fn shutdown_rejects_further_emits_and_drops_sinks_even_with_live_clones() {
        struct DropTracker(Arc<AtomicBool>);
        impl Sink for DropTracker {
            fn emit(&self, _: &Event) {}
        }
        impl Drop for DropTracker {
            fn drop(&mut self) {
                self.0.store(true, Ordering::Release);
            }
        }

        let dropped_flag = Arc::new(AtomicBool::new(false));
        let kept = Kept::default();
        let telemetry = Telemetry::new(
            vec![
                Box::new(Recording {
                    kept: kept.clone(),
                    points_only: false,
                }),
                Box::new(DropTracker(Arc::clone(&dropped_flag))),
            ],
            8,
        )
        .unwrap();
        let _clone = telemetry.clone();
        telemetry.emit(point("before"));
        assert!(telemetry.shutdown(Duration::from_secs(5)));
        assert!(dropped_flag.load(Ordering::Acquire));

        let dropped_before = telemetry.dropped();
        telemetry.emit(point("after"));
        assert_eq!(telemetry.dropped(), dropped_before + 1);
        assert_eq!(kept.names(), ["before"]);
    }
}
