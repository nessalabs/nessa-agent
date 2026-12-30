use std::collections::BTreeMap;
use std::sync::Arc;

use bytes::Bytes;
use futures_util::stream::{self, BoxStream, StreamExt};
use nessa_agent_launch::protocol::{TokenRefusal, TurnTokenClaims};
use nessa_agent_launch::spec::EgressProvider;
use nessa_deployment_core::LeaseTerm;
use serde_json::json;

use super::gateway::{
    ModelGateway, UpstreamExchange, UpstreamFailure, UpstreamRequest, UpstreamUsage,
};
use super::keys::ModelKeys;
use super::request::{read_request, RequestShape, ShapeError};
use super::store::{AdmitRequest, Attribution, EgressStore, EgressStoreError, RowEnd};
use super::term::EpochView;
use super::token::{claims_term, TurnTokenVerifier};
use super::work::{Work, Working};
use crate::domain::{
    normalize, Admission, CostMicros, LedgerOutcome, PriceTable, RequestId, RunRef, TokenUsage,
    Usage,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Route {
    Billable(EgressProvider),
    CountTokens,
    Models,
    NotFound,
}

impl Route {
    pub fn of(method: &str, path: &str) -> Self {
        match (method, path) {
            ("POST", "/anthropic/v1/messages") => Self::Billable(EgressProvider::Anthropic),
            ("POST", "/openai/v1/responses") => Self::Billable(EgressProvider::Openai),
            ("POST", "/anthropic/v1/messages/count_tokens") => Self::CountTokens,
            ("GET", "/openai/v1/models") => Self::Models,
            _ => Self::NotFound,
        }
    }

    fn upstream(self) -> Option<(EgressProvider, &'static str)> {
        match self {
            Self::Billable(EgressProvider::Anthropic) => {
                Some((EgressProvider::Anthropic, "/v1/messages"))
            }
            Self::Billable(EgressProvider::Openai) => Some((EgressProvider::Openai, "/responses")),
            Self::CountTokens => Some((EgressProvider::Anthropic, "/v1/messages/count_tokens")),
            Self::Models => Some((EgressProvider::Openai, "/models")),
            Self::NotFound => None,
        }
    }
}

pub struct Incoming {
    pub method: String,
    pub path: String,
    pub headers: Vec<(String, String)>,
    pub body: Bytes,
    pub peer: String,
}

pub struct Answer {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: BoxStream<'static, Result<Bytes, std::io::Error>>,
}

impl Answer {
    fn json(status: u16, value: serde_json::Value) -> Self {
        Self {
            status,
            headers: vec![("content-type".into(), "application/json".into())],
            body: stream::once(async move { Ok(Bytes::from(value.to_string())) }).boxed(),
        }
    }

    fn error(provider: EgressProvider, status: u16, kind: &str, code: &str) -> Self {
        Self::json(
            status,
            match provider {
                EgressProvider::Anthropic => {
                    json!({"type": "error", "error": {"type": kind, "message": code}})
                }
                EgressProvider::Openai => {
                    json!({"error": {"type": kind, "code": code, "message": code}})
                }
            },
        )
    }

    fn not_found() -> Self {
        Self::json(
            404,
            json!({"error": {"type": "not_found_error", "message": "not_found"}}),
        )
    }
}

pub struct EgressParts {
    pub deployment: String,
    pub term: Arc<dyn EpochView>,
    pub verifier: Arc<dyn TurnTokenVerifier>,
    pub store: Arc<dyn EgressStore>,
    pub keys: Arc<dyn ModelKeys>,
    pub gateways: Vec<Arc<dyn ModelGateway>>,
    pub prices: Arc<dyn super::PriceSource>,
    pub refusals: Arc<dyn super::BudgetRefusalWatch>,
}

pub const REFUSAL_WATCH_WAIT: std::time::Duration = std::time::Duration::from_secs(5);

pub struct Egress {
    parts: Arc<EgressParts>,
    work: Arc<Work>,
    gateways: BTreeMap<EgressProviderKey, Arc<dyn ModelGateway>>,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct EgressProviderKey(u8);

fn key_of(provider: EgressProvider) -> EgressProviderKey {
    EgressProviderKey(match provider {
        EgressProvider::Anthropic => 0,
        EgressProvider::Openai => 1,
    })
}

const FORWARDED_HEADERS: [&str; 6] = [
    "content-type",
    "accept",
    "user-agent",
    "anthropic-version",
    "anthropic-beta",
    "openai-beta",
];

fn forwarded(headers: &[(String, String)]) -> Vec<(String, String)> {
    headers
        .iter()
        .filter(|(name, _)| {
            let name = name.to_ascii_lowercase();
            FORWARDED_HEADERS.contains(&name.as_str()) || name.starts_with("x-stainless-")
        })
        .cloned()
        .collect()
}

const ANSWERED_HEADERS: [&str; 5] = [
    "content-type",
    "retry-after",
    "request-id",
    "x-request-id",
    "openai-processing-ms",
];

const ANSWERED_PREFIXES: [&str; 2] = ["anthropic-ratelimit-", "x-ratelimit-"];

fn answered(headers: Vec<(String, String)>) -> Vec<(String, String)> {
    headers
        .into_iter()
        .filter(|(name, _)| {
            let name = name.to_ascii_lowercase();
            ANSWERED_HEADERS.contains(&name.as_str())
                || ANSWERED_PREFIXES
                    .iter()
                    .any(|prefix| name.starts_with(prefix))
        })
        .collect()
}

fn bearer(headers: &[(String, String)]) -> Option<String> {
    let find = |wanted: &str| {
        headers
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(wanted))
            .map(|(_, value)| value.trim().to_owned())
    };
    find("x-api-key").filter(|key| !key.is_empty()).or_else(|| {
        find("authorization")
            .and_then(|value| {
                let (scheme, token) = value.split_once(' ')?;
                scheme
                    .eq_ignore_ascii_case("bearer")
                    .then(|| token.trim().to_owned())
            })
            .filter(|token| !token.is_empty())
    })
}

pub fn now_ms() -> u64 {
    nessa_timer::clock::wall_now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| {
            u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX)
        })
}

