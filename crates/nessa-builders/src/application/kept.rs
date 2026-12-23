use serde::{de::DeserializeOwned, Serialize};

use super::service::PageBuilders;
use super::{Action, Caller, Filing, KeptRequest};
use crate::domain::{request_key, BuildersProblem};

pub(super) struct Asked {
    pub(super) key: String,
    ask: String,
}

pub(super) struct Remembered<Plan, Answer> {
    pub(super) plan: Plan,
    pub(super) answer: Option<Answer>,
}

fn text(value: &impl Serialize) -> Result<String, BuildersProblem> {
    serde_json::to_string(value).map_err(|_| BuildersProblem::StorageUnavailable)
}

fn read<Out: DeserializeOwned>(text: &str) -> Result<Out, BuildersProblem> {
    serde_json::from_str(text).map_err(|_| BuildersProblem::StorageUnavailable)
}

impl Asked {
    pub(super) fn new(
        caller: &Caller,
        request: &str,
        action: &Action,
    ) -> Result<Self, BuildersProblem> {
        Ok(Self {
            key: request_key(
                &caller.organization_id,
                &caller.principal_id,
                action.name(),
                request,
            ),
            ask: text(action)?,
        })
    }

    fn remembered<Plan: DeserializeOwned, Answer: DeserializeOwned>(
        &self,
        kept: &KeptRequest,
    ) -> Result<Remembered<Plan, Answer>, BuildersProblem> {
        if kept.ask != self.ask {
            return Err(BuildersProblem::RequestReused);
        }
        Ok(Remembered {
            plan: read(&kept.plan)?,
            answer: kept.answer.as_deref().map(read).transpose()?,
        })
    }
}

impl PageBuilders {
    pub(super) async fn recall<Plan: DeserializeOwned, Answer: DeserializeOwned>(
        &self,
        asked: &Asked,
    ) -> Result<Option<Remembered<Plan, Answer>>, BuildersProblem> {
        self.parts
            .requests
            .find(&asked.key)
            .await?
            .map(|kept| asked.remembered(&kept))
            .transpose()
    }

    pub(super) async fn begin<Plan: Serialize + DeserializeOwned>(
        &self,
        asked: &Asked,
        plan: &Plan,
    ) -> Result<Plan, BuildersProblem> {
        let kept = self
            .parts
            .requests
            .begin(&asked.key, &asked.ask, &text(plan)?)
            .await?;
        Ok(asked.remembered::<Plan, serde::de::IgnoredAny>(&kept)?.plan)
    }

    pub(super) async fn finish<Answer: Serialize + DeserializeOwned>(
        &self,
        asked: &Asked,
        answer: &Answer,
    ) {
        let _ = self.keep_answer(asked, answer).await;
    }

    pub(super) async fn keep_answer<Answer: Serialize + DeserializeOwned>(
        &self,
        asked: &Asked,
        answer: &Answer,
    ) -> Result<Answer, BuildersProblem> {
        let answer = text(answer)?;
        read(&self.parts.requests.finish(&asked.key, &answer).await?)
    }

    pub(super) async fn is_new(
        &self,
        caller: &Caller,
        asked: &Asked,
        filing: Filing<'_>,
    ) -> Result<(), BuildersProblem> {
        match self.parts.shelf.filed(caller, &asked.key, filing).await? {
            Some(_) if self.parts.requests.find(&asked.key).await?.is_none() => {
                Err(BuildersProblem::RequestReused)
            }
            _ => Ok(()),
        }
    }

    pub(super) async fn forget(&self, asked: &Asked) -> Result<(), BuildersProblem> {
        self.parts.requests.forget(&asked.key).await
    }
}
