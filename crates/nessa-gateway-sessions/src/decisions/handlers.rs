use async_trait::async_trait;
use nessa_contract_sessions::methods::{
    DecisionsDeleteHelperNote, DecisionsExplain, DecisionsGetHelper, DecisionsGetHelperQueue,
    DecisionsGetOverview, DecisionsListSettled, DecisionsSetAutoPick, DecisionsSetHelper,
    DecisionsShowAnyway, SessionsListDecisions,
};
use nessa_contract_sessions::shapes::{
    DecisionHelperChange, DecisionHelperSettingsState, DecisionsDeleteHelperNoteParams,
    DecisionsDeleteHelperNoteResult, DecisionsExplainParams, DecisionsExplainResult,
    DecisionsGetHelperParams, DecisionsGetHelperQueueParams, DecisionsGetHelperQueueResult,
    DecisionsGetOverviewParams, DecisionsGetOverviewResult, DecisionsListSettledParams,
    DecisionsListSettledResult, DecisionsSetAutoPickParams, DecisionsSetAutoPickResult,
    DecisionsSetHelperParams, DecisionsSetHelperResult, DecisionsShowAnywayParams,
    DecisionsShowAnywayResult, SessionsListDecisionsParams, SessionsListDecisionsResult,
};
use nessa_conversation::application::{
    AccessAction, EasyChoices, HelperSettingsChange, HelperSettingsKey,
};
use nessa_conversation::asks_wire::told_ask;
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::shapes::SessionErrorCode;
use nessa_product_values::SharedRefusal;
use nessa_session_view::domain::ConversationId;

use super::{answers, fit, DecisionsArea, Explanation, LogPage};
use crate::door::{open, this_request};

const INVALID: Refused<SessionErrorCode> = Refused::Shared(SharedRefusal::InvalidRequest);

fn chat_id(id: &str) -> Result<ConversationId, Refused<SessionErrorCode>> {
    ConversationId::new(id).map_err(|_| INVALID)
}

fn helper_change(
    change: DecisionHelperChange,
) -> Result<HelperSettingsChange, Refused<SessionErrorCode>> {
    let DecisionHelperChange {
        kind,
        key,
        value,
        easy_choices,
        easy_after_seconds,
        agent,
        model,
    } = change;
    match (
        kind.as_str(),
        (key.as_deref(), value),
        (easy_choices.as_deref(), easy_after_seconds),
        (agent, model),
    ) {
        ("set", (Some(key), Some(value)), (None, None), (None, None)) => {
            let key = match key {
                "screen" => HelperSettingsKey::Screen,
                "sendBack" => HelperSettingsKey::SendBack,
                "askWhy" => HelperSettingsKey::AskWhy,
                "ruleQuestions" => HelperSettingsKey::RuleQuestions,
                _ => return Err(INVALID),
            };
            Ok(HelperSettingsChange::Set { key, value })
        }
        ("setEasyChoices", (None, None), (Some(level), Some(after_seconds)), (None, None)) => {
            Ok(HelperSettingsChange::SetEasyChoices {
                level: EasyChoices::named(level).ok_or(INVALID)?,
                after_seconds: u32::try_from(after_seconds).map_err(|_| INVALID)?,
            })
        }
        ("inherit", (None, None), (None, None), (None, None)) => Ok(HelperSettingsChange::Inherit),
        ("own", (None, None), (None, None), (None, None)) => Ok(HelperSettingsChange::Own),
        ("setModel", (None, None), (None, None), (Some(agent), Some(model))) => {
            Ok(HelperSettingsChange::SetModel { agent, model })
        }
        ("clearModel", (None, None), (None, None), (None, None)) => {
            Ok(HelperSettingsChange::ClearModel)
        }
        _ => Err(INVALID),
    }
}

#[async_trait]
impl Handle<SessionsListDecisions> for DecisionsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: SessionsListDecisionsParams,
    ) -> Result<SessionsListDecisionsResult, Refused<SessionErrorCode>> {
        let chat = open::<SessionsListDecisions>(
            self.door.as_ref(),
            caller,
            &params.session_id,
            caller.frame(),
            AccessAction::Act,
        )
        .await?;
        let read = self.chats.asked_in(chat).await?;
        Ok(SessionsListDecisionsResult {
            items: read.decisions.into_iter().map(answers::decision).collect(),
            complete: read.complete,
        })
    }
}

