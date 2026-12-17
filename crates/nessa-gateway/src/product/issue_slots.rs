//! `issue.slot` and `issue.slotCall` (#2283, P3): a provider issue's slot
//! page, and the two calls it may make. Only the board's owner reaches
//! either, under the issue policy (`board_access`): a slot page writes to the
//! provider as the owner's provider session, so no share reaches it
//! (`shared_action` names neither) and a sharee sees the plain issue.
//!
//! ```text
//! issue.slot:      issue (policy) ─▶ issue version ─▶ source version ─▶ link ─▶ offered ─▶ page + input ─▶ open an instance
//! issue.slotCall:  instance open? ─▶ issue (policy, now) ─▶ same source? ─▶ link, same grant? ─▶ offered ─▶ comment | react
//! issue.slotClose: end the instance
//! ```
//!
//! A call names the page instance that asks, never an issue: the gateway aims
//! it at that instance's issue and admits it only while the instance is open
//! on this connection (`providers::slot_pages`). A moved source or an ended
//! grant ends the instance for good, so neither a reopened page nor a grant
//! that came back admits a call from a page opened before
//! (docs/state/services/desktop/workspace/provider-slot.md).
//!
//! The answer names the issue and source versions it was read at, read
//! before the link: the content it carries is that version or newer, never
//! older, so a window that was told of a newer version asks again rather
//! than paint something stale as current
//! (docs/state/services/desktop/workspace/provider-slot-view.md).
use super::{json, Answer, Call, Refused};
use crate::installed_apps::transfer::{TransferError, Transfers};
use crate::providers::slot_pages::{OpenedPage, SlotPages};
use crate::providers::slots::{
    slot_input, CommentOutcome, ProviderSlots, ReactOutcome, ReactionTarget, SlotError, SlotName,
    SlotWriter, MAX_PAGE_BYTES,
};
use base64::Engine as _;
use nessa_issues::domain::ProjectId;
use nessa_protocol::product::generated as wire;
use nessa_timer::clock;
use std::sync::{Arc, Mutex};
use uuid::Uuid;

use wire::IssueErrorCode as Code;

/// The most bytes of a slot answer sent inline; past it, a transfer.
const INLINE_BYTES: usize = super::BUDGET;

/// Give a new connection its own slot page instances, which end with it.
pub(crate) fn attach_slot_pages(state: &mut super::ProductRouteState) {
    state.slot_pages = state
        .provider_slots
        .as_ref()
        .map(|_| Arc::new(Mutex::new(SlotPages::default())));
}