pub fn fresh_request_id() -> RequestId {
    let mut random = [0u8; 10];
    getrandom::fill(&mut random).expect("the operating system gives random bytes");
    RequestId::v7(now_ms(), random)
}

enum Checked {
    Claims(Box<TurnTokenClaims>),
    Refused(Answer),
}

impl Egress {
    pub fn new(parts: EgressParts) -> Self {
        let gateways = parts
            .gateways
            .iter()
            .map(|gateway| (key_of(gateway.provider()), Arc::clone(gateway)))
            .collect();
        Self {
            parts: Arc::new(parts),
            work: Arc::new(Work::default()),
            gateways,
        }
    }

    pub fn work(&self) -> Arc<Work> {
        Arc::clone(&self.work)
    }

    pub fn deployment(&self) -> &str {
        &self.parts.deployment
    }

    pub async fn handle(self: &Arc<Self>, incoming: Incoming) -> Answer {
        let route = Route::of(&incoming.method, &incoming.path);
        let Some((provider, path)) = route.upstream() else {
            return Answer::not_found();
        };
        let claims = match self.check(provider, &incoming).await {
            Checked::Claims(claims) => claims,
            Checked::Refused(answer) => return answer,
        };
        if claims.provider != provider {
            refused_metric(TokenRefusal::Malformed);
            return Answer::error(provider, 401, "authentication_error", "invalid_turn_token");
        }
        if !matches!(route, Route::Billable(_)) {
            return self.passthrough(provider, path, &claims, incoming).await;
        }
        let egress = Arc::clone(self);
        let working = self.work.begin();
        let billed = tokio::spawn(async move {
            let answer = egress.billable(provider, path, *claims, incoming).await;
            drop(working);
            answer
        });
        billed.await.unwrap_or_else(|error| {
            tracing::error!(%error, "a model request's work ended without an answer");
            Answer::error(provider, 500, "api_error", "nessa_egress_failed")
        })
    }

