use super::{LiveDocs, Slot};
use crate::application::ports::VersionRefusal;
use crate::domain::{DocId, DocRefusal};

impl LiveDocs {
    pub(super) async fn settle(&self, doc: &DocId, slot: &Slot) -> Result<(), DocRefusal> {
        let one_at_a_time = slot.settling.lock().await;
        self.settle_held(doc, slot, one_at_a_time).await
    }

    pub(super) async fn settle_held(
        &self,
        doc: &DocId,
        slot: &Slot,
        _one_at_a_time: tokio::sync::MutexGuard<'_, ()>,
    ) -> Result<(), DocRefusal> {
        loop {
            let next = slot
                .session
                .lock()
                .await
                .as_ref()
                .and_then(|session| Some((session.number(), session.next_owed()?)));
            let Some((number, mut next)) = next else {
                return Ok(());
            };
            let seq = next.seq;
            let versions = &self.ports.versions;
            let mut recorded = versions.record(doc, next.clone()).await;
            if recorded == Err(VersionRefusal::MovedOn) {
                next.base = versions.newest(doc).await?.version;
                recorded = versions.record(doc, next).await;
            }
            let version = match recorded {
                Ok(version) => Ok(version),
                Err(VersionRefusal::NoRoom(room)) => Err(room),
                Err(VersionRefusal::Gone) => {
                    self.removed(doc).await?;
                    return Err(DocRefusal::NotFound);
                }
                Err(refusal) => return Err(refusal.into()),
            };
            let mut session = slot.session.lock().await;
            let same = session
                .as_mut()
                .filter(|session| session.number() == number);
            let same = same.ok_or(DocRefusal::Ended)?;
            match version {
                Ok(version) => {
                    same.made(seq, version).await?;
                    let _nobody_listens = self.made.send(doc.clone());
                }
                Err(room) => {
                    same.capped(room).await?;
                    return Err(DocRefusal::NoRoom(room));
                }
            }
        }
    }
}
