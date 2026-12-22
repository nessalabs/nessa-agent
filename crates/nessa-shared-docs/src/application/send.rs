use super::carrier::{Carrier, Desk, Kept, Stay};
use super::locked::{digest_of, seal, Cover};
use super::room::{empty, Ours};
use super::signal::Cursor;
use crate::domain::Then;
use nessa_account_key::application::KeySecret;
use nessa_cloud_contract::{ChangePart, LiveMessageRequest, LivePage, UploadedContent};
use nessa_cloud_sealing::CONTENT_OVERHEAD;
use nessa_docs::domain::{Author, AuthorKind, WriterId};
use nessa_shared_docs_core::waits::replace_wait_ms;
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
        if self.room()?.carry.may_make() && stay.desk.has_news {
            stay.desk.has_news = false;
            self.make(stay).await?;
        }
        if let Some(through) = self.room()?.carry.must_replace() {
            if self.waits_to_replace(stay) {
                return Ok(());
            }
            self.replace(stay, through).await?;
            self.replaced += 1;
            self.replaced_at = Some(clock::now());
            return Err(Then::AGAIN);
        }
        if stay.must_replace && self.room()?.carry.is_at_the_end() {
            let through = self.room()?.carry.place().map_or(0, |place| place.order);
            self.replace(stay, through).await?;
            return Err(Then::AGAIN);
        }
        if self.room()?.carry.must_send() {
            self.send(stay).await?;
        }
        Ok(())
    }

    async fn make(&mut self, stay: &mut Stay) -> Kept<()> {
        let text = self.text().await?;
        let have = self.room()?.mirror.state();
        let change = self.lacking(&mut stay.desk, &have).await?;
        let inspected = self.room()?.mirror.inspect(&change);
        let adds_letters = inspected.is_ok_and(|inspected| !inspected.writers.is_empty());
        if !adds_letters {
            if text == self.room()?.mirror.text() {
                return Ok(());
            }
            if !self.changes_the_mirror(&change)? {
                tracing::warn!(page = %self.shared.page, "the room and the document hold different text under the same numbers");
                self.room()?.carry.diverged();
                return Ok(());
            }
        }
        if (change.len() + CONTENT_OVERHEAD) as u64 > stay.limits.change_bytes {
            stay.must_replace = true;
            return Ok(());
        }
        let request = self.request()?;
        let room = self.room()?;
        if room.carry.made() {
            room.ours = Some(Ours { request, change });
        }
        Ok(())
    }

    fn changes_the_mirror(&mut self, change: &[u8]) -> Kept<bool> {
        let mut after = empty(&*self.ports.merge).ok_or(Then::AGAIN)?;
        let mirror = &self.room()?.mirror;
        let whole = mirror.lacking(None).map_err(|_| Then::AGAIN)?;
        after.merge(&whole).map_err(|_| Then::AGAIN)?;
        after.merge(change).map_err(|_| Then::AGAIN)?;
        Ok(after.text() != mirror.text())
    }

    async fn send(&mut self, stay: &mut Stay) -> Kept<()> {
        let entropy = self.ports.entropy.clone();
        let room = self.room()?;
        let Some(ours) = &room.ours else {
            room.carry.answered();
            return Ok(());
        };
        let part = ChangePart::Content;
        let cover = Cover::Change {
            room: &room.id,
            request: &ours.request,
            part,
        };
        let content = seal(&*entropy, stay.key.as_ref(), cover, &ours.change);
        let message = LiveMessageRequest::Change {
            request_id: ours.request.clone(),
            part,
            content: content.map_err(|_| Then::AGAIN)?,
            as_host: None,
        };
        room.carry.sent();
        stay.tell(message).await
    }

    pub(super) async fn save(&mut self, stay: &mut Stay) -> Kept<()> {
        let room = self.room()?;
        let Some(through) = room.carry.may_save() else {
            return Ok(());
        };
        let state = room.mirror.lacking(None).map_err(|_| Then::AGAIN)?;
        let Some(host) = stay.host.as_ref().filter(|host| host.connection == stay.me) else {
            return Ok(());
        };
        let as_host = host.term;
        let request_id = self.request()?;
        let content = self
            .upload(&stay.room, stay.key.as_ref(), &request_id, &state)
            .await?;
        stay.tell(LiveMessageRequest::Save {
            request_id,
            as_host,
            through,
            content,
            key: stay.key.as_ref().map(|key| key.key.clone()),
        })
        .await
    }

    async fn upload(
        &self,
        room: &str,
        key: Option<&KeySecret>,
        request: &str,
        plain: &[u8],
    ) -> Kept<UploadedContent> {
        let cover = Cover::Saved { room, request };
        let bytes = cover.seal_bytes(&*self.ports.entropy, key, plain);
        let bytes = bytes.map_err(|_| Then::AGAIN)?;
        let digest = digest_of(&bytes);
        Ok(self.ports.live.upload(room, &digest, bytes).await?)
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

    async fn replace(&mut self, stay: &mut Stay, through: u64) -> Kept<()> {
        let page = self.ports.live.page(&self.shared.page).await?;
        if page.room != stay.room {
            return Err(Then::ReadPage);
        }
        self.replace_content(&page, &mut stay.desk, through).await?;
        tracing::warn!(
            page = %self.shared.page,
            room = %stay.room,
            owner = %self.shared.owner.author.person,
            through,
            "the room's content was replaced with the document"
        );
        Ok(())
    }

    pub(super) async fn replace_content(
        &mut self,
        page: &LivePage,
        desk: &mut Desk,
        through: u64,
    ) -> Kept<LivePage> {
        let nothing = empty(&*self.ports.merge).ok_or(Then::AGAIN)?.state();
        let state = self.lacking(desk, &nothing).await?;
        let key = self.room_key(&page.room, page.key.as_ref()).await?;
        let request = self.request()?;
        let content = self
            .upload(&page.room, key.as_ref(), &request, &state)
            .await?;
        let content = super::ports::NewContent {
            request,
            revision: page.revision,
            through,
            content,
            key: key.map(|key| key.key),
        };
        let replaced = self.ports.live.replace(&page.room, &content).await?;
        if replaced.waits_for_content == Some(true) {
            return Err(Then::AGAIN);
        }
        Ok(replaced)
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
        let name = self.ports.names.name_of(by).await;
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