    async fn check(&self, provider: EgressProvider, incoming: &Incoming) -> Checked {
        let refuse = |reason: TokenRefusal| {
            refused_metric(reason);
            Checked::Refused(Answer::error(
                provider,
                401,
                "authentication_error",
                "invalid_turn_token",
            ))
        };
        let Some(token) = bearer(&incoming.headers) else {
            return refuse(TokenRefusal::Malformed);
        };
        let unavailable = || {
            Checked::Refused(Answer::error(
                provider,
                503,
                "api_error",
                "nessa_egress_unavailable",
            ))
        };
        let cached = match self.parts.term.current().await {
            Ok(Some(term)) => term,
            Ok(None) | Err(_) => return unavailable(),
        };
        let claims = match self.verified(&token, &incoming.peer, &cached) {
            Ok(claims) => claims,
            Err(reason) => return refuse(reason),
        };
        let term = claims_term(&claims).expect("verified claims carry a term");
        if term.epoch <= cached.epoch {
            return Checked::Claims(Box::new(claims));
        }
        let fresh = match self.parts.term.refresh().await {
            Ok(Some(term)) => term,
            Ok(None) | Err(_) => return unavailable(),
        };
        match self.verified(&token, &incoming.peer, &fresh) {
            Ok(claims) if term.epoch <= fresh.epoch => Checked::Claims(Box::new(claims)),
            Ok(_) => refuse(TokenRefusal::StaleEpoch),
            Err(reason) => refuse(reason),
        }
    }

    fn verified(
        &self,
        token: &str,
        peer: &str,
        term: &LeaseTerm,
    ) -> Result<TurnTokenClaims, TokenRefusal> {
        self.parts.verifier.verify(token, peer, now_ms(), term)
    }

    fn gateway(&self, provider: EgressProvider) -> Option<Arc<dyn ModelGateway>> {
        self.gateways.get(&key_of(provider)).cloned()
    }

    async fn passthrough(
        &self,
        provider: EgressProvider,
        path: &str,
        claims: &TurnTokenClaims,
        incoming: Incoming,
    ) -> Answer {
        let Some(gateway) = self.gateway(provider) else {
            return Answer::not_found();
        };
        let Some(term) = claims_term(claims) else {
            return Answer::error(provider, 401, "authentication_error", "invalid_turn_token");
        };
        let run = RunRef {
            store: term.store,
            conversation: claims.conversation.clone(),
            turn: claims.turn.clone(),
            run_epoch: term.epoch,
        };
        match self.parts.store.revoked(&run).await {
            Ok(false) => {}
            Ok(true) => {
                refused_metric(TokenRefusal::Revoked);
                return Answer::error(provider, 401, "authentication_error", "invalid_turn_token");
            }
            Err(error) => {
                tracing::warn!(%error, "the egress store cannot say whether a turn is revoked");
                return Answer::error(provider, 503, "api_error", "nessa_egress_unavailable");
            }
        }
        let key = match self
            .parts
            .keys
            .key(&claims.org, &claims.payer.group, provider)
            .await
        {
            Ok(Some(key)) => key,
            Ok(None) => {
                return Answer::error(provider, 403, "permission_error", "nessa_key_removed")
            }
            Err(_) => return Answer::error(provider, 503, "api_error", "nessa_egress_unavailable"),
        };
        let request = UpstreamRequest {
            provider,
            method: incoming.method.clone(),
            path: path.to_owned(),
            headers: forwarded(&incoming.headers),
            body: incoming.body,
            model: String::new(),
            stream: false,
        };
        match gateway.forward(request, key, fresh_request_id()).await {
            Ok(exchange) => Answer {
                status: exchange.status,
                headers: answered(exchange.headers),
                body: exchange
                    .body
                    .map(|chunk| {
                        chunk.map_err(|_| std::io::Error::other("the provider stream was cut"))
                    })
                    .boxed(),
            },
            Err(_) => Answer::error(provider, 502, "api_error", "nessa_provider_unreachable"),
        }
    }

