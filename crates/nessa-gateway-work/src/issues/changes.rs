use async_trait::async_trait;
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_issues::application::{CommentFrom, IssueRef, PersonChange};
use nessa_issues::domain::{
    Actor, CommentBody, Description, IssueEdit, IssueId, PersonMove, ThreadId, Title,
};
use nessa_issues_wire::{
    external, intent, issue_ref, labels, millis, priority, wire_issue, Malformed,
};
use nessa_product_values::Method;
use nessa_protocol::product::generated::Issue as ToldIssue;
use nessa_protocol::product::generated::{
    IssueCommentParams, IssueCommentResult, IssueErrorCode, IssueHandOffParams, IssueHandOffResult,
    IssueLinkExternalParams, IssueLinkExternalResult, IssueSetHelperParams, IssueSetHelperResult,
    IssueSetStatusParams, IssueSetStatusResult, IssueStartLead, IssueUpdateParams,
    IssueUpdateResult,
};
use nessa_protocol::product::methods::{
    IssueComment, IssueCommentError, IssueHandOff, IssueHandOffError, IssueLinkExternal,
    IssueLinkExternalError, IssueSetHelper, IssueSetHelperError, IssueSetStatus,
    IssueSetStatusError, IssueUpdate, IssueUpdateError,
};

use super::refusals::{malformed, refused, unchanged, unread, Told};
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
        let steady = self.moves.steady().await;
        let id = opened.issue(issue).await?.id;
        let issue = opened
            .issues
            .person_change(
                opened.board.owner.clone(),
                Actor::Person(opened.caller.principal().clone()),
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
    ) -> Result<ToldIssue, Refused<IssueHandOffError>> {
        let found = opened.issue(issue).await?;
        if found.version != version {
            return Err(refused(IssueErrorCode::IssueStale));
        }
        if found.status.is_closed() {
            return Err(refused(IssueErrorCode::IssueClosed));
        }
        let thread = opened
            .door
            .start_lead(opened.caller, &found.project, start)
            .await
            .map_err(|why| match refused(why.code) {
                Refused::Because(error) if why.may_have_started => Refused::Unknown(error),
                refused => refused,
            })?;
        let answer = self
            .change(opened, issue, version, PersonChange::HandTo(thread.clone()))
            .await;
        if answer.is_err() && !self.leads(opened, &found.id, &thread).await {
            opened.door.abandon(opened.caller, thread).await;
        }
        answer
    }

    async fn leads(&self, opened: &Opened<'_>, issue: &IssueId, thread: &ThreadId) -> bool {
        let owner = opened.board.owner.clone();
        let stored = opened
            .issues
            .issue(owner, IssueRef::Id(issue.clone()))
            .await;
        stored.is_ok_and(|issue| issue.lead.is_some_and(|lead| lead.thread == *thread))
    }
}

#[async_trait]
impl Handle<IssueUpdate> for IssuesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: IssueUpdateParams,
    ) -> Result<IssueUpdateResult, Refused<IssueUpdateError>> {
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
        let parent = params
            .parent
            .map(|parent| parent.as_deref().map(issue_ref).transpose())
            .transpose()
            .map_err(malformed)?;
        let (opened, _held) = self
            .open(IssueUpdate::NAME, caller, params.owner.as_ref())
            .await?;
        edit.parent = match parent {
            None => None,
            Some(None) => Some(None),
            Some(Some(IssueRef::Id(id))) => Some(Some(id)),
            Some(Some(number)) => {
                let owner = opened.board.owner.clone();
                let parent = opened.issues.issue(owner, number).await.map_err(unread)?;
                Some(Some(parent.id))
            }
        };
        let change = PersonChange::Edit(edit);
        let issue = self
            .change(&opened, &params.issue, params.version, change)
            .await?;
        Ok(IssueUpdateResult { issue })
    }
}

