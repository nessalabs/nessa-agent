use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Sender(pub usize);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Flight {
    pub document: u32,
    pub opened: u32,
    pub close: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Capture {
    Clear,
    Pending(u32),
    Canceled(u32),
    Draining(u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Admission {
    Waiting(Flight),
    Duplicate,
    Refused,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Settlement {
    Ignored,
    Expired,
    Unconfirmed,
    Hidden,
    HideFailed,
}

pub(super) struct Gate {
    timeout: Duration,
    binding: Option<Sender>,
    document: u32,
    opened: u32,
    next_close: u32,
    shown: bool,
    pending: Option<(Flight, Instant)>,
    prepared: Option<Flight>,
    capture: Capture,
}

impl Gate {
    pub(super) fn new(timeout: Duration) -> Self {
        Self {
            timeout,
            binding: None,
            document: 0,
            opened: 0,
            next_close: 0,
            shown: false,
            pending: None,
            prepared: None,
            capture: Capture::Clear,
        }
    }

    pub(super) fn revoke(&mut self) {
        self.binding = None;
        self.pending = None;
        self.prepared = None;
        if let Capture::Pending(request) = self.capture {
            self.capture = Capture::Canceled(request);
        }
    }

    pub(super) fn bind(&mut self, sender: Sender) -> bool {
        if self.binding.is_some() || self.capture != Capture::Clear {
            return false;
        }
        self.document += 1;
        self.binding = Some(sender);
        true
    }

    pub(super) fn reopen(&mut self, show: impl FnOnce() -> bool) -> bool {
        self.pending = None;
        self.prepared = None;
        self.shown = show();
        if self.shown {
            self.opened += 1;
        }
        self.shown
    }

    pub(super) fn permission(&mut self, request: u32) -> bool {
        if self.capture != Capture::Clear
            || self.binding.is_none()
            || !self.shown
            || self.pending.is_some()
        {
            return false;
        }
        self.capture = Capture::Pending(request);
        true
    }

    pub(super) fn late_grant(&mut self, request: u32, handle: u32) -> bool {
        if self.capture != Capture::Canceled(request) {
            return false;
        }
        self.capture = Capture::Draining(handle);
        true
    }

    pub(super) fn no_grant(&mut self, request: u32) -> bool {
        if self.capture != Capture::Canceled(request) {
            return false;
        }
        self.capture = Capture::Clear;
        true
    }

    pub(super) fn stopped(&mut self, handle: u32) -> bool {
        if self.capture != Capture::Draining(handle) {
            return false;
        }
        self.capture = Capture::Clear;
        true
    }

    pub(super) fn request(&mut self, now: Instant) -> Admission {
        if self.binding.is_none() || !self.shown {
            return Admission::Refused;
        }
        if self.pending.is_some_and(|(_, deadline)| now < deadline) {
            return Admission::Duplicate;
        }
        let Some(deadline) = now.checked_add(self.timeout) else {
            return Admission::Refused;
        };
        self.next_close += 1;
        let flight = Flight {
            document: self.document,
            opened: self.opened,
            close: self.next_close,
        };
        self.pending = Some((flight, deadline));
        self.prepared = None;
        if let Capture::Pending(request) = self.capture {
            self.capture = Capture::Canceled(request);
        }
        Admission::Waiting(flight)
    }

    pub(super) fn expire(&mut self, flight: Flight, now: Instant) -> bool {
        if !self
            .pending
            .is_some_and(|(waiting, deadline)| waiting == flight && now >= deadline)
        {
            return false;
        }
        self.pending = None;
        self.prepared = None;
        true
    }

    pub(super) fn prepared(&mut self, sender: Sender, flight: Flight) -> bool {
        if self.binding != Some(sender) || self.pending.is_none_or(|(pending, _)| pending != flight)
        {
            return false;
        }
        self.prepared = Some(flight);
        true
    }

    pub(super) fn ack(
        &mut self,
        sender: Sender,
        flight: Flight,
        now: Instant,
        hide: impl FnOnce() -> bool,
    ) -> Settlement {
        let Some((waiting, deadline)) = self.pending else {
            return Settlement::Ignored;
        };
        if waiting != flight || self.binding != Some(sender) {
            return Settlement::Ignored;
        }
        if now >= deadline && self.expire(flight, now) {
            return Settlement::Expired;
        }
        if self.capture != Capture::Clear || self.prepared != Some(flight) {
            return Settlement::Unconfirmed;
        }
        self.pending = None;
        self.prepared = None;
        if hide() {
            self.shown = false;
            Settlement::Hidden
        } else {
            Settlement::HideFailed
        }
    }
}
