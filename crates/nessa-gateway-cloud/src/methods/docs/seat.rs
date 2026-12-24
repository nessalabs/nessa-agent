use std::ops::Deref;
use std::sync::{Arc, OnceLock};

use nessa_gateway_frame::{AdmittedAs, Caller, ConnectionGone, Event, Tell};

use crate::live_docs::{DocDesk, DocHub, DocOwner, DocSignal, DocSignals};

pub(super) struct Seat {
    tell: Arc<dyn Tell>,
    desk: OnceLock<DocDesk>,
}

pub(super) struct Desk(Arc<Seat>);

impl Seat {
    pub(super) fn of(tell: Arc<dyn Tell>) -> Self {
        Self {
            tell,
            desk: OnceLock::new(),
        }
    }

    pub(super) fn desk(self: Arc<Self>, hub: &DocHub, caller: &Caller) -> Option<Desk> {
        if matches!(caller.admitted_as(), AdmittedAs::App { .. }) {
            return None;
        }
        self.desk.get_or_init(|| {
            let (desk, signals) = hub.connect(owner(caller));
            tokio::spawn(tell_each(signals, self.tell.clone()));
            desk
        });
        Some(Desk(self))
    }
}

impl Deref for Desk {
    type Target = DocDesk;

    fn deref(&self) -> &DocDesk {
        self.0.desk.get().expect("a desk is made before it is used")
    }
}

fn owner(caller: &Caller) -> DocOwner {
    DocOwner {
        organization: caller.organization().clone(),
        principal: caller.principal().clone(),
        app: caller.session().context().app_namespace().clone(),
        surface: caller.credential().as_str().to_owned(),
    }
}

async fn tell_each(mut signals: DocSignals, tell: Arc<dyn Tell>) {
    while let Some(DocSignal { name, payload }) = signals.recv().await {
        if let Err(ConnectionGone) = tell.tell(Event { name, payload }).await {
            break;
        }
    }
}
