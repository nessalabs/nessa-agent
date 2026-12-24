use super::super::provider_slots::McpSlots;
use super::super::socket::{failure, success};
use super::{json, Answer, Call, Refused};
use crate::providers::slot_pages::{OpenedPage, SlotPages};
use crate::providers::slots::{
    fits_call, fits_page, slot_input, CommentOutcome, ProviderSlots, ReactOutcome, ReactionTarget,
    SlotError, SlotName, SlotWriter,
};
use nessa_installed_apps::transfer::{TransferError, Transfers};
use nessa_issues::domain::ProjectId;

use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};
use nessa_timer::clock;
use std::sync::{Arc, Mutex};
use uuid::Uuid;

use nessa_contract_work::shapes::IssueErrorCode as Code;

const INLINE_BYTES: usize = nessa_issues_wire::BUDGET;

pub(super) fn close_page(
    state: &super::ProductRouteState,
    frame: &RequestFrame,
) -> OutgoingMessage {
    let Ok(params) = serde_json::from_value::<nessa_contract_work::shapes::IssueSlotCloseParams>(
        frame.params.clone(),
    ) else {
        return failure(&frame.id, Code::InvalidRequest.as_str());
    };
    close(state, &params.page);
    success(&frame.id, &nessa_product_values::shapes::EmptyResult {})
}

pub(super) fn end_named_page(state: &super::ProductRouteState, frame: &RequestFrame) {
    if frame.method != "issue.slotCall" {
        return;
    }
    if let Some(page) = frame.params.get("page").and_then(serde_json::Value::as_str) {
        close(state, page);
    }
}

fn close(state: &super::ProductRouteState, page: &str) {
    if let Some(pages) = state.slot_pages.as_ref() {
        if let Ok(mut pages) = pages.lock() {
            pages.close(page);
        }
    }
}

pub(crate) fn end_slot_pages(state: &super::ProductRouteState) {
    if let Some(pages) = state.slot_pages.as_ref() {
        if let Ok(mut pages) = pages.lock() {
            pages.end();
        }
    }
}

pub(crate) fn attach_slot_pages(state: &mut super::ProductRouteState) {
    let over_mcp = state.github_provider.is_some()
        || state
            .provider_probe
            .as_ref()
            .is_some_and(|probe| probe.mcp.is_some());
    #[cfg(test)]
    let over_mcp = over_mcp || state.provider_slots.is_some();
    state.slot_pages = over_mcp.then(|| Arc::new(Mutex::new(SlotPages::default())));
}

enum Slots<'c> {
    Mcp(Box<McpSlots<'c>>),
    #[cfg(test)]
    Given(Arc<dyn ProviderSlots>),
}

impl Slots<'_> {
    fn get(&self) -> &dyn ProviderSlots {
        match self {
            Self::Mcp(slots) => slots.as_ref(),
            #[cfg(test)]
            Self::Given(slots) => slots.as_ref(),
        }
    }
}

