use super::{
    aways::{Aways, Turn},
    heard::{Heard, Message, Page, View},
    steps::Hand,
    CallsAs, SignIn, Told,
};
use crate::domain::{AwayError, FarSession};
use base64::{engine::general_purpose::STANDARD, Engine};
use nessa_agent_domain::agent_execution::executions::{ExecutionOutcome, MessageChunk};
use nessa_agent_ports::agent_execution::executions::ExecutionUpdate;
use nessa_contract_sessions::shapes::SessionMessageStatus as Status;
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
    turn_id: String,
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
    turn_id: String,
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
    json!({ "sessionId": conversation })
}

fn far_id(execution: &str) -> String {
    format!("away-{execution}")
}

fn ended(message: &Message) -> Option<Result<ExecutionOutcome, AwayError>> {
    if !message.is_over() {
        return None;
    }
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
                Ok(far) => far.call(CallsAs::Gateway, method, params.clone()).await,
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
        let ended = self.ask(hand, "awayKeys.lend", lent).await;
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
                "projects.create",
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
        let channel = made["project"]["projectId"]
            .as_str()
            .ok_or_else(|| AwayError::Unreadable("its project has no id".into()))?
            .to_owned();
        self.ask(
            hand,
            "projects.setOwnBranches",
            json!({ "projectId": channel, "requestId": conversation, "on": false }),
        )
        .await?;
        self.ask(
            hand,
            "sessions.create",
            json!({
                "sessionId": conversation,
                "requestId": conversation,
                "agent": turn.agent,
                "model": turn.model,
                "approvalMode": turn.mode,
                "projectId": channel,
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
                "sessions.setApprovalMode",
                json!({
                    "sessionId": far.conversation,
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
                "sessions.setModel",
                json!({
                    "sessionId": far.conversation,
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
        let mut trying = far_id(&turn.execution);
        let before = self
            .ask(hand, "sessions.get", read_params(&conversation))
            .await?;
        let mut heard = Heard::since(&read(before)?);
        self.ask(
            hand,
            "sessions.send",
            json!({
                "sessionId": conversation,
                "requestId": trying,
                "turnId": trying,
                "text": text,
                "attachments": [],
                "files": [],
            }),
        )
        .await?;
        hand.record.spoken_in = Some(conversation.clone());
        self.records.save(&hand.record)?;
        let mut declined = HashSet::new();
        let mut stopped = None;
        loop {
            if *stop.borrow_and_update() && stopped.as_ref() != Some(&trying) {
                self.stop_there(hand, &conversation, &trying).await?;
                stopped = Some(trying.clone());
            }
            let view = self
                .ask(hand, "sessions.get", read_params(&conversation))
                .await?;
            let view: View = read(view)?;
            let next = view.try_after(&trying);
            if let Some(message) = view.message(&trying) {
                let earlier = self.missed(hand, &conversation, message, &heard).await?;
                for update in heard.fresh(earlier, message, &view.tools) {
                    told.tell(update);
                }
                for update in heard.cards(&view) {
                    told.tell(update);
                }
                if let (None, Some(outcome)) = (&next, ended(message)) {
                    hand.record.running = None;
                    self.records.save(&hand.record)?;
                    return outcome;
                }
            }
            if let Some(next) = next {
                told.tell(said(
                    "\n\nNessa on the other machine sent this turn to the agent again.\n\n".into(),
                ));
                heard = heard.next_try();
                trying = next;
                continue;
            }
            self.decline(hand, &conversation, &view, told, &mut declined)
                .await?;
            tokio::select! {
                () = clock::sleep(self.settings.read_every) => {}
                _ = stop.changed(), if stopped.is_none() => {}
            }
        }
    }

    async fn missed(
        &self,
        hand: &mut Hand,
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
                    "sessions.getEarlier",
                    json!({
                        "sessionId": conversation,
                        "before": {
                            "turnId": message.turn_id,
                            "at": { "part": start.part, "byte": start.byte },
                        },
                    }),
                )
                .await?,
            )?;
            let earlier = page
                .messages
                .into_iter()
                .find(|earlier| earlier.turn_id == message.turn_id);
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
        id: &str,
    ) -> Result<(), AwayError> {
        self.ask(
            hand,
            "turns.stop",
            json!({
                "sessionId": conversation,
                "requestId": format!("stop-{id}"),
                "turnId": id,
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
        let first = far_id(&execution);
        let mut asked = None;
        for _ in 0..SETTLE_READS {
            let answer = self
                .ask(hand, "sessions.get", read_params(&session.conversation))
                .await;
            let running = match answer {
                Err(AwayError::NoSession) => None,
                answer => {
                    let view: View = read(answer?)?;
                    let last = view.last_try(&first);
                    if view.message(&last).is_some() {
                        hand.record.spoken_in = Some(session.conversation.clone());
                    }
                    view.runs(&last).then_some(last)
                }
            };
            let Some(running) = running else {
                hand.record.running = None;
                return self.records.save(&hand.record);
            };
            if asked.as_ref() != Some(&running) {
                match self.stop_there(hand, &session.conversation, &running).await {
                    Ok(()) | Err(AwayError::NoSession) => asked = Some(running),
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
                        "sessionId": conversation,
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
            if declined.contains(&waiting.review_id) {
                continue;
            }
            match self
                .decline_review(hand, conversation, &waiting.review_id)
                .await
            {
                Ok(title) => {
                    declined.insert(waiting.review_id.clone());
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
            if declined.contains(&waiting.question_set_id) {
                continue;
            }
            match self
                .decline_question(hand, conversation, &waiting.question_set_id)
                .await
            {
                Ok(message) => {
                    declined.insert(waiting.question_set_id.clone());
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
            .whole(hand, "reviews.read", conversation, "reviewId", key)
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
            "reviews.answer",
            json!({
                "sessionId": conversation,
                "requestId": format!("decline-{key}"),
                "turnId": review.turn_id,
                "reviewId": key,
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
            .whole(hand, "questions.read", conversation, "questionSetId", key)
            .await?;
        let question: Question = serde_json::from_slice(&bytes)
            .map_err(|error| AwayError::Unreadable(error.to_string()))?;
        self.ask(
            hand,
            "questions.answer",
            json!({
                "sessionId": conversation,
                "requestId": format!("decline-{key}"),
                "turnId": question.turn_id,
                "questionSetId": key,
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
