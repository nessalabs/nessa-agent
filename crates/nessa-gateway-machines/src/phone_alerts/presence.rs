use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use nessa_auth_ports::domain::CredentialId;
use nessa_gateway_frame::{OnConnection, Opened, UntilItEnds};

type Counts = HashMap<CredentialId, usize>;

#[derive(Default)]
pub struct Connected {
    open: Arc<Mutex<Counts>>,
}

fn counts(open: &Mutex<Counts>) -> MutexGuard<'_, Counts> {
    open.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Connected {
    pub fn is_here(&self, credential: &CredentialId) -> bool {
        counts(&self.open).contains_key(credential)
    }
}

impl OnConnection for Connected {
    fn opened(&self, connection: Opened) -> UntilItEnds {
        let credential = connection.credential;
        *counts(&self.open).entry(credential.clone()).or_default() += 1;
        Box::new(Leaves {
            open: self.open.clone(),
            credential,
        })
    }
}

struct Leaves {
    open: Arc<Mutex<Counts>>,
    credential: CredentialId,
}

impl Drop for Leaves {
    fn drop(&mut self) {
        let mut open = counts(&self.open);
        let left = open.get_mut(&self.credential).map(|count| {
            *count -= 1;
            *count
        });
        if left == Some(0) {
            open.remove(&self.credential);
        }
    }
}
