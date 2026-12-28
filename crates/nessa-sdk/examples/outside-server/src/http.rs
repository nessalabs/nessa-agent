use crate::sessions::{Refusal, Sessions};
use axum::{
    body::{Body, Bytes},
    extract::{Path, Request, State},
    http::{header::AUTHORIZATION, StatusCode},
    middleware::{from_fn, Next},
    response::{IntoResponse, Response},
    routing::{delete, get, post, put},
    Json, Router,
};
use futures_util::stream;
use nessa_sdk::{
    Applied, ExecutionOutcome, NewTurn, RecoveryError, Review, ReviewError, SendError, Turn,
    TurnEvent,
};
use serde_json::{json, Value};
use std::{convert::Infallible, sync::Arc};

pub fn routes(sessions: Arc<Sessions>, key: String) -> Router {
    let expected = format!("Bearer {key}");
    let only_with_the_key = move |request: Request, next: Next| {
        let given = request.headers().get(AUTHORIZATION);
        let known = given.is_some_and(|given| given.as_bytes() == expected.as_bytes());
        async move {
            if known {
                next.run(request).await
            } else {
                problem(
                    StatusCode::UNAUTHORIZED,
                    "the key is missing or wrong",
                    false,
                )
            }
        }
    };
    Router::new()
        .route("/sessions/{session}/messages/{message}", put(send))
        .route("/sessions/{session}/reviews", get(reviews))
        .route(
            "/sessions/{session}/messages/{message}/reviews/{review}",
            post(answer),
        )
        .route("/sessions/{session}/agent", delete(end))
        .layer(from_fn(only_with_the_key))
        .with_state(sessions)
}

async fn send(
    State(sessions): State<Arc<Sessions>>,
    Path((session, message)): Path<(String, String)>,
    text: String,
) -> Response {
    let message = NewTurn::new(text).id(message);
    let sending = tokio::spawn(async move { sessions.send(&session, message).await });
    match sending.await {
        Ok(Ok(turn)) => lines(turn),
        Ok(Err(refusal)) => refused(&refusal),
        Err(_) => broke_off(),
    }
}

async fn reviews(State(sessions): State<Arc<Sessions>>, Path(session): Path<String>) -> Response {
    let Some(agent) = sessions.running(&session).await else {
        return Json(json!([])).into_response();
    };
    let listed = agent.reviews().list();
    match listed {
        Ok(waiting) => Json(waiting.iter().map(shown).collect::<Value>()).into_response(),
        Err(error) => problem(StatusCode::INTERNAL_SERVER_ERROR, &error.to_string(), false),
    }
}

async fn answer(
    State(sessions): State<Arc<Sessions>>,
    Path((session, message, review)): Path<(String, String, String)>,
    word: String,
) -> Response {
    let gone = || problem(StatusCode::NOT_FOUND, "no such review is waiting", false);
    let Some(agent) = sessions.running(&session).await else {
        return gone();
    };
    let reviews = agent.reviews();
    let waiting = match reviews.list() {
        Ok(waiting) => waiting,
        Err(error) => return unanswered(&error),
    };
    let named = |asked: &Review| match asked {
        Review::Permission(asked) => asked.turn_id() == message && asked.id().to_string() == review,
        Review::Question(asked) => asked.turn_id() == message && asked.id().to_string() == review,
        _ => false,
    };
    let answered = match (waiting.iter().find(|asked| named(asked)), word.as_str()) {
        (None, _) => return gone(),
        (Some(Review::Permission(asked)), "allow") => reviews.allow_once(asked).await,
        (Some(Review::Permission(asked)), "deny") => reviews.deny(asked).await,
        (Some(Review::Question(asked)), "deny") => reviews.decline(asked).await,
        _ => {
            return problem(
                StatusCode::BAD_REQUEST,
                "answer a permission with allow or deny, and a question with deny",
                false,
            )
        }
    };
    match answered {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(error) => unanswered(&error),
    }
}

async fn end(State(sessions): State<Arc<Sessions>>, Path(session): Path<String>) -> Response {
    match tokio::spawn(async move { sessions.end(&session).await }).await {
        Ok(Ok(())) => StatusCode::NO_CONTENT.into_response(),
        Ok(Err(error)) => problem(StatusCode::SERVICE_UNAVAILABLE, &error, true),
        Err(_) => broke_off(),
    }
}

