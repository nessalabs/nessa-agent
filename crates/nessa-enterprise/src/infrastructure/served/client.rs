use super::tls::{self, TlsRootPins};
use crate::application::{
    apply_answer, bind_answer, feed_answer, join_answer, AdminChange, Answer, ApplyAnswer,
    AuthorityApply, AuthorityFeed, Call, FeedAnswer, FrameProof, JoinAnswer, JoinTarget,
    OrgBindAnswer,
};
use crate::domain::{
    Acceptance, AuthorityAddress, Binding, CallerProof, Change, EnterpriseId, HeldMark,
    Milliseconds, Observed, Refusal, Revision, VerifiedEmail, NONCE_BYTES,
};
use crate::infrastructure::caller_proof::{admin_intent, claim, request_digest};
use crate::infrastructure::wire::{decode_response, encode_request, unproven_request};
use async_trait::async_trait;
use http::{header, Method, Request, StatusCode, Uri};
use http_body_util::{BodyExt, Full};
use hyper::body::Bytes;
use hyper::client::conn::http1;
use hyper_util::rt::TokioIo;
use nessa_auth::adapters::org_statement::{self, StatementSigner};
use nessa_auth::application::ports::Clock;
use nessa_auth::domain::org_statement::{OrgStatement, StatementBody, MAX_CALL_LIFE_MS};
use nessa_auth::domain::{OrganizationId, PersonName};
use nessa_deployment::application::WorkloadIdentity;
use rustls::pki_types::ServerName;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;

const DEFAULT_TIMEOUT: Duration = Duration::from_secs(10);

pub struct ServedAuthority {
    address: AuthorityAddress,
    pins: TlsRootPins,
    identity: Arc<dyn WorkloadIdentity>,
    signer: Arc<dyn StatementSigner>,
    organization: OrganizationId,
    clock: Arc<dyn Clock>,
    connect_override: Option<SocketAddr>,
    timeout: Duration,
    next_id: AtomicU64,
}

impl ServedAuthority {
    pub fn new(
        address: AuthorityAddress,
        pins: TlsRootPins,
        identity: Arc<dyn WorkloadIdentity>,
        signer: Arc<dyn StatementSigner>,
        organization: OrganizationId,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            address,
            pins,
            identity,
            signer,
            organization,
            clock,
            connect_override: None,
            timeout: DEFAULT_TIMEOUT,
            next_id: AtomicU64::new(1),
        }
    }

    pub fn with_connect_addr(mut self, addr: SocketAddr) -> Self {
        self.connect_override = Some(addr);
        self
    }

    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    pub fn pins(&self) -> &TlsRootPins {
        &self.pins
    }

    pub fn address(&self) -> &AuthorityAddress {
        &self.address
    }

    pub async fn admin(
        &self,
        enterprise: &EnterpriseId,
        session: String,
        expected: Revision,
        change: AdminChange,
    ) -> Option<Answer> {
        let intent = admin_intent(enterprise, self.address.origin(), &change, expected);
        self.send(
            Call::Admin {
                session,
                expected,
                change,
            },
            Some(intent),
        )
        .await
    }

    async fn send(&self, call: Call, intent: Option<[u8; 32]>) -> Option<Answer> {
        nessa_timer::clock::timeout(self.timeout, self.send_once(call, intent))
            .await
            .ok()
            .flatten()
    }

    async fn send_once(&self, call: Call, intent: Option<[u8; 32]>) -> Option<Answer> {
        let credentials = self.identity.credentials().await.ok()?;
        let dialing = tls::dialing_pinned(&credentials, self.pins.clone()).ok()?;
        let uri: Uri = self.address.origin().as_str().parse().ok()?;
        let authority = uri.authority()?;
        let host = authority.host().trim_matches(['[', ']']);
        let port = authority.port_u16().unwrap_or(443);
        let server_name = ServerName::try_from(host.to_owned()).ok()?;

        let tcp = match self.connect_override {
            Some(addr) => TcpStream::connect(addr).await.ok()?,
            None => TcpStream::connect((host, port)).await.ok()?,
        };
        let tls_stream = TlsConnector::from(dialing.config)
            .connect(server_name, tcp)
            .await
            .ok()?;

        let mut nonce = [0u8; NONCE_BYTES];
        getrandom::fill(&mut nonce).ok()?;
        let id = self.next_id.fetch_add(1, Ordering::Relaxed).to_string();
        let unproven = unproven_request(&id, &call);
        let request = request_digest(&unproven);
        let issued_at_ms = Milliseconds::new(self.clock.unix_milliseconds()).ok()?;
        let until_ms = issued_at_ms.get().saturating_add(MAX_CALL_LIFE_MS);

        let observed = Observed {
            channel: dialing.leaf_spki_sha256,
            audience: self.address.origin().clone(),
            request,
            intent,
        };
        let caller_proof =
            CallerProof::expected(observed, self.organization.clone(), issued_at_ms, nonce);
        let statement_obj = OrgStatement::new(
            self.organization.clone(),
            self.signer.public_key(),
            issued_at_ms.get(),
            until_ms,
            StatementBody::EnterpriseCall {
                claim: claim(&caller_proof),
            },
        )
        .ok()?;
        let statement = org_statement::seal(&statement_obj, self.signer.as_ref()).ok()?;
        let frame = encode_request(&id, &call, &FrameProof { statement, nonce }).ok()?;
        let body_bytes = serde_json::to_vec(&frame).ok()?;

        let (mut sender, conn) = http1::handshake(TokioIo::new(tls_stream)).await.ok()?;
        let _driver = AbortOnDrop(tokio::spawn(async move {
            let _ = conn.await;
        }));

        let http_request = Request::builder()
            .method(Method::POST)
            .uri("/call")
            .header(header::HOST, authority.as_str())
            .header(header::CONTENT_TYPE, "application/json")
            .body(Full::new(Bytes::from(body_bytes)))
            .ok()?;

        let response = sender.send_request(http_request).await.ok()?;
        if response.status() != StatusCode::OK {
            return None;
        }
        let collected = response.into_body().collect().await.ok()?;

        let text = String::from_utf8(collected.to_bytes().to_vec()).ok()?;
        let decoded = decode_response(&text).ok()?;
        if decoded.id != id {
            return None;
        }
        Some(decoded.answer)
    }
}

