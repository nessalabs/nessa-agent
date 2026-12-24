//! What happens to an agent that nobody holds any more.
//!
//! ```text
//! last Agent dropped ─▶ taken messages end ─▶ close
//!                         └─ a review that waits ─▶ declined
//! ```

use crate::agent_execution::{
    agents::{Agent as Engine, AgentError, WeakAgent},
    executions::ExecutionUpdate,
    permissions::{
        once_option, ActionContext, ApprovalAttribution, ApprovalBasis, ApprovalRuleReference,
        PermissionAnswer, PermissionCancellationRequest, QuestionAnswer,
    },
};
use nessa_agent_domain::agent_execution::permissions::{
    CustomPermissionCancellationReason, PendingQuestion, PendingReview,
    PermissionCancellationReason, PermissionEffect,
};
use std::future;
use tokio::runtime::Handle;

/// End `engine` once what it has taken has ended, in the name of `actor`. Does nothing
/// when there is nothing left to end: then dropping it is enough.
pub(super) fn finish(engine: Engine, actor: ActionContext, runtime: &Handle) {
    let reading = engine.reading();
    if reading.unfinished.is_empty() && !reading.may_hold_program {
        return;
    }
    let _entered = runtime.enter();
    let weak = engine.downgrade();
    let mut events = engine.subscribe();
    let declining = {
        let actor = actor.clone();
        async move {
            loop {
                decline_all(&weak, &actor).await;
                loop {
                    match events.next().await {
                        Ok(None) => return future::pending().await,
                        Ok(Some(event)) if !asks(event.update()) => {}
                        Ok(Some(_)) | Err(_) => break,
                    }
                }
            }
        }
    };
    let closing = engine.close_when_idle(actor);
    tokio::spawn(async move {
        tokio::select! {
            closed = closing => match closed {
                Ok(_) | Err(AgentError::Closed) => {}
                Err(error) => {
                    tracing::warn!(?error, "an agent that nobody holds was not closed");
                }
            },
            () = declining => {}
        }
    });
}

fn asks(update: &ExecutionUpdate) -> bool {
    matches!(
        update,
        ExecutionUpdate::PermissionRequested { .. } | ExecutionUpdate::QuestionAsked { .. }
    )
}

/// A review that could not be declined ends with its turn.
async fn decline_all(engine: &WeakAgent, actor: &ActionContext) {
    let Some(engine) = engine.upgrade() else {
        return;
    };
    let Ok((permissions, questions)) = engine.pending().await else {
        return;
    };
    for permission in permissions {
        decline(&engine, permission, actor.clone()).await;
    }
    for question in questions {
        let PendingQuestion {
            execution_id, id, ..
        } = &question;
        let answer = QuestionAnswer {
            actor: actor.clone(),
            execution_id: execution_id.clone(),
            id: id.clone(),
            choices: None,
            key: Some(question.key()),
        };
        let _ = engine.answer_question_known(answer).await;
    }
}

async fn decline(engine: &Engine, permission: PendingReview, actor: ActionContext) {
    let key = Some(permission.content.key());
    let deny = once_option(permission.options.choices(), PermissionEffect::Deny);
    if let Some(option) = deny {
        let rule = ApprovalRuleReference::new("nobody-can-answer", "1", actor.clone());
        let rule = rule.expect("a valid rule");
        let answer = PermissionAnswer {
            attribution: ApprovalAttribution::new(actor, ApprovalBasis::Rule(rule)),
            execution_id: permission.execution_id.clone(),
            id: permission.id.clone(),
            option_id: option.id().clone(),
            key,
        };
        let _ = engine.answer_permission(answer).await;
        return;
    }
    let nobody = CustomPermissionCancellationReason::new("nobody_left", "nobody can answer it");
    let request = PermissionCancellationRequest {
        execution_id: permission.execution_id,
        id: permission.id,
        reason: PermissionCancellationReason::custom(nobody.expect("a valid reason")),
        actor,
        key,
    };
    let _ = engine.cancel_permission(request).await;
}
