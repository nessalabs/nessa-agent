use async_trait::async_trait;
use nessa_contract_work::methods::{IssueCreate, IssueCreateError};
use nessa_contract_work::shapes::{Issue as ToldIssue, IssueCreateParams, IssueCreateResult};
use nessa_gateway_frame::{AdmittedAs, Caller, Handle, Refused};
use nessa_issues::application::CreateIssue;
use nessa_issues::domain::{Actor, Description, ProjectId, Title};
use nessa_issues_wire::{external, issue_ref, labels, priority, wire_issue, Malformed};
use nessa_product_values::Method;

use super::refusals::{malformed, refused, unchanged, unsure};
use super::{IssuesArea, Opened};

fn author(caller: &Caller) -> Actor {
    match caller.admitted_as() {
        AdmittedAs::App { app, person, .. } => Actor::App {
            app: app.clone(),
            person: person.clone(),
        },
        AdmittedAs::Owner
        | AdmittedAs::Grant { .. }
        | AdmittedAs::Share { .. }
        | AdmittedAs::Visitor { .. } => Actor::Person(caller.principal().clone()),
    }
}

fn asked(params: &IssueCreateParams) -> Result<CreateIssue, Malformed> {
    if params.lead_thread_id.is_some() && params.start_lead.is_some() {
        return Err(Malformed);
    }
    let description = params.description.as_deref().unwrap_or_default();
    Ok(CreateIssue {
        project: ProjectId::new(&params.project_id).map_err(|_| Malformed)?,
        title: Title::new(&params.title).map_err(|_| Malformed)?,
        description: Description::new(description).map_err(|_| Malformed)?,
        priority: params.priority.map(priority).unwrap_or_default(),
        labels: labels(params.labels.clone().unwrap_or_default())?,
        parent: params.parent.as_deref().map(issue_ref).transpose()?,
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
    ) -> Result<ToldIssue, Refused<IssueCreateError>> {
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
impl Handle<IssueCreate> for IssuesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: IssueCreateParams,
    ) -> Result<IssueCreateResult, Refused<IssueCreateError>> {
        let mut create = asked(&params).map_err(malformed)?;
        let (opened, _held) = self
            .open_to_apps(IssueCreate::NAME, caller, params.owner.as_ref())
            .await?;
        opened.project(&create.project).await.map_err(refused)?;
        let plugin = matches!(caller.admitted_as(), AdmittedAs::App { .. });
        if let Some(parent) = params.parent.as_deref().filter(|_| plugin) {
            opened.issue(parent).await?;
        }
        if let Some(thread) = &params.lead_thread_id {
            let thread = opened.door.thread(caller, thread).await;
            create.lead = Some(thread.map_err(refused)?);
        }
        let Some(start) = &params.start_lead else {
            let issue = self.land(&opened, create).await?;
            return Ok(IssueCreateResult { issue });
        };
        let thread = opened
            .door
            .start_lead(caller, &create.project, start)
            .await
            .map_err(|why| {
                let refused = refused(why.code);
                if why.may_have_started {
                    unsure(refused)
                } else {
                    refused
                }
            })?;
        create.lead = Some(thread.clone());
        match self.land(&opened, create).await {
            Ok(issue) => Ok(IssueCreateResult { issue }),
            Err(refused) => {
                opened.door.abandon(caller, thread).await;
                Err(if plugin { unsure(refused) } else { refused })
            }
        }
    }
}
