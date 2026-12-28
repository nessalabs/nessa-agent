use async_trait::async_trait;
use nessa_contract_work::methods::{IssuesCreate, IssuesCreateError};
use nessa_contract_work::shapes::{Issue as ToldIssue, IssuesCreateParams, IssuesCreateResult};
use nessa_gateway_frame::{AdmittedAs, Caller, Handle, Refused};
use nessa_issues::application::CreateIssue;
use nessa_issues::domain::{Description, ProjectId, Request, Title};
use nessa_issues_wire::{external, issue_ref, labels, priority, wire_issue, Malformed};
use nessa_product_values::{Method, SharedRefusal};

use super::leads::not_started;
use super::naming::{asked_for, author};
use super::refusals::{malformed, refused, unchanged, unread};
use super::{IssuesArea, Opened};

fn asked(params: &IssuesCreateParams) -> Result<CreateIssue, Malformed> {
    if params.lead_session_id.is_some() && params.start_lead.is_some() {
        return Err(Malformed);
    }
    let description = params.description.as_deref().unwrap_or_default();
    Ok(CreateIssue {
        named: None,
        project: ProjectId::new(&params.project_id).map_err(|_| Malformed)?,
        title: Title::new(&params.title).map_err(|_| Malformed)?,
        description: Description::new(description).map_err(|_| Malformed)?,
        priority: params.priority.map(priority).unwrap_or_default(),
        labels: labels(params.labels.clone().unwrap_or_default())?,
        parent: params
            .parent_issue_id
            .as_deref()
            .map(issue_ref)
            .transpose()?,
        external: params
            .external
            .iter()
            .flatten()
            .map(external)
            .collect::<Result<_, _>>()?,
        lead: None,
    })
}

impl IssuesArea {
    async fn land(
        &self,
        opened: &Opened<'_>,
        create: CreateIssue,
    ) -> Result<ToldIssue, Refused<IssuesCreateError>> {
        let _unstopped = opened
            .door
            .unstopped(opened.caller)
            .await
            .map_err(refused)?;
        let steady = self.moves.steady().await;
        opened.project(&create.project).await.map_err(refused)?;
        let issue = opened
            .issues
            .create(
                opened.board.owner.clone(),
                author(opened.caller),
                create,
                &steady,
            )
            .await
            .map_err(unchanged)?;
        Ok(wire_issue(&issue))
    }
}

#[async_trait]
impl Handle<IssuesCreate> for IssuesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: IssuesCreateParams,
    ) -> Result<IssuesCreateResult, Refused<IssuesCreateError>> {
        let mut create = asked(&params).map_err(malformed)?;
        let (opened, _held) = self
            .open_to_apps(IssuesCreate::NAME, caller, params.owner.as_ref())
            .await?;
        opened.project(&create.project).await.map_err(refused)?;
        let request = Request {
            owner: &opened.board.owner,
            author: &author(caller),
            id: &params.request_id,
        };
        let named = request.issue(asked_for(&params)?);
        let owner = opened.board.owner.clone();
        let before = opened.issues.made_before(owner, named.clone()).await;
        if let Some(issue) = before.map_err(unread)? {
            return Ok(IssuesCreateResult {
                issue: wire_issue(&issue),
            });
        }
        let id = named.id.clone();
        create.named = Some(named);
        let plugin = matches!(caller.admitted_as(), AdmittedAs::App { .. });
        if let Some(parent) = params.parent_issue_id.as_deref().filter(|_| plugin) {
            opened.issue(parent).await?;
        }
        if let Some(thread) = &params.lead_session_id {
            let thread = opened.door.thread(caller, thread).await;
            create.lead = Some(thread.map_err(refused)?);
        }
        let Some(start) = &params.start_lead else {
            let issue = self.land(&opened, create).await?;
            return Ok(IssuesCreateResult { issue });
        };
        let thread = opened
            .door
            .start_lead(caller, &create.project, start, Some(&id))
            .await
            .map_err(not_started)?;
        create.lead = Some(thread.clone());
        match self.land(&opened, create).await {
            Ok(issue) => Ok(IssuesCreateResult { issue }),
            Err(Refused::Shared(SharedRefusal::Unavailable)) => {
                Err(Refused::UnknownShared(SharedRefusal::Unavailable))
            }
            Err(unknown @ (Refused::Unknown(_) | Refused::UnknownShared(_))) => Err(unknown),
            Err(refused) => Err(opened.without_a_lead(thread, refused).await),
        }
    }
}
