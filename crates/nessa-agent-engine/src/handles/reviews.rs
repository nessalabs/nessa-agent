//! What an agent waits on a person for.

use super::{
    errors::{self, ReviewError},
    Agent,
};
use crate::agent_execution::{
    agents::{Agent as Engine, Phase},
    permissions::{
        once_option, ApprovalAttribution, ApprovalBasis, PermissionAnswer,
        PermissionCancellationRequest, QuestionAnswer,
    },
    tools::ToolReviewInput,
};
use nessa_agent_domain::agent_execution::{
    executions::ExecutionId,
    permissions::{
        CustomPermissionCancellationReason, PendingQuestion, PendingReview,
        PermissionAuthorityError, PermissionCancellationReason, PermissionEffect, PermissionId,
        PermissionOption, PermissionOptionId, PermissionOptions,
    },
    questions::{AcceptedAnswer, AgentQuestion, QuestionChoice, QuestionId},
};
use std::{fmt, sync::Arc};

type Listed = Result<(Vec<PendingReview>, Vec<PendingQuestion>), PermissionAuthorityError>;

/// Something an agent waits on a person for.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Review {
    /// It asks whether it may use a tool.
    Permission(Permission),
    /// It asks a question.
    Question(Question),
}

/// Names a review, to match a
/// [`TurnEvent::ReviewClosed`](super::TurnEvent::ReviewClosed) with it.
///
/// As text it differs for each review of a session, also between a permission and a
/// question, and when an agent program that was opened again counts its reviews from the
/// start. So a program can send it away and compare what comes back.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ReviewId {
    run: ExecutionId,
    named: Named,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Named {
    Permission(String),
    Question(String),
}

impl ReviewId {
    pub(super) fn of_permission(run: &ExecutionId, id: &PermissionId) -> Self {
        Self {
            run: run.clone(),
            named: Named::Permission(id.as_str().to_owned()),
        }
    }

    pub(super) fn of_question(run: &ExecutionId, id: &QuestionId) -> Self {
        Self {
            run: run.clone(),
            named: Named::Question(id.as_str().to_owned()),
        }
    }
}

impl fmt::Display for ReviewId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (kind, id) = match &self.named {
            Named::Permission(id) => ("permission", id),
            Named::Question(id) => ("question", id),
        };
        let run = self.run.as_str();
        write!(f, "{kind}:{}:{run}:{id}", run.len())
    }
}

/// An agent asks whether it may use a tool.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Permission {
    turn: ExecutionId,
    run: ExecutionId,
    id: PermissionId,
    title: Option<String>,
    tool: String,
    arguments: String,
    options: PermissionOptions,
    waits: Option<Arc<PendingReview>>,
}

impl Permission {
    pub(super) fn asked(
        turn: ExecutionId,
        run: ExecutionId,
        id: PermissionId,
        title: Option<String>,
        input: ToolReviewInput,
        options: PermissionOptions,
    ) -> Self {
        Self {
            turn,
            run,
            id,
            title,
            tool: input.name,
            arguments: input.arguments_json,
            options,
            waits: None,
        }
    }

    fn waiting(turn: ExecutionId, review: PendingReview) -> Self {
        let content = &review.content;
        Self {
            turn,
            run: review.execution_id.clone(),
            id: review.id.clone(),
            title: content.title().map(str::to_owned),
            tool: content.tool_name().to_owned(),
            arguments: content.arguments_json().to_owned(),
            options: review.options.clone(),
            waits: Some(Arc::new(review)),
        }
    }

    /// What the agent program waits with, for a host that draws the review itself.
    /// `None` for one that came with a turn's events.
    #[doc(hidden)]
    pub fn waits(&self) -> Option<&PendingReview> {
        self.waits.as_deref()
    }

    fn key(&self) -> Option<String> {
        self.waits().map(|waits| waits.content.key())
    }

    /// Its name.
    pub fn id(&self) -> ReviewId {
        ReviewId::of_permission(&self.run, &self.id)
    }

    /// The turn that asks, by its message's id.
    pub fn turn_id(&self) -> &str {
        self.turn.as_str()
    }