    async fn billable(
        &self,
        provider: EgressProvider,
        path: &str,
        claims: TurnTokenClaims,
        incoming: Incoming,
    ) -> Answer {
        let term = claims_term(&claims).expect("verified claims carry a term");
        let run = RunRef {
            store: term.store,
            conversation: claims.conversation.clone(),
            turn: claims.turn.clone(),
            run_epoch: term.epoch,
        };
        let Ok(prices) = self.parts.prices.for_turn(&claims.prices).await else {
            tracing::warn!(metric = "nessa.egress.prices_pending", digest = %claims.prices.digest, "a turn names a price table the egress cannot read yet");
            return Answer::error(provider, 503, "api_error", "nessa_prices_pending");
        };
        let request_id = fresh_request_id();
        let shape = read_request(provider, &incoming.body, &prices);
        let model = recorded_model(match &shape {
            Ok(shape) => &shape.model,
            Err(error) => error.model(),
        });
        let attribution = Attribution {
            organization: claims.org.clone(),
            owning_group: claims.owning_group.clone(),
            initiator: claims.initiator.clone(),
            origin_kind: claims.origin_kind,
            payer: claims.payer.clone(),
            provider,
            model,
            price_version: prices.version.clone(),
        };
        let settle = Settle {
            work: Arc::clone(&self.work),
            store: Arc::clone(&self.parts.store),
            attribution: attribution.clone(),
            run: run.clone(),
            request_id,
        };
        let shape = match shape {
            Ok(shape) => shape,
            Err(error) => {
                match &error {
                    ShapeError::Unpriced { .. } => {
                        tracing::warn!(metric = "nessa.egress.unpriced_model", model = %attribution.model, "a model request names a model with no price");
                    }
                    ShapeError::UnmeteredTool { tool: what, .. }
                    | ShapeError::UnmeteredField { field: what, .. } => {
                        tracing::warn!(metric = "nessa.egress.unmetered_request", what = %what, "a model request asks for something the egress cannot price");
                    }
                    _ => {}
                }
                settle.refused(LedgerOutcome::ProviderRefused, CostMicros::ZERO);
                return Answer::error(provider, 400, "invalid_request_error", error.code());
            }
        };
        let Some(reserve) = prices.reservation(
            provider,
            &shape.model,
            &shape.cache.ttls,
            shape.counted_input,
            shape.max_output,
            shape.max_server_tools,
        ) else {
            settle.refused(LedgerOutcome::ProviderRefused, CostMicros::ZERO);
            return Answer::error(
                provider,
                400,
                "invalid_request_error",
                "nessa_model_unpriced",
            );
        };
        let admit = AdmitRequest {
            request: request_id,
            run,
            accounts: claims.accounts.clone(),
            reserve,
            attribution,
        };
        let permit = match self.parts.store.admit(&admit).await {
            Ok(Admission::Admitted { .. }) => Permit::new(settle, reserve),
            Ok(Admission::Refused {
                scope,
                period,
                period_end_ms,
            }) => {
                let refusal = super::BudgetRefusal {
                    scope,
                    period,
                    period_end_ms,
                };
                let told =
                    self.parts
                        .refusals
                        .refused(&claims.conversation, &claims.turn, &refusal);
                let in_time = tokio::select! {
                    () = told => true,
                    () = nessa_timer::clock::sleep(REFUSAL_WATCH_WAIT) => false,
                };
                if !in_time {
                    tracing::warn!(conversation = %claims.conversation, turn = %claims.turn, "the leader was not told of a budget refusal in time");
                }
                return Answer::error(provider, 403, "permission_error", "nessa_budget_exhausted");
            }
            Ok(Admission::Revoked) => {
                refused_metric(TokenRefusal::Revoked);
                return Answer::error(provider, 401, "authentication_error", "invalid_turn_token");
            }
            Err(error) => {
                tracing::warn!(%error, "the egress store refused an admission");
                return Answer::error(provider, 503, "api_error", "nessa_egress_unavailable");
            }
        };
        let key = match self
            .parts
            .keys
            .key(&claims.org, &claims.payer.group, provider)
            .await
        {
            Ok(Some(key)) => key,
            Ok(None) => {
                permit.refused(LedgerOutcome::RefusedKeyRemoved);
                return Answer::error(provider, 403, "permission_error", "nessa_key_removed");
            }
            Err(error) => {
                tracing::warn!(%error, "the model keys are unavailable");
                permit.refused(LedgerOutcome::ProviderRefused);
                return Answer::error(provider, 503, "api_error", "nessa_egress_unavailable");
            }
        };
        let Some(gateway) = self.gateway(provider) else {
            permit.refused(LedgerOutcome::ProviderRefused);
            return Answer::not_found();
        };
        let request = UpstreamRequest {
            provider,
            method: incoming.method,
            path: path.to_owned(),
            headers: forwarded(&incoming.headers),
            body: shape.forwarded(incoming.body),
            model: shape.model.clone(),
            stream: shape.stream,
        };
        match gateway.forward(request, key, request_id).await {
            Ok(exchange) => permit.stream(exchange, shape, prices),
            Err(UpstreamFailure::NotSent) => {
                permit.refused(LedgerOutcome::ProviderRefused);
                Answer::error(provider, 502, "api_error", "nessa_provider_unreachable")
            }
            Err(UpstreamFailure::Lost) => {
                permit.forfeit();
                Answer::error(provider, 502, "api_error", "nessa_provider_unreachable")
            }
        }
    }
}

