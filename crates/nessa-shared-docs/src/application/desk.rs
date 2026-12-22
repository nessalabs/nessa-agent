use super::carrier::{Carrier, Desk, Kept, Stay, ANSWER_WAIT};
use crate::domain::{key_for_room, Rest, Then};
use nessa_cloud_contract::{LivePage, Mode, RoomKeyRequest};
use nessa_docs::application::{LiveEvent, Outside};
use nessa_docs::domain::{ConnectionEnd, DocRefusal};
use nessa_shared_docs_core::switch::{next_step, Page as SwitchPage, Step};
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
        let have = self.room.as_ref().map(|room| room.mirror.state());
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

    pub(super) async fn lacking(&self, desk: &mut Desk, have: &[u8]) -> Kept<Vec<u8>> {
        let docs = &self.ports.docs;
        let mut lacking = docs.lacking(&desk.live, have).await;
        if lacking == Err(DocRefusal::Ended) {
            *desk = self.sit().await?;
            lacking = docs.lacking(&desk.live, have).await;
        }
        lacking.map_err(after_doc)
    }

    pub(super) async fn text(&self) -> Kept<String> {
        let text = self.ports.docs.text(&self.shared.doc).await;
        text.map_err(after_doc)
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
            let step = next_step(SwitchPage {
                is_private: self.shared.mode == Mode::Private,
                has_key: self.has_newest_key(&page, was_read).await?,
                waits: page.waits_for_content == Some(true),
                was_read,
            });
            match step {
                Step::ReadOld => {
                    if let Some(old) = &page.moved_from {
                        desk = self.read_to_the_end(old, desk).await?;
                    }
                    was_read = true;
                }
                Step::SetKey => page = self.set_key(&page).await?,
                Step::Fill => page = self.replace_content(&page, &mut desk, 0).await?,
                Step::Open => return Ok((page, desk)),
            }
        }
    }

    async fn has_newest_key(&self, page: &LivePage, was_read: bool) -> Kept<bool> {
        let Some(key) = &page.key else {
            return Ok(false);
        };
        let wants_reading = page.waits_for_content == Some(true) && !was_read;
        if wants_reading || self.shared.mode != Mode::Private {
            return Ok(true);
        }
        let newest = self.ports.keys.key_for(&key_for_room(&page.room)).await?;
        Ok(key.key != newest.key.key || key.version >= newest.key.version)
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

    async fn set_key(&mut self, page: &LivePage) -> Kept<LivePage> {
        let key = self.ports.keys.key_for(&key_for_room(&page.room)).await?;
        let request = RoomKeyRequest {
            request_id: self.request()?,
            revision: page.revision,
            key: key.key,
        };
        let changed = self.ports.live.set_key(&page.room, &request).await?;
        if changed.key.as_ref() != Some(&request.key) {
            return Err(Then::AGAIN);
        }
        Ok(changed)
    }
}
