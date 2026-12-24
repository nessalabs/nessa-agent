use std::collections::HashMap;

use async_trait::async_trait;
use nessa_contract_work::methods::{IssueList, IssueListError, IssueRead, IssueReadError};
use nessa_contract_work::shapes::{
    IssueCursor as ToldCursor, IssueErrorCode, IssueListParams, IssueListResult, IssueReadParams,
    IssueReadResult,
};
use nessa_gateway_frame::{AdmittedAs, Caller, Handle, Refused};
use nessa_issues::application::{IssueCursor, IssueFilter, IssueRef};
use nessa_issues::domain::{EntryId, ProjectId};
use nessa_issues_wire::{cursor_from, fit, read_page, status, wire_card, wire_cursor, Malformed};
use nessa_product_values::Method;

use super::refusals::{malformed, refused, unread};
use super::{IssuesArea, Opened};

fn listed_head(board: &IssueCursor, plugin: bool, shown: impl Iterator<Item = u64>) -> IssueCursor {
    if !plugin {
        return board.clone();
    }
    IssueCursor {
        incarnation: board.incarnation.clone(),
        change_seq: shown.max().unwrap_or(0),
    }
}

impl Opened<'_> {
    pub(super) async fn shows(&self, project: &ProjectId) -> Result<bool, IssueErrorCode> {
        match self.project(project).await {
            Ok(()) => Ok(true),
            Err(IssueErrorCode::IssueNotPermitted) => Ok(false),
            Err(code) => Err(code),
        }
    }
}

#[async_trait]
impl Handle<IssueList> for IssuesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: IssueListParams,
    ) -> Result<IssueListResult, Refused<IssueListError>> {
        let named = params
            .project_id
            .as_deref()
            .map(ProjectId::new)
            .transpose()
            .map_err(|_| malformed(Malformed))?;
        let (opened, _held) = self
            .open_to_apps(IssueList::NAME, caller, params.owner.as_ref())
            .await?;
        let (project, plugin) = match caller.admitted_as() {
            AdmittedAs::App { project: own, .. } => {
                let own = own.as_deref().map(ProjectId::new).transpose();
                let own = own.map_err(|_| refused(IssueErrorCode::IssueNotPermitted))?;
                (named.or(own), true)
            }
            _ => (named, false),
        };
        match &project {
            Some(project) => opened.project(project).await.map_err(refused)?,
            None if opened.board.shared => {
                return Err(refused(IssueErrorCode::IssueNotPermitted));
            }
            None => {}
        }
        let filter = IssueFilter {
            project,
            include_closed: params.include_closed.unwrap_or(false),
            status: params.status.map(status),
        };
        let page = opened
            .issues
            .list(
                opened.board.owner.clone(),
                filter,
                params.before.as_ref().map(cursor_from),
            )
            .await
            .map_err(unread)?;
        let mut shown = HashMap::new();
        let mut cards = Vec::with_capacity(page.issues.len());
        for issue in &page.issues {
            let shows = match shown.get(&issue.project) {
                Some(shows) => *shows,
                None => {
                    let shows = opened.shows(&issue.project).await.map_err(refused)?;
                    shown.insert(&issue.project, shows);
                    shows
                }
            };
            cards.push((issue.change_seq, shows.then(|| wire_card(issue))));
        }
        let head = listed_head(&page.head, plugin, cards.iter().map(|(seq, _)| *seq));
        let mut answer = IssueListResult {
            provider_board: None,
            issues: Vec::new(),
            before: None,
            head: wire_cursor(&head),
            more: page.more,
            restarted: page.restarted.then_some(true),
        };
        let kept = fit(&answer, &cards, |(_, card)| card.as_ref());
        answer.more = page.more || kept < cards.len();
        answer.before = cards[..kept].last().map(|(seq, _)| ToldCursor {
            incarnation: page.head.incarnation.clone(),
            change_seq: *seq,
        });
        answer.issues = cards
            .into_iter()
            .take(kept)
            .filter_map(|(_, card)| card)
            .collect();
        Ok(answer)
    }
}

#[async_trait]
impl Handle<IssueRead> for IssuesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: IssueReadParams,
    ) -> Result<IssueReadResult, Refused<IssueReadError>> {
        let before = params
            .before
            .as_deref()
            .map(EntryId::new)
            .transpose()
            .map_err(|_| malformed(Malformed))?;
        let (opened, _held) = self
            .open_to_apps(IssueRead::NAME, caller, params.owner.as_ref())
            .await?;
        let id = opened.issue(&params.issue).await?.id;
        let read = opened
            .issues
            .read(opened.board.owner.clone(), IssueRef::Id(id), before)
            .await
            .map_err(unread)?;
        Ok(read_page(&read.issue, &read.entries, read.more))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_plugin_009_an_app_learns_nothing_of_issues_outside_what_it_is_shown() {
        let board = IssueCursor {
            incarnation: "i1".into(),
            change_seq: 90,
        };
        assert_eq!(listed_head(&board, false, [3, 7].into_iter()), board);
        let shown = listed_head(&board, true, [3, 7].into_iter());
        assert_eq!((shown.incarnation.as_str(), shown.change_seq), ("i1", 7));
        assert_eq!(listed_head(&board, true, std::iter::empty()).change_seq, 0);
    }
}