const CLIENT_STALL: std::time::Duration = std::time::Duration::from_secs(60);

fn refused_metric(reason: TokenRefusal) {
    tracing::info!(metric = "nessa.egress.token_refused", reason = ?reason, "the egress refused a turn token");
}

const MAX_SETTLE_ATTEMPTS: u32 = 8;

#[derive(Clone, Copy, Eq, PartialEq)]
enum SettleWrite {
    Done,
    Aborted,
    Refused,
}

#[derive(Clone)]
struct Settle {
    work: Arc<Work>,
    store: Arc<dyn EgressStore>,
    attribution: Attribution,
    run: RunRef,
    request_id: RequestId,
}

impl Settle {
    fn refused(&self, outcome: LedgerOutcome, reserved: CostMicros) {
        self.later(outcome, CostMicros::ZERO, reserved);
    }

    fn later(&self, outcome: LedgerOutcome, cost: CostMicros, reserved: CostMicros) {
        if self.work.is_cancelled() {
            return;
        }
        let settle = self.clone();
        let working = self.work.begin();
        tokio::spawn(async move {
            let _ = settle.write(outcome, None, cost, reserved, None).await;
            drop::<Working>(working);
        });
    }

    async fn write(
        &self,
        outcome: LedgerOutcome,
        usage: Option<TokenUsage>,
        cost: CostMicros,
        reserved: CostMicros,
        provider_request_id: Option<String>,
    ) -> SettleWrite {
        let row = self.attribution.row(
            self.request_id,
            &self.run,
            RowEnd {
                outcome,
                usage,
                cost,
                reserved,
                provider_request_id,
            },
        );
        let mut attempt = 0u32;
        loop {
            match self.store.settle(&row).await {
                Ok(()) => return SettleWrite::Done,
                Err(EgressStoreError::NotHolder) => {
                    tracing::error!(request = %self.request_id, outcome = ?row.outcome, "this process no longer holds the ledger; the row is dropped, and the next holder forfeits its permit if it had one");
                    return SettleWrite::Done;
                }
                Err(EgressStoreError::Unavailable(error)) => {
                    attempt = attempt.saturating_add(1);
                    if self.work.is_cancelled() || attempt >= MAX_SETTLE_ATTEMPTS {
                        tracing::error!(%error, attempt, request = %self.request_id, outcome = ?row.outcome, "giving up on settling ledger row after bounded retries or shutdown");
                        return SettleWrite::Aborted;
                    }
                    tracing::warn!(%error, attempt, request = %self.request_id, "the egress could not settle a ledger row yet");
                    let wait = std::time::Duration::from_millis(200u64 << (attempt - 1).min(7));
                    let cancelled = tokio::select! {
                        () = nessa_timer::clock::sleep(wait) => false,
                        () = self.work.cancelled() => true,
                    };
                    if cancelled {
                        tracing::warn!(attempt, request = %self.request_id, outcome = ?row.outcome, "settlement retry cancelled by shutdown");
                        return SettleWrite::Aborted;
                    }
                }
                Err(error) => {
                    tracing::error!(%error, request = %self.request_id, outcome = ?row.outcome, "the ledger refused a row");
                    return SettleWrite::Refused;
                }
            }
        }
    }
}

struct Permit {
    settle: Option<Settle>,
    reserve: CostMicros,
}

impl Drop for Permit {
    fn drop(&mut self) {
        if let Some(settle) = self.settle.take() {
            tracing::error!(request = %settle.request_id, "a permit has no stored row (its work ended, or the store refused the row); writing a forfeit");
            settle.later(LedgerOutcome::Forfeit, self.reserve, self.reserve);
        }
    }
}

