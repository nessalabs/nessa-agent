use async_trait::async_trait;
use nessa_contract_work::methods::{
    IssuesAddComment, IssuesAddCommentError, IssuesSetExternalLink, IssuesSetExternalLinkError,
    IssuesSetHelper, IssuesSetHelperError, IssuesSetLead, IssuesSetLeadError, IssuesSetStatus,
    IssuesSetStatusError, IssuesUpdate, IssuesUpdateError,
};
use nessa_contract_work::shapes::Issue as ToldIssue;
use nessa_contract_work::shapes::{
    IssueErrorCode, IssueStartLead, IssuesAddCommentParams, IssuesAddCommentResult,
    IssuesSetExternalLinkParams, IssuesSetExternalLinkResult, IssuesSetHelperParams,
    IssuesSetHelperResult, IssuesSetLeadParams, IssuesSetLeadResult, IssuesSetStatusParams,
    IssuesSetStatusResult, IssuesUpdateParams, IssuesUpdateResult,
};
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_issues::application::{CommentFrom, IssueRef, NewComment, PersonChange};
use nessa_issues::domain::{
    CommentBody, Description, IssueEdit, PersonMove, Request, ThreadId, Title,
};
use nessa_issues_wire::{external, intent, labels, millis, priority, wire_issue, Malformed};
use nessa_product_values::Method;

use super::leads::not_started;
use super::naming::{asked_for, author};
use super::refusals::{malformed, refused, unchanged, Told};
use super::{IssuesArea, Opened};

fn wrong<E, T>(_: T) -> Refused<E> {
    malformed(Malformed)
}

impl IssuesArea {
    async fn change<E: Told>(
        &self,
        opened: &Opened<'_>,
        issue: &str,
        version: u64,
        change: PersonChange,
    ) -> Result<ToldIssue, Refused<E>> {
        let _unstopped = opened
            .door
            .unstopped(opened.caller)
            .await
            .map_err(refused)?;
        let steady = self.moves.steady().await;
        let id = opened.issue(issue).await?.id;
        let issue = opened
            .issues
            .person_change(
                opened.board.owner.clone(),
                author(opened.caller),
                IssueRef::Id(id),
                version,
                change,
                &steady,
            )
            .await
            .map_err(unchanged)?;
        Ok(wire_issue(&issue))
    }

    async fn hand_to_a_new_thread(
        &self,
        opened: &Opened<'_>,
        issue: &str,
        version: u64,
        start: &IssueStartLead,
    ) -> Result<ToldIssue, Refused<IssuesSetLeadError>> {
        let found = opened.issue(issue).await?;
        if found.version != version {
            return Err(refused(IssueErrorCode::RevisionMoved));
        }
        if found.status.is_closed() {
            return Err(refused(IssueErrorCode::IssueClosed));
        }
        let thread = opened
            .door
            .start_lead(opened.caller, &found.project, start, None)
            .await
            .map_err(not_started)?;
        let handed = PersonChange::HandTo(thread.clone());
        match self.change(opened, issue, version, handed).await {
            Ok(issue) => Ok(issue),
            Err(refused) => Err(opened.without_a_lead(thread, refused).await),
        }
    }
}

#[async_trait]
impl Handle<IssuesUpdate> for IssuesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: IssuesUpdateParams,
    ) -> Result<IssuesUpdateResult, Refused<IssuesUpdateError>> {
        let title = params.title.as_deref().map(Title::new).transpose();
        let description = params
            .description
            .as_deref()
            .map(Description::new)
            .transpose();
        let mut edit = IssueEdit {
            title: title.map_err(wrong)?,
            description: description.map_err(wrong)?,
            priority: params.priority.map(priority),
            labels: params.labels.map(labels).transpose().map_err(malformed)?,
            parent: None,
        };
        let (opened, _held) = self
            .open_to_apps(IssuesUpdate::NAME, caller, params.owner.as_ref())
            .await?;
        edit.parent = match &params.parent_issue_id {
            None => None,
            Some(None) => Some(None),
            Some(Some(parent)) => Some(Some(opened.issue(parent).await?.id)),
        };
        let change = PersonChange::Edit(edit);
        let issue = self
            .change(&opened, &params.issue_id, params.if_revision, change)
            .await?;
        Ok(IssuesUpdateResult { issue })
    }
}