    /// What it wants to do, in a line to show. The tool's name, when the agent
    /// gave no title.
    pub fn title(&self) -> &str {
        self.title.as_deref().unwrap_or(&self.tool)
    }

    /// The tool's name.
    pub fn tool(&self) -> &str {
        &self.tool
    }

    /// What the tool would be called with, as JSON.
    pub fn arguments_json(&self) -> &str {
        &self.arguments
    }

    /// Every answer it takes.
    pub fn options(&self) -> &[PermissionOption] {
        self.options.choices()
    }

    fn once(&self, effect: PermissionEffect) -> Result<&PermissionOptionId, ReviewError> {
        once_option(self.options(), effect)
            .map(PermissionOption::id)
            .ok_or_else(not_offered)
    }
}

fn not_offered() -> ReviewError {
    ReviewError::Invalid("the agent offers no such answer".into())
}

/// An agent asks a question.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Question {
    turn: ExecutionId,
    run: ExecutionId,
    id: QuestionId,
    question: Arc<AgentQuestion>,
    waits: Option<Arc<PendingQuestion>>,
}

impl Question {
    pub(super) fn asked(
        turn: ExecutionId,
        run: ExecutionId,
        id: QuestionId,
        question: AgentQuestion,
    ) -> Self {
        Self {
            turn,
            run,
            id,
            question: Arc::new(question),
            waits: None,
        }
    }

    fn waiting(turn: ExecutionId, question: PendingQuestion) -> Self {
        Self {
            turn,
            run: question.execution_id.clone(),
            id: question.id.clone(),
            question: question.question.clone(),
            waits: Some(Arc::new(question)),
        }
    }

    /// As [`Permission::waits`].
    #[doc(hidden)]
    pub fn waits(&self) -> Option<&PendingQuestion> {
        self.waits.as_deref()
    }

    fn key(&self) -> Option<String> {
        self.waits().map(PendingQuestion::key)
    }

    /// Its name.
    pub fn id(&self) -> ReviewId {
        ReviewId::of_question(&self.run, &self.id)
    }

    /// The turn that asks, by its message's id.
    pub fn turn_id(&self) -> &str {
        self.turn.as_str()
    }

    /// What it asks, and the answers it takes.
    pub fn asks(&self) -> &AgentQuestion {
        &self.question
    }
}

/// Answers what an agent waits on a person for. See
/// [`Agent::reviews`](super::Agent::reviews).
///
/// An answer goes on when its caller stops waiting.
#[derive(Clone, Debug)]
pub struct Reviews {
    handle: Agent,
}

impl Reviews {
    pub(super) fn new(handle: Agent) -> Self {
        Self { handle }
    }

    /// Everything that waits now: permissions first, then questions, each oldest
    /// first.
    ///
    /// # Errors
    /// [`ReviewError::Unreadable`]: the list could not be read, so something may
    /// be waiting.
    pub fn list(&self) -> Result<Vec<Review>, ReviewError> {
        self.read(Engine::pending)
    }

    /// As [`Reviews::list`], with those that nobody was told of yet: one is still being
    /// saved, or a hook or a remembered rule decides about it. For a host that looks in the
    /// saved session itself, because an answer to one that isn't there yet fails, and the
    /// review is gone.
    #[doc(hidden)]
    pub fn opened(&self) -> Result<Vec<Review>, ReviewError> {
        self.read(Engine::listed)
    }

    fn read(&self, listed: fn(&Engine) -> Listed) -> Result<Vec<Review>, ReviewError> {
        let engine = self.handle.engine();
        let unread =
            |error: PermissionAuthorityError| ReviewError::Unreadable(format!("{error:?}"));
        let (permissions, questions) = listed(engine).map_err(unread)?;
        Ok(permissions
            .into_iter()
            .map(|review| {
                let turn = engine.message_of(&review.execution_id);
                Review::Permission(Permission::waiting(turn, review))
            })
            .chain(questions.into_iter().map(|question| {
                let turn = engine.message_of(&question.execution_id);
                Review::Question(Question::waiting(turn, question))
            }))
            .collect())
    }

    /// Let the agent do it, this once.
    ///
    /// # Errors
    /// As [`Reviews::choose`], and [`ReviewError::Invalid`] when the agent does
    /// not offer it.
    pub async fn allow_once(&self, permission: &Permission) -> Result<(), ReviewError> {
        let option = permission.once(PermissionEffect::Allow)?;
        self.choose(permission, option).await
    }