impl Permit {
    fn new(settle: Settle, reserve: CostMicros) -> Self {
        Self {
            settle: Some(settle),
            reserve,
        }
    }

    fn settle(&self) -> &Settle {
        self.settle
            .as_ref()
            .expect("a permit is armed until its row is stored")
    }

    async fn end(
        mut self,
        outcome: LedgerOutcome,
        usage: Option<TokenUsage>,
        cost: CostMicros,
        provider_request_id: Option<String>,
    ) {
        match self
            .settle()
            .write(outcome, usage, cost, self.reserve, provider_request_id)
            .await
        {
            SettleWrite::Done | SettleWrite::Aborted => {
                self.settle = None;
            }
            SettleWrite::Refused => {
                if outcome == LedgerOutcome::Forfeit {
                    self.settle = None;
                }
            }
        }
    }

    fn later(self, outcome: LedgerOutcome, cost: CostMicros) {
        let working = self.settle().work.begin();
        tokio::spawn(async move {
            self.end(outcome, None, cost, None).await;
            drop::<Working>(working);
        });
    }

    fn refused(self, outcome: LedgerOutcome) {
        self.later(outcome, CostMicros::ZERO);
    }

    fn forfeit(self) {
        let reserve = self.reserve;
        self.later(LedgerOutcome::Forfeit, reserve);
    }

    fn stream(
        self,
        exchange: UpstreamExchange,
        shape: RequestShape,
        prices: Arc<PriceTable>,
    ) -> Answer {
        let reserve = self.reserve;
        let work = Arc::clone(&self.settle().work);
        let provider = self.settle().attribution.provider;
        let UpstreamExchange {
            status,
            headers,
            provider_request_id,
            mut body,
            usage,
        } = exchange;
        let (sender, receiver) = tokio::sync::mpsc::channel::<Result<Bytes, std::io::Error>>(32);
        let (cut, cut_off) = tokio::sync::oneshot::channel::<()>();
        let mut cut = Some(cut);
        let refused = status >= 400;
        let working = work.begin();
        let permit = self;
        tokio::spawn(async move {
            let _working = working;
            let mut client = Some(sender);
            while let Some(chunk) = body.next().await {
                let chunk = chunk.map_err(|_| std::io::Error::other("the provider stream was cut"));
                if let Some(open) = &client {
                    let sent = tokio::select! {
                        sent = open.send(chunk) => sent.is_ok(),
                        () = nessa_timer::clock::sleep(CLIENT_STALL) => false,
                    };
                    if !sent {
                        if let Some(cut) = cut.take() {
                            let _ = cut.send(());
                        }
                        client = None;
                    }
                }
            }
            drop(client);
            if refused {
                permit
                    .end(
                        LedgerOutcome::ProviderRefused,
                        None,
                        CostMicros::ZERO,
                        provider_request_id,
                    )
                    .await;
                return;
            }
            let report = usage.await.unwrap_or(UpstreamUsage::Missing);
            let known = match report {
                UpstreamUsage::Reported(report) => match normalize(provider, &report, &shape.cache)
                {
                    Usage::Known(usage) => prices
                        .cost(provider, &shape.model, &usage)
                        .map(|cost| (usage, cost)),
                    Usage::Missing => None,
                },
                UpstreamUsage::Missing => None,
            };
            match known {
                Some((usage, cost)) => {
                    permit
                        .end(
                            LedgerOutcome::Settled,
                            Some(usage),
                            cost,
                            provider_request_id,
                        )
                        .await
                }
                None => {
                    permit
                        .end(LedgerOutcome::Forfeit, None, reserve, provider_request_id)
                        .await
                }
            }
        });
        Answer {
            status,
            headers: answered(headers),
            body: tokio_stream_of(receiver, cut_off),
        }
    }
}

