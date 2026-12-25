use super::carrier::{Carrier, Desk, Room, Stay, ANSWER_WAIT};
use super::page_side::Kept;
use crate::domain::{Rest, Then};
use nessa_cloud_contract::LivePage;
use nessa_docs::application::{HostedDoc, LiveEvent, Outside};
use nessa_docs::domain::{ConnectionEnd, DocRefusal};
use nessa_shared_docs_core::switch::Step;
use nessa_sync::shared_log::application::CarryProblem;
use nessa_timer::clock;

fn after_doc(refusal: DocRefusal) -> Then {
    match refusal {
        DocRefusal::NotFound | DocRefusal::NotADocument | DocRefusal::ReadOnly => {
            Then::Rest(Rest::NotAllowed)
        }
        _ => Then::AGAIN,
    }
}

impl Carrier {
    pub(super) async fn sit(&self) -> Kept<Desk> {
        let owner = self.shared.owner.clone();
        let have = self.room.as_ref().map(|room| room.carry.state());
        let joined = self
            .ports
            .docs
            .join_unseen(&self.shared.doc, owner, have.as_deref())
            .await
            .map_err(after_doc)?;
        if !joined.can_write {
            return Err(Then::Rest(Rest::NotAllowed));
        }
        Ok(Desk {
            live: joined.live,
            events: joined.events,
            has_news: true,
        })
    }

    pub(super) async fn carry_in(
        &self,
        desk: &mut Desk,
        outside: &Outside,
        change: &[u8],
    ) -> Kept<bool> {
        let docs = &self.ports.docs;
        let mut carried = docs.carry(&desk.live, outside, change).await;
        if carried == Err(DocRefusal::Ended) {
            *desk = self.sit().await?;
            carried = docs.carry(&desk.live, outside, change).await;
        }
        match carried {
            Ok(_) => Ok(true),
            Err(
                refusal @ (DocRefusal::InvalidChange
                | DocRefusal::MissingChanges
                | DocRefusal::TooLarge),
            ) => {
                tracing::warn!(page = %self.shared.page, ?refusal, "a change from outside does not fit the document");
                Ok(false)
            }
            Err(refusal) => Err(after_doc(refusal)),
        }
    }

    pub(super) async fn read_doc<T>(
        &mut self,
        desk: &mut Desk,
        mut read: impl FnMut(Option<&mut Room>, &HostedDoc) -> Result<T, CarryProblem>,
    ) -> Kept<T> {
        let docs = self.ports.docs.clone();
        let mut answer = docs
            .read_with(&desk.live, |doc| read(self.room.as_mut(), doc))
            .await;
        if matches!(answer, Err(DocRefusal::Ended)) {
            *desk = self.sit().await?;
            answer = docs
                .read_with(&desk.live, |doc| read(self.room.as_mut(), doc))
                .await;
        }
        let answer = answer.map_err(after_doc)?;
        answer.map_err(|problem| self.start_anew(problem))
    }

    pub(super) async fn local(&mut self, stay: &mut Stay, event: Option<LiveEvent>) -> Kept<()> {
        match event {
            Some(LiveEvent::Changed { .. }) => stay.desk.has_news = true,
            Some(LiveEvent::Presence {
                writer, by, data, ..
            }) => {
                self.keep_cursor(stay, writer, &by, data).await;
            }
            Some(LiveEvent::Ended(ConnectionEnd::AccessEnded | ConnectionEnd::Removed)) => {
                return Err(Then::Rest(Rest::NotAllowed));
            }
            Some(LiveEvent::Ended(_)) | None => {
                stay.desk = self.sit().await?;
            }
        }
        Ok(())
    }

    pub(super) async fn settle(
        &mut self,
        mut page: LivePage,
        mut desk: Desk,
    ) -> Kept<(LivePage, Desk)> {
        let mut was_read = false;
        loop {
            match self.side.next(&page, was_read).await? {
                Step::ReadOld => {
                    if let Some(old) = &page.moved_from {
                        desk = self.read_to_the_end(old, desk).await?;
                    }
                    was_read = true;
                }
                Step::SetKey => page = self.side.set_key(&page).await?,
                Step::Fill => page = self.fill(&page, &mut desk).await?,
                Step::Open => return Ok((page, desk)),
            }
        }
    }

    async fn read_to_the_end(&mut self, old: &str, desk: Desk) -> Kept<Desk> {
        let mut stay = self.join(old, None, None, desk).await?;
        loop {
            let message = clock::timeout(ANSWER_WAIT, stay.line.receive.recv()).await;
            match self.hear(&mut stay, message.ok().flatten()).await {
                Err(Then::Rest(Rest::NotFound)) => {
                    tracing::warn!(page = %self.shared.page, "the room before the switch is gone");
                    break;
                }
                heard => heard?,
            }
            if self.room()?.carry.is_at_the_end() {
                break;
            }
        }
        self.room = None;
        Ok(stay.desk)
    }
}