    /// Do not let the agent do it, this once. The turn goes on.
    ///
    /// # Errors
    /// As [`Reviews::allow_once`].
    pub async fn deny(&self, permission: &Permission) -> Result<(), ReviewError> {
        let option = permission.once(PermissionEffect::Deny)?;
        self.choose(permission, option).await
    }

    /// Answer with one of [`Permission::options`]. Some of them hold for longer
    /// than this once.
    ///
    /// # Errors
    /// [`ReviewError::Invalid`] when it is none of them. [`ReviewError::applied`] says whether the review may have its answer.
    pub async fn choose(
        &self,
        permission: &Permission,
        option: &PermissionOptionId,
    ) -> Result<(), ReviewError> {
        self.choose_by(permission, option, ApprovalBasis::Explicit)
            .await
    }

    /// As [`Reviews::choose`], recorded with why the host answers.
    #[doc(hidden)]
    pub async fn choose_by(
        &self,
        permission: &Permission,
        option: &PermissionOptionId,
        basis: ApprovalBasis,
    ) -> Result<(), ReviewError> {
        if !permission
            .options()
            .iter()
            .any(|offered| offered.id() == option)
        {
            return Err(not_offered());
        }
        let answer = PermissionAnswer {
            attribution: ApprovalAttribution::new(self.handle.acts(), basis),
            execution_id: permission.run.clone(),
            id: permission.id.clone(),
            option_id: option.clone(),
            key: permission.key(),
        };
        match self.handle.engine().answer_permission(answer).await {
            Ok(_receipt) => Ok(()),
            Err(failure) => Err(errors::review_failure(failure.error(), failure.selection())),
        }
    }

    /// End a permission without a yes or a no, for `reason`, which is recorded. Whether
    /// the turn goes on is up to the agent program.
    ///
    /// # Errors
    /// [`ReviewError::Invalid`] when the reason is empty or too long.
    pub async fn withdraw(
        &self,
        permission: &Permission,
        reason: impl Into<String>,
    ) -> Result<(), ReviewError> {
        let reason = CustomPermissionCancellationReason::new("withdrawn", reason)
            .map_err(|error| ReviewError::Invalid(error.to_string()))?;
        if self.handle.state().phase() == Phase::Closed {
            return Err(ReviewError::NotWaiting);
        }
        let request = PermissionCancellationRequest {
            execution_id: permission.run.clone(),
            id: permission.id.clone(),
            reason: PermissionCancellationReason::custom(reason),
            actor: self.handle.acts(),
            key: permission.key(),
        };
        match self.handle.engine().cancel_permission(request).await {
            Ok(_receipt) => Ok(()),
            Err(error) => Err(errors::withdrawal_failure(&error)),
        }
    }

    /// Answer a question. Only the choices of the questions that are answered are
    /// needed.
    ///
    /// # Errors
    /// [`ReviewError::Invalid`] when a choice was not offered.
    pub async fn answer(
        &self,
        question: &Question,
        choices: Vec<QuestionChoice>,
    ) -> Result<(), ReviewError> {
        let checked = AcceptedAnswer::new(&question.question, choices)
            .map_err(|error| ReviewError::Invalid(error.to_string()))?;
        self.reply(question, Some(checked.choices().to_vec())).await
    }

    /// Leave a question unanswered. The turn goes on.
    ///
    /// # Errors
    /// [`ReviewError::applied`] says whether the question may have been closed.
    pub async fn decline(&self, question: &Question) -> Result<(), ReviewError> {
        self.reply(question, None).await
    }

    async fn reply(
        &self,
        question: &Question,
        choices: Option<Vec<QuestionChoice>>,
    ) -> Result<(), ReviewError> {
        let answer = QuestionAnswer {
            actor: self.handle.acts(),
            execution_id: question.run.clone(),
            id: question.id.clone(),
            choices,
            key: question.key(),
        };
        self.handle
            .engine()
            .answer_question_known(answer)
            .await
            .map_err(|(error, known)| errors::question_failure(&error, known))
    }
}
