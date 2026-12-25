use super::issue_access::{code, Asking, Refused};
use super::provider_connection::ProviderConnection;
use super::provider_slots::McpSlots;
use crate::providers::slot_pages::{OpenedPage, SlotPages};
use crate::providers::slots::{
    fits_call, fits_page, slot_input, CommentOutcome, ProviderSlots, ReactOutcome, ReactionTarget,
    SlotError, SlotName, SlotWriter,
};
use nessa_contract_work::shapes::{
    IssueErrorCode as Code, IssueSlotCall, IssueSlotName, IssueSlotPage, IssuesCallSlotParams,
    IssuesCallSlotResult, IssuesOpenSlotResult, PluginTransfer,
};
use nessa_installed_apps::transfer::{TransferError, Transfers};
use nessa_issues::domain::{Issue, ProjectId};
use nessa_issues_wire::TrackerRefused;
use nessa_timer::clock;
use std::sync::{Arc, Mutex};
use uuid::Uuid;

const INLINE_BYTES: usize = nessa_issues_wire::BUDGET;

pub(super) struct Pages<'a> {
    pub(super) asking: Asking<'a>,
    pub(super) connection: Option<Arc<ProviderConnection>>,
    pub(super) transfers: Option<Arc<Mutex<Transfers>>>,
}

impl From<Refused> for TrackerRefused {
    fn from(refusal: Refused) -> Self {
        Self::before(code(&refusal))
    }
}

fn commented(outcome: CommentOutcome) -> IssuesCallSlotResult {
    let (outcome, comment) = match outcome {
        CommentOutcome::Applied { comment } => ("applied", Some(comment)),
        CommentOutcome::Unknown => ("unknown", None),
    };
    IssuesCallSlotResult {
        outcome: outcome.to_owned(),
        comment,
    }
}

