use async_trait::async_trait;
use nessa_contract_sessions::methods::VoiceCallTool;
use nessa_contract_sessions::methods::VoiceCallToolError;
use nessa_contract_sessions::{
    limits::{
        MAX_VOICE_READ_OFFSET, MAX_VOICE_READ_PATH_CHARACTERS, MAX_VOICE_READ_QUERY_CHARACTERS,
    },
    shapes::{VoiceCallToolParams, VoiceCallToolResult, VoiceReadArguments, VoiceReadTool},
};
use nessa_conversation::application::{VoiceRead as Read, VoiceReadAnswer};
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::{ErrorCode, SharedRefusal};
use nessa_session_view::domain::ConversationId;
use nessa_session_view::view::is_interaction_key;

use super::application::{ReadNamed, ReadOutcome};
use super::{who, DecisionsUnread, VoiceArea};
use crate::door::{themselves, Shut};

type Unread = Refused<VoiceCallToolError>;

const INVALID: Unread = Refused::Shared(SharedRefusal::InvalidRequest);
const UNAVAILABLE: Unread = Refused::Shared(SharedRefusal::Unavailable);

struct Question<'a> {
    grant_live: bool,
    ask: &'a str,
    tool: VoiceReadTool,
    arguments: &'a VoiceReadArguments,
}

fn in_bounds(arguments: &VoiceReadArguments) -> bool {
    let path = arguments
        .path
        .as_ref()
        .is_none_or(|path| path.chars().count() <= MAX_VOICE_READ_PATH_CHARACTERS);
    let query = arguments.query.as_ref().is_none_or(|query| {
        !query.is_empty() && query.chars().count() <= MAX_VOICE_READ_QUERY_CHARACTERS
    });
    let offset = arguments
        .offset
        .is_none_or(|offset| offset <= MAX_VOICE_READ_OFFSET as u64);
    path && query && offset
}

fn target(tool: VoiceReadTool, arguments: &VoiceReadArguments) -> Option<&str> {
    match tool {
        VoiceReadTool::SearchFiles => arguments.query.as_deref(),
        VoiceReadTool::ReadSession | VoiceReadTool::ListChanges => None,
        VoiceReadTool::ReadChange | VoiceReadTool::ListFiles | VoiceReadTool::ReadFile => {
            Some(arguments.path.as_deref().unwrap_or_default())
        }
    }
}

fn asked(tool: VoiceReadTool, arguments: &VoiceReadArguments) -> Option<Read> {
    let path = arguments.path.clone().unwrap_or_default();
    let offset = usize::try_from(arguments.offset.unwrap_or(0)).unwrap_or(usize::MAX);
    Some(match tool {
        VoiceReadTool::ReadSession => Read::Chat { skip: offset },
        VoiceReadTool::ListChanges => Read::Changes,
        VoiceReadTool::ReadChange => Read::Change { path, offset },
        VoiceReadTool::ListFiles => Read::Files { path },
        VoiceReadTool::ReadFile => Read::File { path, offset },
        VoiceReadTool::SearchFiles => Read::Search {
            query: arguments
                .query
                .clone()
                .filter(|query| !query.trim().is_empty())?,
        },
    })
}

fn code(refused: &Unread) -> &'static str {
    match refused {
        Refused::Because(error) | Refused::Unknown(error) => error.code(),
        Refused::Shared(shared) | Refused::UnknownShared(shared) => shared.code(),
    }
}

fn unread(why: DecisionsUnread) -> Unread {
    match why {
        DecisionsUnread::NotWaiting => Refused::Because(VoiceCallToolError::DecisionNotWaiting),
        DecisionsUnread::NotFound => Refused::Because(VoiceCallToolError::SessionNotFound),
        DecisionsUnread::NotConfigured | DecisionsUnread::Unavailable => UNAVAILABLE,
    }
}

fn shut_out(shut: Shut) -> Unread {
    shut.among([
        VoiceCallToolError::SessionNotFound,
        VoiceCallToolError::SessionDeleted,
    ])
}

fn outcome(
    grant_live: bool,
    answered: &Result<(ConversationId, VoiceReadAnswer), Unread>,
) -> ReadOutcome {
    match answered {
        Ok((_, answer)) => answer
            .refused
            .map_or(ReadOutcome::Answered, ReadOutcome::Refused),
        Err(_) if !grant_live => ReadOutcome::NoGrant,
        Err(UNAVAILABLE) => ReadOutcome::Unavailable,
        Err(refused) => ReadOutcome::Refused(code(refused)),
    }
}

impl VoiceArea {
    async fn read(
        &self,
        caller: &Caller,
        question: Question<'_>,
    ) -> Result<(ConversationId, VoiceReadAnswer), Unread> {
        if !in_bounds(question.arguments) {
            return Err(INVALID);
        }
        if !question.grant_live {
            return Err(Refused::Because(VoiceCallToolError::VoiceGrantUnknown));
        }
        let what = asked(question.tool, question.arguments).ok_or(INVALID)?;
        let by = themselves(caller, caller.frame().to_owned());
        let ask = question.ask;
        let chat = self.decisions.chat_of(&by, ask).await.map_err(unread)?;
        let admitted = self.door.may_read(caller, &chat).await;
        admitted.map_err(shut_out)?;
        let answer = self.decisions.read(&by, &chat, ask, what).await;
        Ok((chat, answer.map_err(unread)?))
    }
}

#[async_trait]
impl Handle<VoiceCallTool> for VoiceArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: VoiceCallToolParams,
    ) -> Result<VoiceCallToolResult, Unread> {
        let calls = self.calls(VoiceCallToolError::NotSupported)?;
        if uuid::Uuid::parse_str(&params.grant_id).is_err() || !is_interaction_key(&params.ask_id) {
            return Err(INVALID);
        }
        let by = who(caller);
        let grant_live = calls.has_decisions_grant(&by, &params.grant_id);
        let question = Question {
            grant_live,
            ask: &params.ask_id,
            tool: params.tool,
            arguments: &params.arguments,
        };
        let answered = self.read(caller, question).await;
        let chat = answered.as_ref().ok().map(|(chat, _)| chat.to_string());
        let named = in_bounds(&params.arguments).then_some(&params.arguments);
        calls
            .record_read(
                &by,
                &params.grant_id,
                chat.as_deref(),
                &params.ask_id,
                ReadNamed {
                    tool: params.tool.as_str(),
                    target: named.and_then(|arguments| target(params.tool, arguments)),
                    offset: named.and_then(|arguments| arguments.offset),
                },
                outcome(grant_live, &answered),
            )
            .map_err(|_| Refused::Because(VoiceCallToolError::AuditUnavailable))?;
        let (_, answer) = answered?;
        Ok(VoiceCallToolResult {
            text: answer.text,
            next: answer.next,
        })
    }
}