#[async_trait]
impl Handle<IssuesSetStatus> for IssuesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: IssuesSetStatusParams,
    ) -> Result<IssuesSetStatusResult, Refused<IssuesSetStatusError>> {
        let to = match params.action.as_str() {
            "close" => PersonMove::Close,
            "cancel" => PersonMove::Cancel,
            "reopen" => PersonMove::Reopen,
            "park" => PersonMove::Park,
            "unpark" => PersonMove::Unpark,
            _ => return Err(malformed(Malformed)),
        };
        let (opened, _held) = self
            .open_to_apps(IssuesSetStatus::NAME, caller, params.owner.as_ref())
            .await?;
        let issue = self
            .change(
                &opened,
                &params.issue_id,
                params.if_revision,
                PersonChange::Move(to),
            )
            .await?;
        Ok(IssuesSetStatusResult { issue })
    }
}

#[async_trait]
impl Handle<IssuesSetLead> for IssuesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: IssuesSetLeadParams,
    ) -> Result<IssuesSetLeadResult, Refused<IssuesSetLeadError>> {
        if params.session_id.is_some() == params.start_lead.is_some() {
            return Err(malformed(Malformed));
        }
        let (opened, _held) = self
            .open_to_apps(IssuesSetLead::NAME, caller, params.owner.as_ref())
            .await?;
        let issue = if let Some(start) = &params.start_lead {
            self.hand_to_a_new_thread(&opened, &params.issue_id, params.if_revision, start)
                .await?
        } else {
            let change = match params.session_id.flatten() {
                Some(thread) => {
                    let thread = opened.door.thread(caller, &thread).await;
                    PersonChange::HandTo(thread.map_err(refused)?)
                }
                None => PersonChange::RemoveLead,
            };
            self.change(&opened, &params.issue_id, params.if_revision, change)
                .await?
        };
        Ok(IssuesSetLeadResult { issue })
    }
}

#[async_trait]
impl Handle<IssuesSetHelper> for IssuesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: IssuesSetHelperParams,
    ) -> Result<IssuesSetHelperResult, Refused<IssuesSetHelperError>> {
        let (opened, _held) = self
            .open_to_apps(IssuesSetHelper::NAME, caller, params.owner.as_ref())
            .await?;
        let change = if params.helping {
            let thread = opened.door.thread(caller, &params.session_id).await;
            PersonChange::AddHelper(thread.map_err(refused)?)
        } else {
            PersonChange::RemoveHelper(ThreadId::new(&params.session_id).map_err(wrong)?)
        };
        let issue = self
            .change(&opened, &params.issue_id, params.if_revision, change)
            .await?;
        Ok(IssuesSetHelperResult { issue })
    }
}

#[async_trait]
impl Handle<IssuesAddComment> for IssuesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: IssuesAddCommentParams,
    ) -> Result<IssuesAddCommentResult, Refused<IssuesAddCommentError>> {
        let body = CommentBody::new(&params.body).map_err(wrong)?;
        let (opened, _held) = self
            .open_to_apps(IssuesAddComment::NAME, caller, params.owner.as_ref())
            .await?;
        let issue = opened.issue(&params.issue_id).await?;
        let author = author(caller);
        let asked = asked_for(&(
            issue.id.as_str(),
            body.as_str(),
            params.intent.map(intent).unwrap_or_default().as_str(),
        ))?;
        let request = Request {
            owner: &opened.board.owner,
            author: &author,
            id: &params.request_id,
        };
        let comment = NewComment {
            named: Some(request.comment(asked)),
            body,
            intent: params.intent.map(intent).unwrap_or_default(),
        };
        let _unstopped = opened.door.unstopped(caller).await.map_err(refused)?;
        let from = if opened.board.shared {
            CommentFrom::Share
        } else {
            CommentFrom::Owner {
                surface: caller.credential().as_str().to_owned(),
            }
        };
        let entry = opened
            .issues
            .comment(
                opened.board.owner.clone(),
                author.clone(),
                IssueRef::Id(issue.id),
                comment,
                from,
            )
            .await
            .map_err(unchanged)?;
        Ok(IssuesAddCommentResult {
            entry_id: entry.id.as_str().to_owned(),
            issue_id: entry.issue.as_str().to_owned(),
            at_ms: millis(entry.at),
        })
    }
}

#[async_trait]
impl Handle<IssuesSetExternalLink> for IssuesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: IssuesSetExternalLinkParams,
    ) -> Result<IssuesSetExternalLinkResult, Refused<IssuesSetExternalLinkError>> {
        let link = external(&params.external).map_err(malformed)?;
        let change = if params.linked {
            PersonChange::Link(link)
        } else {
            PersonChange::Unlink(link)
        };
        let (opened, _held) = self
            .open_to_apps(IssuesSetExternalLink::NAME, caller, params.owner.as_ref())
            .await?;
        let issue = self
            .change(&opened, &params.issue_id, params.if_revision, change)
            .await?;
        Ok(IssuesSetExternalLinkResult { issue })
    }
}