impl Call<'_> {
    pub(super) async fn slot(&self) -> Answer {
        let params: nessa_contract_work::shapes::IssueSlotParams = self.params()?;
        let slot = slot_name(params.slot);
        let issue = self.asking.allowed_issue(&params.issue).await?;
        let source_version = self.source_version(&issue.project).await?;
        let none = nessa_contract_work::shapes::IssueSlotResult {
            issue_version: issue.version,
            source_version,
            page_id: None,
            page: None,
            transfer: None,
        };
        let Some(held) = self.slots() else {
            return json(&none);
        };
        let slots = held.get();
        let link = match slots
            .link(
                &self.asking.owner,
                &issue.project,
                &issue.id,
                source_version,
            )
            .await
        {
            Ok(Some(link)) => link,
            Ok(None) | Err(SlotError::Revoked | SlotError::Closed) => return json(&none),
            Err(error) => return Err(refused(error)),
        };
        if !slots.offers(&link, slot).await.map_err(refused)? {
            return json(&none);
        }
        let page = match slots.page(&link, slot).await {
            Ok(Some(page)) => page,
            Ok(None) | Err(SlotError::Revoked | SlotError::Closed) => return json(&none),
            Err(error) => return Err(refused(error)),
        };
        let Some(input) = slot_input(slot, &link, &page) else {
            return json(&none);
        };
        let page = nessa_contract_work::shapes::IssueSlotPage {
            uri: page.uri,
            html: page.html,
            input_json: input.to_string(),
            prefers_border: page.prefers_border,
        };
        let shaped = serde_json::to_value(&page).map_err(|_| Refused::Unavailable)?;
        if !fits_page(&shaped) {
            return json(&none);
        }
        let page_id = Uuid::new_v4().to_string();
        let opened = OpenedPage {
            owner: self.asking.owner.clone(),
            project: issue.project.clone(),
            issue: issue.id.clone(),
            slot,
            source_version,
            issue_version: issue.version,
            grant: link.grant.clone(),
            version: link.version.clone(),
        };
        let inline = nessa_contract_work::shapes::IssueSlotResult {
            page_id: Some(page_id.clone()),
            page: Some(page),
            ..none
        };
        let encoded = serde_json::to_vec(&inline).map_err(|_| Refused::Unavailable)?;
        self.pages(|pages| pages.open(page_id.clone(), opened))?
            .map_err(|_| Refused::Code(Code::IssueSlotCapacity))?;
        if encoded.len() <= INLINE_BYTES {
            return json(&inline);
        }
        let held = serde_json::to_vec(&inline.page)
            .map_err(|_| Refused::Unavailable)
            .and_then(|page| self.hold(page));
        let held = match held {
            Ok(held) => held,
            Err(refusal) => return Err(self.end_page(&page_id, refusal)),
        };
        json(&nessa_contract_work::shapes::IssueSlotResult {
            issue_version: inline.issue_version,
            source_version: inline.source_version,
            page_id: inline.page_id,
            page: None,
            transfer: Some(held),
        })
    }

    pub(super) async fn slot_call(&self) -> Answer {
        if !fits_call(&self.frame.params) {
            return Err(Refused::Invalid);
        }
        let params: nessa_contract_work::shapes::IssueSlotCallParams = self.params()?;
        let call = Asked::from_wire(params.call)?;
        let opened = self
            .pages(|pages| pages.get(&params.page).cloned())?
            .filter(|opened| opened.owner == self.asking.owner)
            .ok_or(Refused::Code(Code::IssueSlotClosed))?;
        let issue = match self.asking.allowed_issue(opened.issue.as_str()).await {
            Ok(issue) => issue,
            Err(refusal) => return Err(self.end_page(&params.page, refusal)),
        };
        if self.source_version(&issue.project).await? != opened.source_version
            || issue.version != opened.issue_version
        {
            return Err(self.end_page(&params.page, Refused::Code(Code::IssueSlotClosed)));
        }
        let held = self.slots().ok_or(Refused::Code(Code::IssueSlotClosed))?;
        let slots = held.get();
        let link = match slots
            .link(
                &self.asking.owner,
                &issue.project,
                &issue.id,
                opened.source_version,
            )
            .await
        {
            Ok(Some(link)) if link.grant == opened.grant && link.version == opened.version => link,
            Ok(_) => return Err(self.end_page(&params.page, Refused::Code(Code::IssueSlotClosed))),
            Err(error) => return Err(self.end_page_on(&params.page, error)),
        };
        let offered = slots
            .offers(&link, opened.slot)
            .await
            .map_err(|error| self.end_page_on(&params.page, error))?;
        if !offered {
            return Err(self.end_page(&params.page, Refused::Code(Code::IssueSlotClosed)));
        }
        if self.source_version(&issue.project).await? != opened.source_version {
            return Err(self.end_page(&params.page, Refused::Code(Code::IssueSlotClosed)));
        }
        let still_open = self.pages(|pages| pages.get(&params.page) == Some(&opened))?;
        if !still_open {
            return Err(Refused::Code(Code::IssueSlotClosed));
        }
        let slot = opened.slot;
        let shown = || {
            self.pages(|pages| pages.get(&params.page) == Some(&opened))
                .unwrap_or(false)
        };
        let writer = SlotWriter {
            principal: self.asking.session.context().principal_id().clone(),
            slot,
            shown: &shown,
        };
        let answer = match call {
            Asked::Comment(body) => match slots.comment(&link, &writer, body).await {
                Ok(CommentOutcome::Applied { comment }) => {
                    nessa_contract_work::shapes::IssueSlotCallResult {
                        outcome: "applied".to_owned(),
                        comment: Some(comment),
                    }
                }
                Ok(CommentOutcome::Unknown) => nessa_contract_work::shapes::IssueSlotCallResult {
                    outcome: "unknown".to_owned(),
                    comment: None,
                },
                Err(error) => return Err(self.end_page_on(&params.page, error)),
            },
            Asked::React {
                target,
                reaction,
                on,
            } => match slots.react(&link, &writer, target, reaction, on).await {
                Ok(outcome) => nessa_contract_work::shapes::IssueSlotCallResult {
                    outcome: match outcome {
                        ReactOutcome::Applied => "applied",
                        ReactOutcome::Pending => "pending",
                        ReactOutcome::Unknown => "unknown",
                    }
                    .to_owned(),
                    comment: None,
                },
                Err(error) => return Err(self.end_page_on(&params.page, error)),
            },
        };
        json(&answer)
    }

    fn end_page(&self, page: &str, refusal: Refused) -> Refused {
        let _ = self.pages(|pages| pages.close(page));
        refusal
    }

    fn end_page_on(&self, page: &str, error: SlotError) -> Refused {
        match error {
            SlotError::Revoked | SlotError::Closed => self.end_page(page, refused(error)),
            SlotError::Denied
            | SlotError::Unavailable
            | SlotError::Stale
            | SlotError::Invalid
            | SlotError::Store => refused(error),
        }
    }

    fn pages<T>(&self, step: impl FnOnce(&mut SlotPages) -> T) -> Result<T, Refused> {
        let pages = self
            .asking
            .state
            .slot_pages
            .as_ref()
            .ok_or(Refused::Code(Code::IssueSlotClosed))?;
        let mut pages = pages.lock().map_err(|_| Refused::Unavailable)?;
        Ok(step(&mut pages))
    }

    fn slots(&self) -> Option<Slots<'_>> {
        let slots = McpSlots::for_session(self.asking.state, self.asking.session, &self.frame.id)
            .map(|slots| Slots::Mcp(Box::new(slots)));
        #[cfg(test)]
        let slots = slots.or_else(|| self.asking.state.provider_slots.clone().map(Slots::Given));
        slots
    }

    async fn source_version(&self, project: &ProjectId) -> Result<u64, Refused> {
        let Some(sources) = self.asking.service.sources() else {
            return Ok(0);
        };
        let view = sources
            .view(self.asking.owner.clone(), project.clone())
            .await
            .map_err(|_| Refused::Unavailable)?;
        Ok(view.row.as_ref().map_or(0, |row| row.version))
    }

    fn hold(&self, bytes: Vec<u8>) -> Result<nessa_contract_work::shapes::AppTransfer, Refused> {
        let held = self.transfers(|transfers| transfers.hold(bytes, clock::now()))?;
        Ok(nessa_contract_work::shapes::AppTransfer {
            transfer_id: held.transfer_id,
            size: held.size,
            digest: held.digest,
        })
    }
}

