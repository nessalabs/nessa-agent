use std::sync::{Arc, Mutex};

#[cfg_attr(not(feature = "terminal-engine"), allow(dead_code))]
pub(crate) struct BatchSlot {
    pending: Mutex<Option<Vec<String>>>,
    notify: Mutex<Option<Arc<dyn Fn() + Send + Sync>>>,
}

#[cfg_attr(not(feature = "terminal-engine"), allow(dead_code))]
impl BatchSlot {
    pub(crate) fn new() -> Arc<Self> {
        Arc::new(Self {
            pending: Mutex::new(None),
            notify: Mutex::new(None),
        })
    }

    pub(crate) fn on_push(self: &Arc<Self>, notify: Arc<dyn Fn() + Send + Sync>) {
        *self
            .notify
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(notify);
    }

    pub(crate) fn try_push(&self, messages: Vec<String>) -> bool {
        let mut pending = self
            .pending
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if pending.is_some() {
            return false;
        }
        *pending = Some(messages);
        drop(pending);
        self.notify_waiter();
        true
    }

    #[cfg(test)]
    pub(crate) fn force(&self, messages: Vec<String>) {
        let mut pending = self
            .pending
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let occupied = pending.is_some();
        *pending = Some(messages);
        drop(pending);
        if !occupied {
            self.notify_waiter();
        }
    }

    pub(crate) fn take(&self) -> Option<Vec<String>> {
        self.pending
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .take()
    }

    fn notify_waiter(&self) {
        if let Some(notify) = self
            .notify
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
        {
            notify();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::BatchSlot;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    #[test]
    fn an_occupied_slot_keeps_its_batch_until_the_session_ends() {
        let slot = BatchSlot::new();
        let pushes = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&pushes);
        slot.on_push(Arc::new(move || {
            counted.fetch_add(1, Ordering::SeqCst);
        }));
        assert!(slot.try_push(vec!["frame".into()]));
        assert!(!slot.try_push(vec!["later".into()]));
        slot.force(vec!["Error".into(), "Exit".into()]);
        assert_eq!(pushes.load(Ordering::SeqCst), 1);
        assert_eq!(
            slot.take().as_deref(),
            Some(["Error".to_owned(), "Exit".to_owned()].as_slice())
        );
    }
}
