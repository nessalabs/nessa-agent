use super::carrier::{Carrier, Desk, Saving, Stay};
use super::locked::{seal, Cover};
use super::page_side::Kept;
use super::signal::Cursor;
use crate::domain::Then;
use nessa_cloud_contract::{ChangePart, LiveMessageRequest, LivePage};
use nessa_cloud_sealing::CONTENT_OVERHEAD;
use nessa_docs::domain::{Author, AuthorKind, WriterId};
use nessa_shared_docs_core::waits::replace_wait_ms;
use nessa_sync::shared_log::application::{CarryProblem, Copy, Made, Merged, Replacement};
use nessa_sync::shared_log::domain::{Id, WhyReplace};
use nessa_timer::clock;
use std::time::Duration;

const CURSOR_PACE: Duration = Duration::from_millis(100);
const CURSORS_A_SECOND: usize = 10;
const CALM: Duration = Duration::from_secs(3_600);

impl Carrier {
    pub(super) async fn pump(&mut self, stay: &mut Stay) -> Kept<()> {
        if stay.go_on_at.is_some() {
            return Ok(());
        }
        if self.room()?.carry.is_even() && stay.desk.has_news {
            self.make(stay).await?;
        }
        let Some(why) = self.room()?.carry.must_replace() else {
            return self.send(stay).await;
        };
        let is_counted = why != WhyReplace::TooLarge;
        if is_counted && self.waits_to_replace(stay) {
            return Ok(());
        }
        self.replace(stay).await?;
        if is_counted {
            self.replaced += 1;
            self.replaced_at = Some(clock::now());
        }
        Err(Then::AGAIN)
    }

    async fn make(&mut self, stay: &mut Stay) -> Kept<()> {
        let request = self.side.request()?;
        let request = Id::new(&request).map_err(|_| Then::AGAIN)?;
        let most_bytes = usize::try_from(stay.limits.change_bytes).unwrap_or(usize::MAX);
        let most_bytes = most_bytes.saturating_sub(CONTENT_OVERHEAD);
        let made = self.read_doc(&mut stay.desk, |room, doc| {
            let carry = &mut room.ok_or(CarryProblem::Contradiction)?.carry;
            carry.make(doc, request.clone(), most_bytes)
        });
        let made = made.await?;
        stay.desk.has_news = false;
        if made == Made::MustReplace {
            tracing::warn!(page = %self.shared.page, "no change can bring the room to the document's text");
        }
        Ok(())
    }

    async fn send(&mut self, stay: &mut Stay) -> Kept<()> {
        let entropy = self.ports.entropy.clone();
        let Some((request, change)) = self.room()?.carry.send() else {
            return Ok(());
        };
        let part = ChangePart::Content;
        let cover = Cover::Change {
            room: &stay.room,
            request: request.as_str(),
            part,
        };
        let content = seal(&*entropy, stay.key.as_ref(), cover, change);
        let message = LiveMessageRequest::Change {
            request_id: request.as_str().to_owned(),
            part,
            content: content.map_err(|_| Then::AGAIN)?,
            as_host: None,
        };
        stay.tell(message).await
    }

    pub(super) fn save(&mut self, stay: &mut Stay) -> Kept<()> {
        let Some(host) = stay.host.as_ref().filter(|host| host.connection == stay.me) else {
            return Ok(());
        };
        let as_host = host.term;
        if stay
            .saving
            .as_ref()
            .is_some_and(|saving| saving.as_host == as_host)
        {
            return Ok(());
        }
        let copy = self.room()?.carry.copy();
        let copy = copy.map_err(|problem| self.start_anew(problem))?;
        let Some(Copy { through, bytes }) = copy else {
            return Ok(());
        };
        let request_id = self.side.request()?;
        let content = self
            .side
            .upload(&stay.room, stay.key.as_ref(), &request_id, &bytes)?;
        let key = stay.key.as_ref().map(|key| key.key.clone());
        let save = async move {
            Ok(LiveMessageRequest::Save {
                request_id,
                as_host,
                through,
                content: content.await?,
                key,
            })
        };
        stay.saving = Some(Saving {
            as_host,
            save: Box::pin(save),
        });
        Ok(())
    }

    fn waits_to_replace(&mut self, stay: &mut Stay) -> bool {
        let Some(last) = self.replaced_at else {
            return false;
        };
        let now = clock::now();
        if now.duration_since(last) > CALM {
            self.replaced = 0;
        }
        let due = last + Duration::from_millis(replace_wait_ms(self.replaced));
        if due > now {
            stay.go_on_at = Some(due);
        }
        due > now
    }

    async fn replace(&mut self, stay: &mut Stay) -> Kept<()> {
        let page = self.ports.live.page(&self.shared.page).await?;
        if page.room != stay.room {
            return Err(Then::ReadPage);
        }
        let replacement = self.read_doc(&mut stay.desk, |room, doc| {
            let room = room.ok_or(CarryProblem::Contradiction)?;
            room.carry.replacement(doc)
        });
        let Replacement { at, why, content } = replacement.await?.ok_or(Then::AGAIN)?;
        if page.generation != at.generation {
            return Err(Then::AGAIN);
        }
        self.side.fill(&page, at.order, &content).await?;
        tracing::warn!(
            page = %self.shared.page,
            room = %stay.room,
            owner = %self.shared.owner.author.person,
            through = at.order,
            ?why,
            "the room's content was replaced with the document"
        );
        Ok(())
    }

    pub(super) async fn fill(&mut self, page: &LivePage, desk: &mut Desk) -> Kept<LivePage> {
        let content = self.read_doc(desk, |_, doc| Ok(doc.lacking(None)?));
        let content = content.await?;
        self.side.fill(page, 0, &content).await
    }

    pub(super) async fn keep_cursor(
        &mut self,
        stay: &mut Stay,
        writer: WriterId,
        by: &Author,
        at: Option<Vec<u8>>,
    ) {
        if stay.people.len() < 2 {
            return;
        }
        let organization = &self.shared.owner.organization;
        let name = self.ports.names.name_of(organization, by).await;
        stay.cursors.insert(
            writer,
            Cursor {
                writer,
                name,
                agent: matches!(by.kind, AuthorKind::Agent { .. }),
                at,
            },
        );
        stay.cursors_at
            .get_or_insert_with(|| clock::now() + CURSOR_PACE);
    }

    pub(super) fn show_cursors(&mut self, stay: &mut Stay) {
        let a_second = usize::try_from(stay.limits.signals_per_second).unwrap_or_default();
        for _ in 0..(a_second / CURSORS_A_SECOND).max(1) {
            let Some((_, cursor)) = stay.cursors.pop_first() else {
                break;
            };
            let cover = Cover::Signal {
                room: &stay.room,
                connection: &stay.me,
            };
            let content = seal(
                &*self.ports.entropy,
                stay.key.as_ref(),
                cover,
                &cursor.write(),
            );
            if let Ok(content) = content {
                let _dropped = stay
                    .line
                    .send
                    .try_send(LiveMessageRequest::Signal { content });
            }
        }
        stay.cursors_at = (!stay.cursors.is_empty()).then(|| clock::now() + CURSOR_PACE);
    }
}
