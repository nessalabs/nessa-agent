use nessa_browser_sessions::served_origin::{PageOrigin, ServedOrigin};
use crate::product::ProductRouteState;
use axum::{
    extract::State,
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use nessa_auth::application::{
    ports::{AccessError, SessionEvidence},
    session::{AuthenticateSession, ResumeSession},
};
use nessa_browser_sessions::{
    application::{
        invalidation_reason, BrowserSessionVerifier, ClaimLoginCode, ReadBrowserSession, SignIn,
    },
    domain::value_objects::{LoginCode, RemovalReason},
};
use serde::Deserialize;
use std::fmt::Write;
use tokio::sync::oneshot;

pub fn encode_session_id(bytes: [u8; 32]) -> String {
    let mut id = String::with_capacity(64);
    for byte in bytes {
        write!(&mut id, "{byte:02x}").expect("writing to a String cannot fail");
    }
    id
}

fn new_session_id() -> Result<String, AccessError> {
    let mut bytes = [0_u8; 32];
    getrandom::fill(&mut bytes).map_err(|_| AccessError::Unavailable)?;
    Ok(encode_session_id(bytes))
}

pub fn new_login_code() -> Result<LoginCode, AccessError> {
    LoginCode::new(&new_session_id()?).ok_or(AccessError::Unavailable)
}

fn allowed(served: &ServedOrigin, headers: &HeaderMap) -> Option<PageOrigin> {
    served
        .page_origin(headers)
        .filter(|_| headers.get("x-nessa-browser").is_some_and(|v| v == "1"))
}
fn response(status: StatusCode, value: Option<String>) -> Response {
    let mut response = status.into_response();
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, "no-store".parse().unwrap());
    if let Some(value) = value {
        response
            .headers_mut()
            .insert(header::SET_COOKIE, value.parse().unwrap());
    }
    response
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Login {
    token: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Claim {
    code: String,
}

async fn operation_result<T>(
    deadline: std::time::Duration,
    result: oneshot::Receiver<Result<T, AccessError>>,
) -> Result<T, AccessError> {
    nessa_timer::clock::timeout(deadline, result)
        .await
        .map_err(|_| AccessError::Unavailable)?
        .map_err(|_| AccessError::Unavailable)?
}

pub async fn login(
    State(state): State<ProductRouteState>,
    headers: HeaderMap,
    Json(body): Json<Login>,
) -> Response {
    sign_in(state, headers, |_| async move { Ok(body.token) }).await
}

/// `POST /browser/claim`: spend a one-time login code, mint the browser
/// credential it names, and sign in with it as a pasted token would.
pub async fn claim(
    State(state): State<ProductRouteState>,
    headers: HeaderMap,
    Json(body): Json<Claim>,
) -> Response {
    sign_in(state, headers, |state| async move {
        let code = LoginCode::new(&body.code).ok_or(AccessError::InvalidCredential)?;
        ClaimLoginCode {
            codes: state.browser.login_codes.as_ref(),
            windows: state
                .accounts
                .windows
                .as_deref()
                .ok_or(AccessError::Unavailable)?,
            clock: state.clock.as_ref(),
        }
        .execute(&code)
        .await
    })
    .await
}

async fn sign_in<F, T>(state: ProductRouteState, headers: HeaderMap, token: F) -> Response
where
    F: FnOnce(ProductRouteState) -> T + Send + 'static,
    T: std::future::Future<Output = Result<String, AccessError>> + Send,
{
    let Some(page) = allowed(&state.browser.served, &headers) else {
        return response(StatusCode::FORBIDDEN, None);
    };
    let Ok(permit) = state.admission.requests().clone().try_acquire_owned() else {
        return response(StatusCode::TOO_MANY_REQUESTS, None);
    };
    let Some(store) = &state.browser.sessions else {
        return response(StatusCode::SERVICE_UNAVAILABLE, None);
    };
    let Ok(id) = new_session_id() else {
        return response(StatusCode::SERVICE_UNAVAILABLE, None);
    };
    let request_origin = page.as_str().to_owned();
    let prior = page.cookie(&headers).map(str::to_owned);
    let operation_state = state.clone();
    let operation_store = store.clone();
    let operation_id = id.clone();
    let (reply, result) = oneshot::channel();
    tokio::spawn(async move {
        let _permit = permit;
        let outcome = async {
            let token = token(operation_state.clone()).await?;
            let now = operation_state.clock.unix_seconds();
            let prior_id = match prior.as_deref() {
                Some(id) => ReadBrowserSession {
                    store: operation_store.as_ref(),
                }
                .execute(id, now)
                .await?
                .filter(|session| session.origin() == request_origin)
                .map(|_| id.to_owned()),
                None => None,
            };
            let (lifetime, replaced) = SignIn {
                authentication: AuthenticateSession {
                    policy: operation_state.policy.as_ref(),
                    verifier: operation_state.verifier.as_ref(),
                    access: operation_state.access.as_ref(),
                    clock: operation_state.clock.as_ref(),
                },
                store: operation_store.as_ref(),
                audience: &operation_state.audience,
                served: &operation_state.browser.served,
            }
            .execute(
                token,
                request_origin,
                operation_id.clone(),
                prior_id.as_deref(),
            )
            .await?;
            Ok::<_, AccessError>((lifetime, replaced))
        }
        .await;
        let (lifetime, prior) = match outcome {
            Ok(value) => value,
            Err(error) => {
                let _ = reply.send(Err(error));
                return;
            }
        };
        if let Err(Ok(_)) = reply.send(Ok(lifetime)) {
            let cleanup_at = match operation_store.get(operation_id.clone()).await {
                Ok(Some(session)) => prior
                    .as_ref()
                    .map(|(_, prior)| prior.renewed_at())
                    .unwrap_or(0)
                    .max(operation_state.clock.unix_seconds())
                    .max(session.renewed_at()),
                Ok(None) => return,
                Err(error) => {
                    tracing::error!(?error, "failed to inspect an abandoned browser login");
                    return;
                }
            };
            if let Err(error) = operation_store
                .abandon_login(operation_id, prior, cleanup_at)
                .await
            {
                tracing::error!(?error, "failed to reclaim an abandoned browser login");
            }
        }
    });
    let result = operation_result(state.settings.handshake_timeout(), result).await;
    let lifetime = match result {
        Ok(lifetime) => lifetime,
        Err(error) if error.is_momentary() => {
            return response(StatusCode::SERVICE_UNAVAILABLE, None)
        }
        _ => return response(StatusCode::UNAUTHORIZED, None),
    };
    response(StatusCode::NO_CONTENT, Some(page.set_cookie(&id, lifetime)))
}
pub async fn check(State(state): State<ProductRouteState>, headers: HeaderMap) -> Response {
    let Some(page) = allowed(&state.browser.served, &headers) else {
        return response(StatusCode::FORBIDDEN, None);
    };
    let Some(store) = &state.browser.sessions else {
        return response(StatusCode::SERVICE_UNAVAILABLE, None);
    };
    let Some(id) = page.cookie(&headers) else {
        return response(StatusCode::UNAUTHORIZED, None);
    };
    let Ok(permit) = state.admission.requests().clone().try_acquire_owned() else {
        return response(StatusCode::SERVICE_UNAVAILABLE, None);
    };
    let operation_state = state.clone();
    let operation_store = store.clone();
    let id = id.to_owned();
    let operation_id = id.clone();
    let request_origin = page.as_str().to_owned();
    let (reply, result) = oneshot::channel();
    tokio::spawn(async move {
        let _permit = permit;
        let outcome = async {
            let now = operation_state.clock.unix_seconds();
            let Some(_session) = (ReadBrowserSession {
                store: operation_store.as_ref(),
            })
            .execute(&operation_id, now)
            .await?
            .filter(|session| session.origin() == request_origin) else {
                return Ok(None);
            };
            let evidence = SessionEvidence::new(operation_id.as_bytes().to_vec())?;
            let verifier = BrowserSessionVerifier {
                store: operation_store.as_ref(),
                expected_origin: &request_origin,
                served: &operation_state.browser.served,
                now,
            };
            let identity = match (ResumeSession {
                policy: operation_state.policy.as_ref(),
                verifier: &verifier,
                access: operation_state.access.as_ref(),
                clock: operation_state.clock.as_ref(),
            })
            .execute(&evidence, &operation_state.audience)
            .await
            {
                Ok((identity, _)) => identity,
                Err(error) => {
                    if let Some(reason) = invalidation_reason(error) {
                        operation_store
                            .remove(
                                operation_id.clone(),
                                operation_state.clock.unix_seconds(),
                                reason,
                                None,
                            )
                            .await?;
                    }
                    return Err(error);
                }
            };
            let renewal_now = operation_state.clock.unix_seconds();
            let renewed = operation_store
                .renew(
                    operation_id,
                    renewal_now,
                    identity.context().credential_id().clone(),
                )
                .await?;
            Ok(Some(renewed))
        }
        .await;
        let _ = reply.send(outcome);
    });
    let result = operation_result(state.settings.handshake_timeout(), result).await;
    match result {
        Ok(Some(renewed)) => {
            let now = state.clock.unix_seconds();
            response(
                StatusCode::NO_CONTENT,
                Some(page.set_cookie(&id, renewed.idle_expires_at().saturating_sub(now))),
            )
        }
        Ok(None) => response(StatusCode::UNAUTHORIZED, None),
        Err(error) if error.is_momentary() => response(StatusCode::SERVICE_UNAVAILABLE, None),
        Err(_) => response(StatusCode::UNAUTHORIZED, None),
    }
}
pub async fn logout(State(state): State<ProductRouteState>, headers: HeaderMap) -> Response {
    let Some(page) = allowed(&state.browser.served, &headers) else {
        return response(StatusCode::FORBIDDEN, None);
    };
    let Ok(permit) = state.admission.requests().clone().try_acquire_owned() else {
        return response(StatusCode::SERVICE_UNAVAILABLE, None);
    };
    let operation_state = state.clone();
    let operation_store = state.browser.sessions.clone();
    let id = page.cookie(&headers).map(str::to_owned);
    let request_origin = page.as_str().to_owned();
    let (reply, removal) = oneshot::channel();
    tokio::spawn(async move {
        let _permit = permit;
        let outcome = async {
            if let (Some(store), Some(id)) = (&operation_store, id.as_deref()) {
                if let Some(_session) = (ReadBrowserSession {
                    store: store.as_ref(),
                })
                .execute(id, operation_state.clock.unix_seconds())
                .await?
                .filter(|session| session.origin() == request_origin)
                {
                    let evidence = SessionEvidence::new(id.as_bytes().to_vec())?;
                    let verifier = BrowserSessionVerifier {
                        store: store.as_ref(),
                        expected_origin: &request_origin,
                        served: &operation_state.browser.served,
                        now: operation_state.clock.unix_seconds(),
                    };
                    let (reason, initiator) = match (ResumeSession {
                        policy: operation_state.policy.as_ref(),
                        verifier: &verifier,
                        access: operation_state.access.as_ref(),
                        clock: operation_state.clock.as_ref(),
                    })
                    .execute(&evidence, &operation_state.audience)
                    .await
                    {
                        Ok((identity, _)) => (
                            RemovalReason::SignOut,
                            Some(identity.context().credential_id().clone()),
                        ),
                        Err(error) => match invalidation_reason(error) {
                            Some(reason) => (reason, None),
                            None => return Err(error),
                        },
                    };
                    store
                        .remove(
                            id.to_owned(),
                            operation_state.clock.unix_seconds(),
                            reason,
                            initiator,
                        )
                        .await?;
                }
            }
            Ok::<(), AccessError>(())
        }
        .await;
        let _ = reply.send(outcome);
    });
    if operation_result(state.settings.handshake_timeout(), removal)
        .await
        .is_err()
    {
        return response(StatusCode::SERVICE_UNAVAILABLE, None);
    }
    response(StatusCode::NO_CONTENT, Some(page.set_cookie("", 0)))
}