fn reacted(outcome: ReactOutcome) -> IssuesCallSlotResult {
    let outcome = match outcome {
        ReactOutcome::Applied => "applied",
        ReactOutcome::Pending => "pending",
        ReactOutcome::Unknown => "unknown",
    };
    IssuesCallSlotResult {
        outcome: outcome.to_owned(),
        comment: None,
    }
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

impl Pages<'_> {
    pub(super) async fn open(
        &self,
        issue: &Issue,
        slot: IssueSlotName,
    ) -> Result<IssuesOpenSlotResult, TrackerRefused> {
        Ok(self.opened(issue, slot_name(slot)).await?)
    }

    async fn opened(&self, issue: &Issue, slot: SlotName) -> Result<IssuesOpenSlotResult, Refused> {
        let source_version = self.source_version(&issue.project).await?;
        let none = IssuesOpenSlotResult {
            issue_revision: issue.version,
            source_revision: source_version,
            page_id: None,
            page: None,
            transfer: None,
        };
        let Some(held) = self.slots() else {
            return Ok(none);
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
            Ok(None) | Err(SlotError::Revoked | SlotError::Closed) => return Ok(none),
            Err(error) => return Err(refused(error)),
        };
        if !slots.offers(&link, slot).await.map_err(refused)? {
            return Ok(none);
        }
        let page = match slots.page(&link, slot).await {
            Ok(Some(page)) => page,
            Ok(None) | Err(SlotError::Revoked | SlotError::Closed) => return Ok(none),
            Err(error) => return Err(refused(error)),
        };
        let Some(input) = slot_input(slot, &link, &page) else {
            return Ok(none);
        };
        let page = IssueSlotPage {
            uri: page.uri,
            html: page.html,
            input_json: input.to_string(),
            prefers_border: page.prefers_border,
        };
        let shaped = serde_json::to_value(&page).map_err(|_| Refused::Unavailable)?;
        if !fits_page(&shaped) {
            return Ok(none);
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
        let inline = IssuesOpenSlotResult {
            page_id: Some(page_id.clone()),
            page: Some(page),
            ..none
        };
        let encoded = serde_json::to_vec(&inline).map_err(|_| Refused::Unavailable)?;
        self.pages(|pages| pages.open(page_id.clone(), opened))?
            .map_err(|_| Refused::Code(Code::IssueSlotLimitReached))?;
        if encoded.len() <= INLINE_BYTES {
            return Ok(inline);
        }
        let held = serde_json::to_vec(&inline.page)
            .map_err(|_| Refused::Unavailable)
            .and_then(|page| self.hold(page));
        let held = match held {
            Ok(held) => held,
            Err(refusal) => return Err(self.end_page(&page_id, refusal)),
        };
        Ok(IssuesOpenSlotResult {
            issue_revision: inline.issue_revision,
            source_revision: inline.source_revision,
            page_id: inline.page_id,
            page: None,
            transfer: Some(held),
        })
    }

    pub(super) async fn call(
        &self,
        params: IssuesCallSlotParams,
    ) -> Result<IssuesCallSlotResult, TrackerRefused> {
        let said = serde_json::to_value(&params).ok();
        if !said.is_some_and(|said| fits_call(&said)) {
            return Err(Refused::Invalid.into());
        }
        let call = Asked::from_wire(params.call)?;
        let opened = self
            .pages(|pages| pages.get(&params.page).cloned())?
            .filter(|opened| opened.owner == self.asking.owner)
            .ok_or(Refused::Code(Code::IssueSlotClosed))?;
        let issue = match self.asking.allowed_issue(opened.issue.as_str()).await {
            Ok(issue) => issue,
            Err(refusal) => return Err(self.end_page(&params.page, refusal).into()),
        };
        if self.source_version(&issue.project).await? != opened.source_version
            || issue.version != opened.issue_version
        {
            return Err(self.closed(&params.page));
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
            Ok(_) => return Err(self.closed(&params.page)),
            Err(error) => return Err(self.end_page_on(&params.page, error).into()),
        };
        let offered = slots
            .offers(&link, opened.slot)
            .await
            .map_err(|error| self.end_page_on(&params.page, error))?;
        if !offered {
            return Err(self.closed(&params.page));
        }
        if self.source_version(&issue.project).await? != opened.source_version {
            return Err(self.closed(&params.page));
        }
        let still_open = self.pages(|pages| pages.get(&params.page) == Some(&opened))?;
        if !still_open {
            return Err(Refused::Code(Code::IssueSlotClosed).into());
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
        let written = match call {
            Asked::Comment(body) => slots.comment(&link, &writer, body).await.map(commented),
            Asked::React {
                target,
                reaction,
                on,
            } => slots
                .react(&link, &writer, target, reaction, on)
                .await
                .map(reacted),
        };
        written.map_err(|error| {
            let refusal = code(&self.end_page_on(&params.page, error));
            match error {
                SlotError::Unavailable | SlotError::Store => TrackerRefused::during(refusal),
                SlotError::Revoked
                | SlotError::Denied
                | SlotError::Stale
                | SlotError::Invalid
                | SlotError::Closed => TrackerRefused::before(refusal),
            }
        })
    }

    fn closed(&self, page: &str) -> TrackerRefused {
        self.end_page(page, Refused::Code(Code::IssueSlotClosed))
            .into()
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
        let connection = self
            .connection
            .as_ref()
            .ok_or(Refused::Code(Code::IssueSlotClosed))?;
        Ok(connection.pages(step))
    }

    fn slots(&self) -> Option<Slots<'_>> {
        let slots =
            McpSlots::for_session(self.asking.state, self.asking.session, self.asking.request)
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

    fn hold(&self, bytes: Vec<u8>) -> Result<PluginTransfer, Refused> {
        let held = self.transfers(|transfers| transfers.hold(bytes, clock::now()))?;
        Ok(PluginTransfer {
            transfer_id: held.transfer_id,
            size: held.size,
            digest: held.digest,
        })
    }
}

impl Pages<'_> {
    fn transfers<T>(
        &self,
        step: impl FnOnce(&mut Transfers) -> Result<T, TransferError>,
    ) -> Result<T, Refused> {
        let transfers = self
            .transfers
            .as_ref()
            .ok_or(Refused::Code(Code::IssueSlotLimitReached))?;
        let mut transfers = transfers.lock().map_err(|_| Refused::Unavailable)?;
        step(&mut transfers).map_err(|error| match error {
            TransferError::Capacity | TransferError::TooLarge => {
                Refused::Code(Code::IssueSlotLimitReached)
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
    fn from_wire(call: IssueSlotCall) -> Result<Self, Refused> {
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
        SlotError::Denied => Code::NotAllowed,
        SlotError::Stale => Code::RevisionMoved,
        SlotError::Closed => Code::IssueSlotClosed,
        SlotError::Invalid => return Refused::Invalid,
        SlotError::Store => Code::Unavailable,
    })
}

fn slot_name(name: IssueSlotName) -> SlotName {
    match name {
        IssueSlotName::IssueDetails => SlotName::IssueDetails,
    }
}
