use async_trait::async_trait;
use nessa_contract_work::methods::{
    IssuesGetGithub, IssuesGetGithubError, IssuesGetText, IssuesGetTextError, IssuesListChildren,
    IssuesListChildrenError,
};
use nessa_contract_work::shapes::{
    IssueChildrenCursor, IssueErrorCode, IssueGithubRefresh, IssuesGetGithubParams,
    IssuesGetGithubResult, IssuesGetTextParams, IssuesGetTextResult, IssuesListChildrenParams,
    IssuesListChildrenResult,
};
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_issues::application::{GithubReader, IssueRef, Refresh, TextField};
use nessa_issues::domain::EntryId;
use nessa_issues_wire::{bytes, fit, wire_card, Malformed};
use nessa_product_values::Method;

use super::linked;
use super::refusals::{malformed, refused, unread};
use super::IssuesArea;

fn text_field(value: &str) -> Result<TextField, Malformed> {
    Ok(match value {
        "description" => TextField::Description,
        "body" => TextField::Body,
        "from" => TextField::From,
        "to" => TextField::To,
        _ => return Err(Malformed),
    })
}

#[async_trait]
impl Handle<IssuesGetText> for IssuesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: IssuesGetTextParams,
    ) -> Result<IssuesGetTextResult, Refused<IssuesGetTextError>> {
        let entry = params
            .entry_id
            .as_deref()
            .map(EntryId::new)
            .transpose()
            .map_err(|_| malformed(Malformed))?;
        let field = params
            .field
            .as_deref()
            .map(text_field)
            .transpose()
            .map_err(malformed)?;
        let (opened, _held) = self
            .open_to_apps(IssuesGetText::NAME, caller, params.owner.as_ref())
            .await?;
        let issue = opened.issue(&params.issue_id).await?;
        let text = opened
            .issues
            .read_text(
                opened.board.owner.clone(),
                IssueRef::Id(issue.id),
                entry,
                field,
            )
            .await
            .map_err(unread)?;
        Ok(IssuesGetTextResult {
            bytes: bytes(&text),
            text,
        })
    }
}

#[async_trait]
impl Handle<IssuesListChildren> for IssuesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: IssuesListChildrenParams,
    ) -> Result<IssuesListChildrenResult, Refused<IssuesListChildrenError>> {
        let above = params
            .after
            .map_or(Ok(0), |cursor| u32::try_from(cursor.number))
            .map_err(|_| malformed(Malformed))?;
        let (opened, _held) = self
            .open_to_apps(IssuesListChildren::NAME, caller, params.owner.as_ref())
            .await?;
        let parent = opened.issue(&params.parent_issue_id).await?;
        opened.project(&parent.project).await.map_err(refused)?;
        let page = opened
            .issues
            .children(opened.board.owner.clone(), parent.project, parent.id, above)
            .await
            .map_err(unread)?
            .ok_or_else(|| refused(IssueErrorCode::IssueNotFound))?;
        let cards: Vec<_> = page.issues.iter().map(wire_card).collect();
        let mut answer = IssuesListChildrenResult {
            items: Vec::new(),
            complete: page.complete,
            next: None,
        };
        let kept = fit(&answer, &cards, |card| Some(card));
        answer.complete = page.complete && kept == cards.len();
        answer.items = cards.into_iter().take(kept).collect();
        let last = answer.items.last().map(|card| card.number);
        answer.next = last
            .filter(|_| !answer.complete)
            .map(|number| IssueChildrenCursor { number });
        Ok(answer)
    }
}

#[async_trait]
impl Handle<IssuesGetGithub> for IssuesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: IssuesGetGithubParams,
    ) -> Result<IssuesGetGithubResult, Refused<IssuesGetGithubError>> {
        let (opened, _held) = self
            .open(IssuesGetGithub::NAME, caller, params.owner.as_ref())
            .await?;
        let issue = opened.issue(&params.issue_id).await?;
        let holds_sign_in = opened.door.may_use_github(caller).await;
        let refresh = match params.refresh {
            IssueGithubRefresh::Cached => Refresh::Cached,
            IssueGithubRefresh::Now => Refresh::Now,
        };
        let read = opened
            .issues
            .read_github(
                &opened.board.owner,
                GithubReader::Person {
                    organization: caller.organization().clone(),
                    principal: caller.principal().clone(),
                },
                &issue,
                holds_sign_in,
                refresh,
            )
            .await
            .map_err(|why| refused(linked::refused(&why)))?;
        Ok(linked::result(&issue.id, &read))
    }
}