fn tokio_stream_of(
    mut receiver: tokio::sync::mpsc::Receiver<Result<Bytes, std::io::Error>>,
    cut_off: tokio::sync::oneshot::Receiver<()>,
) -> BoxStream<'static, Result<Bytes, std::io::Error>> {
    let mut cut_off = Some(cut_off);
    stream::poll_fn(move |context| {
        if let Some(waiting) = cut_off.as_mut() {
            match std::future::Future::poll(std::pin::Pin::new(waiting), context) {
                std::task::Poll::Ready(Ok(())) => {
                    cut_off = None;
                    receiver.close();
                    return std::task::Poll::Ready(Some(Err(std::io::Error::other(
                        "the client stopped reading",
                    ))));
                }
                std::task::Poll::Ready(Err(_)) => cut_off = None,
                std::task::Poll::Pending => {}
            }
        }
        receiver.poll_recv(context)
    })
    .boxed()
}

pub const MAX_RECORDED_MODEL_BYTES: usize = 256;

fn recorded_model(named: &str) -> String {
    let mut end = named.len().min(MAX_RECORDED_MODEL_BYTES);
    while !named.is_char_boundary(end) {
        end -= 1;
    }
    named[..end].to_owned()
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    use async_trait::async_trait;
    use nessa_agent_launch::protocol::{OriginKind, Payer};

    use super::*;
    use crate::application::store::{AccountsAt, Held, RowPage, RowQuery, UsageRead};
    use crate::domain::{LedgerRow, RunRef};

    struct UnavailableStore {
        settle_calls: AtomicUsize,
    }

    #[async_trait]
    impl UsageRead for UnavailableStore {
        async fn rows(&self, _: &RowQuery) -> Result<RowPage, EgressStoreError> {
            Err(EgressStoreError::Unavailable("down".into()))
        }
        async fn accounts(&self) -> Result<AccountsAt, EgressStoreError> {
            Err(EgressStoreError::Unavailable("down".into()))
        }
        async fn spend(&self) -> Result<AccountsAt, EgressStoreError> {
            Err(EgressStoreError::Unavailable("down".into()))
        }
    }

    #[async_trait]
    impl EgressStore for UnavailableStore {
        async fn admit(&self, _: &AdmitRequest) -> Result<Admission, EgressStoreError> {
            Err(EgressStoreError::Unavailable("down".into()))
        }
        async fn settle(&self, _: &LedgerRow) -> Result<(), EgressStoreError> {
            self.settle_calls.fetch_add(1, Ordering::SeqCst);
            Err(EgressStoreError::Unavailable("down".into()))
        }
        async fn hold(&self, _: u64) -> Result<Held, EgressStoreError> {
            Err(EgressStoreError::Unavailable("down".into()))
        }
        async fn revoked(&self, _: &RunRef) -> Result<bool, EgressStoreError> {
            Err(EgressStoreError::Unavailable("down".into()))
        }
        async fn reconcile(&self) -> Result<u64, EgressStoreError> {
            Err(EgressStoreError::Unavailable("down".into()))
        }
    }

    #[tokio::test]
    async fn settle_write_exits_promptly_when_work_is_cancelled() {
        let work = Arc::new(Work::default());
        let store = Arc::new(UnavailableStore {
            settle_calls: AtomicUsize::new(0),
        });
        let settle = Settle {
            work: Arc::clone(&work),
            store: store.clone(),
            attribution: Attribution {
                organization: "org".into(),
                owning_group: "grp".into(),
                initiator: "usr".into(),
                origin_kind: OriginKind::Person,
                payer: Payer {
                    kind: nessa_agent_launch::protocol::PayerKind::Team,
                    group: "grp".into(),
                    fallback: false,
                },
                provider: EgressProvider::Anthropic,
                model: "m".into(),
                price_version: "v1".into(),
            },
            run: RunRef {
                store: nessa_deployment_core::StoreIncarnation::from_bytes([1; 16]),
                conversation: "c1".into(),
                turn: "t1".into(),
                run_epoch: nessa_deployment_core::Epoch::new(1).unwrap(),
            },
            request_id: RequestId::from_bytes([2; 16]),
        };
        settle.refused(
            LedgerOutcome::ProviderRefused,
            CostMicros::new(10).unwrap(),
        );
        // Wait for at least one attempt, then cancel shutdown and ensure drain completes promptly.
        tokio::time::sleep(Duration::from_millis(30)).await;
        work.cancel();
        assert!(work.drained(Duration::from_millis(500)).await);
        assert!(store.settle_calls.load(Ordering::SeqCst) >= 1);
    }
}
