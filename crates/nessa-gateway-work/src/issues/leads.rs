use nessa_gateway_frame::Refused;
use nessa_issues::domain::ThreadId;

use super::refusals::{refused, unsure, Told};
use super::{LeadRefused, Opened};

pub(super) fn not_started<E: Told>(why: LeadRefused) -> Refused<E> {
    let refused = refused(why.code);
    if why.may_have_started {
        unsure(refused)
    } else {
        refused
    }
}

impl Opened<'_> {
    pub(super) async fn without_a_lead<E>(
        &self,
        thread: ThreadId,
        refused: Refused<E>,
    ) -> Refused<E> {
        let on = self.issues.thread_issues(thread.clone()).await;
        let idle = on.is_ok_and(|issues| issues.is_empty());
        if idle && self.door.abandon(self.caller, thread).await {
            refused
        } else {
            unsure(refused)
        }
    }
}