impl Call<'_> {
    fn transfers<T>(
        &self,
        step: impl FnOnce(&mut Transfers) -> Result<T, TransferError>,
    ) -> Result<T, Refused> {
        let transfers = self
            .asking
            .state
            .accounts
            .app_transfers
            .as_ref()
            .ok_or(Refused::Code(Code::IssueSlotCapacity))?;
        let mut transfers = transfers.lock().map_err(|_| Refused::Unavailable)?;
        step(&mut transfers).map_err(|error| match error {
            TransferError::Capacity | TransferError::TooLarge => {
                Refused::Code(Code::IssueSlotCapacity)
            }
            TransferError::NotFound | TransferError::Invalid | TransferError::Mismatch => {
                Refused::Unavailable
            }
        })
    }
}

enum Asked {
    Comment(String),
    React {
        target: ReactionTarget,
        reaction: String,
        on: bool,
    },
}

impl Asked {
    fn from_wire(call: nessa_contract_work::shapes::IssueSlotCall) -> Result<Self, Refused> {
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
        SlotError::Stale => Code::IssueStale,
        SlotError::Closed => Code::IssueSlotClosed,
        SlotError::Invalid => return Refused::Invalid,
        SlotError::Store => Code::IssuesUnavailable,
    })
}

fn slot_name(name: nessa_contract_work::shapes::IssueSlotName) -> SlotName {
    match name {
        nessa_contract_work::shapes::IssueSlotName::IssueDetails => SlotName::IssueDetails,
    }
}