#[async_trait]
impl Handle<DecisionsSetAutoPick> for DecisionsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: DecisionsSetAutoPickParams,
    ) -> Result<DecisionsSetAutoPickResult, Refused<SessionErrorCode>> {
        let chat = open::<DecisionsSetAutoPick>(
            self.door.as_ref(),
            caller,
            &params.session_id,
            caller.frame(),
            AccessAction::Act,
        )
        .await?;
        let paused = self.chats.pause_pick(chat, &params.ask_id, params.paused);
        Ok(DecisionsSetAutoPickResult {
            applied: paused.await?,
        })
    }
}

#[async_trait]
impl Handle<DecisionsListSettled> for DecisionsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: DecisionsListSettledParams,
    ) -> Result<DecisionsListSettledResult, Refused<SessionErrorCode>> {
        let limit = params.limit.map(usize::try_from).transpose();
        let page = LogPage {
            project: params.project_id,
            cursor: params.after,
            limit: limit.map_err(|_| INVALID)?,
        };
        let read = self.history.log(this_request(caller), page).await?;
        fit::log(caller.frame(), read).map_err(Refused::Shared)
    }
}

#[async_trait]
impl Handle<DecisionsGetOverview> for DecisionsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: DecisionsGetOverviewParams,
    ) -> Result<DecisionsGetOverviewResult, Refused<SessionErrorCode>> {
        let read = self
            .history
            .overview(this_request(caller), params.project_id);
        fit::overview(caller.frame(), answers::overview(read.await?)).map_err(Refused::Shared)
    }
}

#[async_trait]
impl Handle<DecisionsExplain> for DecisionsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: DecisionsExplainParams,
    ) -> Result<DecisionsExplainResult, Refused<SessionErrorCode>> {
        let why = Explanation {
            chat: params.session_id.as_deref().map(chat_id).transpose()?,
            ask: params.ask_id,
            reason: params.reason,
        };
        let kept = self.history.explain(this_request(caller), why).await?;
        Ok(DecisionsExplainResult {
            ask_id: kept.ask_id,
            reason: kept.reason,
            explained_at_ms: kept.explained_at_ms,
        })
    }
}

#[async_trait]
impl Handle<DecisionsGetHelper> for DecisionsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: DecisionsGetHelperParams,
    ) -> Result<DecisionHelperSettingsState, Refused<SessionErrorCode>> {
        let read = self
            .helper
            .settings(this_request(caller), params.project_id);
        Ok(answers::settings(read.await?))
    }
}

#[async_trait]
impl Handle<DecisionsSetHelper> for DecisionsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: DecisionsSetHelperParams,
    ) -> Result<DecisionsSetHelperResult, Refused<SessionErrorCode>> {
        let change = helper_change(params.change)?;
        let by = this_request(caller);
        let set = self
            .helper
            .set(by, params.project_id, change, params.if_revision);
        Ok(DecisionsSetHelperResult {
            helper: answers::settings(set.await?),
        })
    }
}

#[async_trait]
impl Handle<DecisionsGetHelperQueue> for DecisionsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: DecisionsGetHelperQueueParams,
    ) -> Result<DecisionsGetHelperQueueResult, Refused<SessionErrorCode>> {
        let read = self.helper.queue(this_request(caller), params.project_id);
        let queue = read.await?;
        let answer = DecisionsGetHelperQueueResult {
            screening: queue.screening,
            returned: queue
                .returned
                .into_iter()
                .filter_map(answers::returned)
                .collect(),
            answered: queue
                .answered
                .into_iter()
                .filter_map(answers::answered)
                .collect(),
            truncated: queue.truncated,
        };
        fit::queue(caller.frame(), answer).map_err(Refused::Shared)
    }
}

#[async_trait]
impl Handle<DecisionsShowAnyway> for DecisionsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: DecisionsShowAnywayParams,
    ) -> Result<DecisionsShowAnywayResult, Refused<SessionErrorCode>> {
        let chat = chat_id(&params.session_id)?;
        let by = this_request(caller);
        let shown = self.helper.show_anyway(by, chat, params.ask_id).await?;
        Ok(DecisionsShowAnywayResult {
            ask: told_ask(shown),
        })
    }
}

#[async_trait]
impl Handle<DecisionsDeleteHelperNote> for DecisionsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: DecisionsDeleteHelperNoteParams,
    ) -> Result<DecisionsDeleteHelperNoteResult, Refused<SessionErrorCode>> {
        let forgot = self
            .helper
            .forget_note(this_request(caller), params.note_id);
        Ok(DecisionsDeleteHelperNoteResult {
            deleted: forgot.await?,
        })
    }
}
