use async_trait::async_trait;
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_issues::application::{GithubReader, IssueRef, Refresh, TextField};
use nessa_issues::domain::EntryId;
use nessa_issues_wire::{bytes, fit, wire_card, Malformed};
use nessa_product_values::Method;
use nessa_protocol::product::generated::{
    IssueChildrenCursor, IssueChildrenParams, IssueChildrenResult, IssueErrorCode,
    IssueGithubRefresh, IssueReadGithubParams, IssueReadGithubResult, IssueReadTextParams,
    IssueReadTextResult,
};
use nessa_protocol::product::methods::{
    IssueChildren, IssueChildrenError, IssueReadGithub, IssueReadGithubError, IssueReadText,
    IssueReadTextError,
};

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
impl Handle<IssueReadText> for IssuesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: IssueReadTextParams,
    ) -> Result<IssueReadTextResult, Refused<IssueReadTextError>> {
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
            .open(IssueReadText::NAME, caller, params.owner.as_ref())
            .await?;
        let issue = opened.issue(&params.issue).await?;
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
        Ok(IssueReadTextResult {
            bytes: bytes(&text),
            text,
        })
    }
}

#[async_trait]
impl Handle<IssueChildren> for IssuesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: IssueChildrenParams,
    ) -> Result<IssueChildrenResult, Refused<IssueChildrenError>> {
        let above = params
            .cursor
            .map_or(Ok(0), |cursor| u32::try_from(cursor.number))
            .map_err(|_| malformed(Malformed))?;
        let (opened, _held) = self
            .open(IssueChildren::NAME, caller, params.owner.as_ref())
            .await?;
        let parent = opened.issue(&params.issue).await?;
        opened
            .door
            .project(opened.method, caller, &opened.board, &parent.project)
            .await
            .map_err(refused)?;
        let page = opened
            .issues
            .children(opened.board.owner.clone(), parent.project, parent.id, above)
            .await
            .map_err(unread)?
            .ok_or_else(|| refused(IssueErrorCode::IssueNotFound))?;
        let cards: Vec<_> = page.issues.iter().map(wire_card).collect();
        let mut answer = IssueChildrenResult {
            issues: Vec::new(),
            complete: page.complete,
            cursor: None,
        };
        let kept = fit(&answer, &cards, |card| Some(card));
        answer.complete = page.complete && kept == cards.len();
        answer.issues = cards.into_iter().take(kept).collect();
        let last = answer.issues.last().map(|card| card.number);
        answer.cursor = last
            .filter(|_| !answer.complete)
            .map(|number| IssueChildrenCursor { number });
        Ok(answer)
    }
}

#[async_trait]
impl Handle<IssueReadGithub> for IssuesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: IssueReadGithubParams,
    ) -> Result<IssueReadGithubResult, Refused<IssueReadGithubError>> {
        let (opened, _held) = self
            .open(IssueReadGithub::NAME, caller, params.owner.as_ref())
            .await?;
        let issue = opened.issue(&params.issue).await?;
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