impl Call<'_> {
    pub(super) async fn slot(&self) -> Answer {
        let params: wire::IssueSlotParams = self.params()?;
        let slot = slot_name(params.slot);
        let issue = self.allowed_issue(&params.issue).await?;
        let source_version = self.source_version(&issue.project).await?;
        let none = wire::IssueSlotResult {
            issue_version: issue.version,
            source_version,
            page_id: None,
            page: None,
            transfer: None,
        };
        let Some(slots) = self.slots() else {
            return json(&none);
        };
        let Some(link) = slots
            .link(&self.owner, &issue.project, &issue.id)
            .await
            .map_err(refused)?
        else {
            return json(&none);
        };
        if !slots.offers(&link, slot).await.map_err(refused)? {
            return json(&none);
        }
        let Some(page) = slots.page(&link, slot).await.map_err(refused)? else {
            return json(&none);
        };
        // A page or an input the contract does not allow is the provider's
        // fault: the plain issue shows, as with no page.
        let Some(input) = slot_input(slot, &link) else {
            return json(&none);
        };
        if page.html.is_empty()
            || page.html.len() > MAX_PAGE_BYTES
            || !page.uri.starts_with("ui://")
        {
            return json(&none);
        }
        let page = wire::IssueSlotPage {
            uri: page.uri,
            html: page.html,
            input_json: input.to_string(),
            prefers_border: page.prefers_border,
        };
        let page_id = Uuid::new_v4().to_string();
        let opened = OpenedPage {
            owner: self.owner.clone(),
            project: issue.project.clone(),
            issue: issue.id.clone(),
            slot,
            source_version,
            grant: link.grant.clone(),
        };
        let inline = wire::IssueSlotResult {
            page_id: Some(page_id.clone()),
            page: Some(page),
            ..none
        };
        let encoded = serde_json::to_vec(&inline).map_err(|_| Refused::Unavailable)?;
        if encoded.len() <= INLINE_BYTES {
            self.pages(|pages| pages.open(page_id, opened))?;
            return json(&inline);
        }
        let page = serde_json::to_vec(&inline.page).map_err(|_| Refused::Unavailable)?;
        let held = self.hold(page)?;
        self.pages(|pages| pages.open(page_id, opened))?;
        json(&wire::IssueSlotResult {
            issue_version: inline.issue_version,
            source_version: inline.source_version,
            page_id: inline.page_id,
            page: None,
            transfer: Some(held),
        })
    }

    pub(super) async fn slot_call(&self) -> Answer {
        let params: wire::IssueSlotCallParams = self.params()?;
        let call = Asked::from_wire(params.call)?;
        let opened = self
            .pages(|pages| pages.get(&params.page).cloned())?
            .filter(|opened| opened.owner == self.owner)
            .ok_or(Refused::Code(Code::IssueSlotClosed))?;
        let issue = match self.allowed_issue(opened.issue.as_str()).await {
            Ok(issue) => issue,
            Err(refusal) => return Err(self.end_page(&params.page, refusal)),
        };
        if self.source_version(&issue.project).await? != opened.source_version {
            return Err(self.end_page(&params.page, Refused::Code(Code::IssueSlotClosed)));
        }
        let slots = self.slots().ok_or(Refused::Code(Code::IssueSlotClosed))?;
        let link = match slots.link(&self.owner, &issue.project, &issue.id).await {
            Ok(Some(link)) if link.grant == opened.grant => link,
            Ok(_) => {
                return Err(self.end_page(&params.page, Refused::Code(Code::IssueSlotClosed)))
            }
            Err(error) => return Err(self.end_page_on(&params.page, error)),
        };
        if !slots.offers(&link, opened.slot).await.map_err(refused)? {
            return Err(Refused::Code(Code::IssueSlotClosed));
        }
        let slot = opened.slot;
        let writer = SlotWriter {
            principal: self.session.context().principal_id().clone(),
            slot,
        };
        let answer = match call {
            Asked::Comment(body) => match slots.comment(&link, &writer, body).await {
                Ok(CommentOutcome::Applied { comment }) => wire::IssueSlotCallResult {
                    outcome: "applied".to_owned(),
                    comment: Some(comment),
                },
                Ok(CommentOutcome::Unknown) => wire::IssueSlotCallResult {
                    outcome: "unknown".to_owned(),
                    comment: None,
                },
                Err(error) => return Err(refused(error)),
            },
            Asked::React {
                target,
                reaction,
                on,
            } => match slots.react(&link, &writer, target, reaction, on).await {
                Ok(outcome) => wire::IssueSlotCallResult {
                    outcome: match outcome {
                        ReactOutcome::Applied => "applied",
                        ReactOutcome::Pending => "pending",
                    }
                    .to_owned(),
                    comment: None,
                },
                Err(error) => return Err(refused(error)),
            },
        };
        json(&answer)
    }

    /// One range of a slot page held as a transfer of this connection.
    pub(super) fn slot_read(&self) -> Answer {
        let params: wire::IssueSlotReadParams = self.params()?;
        let max = usize::try_from(params.max_bytes).map_err(|_| Refused::Invalid)?;
        let bytes = self.transfers(|transfers| {
            transfers.read(&params.transfer_id, params.offset, max, clock::now())
        })?;
        json(&wire::AppsTransferReadResult {
            offset: params.offset,
            data: base64::engine::general_purpose::STANDARD.encode(bytes),
        })
    }

    /// Ends a page instance of this connection; one not open changes nothing.
    pub(super) fn slot_close(&self) -> Answer {
        let params: wire::IssueSlotCloseParams = self.params()?;
        self.pages(|pages| pages.close(&params.page))?;
        json(&wire::EmptyResult {})
    }

    /// Ends `page` for good and answers `refusal`: the instance outlived its
    /// source, its grant or its access.
    fn end_page(&self, page: &str, refusal: Refused) -> Refused {
        let _ = self.pages(|pages| pages.close(page));
        refusal
    }

    /// An ended grant ends the instance; a refusal of this one call, or a
    /// provider that did not answer, leaves it open.
    fn end_page_on(&self, page: &str, error: SlotError) -> Refused {
        match error {
            SlotError::Revoked => self.end_page(page, refused(error)),
            SlotError::Denied | SlotError::Unavailable | SlotError::Store => refused(error),
        }
    }

    /// A step on this connection's open page instances. A connection without
    /// them (no provider slots composed) has none open.
    fn pages<T>(&self, step: impl FnOnce(&mut SlotPages) -> T) -> Result<T, Refused> {
        let pages = self
            .state
            .slot_pages
            .as_ref()
            .ok_or(Refused::Code(Code::IssueSlotClosed))?;
        let mut pages = pages.lock().map_err(|_| Refused::Unavailable)?;
        Ok(step(&mut pages))
    }

    fn slots(&self) -> Option<Arc<dyn ProviderSlots>> {
        self.state.provider_slots.clone()
    }

    /// The project's source version now, as `issue.readSource` names it.
    async fn source_version(&self, project: &ProjectId) -> Result<u64, Refused> {
        let Some(sources) = self.service.sources() else {
            return Ok(0);
        };
        let view = sources
            .view(self.owner.clone(), project.clone())
            .await
            .map_err(|_| Refused::Unavailable)?;
        Ok(view.row.as_ref().map_or(0, |row| row.version))
    }

    /// Hold `bytes` as a transfer of this connection, for the window to read
    /// back with `apps.transferRead`: the one owner of answers past a frame.
    fn hold(&self, bytes: Vec<u8>) -> Result<wire::AppTransfer, Refused> {
        let held = self.transfers(|transfers| transfers.hold(bytes, clock::now()))?;
        Ok(wire::AppTransfer {
            transfer_id: held.transfer_id,
            size: held.size,
            digest: held.digest,
        })
    }
}