fn lines(turn: Turn) -> Response {
    let events = stream::unfold(Some(turn), |turn| async {
        let mut turn = turn?;
        loop {
            let Some(event) = turn.next().await else {
                return Some((line(&ending(&turn).await), None));
            };
            if let Some(event) = told(&event) {
                return Some((line(&event), Some(turn)));
            }
        }
    });
    Body::from_stream(events).into_response()
}

fn line(value: &Value) -> Result<Bytes, Infallible> {
    Ok(Bytes::from(format!("{value}\n")))
}

fn told(event: &TurnEvent) -> Option<Value> {
    match event {
        TurnEvent::Text(text) => Some(json!({ "text": text })),
        TurnEvent::Review(review) => Some(json!({ "review": shown(review) })),
        TurnEvent::ReviewClosed(id) => Some(json!({ "reviewClosed": id.to_string() })),
        TurnEvent::Skipped => Some(json!({ "skipped": true })),
        _ => None,
    }
}

fn shown(review: &Review) -> Value {
    match review {
        Review::Permission(asked) => json!({
            "message": asked.turn_id(),
            "id": asked.id().to_string(),
            "wants": asked.title(),
            "tool": asked.tool(),
            "arguments": asked.arguments_json(),
        }),
        Review::Question(asked) => json!({
            "message": asked.turn_id(),
            "id": asked.id().to_string(),
            "asks": asked.asks().message(),
        }),
        _ => Value::Null,
    }
}

async fn ending(turn: &Turn) -> Value {
    match turn.result().await {
        Ok(outcome) => json!({ "ended": match outcome {
            ExecutionOutcome::Completed => "completed",
            ExecutionOutcome::OutputLimit => "output limit",
            ExecutionOutcome::RequestLimit => "request limit",
            ExecutionOutcome::Refused => "refused",
            ExecutionOutcome::Cancelled => "cancelled",
        }}),
        Err(error) => json!({
            "error": error.to_string(),
            "mayHaveHappened": error.applied() != Applied::No,
        }),
    }
}

fn refused(refusal: &Refusal) -> Response {
    let (status, sentence) = match refusal {
        Refusal::Stopping => (StatusCode::SERVICE_UNAVAILABLE, "the server stops".into()),
        Refusal::Open(error) => (StatusCode::BAD_GATEWAY, error.to_string()),
        Refusal::Send(error) => (
            match error {
                SendError::Refused(_) => StatusCode::BAD_REQUEST,
                SendError::IdTaken => StatusCode::CONFLICT,
                SendError::Full => StatusCode::TOO_MANY_REQUESTS,
                SendError::Closed
                | SendError::Recovering
                | SendError::NeedsClose
                | SendError::NotReady(_) => StatusCode::SERVICE_UNAVAILABLE,
                _ => StatusCode::INTERNAL_SERVER_ERROR,
            },
            error.to_string(),
        ),
        Refusal::GoOn(error) => (
            match error {
                RecoveryError::HeldBack | RecoveryError::Exhausted => StatusCode::CONFLICT,
                RecoveryError::Refused(_) => StatusCode::BAD_REQUEST,
                RecoveryError::Full => StatusCode::TOO_MANY_REQUESTS,
                RecoveryError::Closed | RecoveryError::NotReady(_) => {
                    StatusCode::SERVICE_UNAVAILABLE
                }
                _ => StatusCode::INTERNAL_SERVER_ERROR,
            },
            error.to_string(),
        ),
    };
    problem(status, &sentence, refusal.may_have_happened())
}

fn unanswered(error: &ReviewError) -> Response {
    let status = match error {
        ReviewError::NotWaiting => StatusCode::NOT_FOUND,
        ReviewError::Invalid(_) => StatusCode::BAD_REQUEST,
        _ => StatusCode::INTERNAL_SERVER_ERROR,
    };
    problem(status, &error.to_string(), error.applied() != Applied::No)
}

fn broke_off() -> Response {
    let sentence = "the server broke off";
    problem(StatusCode::INTERNAL_SERVER_ERROR, sentence, true)
}

fn problem(status: StatusCode, sentence: &str, may_have_happened: bool) -> Response {
    let body = json!({ "error": sentence, "mayHaveHappened": may_have_happened });
    (status, Json(body)).into_response()
}
