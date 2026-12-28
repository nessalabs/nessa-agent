use async_trait::async_trait;
use nessa_contract_desk::methods::TerminalsOpen;
use nessa_contract_desk::methods::TerminalsOpenError;
use nessa_contract_desk::shapes::{TerminalsOpenParams, TerminalsOpenResult};
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::SharedRefusal;
use nessa_session_view::domain::ConversationId;

use super::refusals::not_opened;
use super::shapes::{size, summary};
use super::{blocking, NoPlace, StartsIn, TerminalsArea};
use crate::terminal::{OpenRequest, TerminalKind};

type NotOpened = Refused<TerminalsOpenError>;

const HERE: &str = "here";

#[async_trait]
impl Handle<TerminalsOpen> for TerminalsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: TerminalsOpenParams,
    ) -> Result<TerminalsOpenResult, NotOpened> {
        let unavailable = Refused::Shared(SharedRefusal::Unavailable);
        let link = self.link_of(caller).ok_or(unavailable)?;
        let size = size(params.cols, params.rows)?;
        let (starts_in, kind) = asked_for(&params)?;
        let folder = self
            .places
            .folder(caller, &params.request_id, starts_in)
            .await
            .map_err(no_place)?;
        let host = self.host.clone();
        let owner = link.owner().principal.clone();
        let by = caller.principal().as_str().to_owned();
        let opened = blocking(move || {
            let Some(folder) = host.folder(&folder) else {
                tracing::warn!(
                    principal = %link.owner().principal,
                    %by,
                    channel_id = ?params.project_id,
                    conversation_id = ?params.session_id,
                    reason = "terminal_folder_missing",
                    "terminal open refused"
                );
                return Err(Refused::Because(TerminalsOpenError::TerminalFolderMissing));
            };
            let request = OpenRequest {
                owner: link.owner().clone(),
                request_id: params.request_id,
                channel_id: params.project_id,
                conversation_id: params.session_id,
                folder,
                runs_on: HERE.into(),
                kind,
                size,
                reopen: None,
            };
            link.open(request, host.login_shell()).map_err(not_opened)
        })
        .await?;
        tracing::info!(
            terminal = %opened.id,
            principal = %owner,
            by = caller.principal().as_str(),
            runs_on = %opened.runs_on,
            run = matches!(opened.kind, TerminalKind::Run { .. }),
            "terminal opened"
        );
        Ok(TerminalsOpenResult {
            terminal: summary(&opened),
        })
    }
}

fn asked_for(params: &TerminalsOpenParams) -> Result<(StartsIn, TerminalKind), NotOpened> {
    match (&params.project_id, &params.session_id, &params.command) {
        (channel, None, None) => Ok((StartsIn::Channel(channel.clone()), TerminalKind::Shell)),
        (None, Some(conversation), Some(command))
            if !command.trim().is_empty() && !command.contains('\0') =>
        {
            let conversation = ConversationId::new(conversation).map_err(|_| unreadable())?;
            let command = command.clone();
            Ok((
                StartsIn::Conversation(conversation),
                TerminalKind::Run { command },
            ))
        }
        _ => Err(unreadable()),
    }
}

fn no_place(why: NoPlace) -> NotOpened {
    Refused::Because(match why {
        NoPlace::Unreadable => return unreadable(),
        NoPlace::ChannelNotFound => TerminalsOpenError::ProjectNotFound,
        NoPlace::ConversationNotFound => TerminalsOpenError::SessionNotFound,
        NoPlace::Unavailable => return Refused::Shared(SharedRefusal::Unavailable),
    })
}

fn unreadable() -> NotOpened {
    Refused::Shared(SharedRefusal::InvalidRequest)
}