struct AbortOnDrop(tokio::task::JoinHandle<()>);

impl Drop for AbortOnDrop {
    fn drop(&mut self) {
        self.0.abort();
    }
}

#[async_trait]
impl AuthorityFeed for ServedAuthority {
    async fn view(&self, organization: &OrganizationId, after: Option<HeldMark>) -> FeedAnswer {
        let Some(answer) = self
            .send(
                Call::View {
                    organization: organization.clone(),
                    after,
                },
                None,
            )
            .await
        else {
            return FeedAnswer::Unreachable;
        };
        feed_answer(answer)
    }
}

#[async_trait]
impl AuthorityApply for ServedAuthority {
    async fn apply(&self, organization: &OrganizationId, change: Change) -> ApplyAnswer {
        if organization != &self.organization {
            return ApplyAnswer::Refused(Refusal::NotPermitted);
        }
        let Some(call) = crate::application::organization_call(organization, change) else {
            return ApplyAnswer::Refused(Refusal::NotPermitted);
        };
        let Some(answer) = self.send(call, None).await else {
            return ApplyAnswer::Unreachable;
        };
        apply_answer(answer)
    }

    async fn bind(
        &self,
        organization: &OrganizationId,
        binding: Binding,
        email: Option<VerifiedEmail>,
        display_name: PersonName,
    ) -> OrgBindAnswer {
        if organization != &self.organization {
            return OrgBindAnswer::Refused(Refusal::NotPermitted);
        }
        let Some(answer) = self
            .send(
                Call::Bind {
                    binding,
                    email,
                    display_name,
                },
                None,
            )
            .await
        else {
            return OrgBindAnswer::Unreachable;
        };
        bind_answer(answer)
    }
}

#[async_trait]
impl JoinTarget for ServedAuthority {
    async fn join(&self, acceptance: Acceptance) -> JoinAnswer {
        let enterprise = acceptance.enterprise.clone();
        let Some(answer) = self.send(Call::Join { acceptance }, None).await else {
            return JoinAnswer::Unreachable;
        };
        join_answer(enterprise, answer)
    }
}

#[async_trait]
impl crate::application::AuthorityAdmin for ServedAuthority {
    async fn relay_admin(
        &self,
        enterprise: &EnterpriseId,
        caller: crate::application::AdminCaller<'_>,
        expected: Revision,
        change: AdminChange,
    ) -> crate::application::AdminRelayAnswer {
        let crate::application::AdminCaller::Token(session) = caller else {
            return crate::application::AdminRelayAnswer::SessionInvalid;
        };
        let Some(answer) = self
            .admin(enterprise, session.to_owned(), expected, change)
            .await
        else {
            return crate::application::AdminRelayAnswer::Unavailable;
        };
        crate::application::admin_relay_answer(answer, expected)
    }

    async fn admin_people(
        &self,
        person: &crate::domain::PersonId,
        query: Option<&str>,
        after: Option<&crate::domain::PersonId>,
        standing: Option<crate::domain::Standing>,
    ) -> crate::application::AdminPeopleAnswer {
        let Some(answer) = self
            .send(
                Call::AdminPeople {
                    person: person.clone(),
                    query: query.map(str::to_owned),
                    after: after.cloned(),
                    standing,
                },
                None,
            )
            .await
        else {
            return crate::application::AdminPeopleAnswer::Unavailable;
        };
        crate::application::admin_people_answer(answer)
    }

    fn authority_origin(&self) -> Option<nessa_types::http_origin::HttpOrigin> {
        Some(self.address.origin().clone())
    }
}
