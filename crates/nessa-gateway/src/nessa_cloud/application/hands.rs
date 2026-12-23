use std::collections::HashSet;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use nessa_cloud_client::DeviceToken;
use tokio::sync::Notify;

#[derive(Clone)]
pub(super) struct Hands {
    sign_ins: Arc<Mutex<HashSet<String>>>,
    maybe_replaced: Arc<Mutex<Option<String>>>,
    to_end: Arc<Notify>,
}

pub(super) struct InHands {
    hands: Hands,
    sign_in: String,
}

impl Hands {
    pub fn new(to_end: Arc<Notify>) -> Self {
        Self {
            sign_ins: Arc::default(),
            maybe_replaced: Arc::default(),
            to_end,
        }
    }

    fn held(&self) -> MutexGuard<'_, HashSet<String>> {
        self.sign_ins.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn take(&self, token: &DeviceToken) -> InHands {
        let sign_in = token.sign_in().to_owned();
        self.held().insert(sign_in.clone());
        InHands {
            hands: self.clone(),
            sign_in,
        }
    }

    fn doubt(&self) -> MutexGuard<'_, Option<String>> {
        self.maybe_replaced
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    pub fn maybe_replaced(&self, sign_in: &str) {
        *self.doubt() = Some(sign_in.to_owned());
    }

    pub fn may_have_replaced(&self, sign_in: &str) -> bool {
        self.doubt().as_deref() == Some(sign_in)
    }

    pub fn have(&self, sign_in: &str) -> bool {
        self.held().contains(sign_in)
    }
}

impl Drop for InHands {
    fn drop(&mut self) {
        self.hands.held().remove(&self.sign_in);
        self.hands.to_end.notify_one();
    }
}
