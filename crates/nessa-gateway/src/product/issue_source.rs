use super::state::ProductRouteState;
use nessa_auth::domain::Owner;
use nessa_issues::application::{SourceError, SourceKind, SourceRefused};
use nessa_issues::domain::ProjectId;
use nessa_issues_wire::{repository, source_view};

pub(super) enum CreateRefused {
    Invalid,
    Source(nessa_product_values::shapes::ChannelErrorCode),
    Channel(crate::conversation::application::ChannelError),
}

pub(super) async fn create_channel(
    state: &ProductRouteState,
    caller: crate::conversation::application::ConversationCaller,
    owner: Owner,
    request_id: String,
    request: crate::conversation::domain::ChannelRequest,
    issues: Option<&nessa_product_values::shapes::IssueSource>,
) -> Result<
    (
        crate::conversation::domain::Channel,
        Option<nessa_product_values::shapes::IssueSourceView>,
    ),
    CreateRefused,
> {
    use crate::conversation::application::ConversationService;
    use nessa_product_values::shapes::ChannelErrorCode as Code;
    let conversations = state
        .conversation
        .service
        .as_ref()
        .ok_or(CreateRefused::Source(Code::ConversationsNotConfigured))?;
    let repository = issues
        .map(repository)
        .transpose()
        .map_err(|_| CreateRefused::Invalid)?
        .flatten();
    let sources = state
        .issues
        .as_ref()
        .and_then(|service| service.sources().cloned());
    let id = ConversationService::channel_id(&owner, &request_id);
    let project = ProjectId::new(id.as_str()).map_err(|_| CreateRefused::Invalid)?;
    let _making = match &sources {
        Some(sources) => Some(sources.making(owner.clone(), project.clone()).await),
        None => None,
    };
    let retry = conversations
        .channel_by_request(&owner, &request_id)
        .await
        .map_err(CreateRefused::Channel)?
        .is_some();
    let pending = match (&repository, retry) {
        (Some(repository), false) => {
            let sources = sources
                .as_ref()
                .ok_or(CreateRefused::Source(Code::ChannelIssuesSourceUnreachable))?;
            let view = sources
                .put_pending(owner.clone(), project.clone(), repository)
                .await
                .map_err(|refusal| CreateRefused::Source(channel_code(refusal)))?;
            Some(view.kind)
        }
        _ => None,
    };
    let channel = match conversations
        .create_channel(caller, owner.clone(), request_id, request)
        .await
    {
        Ok(channel) => channel,
        Err(error) => {
            if pending.is_some() {
                if let Some(sources) = &sources {
                    let _ = sources.drop_pending(owner, project).await;
                }
            }
            return Err(CreateRefused::Channel(error));
        }
    };
    let view = match (&sources, pending) {
        (Some(sources), Some(kind)) => sources.arm_made(owner, project, kind).await.ok(),
        (Some(sources), None) => sources.view(owner, project).await.ok(),
        (None, _) => None,
    };
    let view = view.filter(|view| !matches!(view.kind, SourceKind::Nessa));
    Ok((channel, view.as_ref().map(source_view)))
}

fn channel_code(refusal: SourceRefused) -> nessa_product_values::shapes::ChannelErrorCode {
    use nessa_product_values::shapes::ChannelErrorCode as Code;
    match refusal {
        SourceRefused::Source(SourceError::NotFound) => Code::ChannelIssuesSourceNotFound,
        SourceRefused::Source(SourceError::NotConnected) => Code::ChannelIssuesSourceNotConnected,
        SourceRefused::Source(SourceError::Unauthorized) => Code::ChannelIssuesSourceUnauthorized,
        SourceRefused::Source(SourceError::Unreachable | SourceError::RateLimited) => {
            Code::ChannelIssuesSourceUnreachable
        }
        SourceRefused::NotExternal
        | SourceRefused::Pending
        | SourceRefused::Stale
        | SourceRefused::Unavailable => Code::ChannelStorageUnavailable,
    }
}

#[cfg(test)]
#[path = "../../tests/product/issue_source.rs"]
mod tests;