#[async_trait]
impl Handle<IssueSetStatus> for IssuesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: IssueSetStatusParams,
    ) -> Result<IssueSetStatusResult, Refused<IssueSetStatusError>> {
        let to = match params.action.as_str() {
            "close" => PersonMove::Close,
            "cancel" => PersonMove::Cancel,
            "reopen" => PersonMove::Reopen,
            "park" => PersonMove::Park,
            "unpark" => PersonMove::Unpark,
            _ => return Err(malformed(Malformed)),
        };
        let (opened, _held) = self
            .open(IssueSetStatus::NAME, caller, params.owner.as_ref())
            .await?;
        let issue = self
            .change(
                &opened,
                &params.issue,
                params.version,
                PersonChange::Move(to),
            )
            .await?;
        Ok(IssueSetStatusResult { issue })
    }
}

#[async_trait]
impl Handle<IssueHandOff> for IssuesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: IssueHandOffParams,
    ) -> Result<IssueHandOffResult, Refused<IssueHandOffError>> {
        if params.thread_id.is_some() == params.start_lead.is_some() {
            return Err(malformed(Malformed));
        }
        let (opened, _held) = self
            .open(IssueHandOff::NAME, caller, params.owner.as_ref())
            .await?;
        let issue = if let Some(start) = &params.start_lead {
            self.hand_to_a_new_thread(&opened, &params.issue, params.version, start)
                .await?
        } else {
            let change = match params.thread_id.flatten() {
                Some(thread) => {
                    let thread = opened.door.thread(caller, &thread).await;
                    PersonChange::HandTo(thread.map_err(refused)?)
                }
                None => PersonChange::RemoveLead,
            };
            self.change(&opened, &params.issue, params.version, change)
                .await?
        };
        Ok(IssueHandOffResult { issue })
    }
}

#[async_trait]
impl Handle<IssueSetHelper> for IssuesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: IssueSetHelperParams,
    ) -> Result<IssueSetHelperResult, Refused<IssueSetHelperError>> {
        let (opened, _held) = self
            .open(IssueSetHelper::NAME, caller, params.owner.as_ref())
            .await?;
        let change = if params.helping {
            let thread = opened.door.thread(caller, &params.thread_id).await;
            PersonChange::AddHelper(thread.map_err(refused)?)
        } else {
            PersonChange::RemoveHelper(ThreadId::new(&params.thread_id).map_err(wrong)?)
        };
        let issue = self
            .change(&opened, &params.issue, params.version, change)
            .await?;
        Ok(IssueSetHelperResult { issue })
    }
}

#[async_trait]
impl Handle<IssueComment> for IssuesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: IssueCommentParams,
    ) -> Result<IssueCommentResult, Refused<IssueCommentError>> {
        let body = CommentBody::new(&params.body).map_err(wrong)?;
        let (opened, _held) = self
            .open(IssueComment::NAME, caller, params.owner.as_ref())
            .await?;
        let issue = opened.issue(&params.issue).await?;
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
                Actor::Person(caller.principal().clone()),
                IssueRef::Id(issue.id),
                body,
                params.intent.map(intent).unwrap_or_default(),
                from,
            )
            .await
            .map_err(unchanged)?;
        Ok(IssueCommentResult {
            entry_id: entry.id.as_str().to_owned(),
            issue_id: entry.issue.as_str().to_owned(),
            at: millis(entry.at),
        })
    }
}

#[async_trait]
impl Handle<IssueLinkExternal> for IssuesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: IssueLinkExternalParams,
    ) -> Result<IssueLinkExternalResult, Refused<IssueLinkExternalError>> {
        let link = external(&params.external).map_err(malformed)?;
        let change = if params.linked {
            PersonChange::Link(link)
        } else {
            PersonChange::Unlink(link)
        };
        let (opened, _held) = self
            .open(IssueLinkExternal::NAME, caller, params.owner.as_ref())
            .await?;
        let issue = self
            .change(&opened, &params.issue, params.version, change)
            .await?;
        Ok(IssueLinkExternalResult { issue })
    }
}
