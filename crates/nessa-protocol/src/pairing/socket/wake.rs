use std::{
    net::SocketAddr,
    sync::{Arc, Mutex, PoisonError, Weak},
    task::Waker,
    time::Duration,
};

pub const NATIVE_CONNECTION_CAPACITY: usize = 8;
pub const WAKE_TICK: Duration = Duration::from_millis(100);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeWakeCause {
    AdmissionRetirement,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeWakeOutcome {
    target: SocketAddr,
    cause: NativeWakeCause,
}
impl NativeWakeOutcome {
    pub fn target(&self) -> SocketAddr {
        self.target
    }
    pub fn cause(&self) -> NativeWakeCause {
        self.cause
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeWakeReport {
    entries: [Option<NativeWakeOutcome>; NATIVE_CONNECTION_CAPACITY],
}
impl NativeWakeReport {
    pub fn iter(&self) -> impl Iterator<Item = &NativeWakeOutcome> {
        self.entries.iter().flatten()
    }
}

struct EndpointState {
    wake: Option<NativeWakeOutcome>,
    reader: Option<Waker>,
}
pub struct WakeEndpoint {
    target: SocketAddr,
    state: Mutex<EndpointState>,
}
impl WakeEndpoint {
    pub fn new(target: SocketAddr) -> Arc<Self> {
        Arc::new(Self {
            target,
            state: Mutex::new(EndpointState {
                wake: None,
                reader: None,
            }),
        })
    }
    pub fn woken(&self) -> bool {
        self.state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .wake
            .is_some()
    }
    pub fn wake_reader(&self, reader: &Waker) -> bool {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if state.wake.is_some() {
            return true;
        }
        if !state
            .reader
            .as_ref()
            .is_some_and(|known| known.will_wake(reader))
        {
            state.reader = Some(reader.clone());
        }
        false
    }
    fn wake(&self) -> Option<NativeWakeOutcome> {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if state.wake.is_none() {
            state.wake = Some(NativeWakeOutcome {
                target: self.target,
                cause: NativeWakeCause::AdmissionRetirement,
            });
        }
        let outcome = state.wake;
        let reader = state.reader.take();
        drop(state);
        if let Some(reader) = reader {
            reader.wake();
        }
        outcome
    }
}
pub struct WakeEndpoints {
    active: Vec<Weak<WakeEndpoint>>,
    report: Option<NativeWakeReport>,
}
impl Default for WakeEndpoints {
    fn default() -> Self {
        Self::new()
    }
}
impl WakeEndpoints {
    pub fn new() -> Self {
        Self {
            active: Vec::with_capacity(NATIVE_CONNECTION_CAPACITY),
            report: None,
        }
    }
    pub fn register(&mut self, endpoint: &Arc<WakeEndpoint>) {
        self.active.retain(|endpoint| endpoint.strong_count() != 0);
        assert!(
            self.active.len() < NATIVE_CONNECTION_CAPACITY,
            "registration requires a held connection permit"
        );
        self.active.push(Arc::downgrade(endpoint));
    }
    pub fn remove(&mut self, endpoint: &Arc<WakeEndpoint>) {
        self.active
            .retain(|known| !std::ptr::eq(known.as_ptr(), Arc::as_ptr(endpoint)));
    }
    pub fn report(&self) -> Option<NativeWakeReport> {
        self.report
    }
    pub fn close(&mut self) -> NativeWakeReport {
        *self.report.get_or_insert_with(|| {
            let mut report = NativeWakeReport {
                entries: [None; NATIVE_CONNECTION_CAPACITY],
            };
            for (index, endpoint) in self.active.iter().filter_map(Weak::upgrade).enumerate() {
                report.entries[index] = endpoint.wake();
            }
            report
        })
    }
}
