use super::{
    aways::{Aways, Turn},
    heard::{Heard, Message, Page, View},
    steps::Hand,
    SignIn, Told,
};
use crate::domain::{AwayError, FarSession};
use base64::{engine::general_purpose::STANDARD, Engine};
use nessa_agent_domain::agent_execution::executions::{ExecutionOutcome, MessageChunk};
use nessa_agent_ports::agent_execution::executions::ExecutionUpdate;
use nessa_contract_sessions::shapes::ConversationMessageStatus as Status;
use nessa_timer::clock;
use serde::{de::DeserializeOwned, Deserialize};
use serde_json::{json, Value};
use std::collections::HashSet;
use tokio::sync::watch;

const CALLS: u32 = 12;
const RANGE: u64 = 16 * 1024;
const PAGES: usize = 64;
const SETTLE_READS: u32 = 120;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Range {
    total_bytes: u64,
    data: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Review {
    execution_id: String,
    permission_id: String,
    title: String,
    options: Vec<Choice>,
}

#[derive(Deserialize)]
struct Choice {
    id: String,
    effect: String,
    #[serde(default)]
    remembers: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Question {
    execution_id: String,
    question_id: String,
    message: String,
}

fn read<T: DeserializeOwned>(value: Value) -> Result<T, AwayError> {
    serde_json::from_value(value).map_err(|error| AwayError::Unreadable(error.to_string()))
}

async fn asked_to_stop(stop: &mut watch::Receiver<bool>) {
    if stop.wait_for(|stop| *stop).await.is_err() {
        std::future::pending::<()>().await;
    }
}

fn read_params(conversation: &str) -> Value {
    json!({ "conversationId": conversation })
}

fn ended(message: &Message) -> Option<Result<ExecutionOutcome, AwayError>> {
    match message.status {
        Status::Queued | Status::Running => None,
        Status::Completed | Status::Injected => Some(Ok(ExecutionOutcome::Completed)),
        Status::Cancelled => Some(Ok(ExecutionOutcome::Cancelled)),
        Status::Failed | Status::Unresolved => Some(Err(AwayError::TurnFailed(
            message
                .error
                .clone()
                .unwrap_or_else(|| "the turn failed on the other machine".into()),
        ))),
    }
}

impl SignIn {
    fn id(&self) -> Option<String> {
        match self {
            Self::ItsOwn => None,
            Self::Lent { id, .. } => Some(id.clone()),
        }
    }

    fn hide_in(&self, answer: Result<Value, AwayError>) -> Result<Value, AwayError> {
        let Self::Lent { key, .. } = self else {
            return answer;
        };
        match answer {
            Ok(mut answer) => {
                key.hide_in(&mut answer);
                Ok(answer)
            }
            Err(error) => Err(error.with_words(|words| key.hidden(words))),
        }
    }
}

impl Aways {
    async fn ask(&self, hand: &mut Hand, method: &str, params: Value) -> Result<Value, AwayError> {
        let mut calls = 0;
        loop {
            let answer = match self.reach(hand).await {
                Ok(far) => far.call(method, params.clone()).await,
                Err(error) => Err(error),
            };
            let answer = hand.sign_in.hide_in(answer);
            match answer {
                Err(AwayError::Lost(why)) if calls < CALLS => {
                    calls += 1;
                    hand.reached = None;
                    tracing::warn!(why, method, "the other machine's gateway is asked again");
                    clock::sleep(self.settings.try_again).await;
                }
                Err(AwayError::NoSession) => {
                    hand.record.far = None;
                    self.records.save(&hand.record)?;
                    return Err(AwayError::NoSession);
                }
                answer => return answer,
            }
        }
    }

    async fn lend(&self, hand: &mut Hand, agent: &str) -> Result<(), AwayError> {
        let ask = hand.asks_for(agent);
        hand.sign_in = self.sign_ins.take(&ask).await?;
        let SignIn::Lent { key, .. } = &hand.sign_in else {
            return Ok(());
        };
        let lent = json!({
            "requestId": uuid::Uuid::new_v4().to_string(),
            "agent": agent,
            "key": key.expose(),
        });
        let ended = self.ask(hand, "awayKey.lend", lent).await;
        let word = ended.as_ref().map(|_| ()).map_err(AwayError::word);
        let kept = self.sign_ins.lent(&ask, word).await;
        ended.and(kept)
    }

    async fn session_there(
        &self,
        hand: &mut Hand,
        turn: &Turn,
    ) -> Result<(String, bool), AwayError> {
        let key = hand.sign_in.id();
        let other_key = |hand: &Hand| hand.record.far.as_ref().is_some_and(|far| far.key != key);
        let earlier = hand.record.running.as_ref();
        if earlier.is_some_and(|earlier| *earlier != turn.execution) || other_key(hand) {
            self.settled_there(hand).await?;
        }
        if other_key(hand) {
            hand.record.far = None;
        }
        if let Some(far) = hand.record.far.clone().filter(|far| far.open) {
            self.set_as_here(hand, turn, &far).await?;
            let starts_over = hand.record.starts_over(&far.conversation);
            return Ok((far.conversation, starts_over));
        }
        let conversation = match &hand.record.far {
            Some(far) if far.mode == turn.mode && far.model == turn.model => {
                far.conversation.clone()
            }
            _ => uuid::Uuid::new_v4().to_string(),
        };
        hand.record.far = Some(FarSession {
            conversation: conversation.clone(),
            open: false,
            model: turn.model.clone(),
            mode: turn.mode.clone(),
            key: key.clone(),
        });
        self.records.save(&hand.record)?;
        let home = self.reach(hand).await?.home().await?;
        let root = std::path::Path::new(&home)
            .join(hand.record.far_root())
            .join(&hand.record.within);
        let made = self
            .ask(
                hand,
                "channel.create",
                json!({
                    "requestId": conversation,
                    "name": hand.record.branch,
                    "folder": root,
                    "agent": turn.agent,
                    "model": turn.model,
                    "approvalMode": turn.mode,
                }),
            )
            .await?;
        let channel = made["channel"]["channelId"]
            .as_str()
            .ok_or_else(|| AwayError::Unreadable("its project has no id".into()))?
            .to_owned();
        self.ask(
            hand,
            "conversation.create",
            json!({
                "conversationId": conversation,
                "requestId": conversation,
                "agent": turn.agent,
                "model": turn.model,
                "approvalMode": turn.mode,
                "channelId": channel,
            }),
        )
        .await?;
        hand.record.far = Some(FarSession {
            conversation: conversation.clone(),
            open: true,
            model: turn.model.clone(),
            mode: turn.mode.clone(),
            key,
        });
        self.records.save(&hand.record)?;
        let starts_over = hand.record.starts_over(&conversation);
        Ok((conversation, starts_over))
    }

    async fn set_as_here(
        &self,
        hand: &mut Hand,
        turn: &Turn,
        far: &FarSession,
    ) -> Result<(), AwayError> {
        if far.mode != turn.mode {
            self.far_is(hand, |far| far.mode.clear())?;
            self.ask(
                hand,
                "conversation.setApprovalMode",
                json!({
                    "conversationId": far.conversation,
                    "requestId": format!("mode-{}", turn.execution),
                    "mode": turn.mode,
                }),
            )
            .await?;
            self.far_is(hand, |far| far.mode.clone_from(&turn.mode))?;
        }
        if far.model != turn.model {
            self.far_is(hand, |far| far.model.clear())?;
            self.ask(
                hand,
                "conversation.setModel",
                json!({
                    "conversationId": far.conversation,
                    "requestId": format!("model-{}", turn.execution),
                    "agent": turn.agent,
                    "model": turn.model,
                }),
            )
            .await?;
            self.far_is(hand, |far| far.model.clone_from(&turn.model))?;
        }
        Ok(())
    }

    fn far_is(
        &self,
        hand: &mut Hand,
        change: impl FnOnce(&mut FarSession),
    ) -> Result<(), AwayError> {
        hand.record.far.as_mut().map(change);
        self.records.save(&hand.record)
    }

    pub(super) async fn run_there(
        &self,
        hand: &mut Hand,
        turn: &Turn,
        told: &dyn Told,
        stop: &mut watch::Receiver<bool>,
    ) -> Result<ExecutionOutcome, AwayError> {
        self.lend(hand, &turn.agent).await?;
        let (conversation, starts_over) = tokio::select! {
            biased;
            () = asked_to_stop(stop) => return Ok(ExecutionOutcome::Cancelled),
            session = self.session_there(hand, turn) => session?,
        };
        let text = if starts_over {
            format!(
                "(You go on with a thread in a new session. Its earlier messages aren't here, but its files are, on the branch {}.)\n\n{}",
                hand.record.branch, turn.text
            )
        } else {
            turn.text.clone()
        };
        hand.record.running = Some(turn.execution.clone());
        self.records.save(&hand.record)?;
        self.ask(
            hand,
            "conversation.send",
            json!({
                "conversationId": conversation,
                "requestId": turn.execution,
                "executionId": turn.execution,
                "text": text,
                "attachments": [],
                "files": [],
            }),
        )
        .await?;
        hand.record.spoken_in = Some(conversation.clone());
        self.records.save(&hand.record)?;
        let mut heard = Heard::default();
        let mut declined = HashSet::new();
        let mut stopping = false;
        loop {
            if *stop.borrow_and_update() && !stopping {
                self.stop_there(hand, &conversation, &turn.execution)
                    .await?;
                stopping = true;
            }
            let view = self
                .ask(hand, "conversation.read", read_params(&conversation))
                .await?;
            let view: View = read(view)?;
            if let Some(message) = view.message(&turn.execution) {
                let earlier = self
                    .missed(hand, turn, &conversation, message, &heard)
                    .await?;
                for update in heard.fresh(earlier, message, &view.tools) {
                    told.tell(update);
                }
                if let Some(outcome) = ended(message) {
                    hand.record.running = None;
                    self.records.save(&hand.record)?;
                    return outcome;
                }
            }
            self.decline(hand, &conversation, &view, told, &mut declined)
                .await?;
            tokio::select! {
                () = clock::sleep(self.settings.read_every) => {}
                _ = stop.changed(), if !stopping => {}
            }
        }
    }

    async fn missed(
        &self,
        hand: &mut Hand,
        turn: &Turn,
        conversation: &str,
        message: &Message,
        heard: &Heard,
    ) -> Result<Vec<Message>, AwayError> {
        let mut pages: Vec<Message> = Vec::new();
        let mut start = message.start();
        while heard.missed(start) && pages.len() < PAGES {
            let page: Page = read(
                self.ask(
                    hand,
                    "conversation.readEarlier",
                    json!({
                        "conversationId": conversation,
                        "before": {
                            "executionId": turn.execution,
                            "at": { "part": start.part, "byte": start.byte },
                        },
                    }),
                )
                .await?,
            )?;
            let earlier = page
                .messages
                .into_iter()
                .find(|message| message.execution_id == turn.execution);
            match earlier {
                Some(earlier) if earlier.start() < start => {
                    start = earlier.start();
                    pages.insert(0, earlier);
                }
                _ => break,
            }
        }
        Ok(pages)
    }

    async fn stop_there(
        &self,
        hand: &mut Hand,
        conversation: &str,
        execution: &str,
    ) -> Result<(), AwayError> {
        self.ask(
            hand,
            "conversation.stop",
            json!({
                "conversationId": conversation,
                "requestId": format!("stop-{execution}"),
                "executionId": execution,
            }),
        )
        .await
        .map(|_| ())
    }

    pub(super) async fn settled_there(&self, hand: &mut Hand) -> Result<(), AwayError> {
        let (Some(execution), Some(session)) =
            (hand.record.running.clone(), hand.record.far.clone())
        else {
            return Ok(());
        };
        let mut asked = false;
        for _ in 0..SETTLE_READS {
            let answer = self
                .ask(
                    hand,
                    "conversation.read",
                    read_params(&session.conversation),
                )
                .await;
            let running = match answer {
                Err(AwayError::NoSession) => false,
                answer => {
                    let view: View = read(answer?)?;
                    if view.message(&execution).is_some() {
                        hand.record.spoken_in = Some(session.conversation.clone());
                    }
                    view.message(&execution)
                        .is_some_and(|message| ended(message).is_none())
                        || view.is_waiting(&execution)
                }
            };
            if !running {
                hand.record.running = None;
                return self.records.save(&hand.record);
            }
            if !asked {
                match self
                    .stop_there(hand, &session.conversation, &execution)
                    .await
                {
                    Ok(()) | Err(AwayError::NoSession) => asked = true,
                    Err(error) => return Err(error),
                }
            }
            clock::sleep(self.settings.read_every).await;
        }
        Err(AwayError::Lost("the turn there doesn't stop".into()))
    }

    async fn whole(
        &self,
        hand: &mut Hand,
        method: &str,
        conversation: &str,
        name: &str,
        key: &str,
    ) -> Result<Vec<u8>, AwayError> {
        let mut bytes = Vec::new();
        loop {
            let offset = bytes.len() as u64;
            let range: Range = read(
                self.ask(
                    hand,
                    method,
                    json!({
                        "conversationId": conversation,
                        name: key,
                        "offset": offset,
                        "maxBytes": RANGE,
                    }),
                )
                .await?,
            )?;
            let part = STANDARD
                .decode(&range.data)
                .map_err(|error| AwayError::Unreadable(error.to_string()))?;
            let empty = part.is_empty();
            bytes.extend(part);
            if empty || bytes.len() as u64 >= range.total_bytes {
                if let SignIn::Lent { key, .. } = &hand.sign_in {
                    key.hide(&mut bytes);
                }
                return Ok(bytes);
            }
        }
    }

    async fn decline(
        &self,
        hand: &mut Hand,
        conversation: &str,
        view: &View,
        told: &dyn Told,
        declined: &mut HashSet<String>,
    ) -> Result<(), AwayError> {
        for waiting in &view.permissions {
            if declined.contains(&waiting.review) {
                continue;
            }
            match self
                .decline_review(hand, conversation, &waiting.review)
                .await
            {
                Ok(title) => {
                    declined.insert(waiting.review.clone());
                    told.tell(said(format!(
                        "\n\nDeclined on the other machine, since nobody can answer there: {title}\n\n"
                    )));
                }
                Err(AwayError::Refused(why)) => {
                    tracing::warn!(why, "a review on the other machine was not declined");
                }
                Err(error) => return Err(error),
            }
        }
        for waiting in &view.questions {
            if declined.contains(&waiting.question) {
                continue;
            }
            match self
                .decline_question(hand, conversation, &waiting.question)
                .await
            {
                Ok(message) => {
                    declined.insert(waiting.question.clone());
                    told.tell(said(format!(
                        "\n\nLeft unanswered on the other machine, since nobody can answer there: {message}\n\n"
                    )));
                }
                Err(AwayError::Refused(why)) => {
                    tracing::warn!(why, "a question on the other machine was not declined");
                }
                Err(error) => return Err(error),
            }
        }
        Ok(())
    }

    async fn decline_review(
        &self,
        hand: &mut Hand,
        conversation: &str,
        key: &str,
    ) -> Result<String, AwayError> {
        let bytes = self
            .whole(
                hand,
                "conversation.permissionReview",
                conversation,
                "review",
                key,
            )
            .await?;
        let review: Review = serde_json::from_slice(&bytes)
            .map_err(|error| AwayError::Unreadable(error.to_string()))?;
        let option = review
            .options
            .iter()
            .filter(|option| option.effect == "deny")
            .min_by_key(|option| option.remembers)
            .ok_or_else(|| AwayError::Refused("a review can't be declined".into()))?;
        self.ask(
            hand,
            "conversation.answer",
            json!({
                "conversationId": conversation,
                "requestId": format!("decline-{key}"),
                "executionId": review.execution_id,
                "review": key,
                "permissionId": review.permission_id,
                "optionId": option.id,
            }),
        )
        .await?;
        Ok(review.title)
    }

    async fn decline_question(
        &self,
        hand: &mut Hand,
        conversation: &str,
        key: &str,
    ) -> Result<String, AwayError> {
        let bytes = self
            .whole(
                hand,
                "conversation.questionReview",
                conversation,
                "question",
                key,
            )
            .await?;
        let question: Question = serde_json::from_slice(&bytes)
            .map_err(|error| AwayError::Unreadable(error.to_string()))?;
        self.ask(
            hand,
            "conversation.answerQuestion",
            json!({
                "conversationId": conversation,
                "requestId": format!("decline-{key}"),
                "executionId": question.execution_id,
                "question": key,
                "questionId": question.question_id,
            }),
        )
        .await?;
        Ok(question.message)
    }
}

fn said(text: String) -> ExecutionUpdate {
    ExecutionUpdate::Message(MessageChunk::text(text))
}