impl Call<'_> {
    /// A step on this connection's held transfers. A connection without them
    /// (no apps composed) holds none, and a missing transfer is not found.
    fn transfers<T>(
        &self,
        step: impl FnOnce(&mut Transfers) -> Result<T, TransferError>,
    ) -> Result<T, Refused> {
        let transfers = self
            .state
            .accounts
            .app_transfers
            .as_ref()
            .ok_or(Refused::Unavailable)?;
        let mut transfers = transfers.lock().map_err(|_| Refused::Unavailable)?;
        step(&mut transfers).map_err(|error| match error {
            TransferError::NotFound => Refused::Code(Code::IssueSlotClosed),
            TransferError::Invalid => Refused::Invalid,
            TransferError::Capacity | TransferError::Mismatch | TransferError::TooLarge => {
                Refused::Unavailable
            }
        })
    }
}

/// What a page asked, held to the two shapes it may take.
enum Asked {
    Comment(String),
    React {
        target: ReactionTarget,
        reaction: String,
        on: bool,
    },
}

impl Asked {
    fn from_wire(call: wire::IssueSlotCall) -> Result<Self, Refused> {
        match (
            call.tool.as_str(),
            call.body,
            call.target,
            call.reaction,
            call.on,
        ) {
            ("provider_comment", Some(body), None, None, None) => Ok(Self::Comment(body)),
            ("provider_react", None, Some(target), Some(reaction), Some(on)) => {
                let target = match (target.kind.as_str(), target.comment) {
                    ("issue", None) => ReactionTarget::Issue,
                    ("comment", Some(comment)) => ReactionTarget::Comment(comment),
                    _ => return Err(Refused::Invalid),
                };
                Ok(Self::React {
                    target,
                    reaction,
                    on,
                })
            }
            _ => Err(Refused::Invalid),
        }
    }
}

fn refused(error: SlotError) -> Refused {
    Refused::Code(match error {
        SlotError::Unavailable => Code::IssueSourceUnreachable,
        SlotError::Revoked => Code::IssueNotFound,
        SlotError::Denied => Code::IssueNotPermitted,
        SlotError::Store => Code::IssuesUnavailable,
    })
}

fn slot_name(name: wire::IssueSlotName) -> SlotName {
    match name {
        wire::IssueSlotName::IssueDetails => SlotName::IssueDetails,
    }
}
