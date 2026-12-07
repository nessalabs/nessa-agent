use super::{
    connect_reader, ConversationId, FollowedChat, FollowedChats, GatewayConnection, MonotonicClock,
    ReaderAccess, Session, Stopping, CHAT_OPEN_BACKOFF_MS,
};
use crate::read_only_sync::application::follow::Wait;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc, Arc,
};
use std::thread;

pub(super) struct PendingOpen {
    pub(super) target: (String, String, i64),
    lifetime: Option<Arc<Stopping>>,
    result: mpsc::Receiver<Option<Session>>,
}

impl PendingOpen {
    pub(super) fn start<'scope, 'env: 'scope>(
        workers: &'scope thread::Scope<'scope, 'env>,
        access: ReaderAccess<'env>,
        parent: &Arc<Stopping>,
        offline: Arc<AtomicBool>,
        target: (String, String, i64),
        id: ConversationId,
    ) -> std::io::Result<Self> {
        let clock = parent.clock.clone();
        let lifetime = Arc::new(Stopping::new(
            parent.stop.clone(),
            clock.clone(),
            parent.until.load(Ordering::SeqCst),
        ));
        let ending = lifetime.clone();
        let (sender, result) = mpsc::sync_channel(1);
        thread::Builder::new()
            .name("nessa-retained-open-view".into())
            .spawn_scoped(workers, move || {
                let session = open_view(&access, &clock, &ending, &offline, &id);
                let _ = sender.send(session);
            })?;
        Ok(Self {
            target,
            lifetime: Some(lifetime),
            result,
        })
    }

    pub(super) fn retire(&self) {
        if let Some(lifetime) = &self.lifetime {
            lifetime.interrupt_owner();
        }
    }
}

impl Drop for PendingOpen {
    fn drop(&mut self) {
        self.retire();
    }
}

impl FollowedChats {
    pub(super) fn take_opened(
        &mut self,
        present: &[(String, String, i64)],
        slots: usize,
        now: u64,
    ) {
        let Some(job) = self.opening.as_mut() else {
            return;
        };
        if self.views.len() >= slots || !present.contains(&job.target) {
            job.retire();
        }
        let session = match job.result.try_recv() {
            Ok(session) => session,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => None,
        };
        let mut job = self.opening.take().expect("polled opening");
        if job
            .lifetime
            .as_ref()
            .is_some_and(|lifetime| lifetime.note_end())
        {
            return;
        }
        if let Some(session) = session {
            job.lifetime.take();
            self.adopt_view(&job.target.0, session);
        } else {
            self.retry_at_ms.insert(
                job.target.0.clone(),
                now.saturating_add(CHAT_OPEN_BACKOFF_MS),
            );
        }
    }

    pub(super) fn adopt_view(&mut self, conversation: &str, session: Session) {
        self.retry_at_ms.remove(conversation);
        tracing::debug!(conversation, "retained Product chat opened");
        self.views.push(FollowedChat {
            connection: GatewayConnection::new(session),
            conversation: conversation.to_owned(),
            pending: true,
        });
    }
}

pub(super) fn open_view(
    access: &ReaderAccess<'_>,
    clock: &Arc<dyn MonotonicClock>,
    ending: &Arc<Stopping>,
    offline: &Arc<AtomicBool>,
    id: &ConversationId,
) -> Option<Session> {
    let conversation = id.to_string();
    let session = connect_reader(access, clock, ending, offline)
        .inspect_err(|error| {
            tracing::debug!(
                conversation,
                ?error,
                "retained Product chat connection ended"
            )
        })
        .ok()?;
    let connection = GatewayConnection::new(session);
    match connection.subscribe(id) {
        Ok(subscribed) if matches!(subscribed.first, Wait::View { .. }) => {
            connection.into_session().ok()
        }
        result => {
            tracing::debug!(conversation, error = ?result.err(), "retained Product chat subscribe ended");
            None
        }
    }
}
