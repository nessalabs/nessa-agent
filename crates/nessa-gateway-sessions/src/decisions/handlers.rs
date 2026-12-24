use async_trait::async_trait;
use nessa_contract_sessions::methods::{
    ConversationDecisions, ConversationPauseAutoPick, DecisionExplain, DecisionForgetNote,
    DecisionHelperQueue, DecisionHelperSettings, DecisionLog, DecisionOverview, DecisionSetHelper,
    DecisionShowAnyway,
};
use nessa_contract_sessions::shapes::{
    ConversationDecisionsParams, ConversationDecisionsResult, ConversationPauseAutoPickParams,
    ConversationPauseAutoPickResult, DecisionExplainParams, DecisionExplainResult,
    DecisionForgetNoteParams, DecisionForgetNoteResult, DecisionHelperChange,
    DecisionHelperQueueParams, DecisionHelperQueueResult, DecisionHelperSettingsParams,
    DecisionHelperSettingsState, DecisionLogParams, DecisionLogResult, DecisionOverviewParams,
    DecisionOverviewResult, DecisionSetHelperParams, DecisionSetHelperResult,
    DecisionShowAnywayParams, DecisionShowAnywayResult,
};
use nessa_conversation::application::{
    AccessAction, EasyChoices, HelperSettingsChange, HelperSettingsKey,
};
use nessa_conversation::asks_wire::told_ask;
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::shapes::ConversationErrorCode;
use nessa_product_values::SharedRefusal;
use nessa_session_view::domain::ConversationId;

use super::{answers, fit, DecisionsArea, Explanation, LogPage};
use crate::door::{open, this_request};

const INVALID: Refused<ConversationErrorCode> = Refused::Shared(SharedRefusal::InvalidRequest);

fn chat_id(id: &str) -> Result<ConversationId, Refused<ConversationErrorCode>> {
    ConversationId::new(id).map_err(|_| INVALID)
}

fn helper_change(
    change: DecisionHelperChange,
) -> Result<HelperSettingsChange, Refused<ConversationErrorCode>> {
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
impl Handle<ConversationDecisions> for DecisionsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ConversationDecisionsParams,
    ) -> Result<ConversationDecisionsResult, Refused<ConversationErrorCode>> {
        let chat = open::<ConversationDecisions>(
            self.door.as_ref(),
            caller,
            &params.conversation_id,
            caller.frame(),
            AccessAction::Act,
        )
        .await?;
        let read = self.chats.asked_in(chat).await?;
        Ok(ConversationDecisionsResult {
            decisions: read.decisions.into_iter().map(answers::decision).collect(),
            complete: read.complete,
        })
    }
}

#[async_trait]
impl Handle<ConversationPauseAutoPick> for DecisionsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ConversationPauseAutoPickParams,
    ) -> Result<ConversationPauseAutoPickResult, Refused<ConversationErrorCode>> {
        let chat = open::<ConversationPauseAutoPick>(
            self.door.as_ref(),
            caller,
            &params.conversation_id,
            caller.frame(),
            AccessAction::Act,
        )
        .await?;
        let paused = self.chats.pause_pick(chat, &params.ask_id, params.paused);
        Ok(ConversationPauseAutoPickResult {
            applied: paused.await?,
        })
    }
}

#[async_trait]
impl Handle<DecisionLog> for DecisionsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: DecisionLogParams,
    ) -> Result<DecisionLogResult, Refused<ConversationErrorCode>> {
        let limit = params.limit.map(usize::try_from).transpose();
        let page = LogPage {
            project: params.project_id,
            cursor: params.cursor,
            limit: limit.map_err(|_| INVALID)?,
        };
        let read = self.history.log(this_request(caller), page).await?;
        fit::log(caller.frame(), read).map_err(Refused::Shared)
    }
}

#[async_trait]
impl Handle<DecisionOverview> for DecisionsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: DecisionOverviewParams,
    ) -> Result<DecisionOverviewResult, Refused<ConversationErrorCode>> {
        let read = self
            .history
            .overview(this_request(caller), params.project_id);
        fit::overview(caller.frame(), answers::overview(read.await?)).map_err(Refused::Shared)
    }
}

#[async_trait]
impl Handle<DecisionExplain> for DecisionsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: DecisionExplainParams,
    ) -> Result<DecisionExplainResult, Refused<ConversationErrorCode>> {
        let why = Explanation {
            chat: params.conversation_id.as_deref().map(chat_id).transpose()?,
            ask: params.ask_id,
            reason: params.reason,
        };
        let kept = self.history.explain(this_request(caller), why).await?;
        Ok(DecisionExplainResult {
            ask_id: kept.ask_id,
            reason: kept.reason,
            explained_at_ms: kept.explained_at_ms,
        })
    }
}

#[async_trait]
impl Handle<DecisionHelperSettings> for DecisionsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: DecisionHelperSettingsParams,
    ) -> Result<DecisionHelperSettingsState, Refused<ConversationErrorCode>> {
        let read = self
            .helper
            .settings(this_request(caller), params.project_id);
        Ok(answers::settings(read.await?))
    }
}

#[async_trait]
impl Handle<DecisionSetHelper> for DecisionsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: DecisionSetHelperParams,
    ) -> Result<DecisionSetHelperResult, Refused<ConversationErrorCode>> {
        let change = helper_change(params.change)?;
        let by = this_request(caller);
        let set = self
            .helper
            .set(by, params.project_id, change, params.base_rev);
        Ok(DecisionSetHelperResult {
            helper: answers::settings(set.await?),
        })
    }
}

#[async_trait]
impl Handle<DecisionHelperQueue> for DecisionsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: DecisionHelperQueueParams,
    ) -> Result<DecisionHelperQueueResult, Refused<ConversationErrorCode>> {
        let read = self.helper.queue(this_request(caller), params.project_id);
        let queue = read.await?;
        let answer = DecisionHelperQueueResult {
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
impl Handle<DecisionShowAnyway> for DecisionsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: DecisionShowAnywayParams,
    ) -> Result<DecisionShowAnywayResult, Refused<ConversationErrorCode>> {
        let chat = chat_id(&params.conversation_id)?;
        let by = this_request(caller);
        let shown = self.helper.show_anyway(by, chat, params.ask_id).await?;
        Ok(DecisionShowAnywayResult {
            ask: told_ask(shown),
        })
    }
}

#[async_trait]
impl Handle<DecisionForgetNote> for DecisionsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: DecisionForgetNoteParams,
    ) -> Result<DecisionForgetNoteResult, Refused<ConversationErrorCode>> {
        let forgot = self
            .helper
            .forget_note(this_request(caller), params.note_id);
        Ok(DecisionForgetNoteResult {
            deleted: forgot.await?,
        })
    }
}
