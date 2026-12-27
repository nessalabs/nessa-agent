use std::any::Any;
use std::collections::BTreeMap;
use std::marker::PhantomData;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_auth::domain::PrincipalId;
use nessa_gateway_follows::{Followed, NotRead, Place, Read, Row, Then, Woken};
use nessa_product_values::{ErrorCode, SharedRefusal};
use nessa_types::app_identity::ExtensionAppId;
use serde_json::Value;

use crate::connection::ConnectionId;

pub const MOST_EVENT_READERS: usize = 8;

#[derive(Clone)]
pub struct FollowAsk {
    pub connection: ConnectionId,
    pub session: AuthenticatedSession,
    pub person: PrincipalId,
    pub app: Option<ExtensionAppId>,
    pub method: &'static str,
    pub params: Value,
}

pub struct Admitted<P> {
    pub session: AuthenticatedSession,
    pub proof: P,
}

pub struct FollowCaller {
    inner: Box<dyn Any + Send + Sync>,
}

impl FollowCaller {
    pub fn unguarded(session: AuthenticatedSession) -> Self {
        Self {
            inner: Box::new(session),
        }
    }
}

#[async_trait]
pub trait FollowCheck: Send + Sync + 'static {
    type Proof: Send + Sync + 'static;

    async fn check(&self, session: &AuthenticatedSession) -> Result<Self::Proof, NotRead>;
}

#[async_trait]
trait ErasedFollowCheck: Send + Sync + 'static {
    async fn admit(&self, session: AuthenticatedSession) -> Result<FollowCaller, NotRead>;
}

struct ErasedCheck<C>(C);

#[async_trait]
impl<C> ErasedFollowCheck for ErasedCheck<C>
where
    C: FollowCheck,
{
    async fn admit(&self, session: AuthenticatedSession) -> Result<FollowCaller, NotRead> {
        let proof = self.0.check(&session).await?;
        Ok(FollowCaller {
            inner: Box::new(Admitted { session, proof }),
        })
    }
}

#[derive(Clone)]
pub struct FollowGuard(Arc<dyn ErasedFollowCheck>);

impl FollowGuard {
    pub async fn admit(&self, session: AuthenticatedSession) -> Result<FollowCaller, NotRead> {
        self.0.admit(session).await
    }
}

pub struct FollowSource(Box<dyn Followed<Caller = FollowCaller, Change = Value>>);

#[async_trait]
impl Followed for FollowSource {
    type Caller = FollowCaller;
    type Change = Value;

    async fn changed(&mut self) -> Woken {
        self.0.changed().await
    }

    async fn read(
        &mut self,
        caller: &FollowCaller,
        after: Option<&Place>,
    ) -> Result<Read<Value>, NotRead> {
        self.0.read(caller, after).await
    }

    fn gathers(&self) -> Duration {
        self.0.gathers()
    }
}

struct UnguardedFollowed<S> {
    follow_id: String,
    source: S,
}

#[async_trait]
impl<S> Followed for UnguardedFollowed<S>
where
    S: Followed<Caller = AuthenticatedSession>,
{
    type Caller = FollowCaller;
    type Change = S::Change;

    async fn changed(&mut self) -> Woken {
        self.source.changed().await
    }

    async fn read(
        &mut self,
        caller: &FollowCaller,
        after: Option<&Place>,
    ) -> Result<Read<S::Change>, NotRead> {
        let Some(session) = caller.inner.downcast_ref::<AuthenticatedSession>() else {
            tracing::error!(
                follow = %self.follow_id,
                why = "caller did not match unguarded follow source",
                "a followed thing broke its contract",
            );
            return Err(NotRead::Again(Some(SharedRefusal::Unavailable.into())));
        };
        self.source.read(session, after).await
    }

    fn gathers(&self) -> Duration {
        self.source.gathers()
    }
}

struct GuardedFollowed<P, S> {
    follow_id: String,
    source: S,
    proof: PhantomData<fn() -> P>,
}

#[async_trait]
impl<P, S> Followed for GuardedFollowed<P, S>
where
    P: Send + Sync + 'static,
    S: Followed<Caller = Admitted<P>>,
{
    type Caller = FollowCaller;
    type Change = S::Change;

    async fn changed(&mut self) -> Woken {
        self.source.changed().await
    }

    async fn read(
        &mut self,
        caller: &FollowCaller,
        after: Option<&Place>,
    ) -> Result<Read<S::Change>, NotRead> {
        let Some(admitted) = caller.inner.downcast_ref::<Admitted<P>>() else {
            tracing::error!(
                follow = %self.follow_id,
                why = "caller proof did not match guarded follow source",
                "a followed thing broke its contract",
            );
            return Err(NotRead::Again(Some(SharedRefusal::Unavailable.into())));
        };
        self.source.read(admitted, after).await
    }

    fn gathers(&self) -> Duration {
        self.source.gathers()
    }
}

struct JsonFollowed<S> {
    follow_id: String,
    inner: S,
}

#[async_trait]
impl<S> Followed for JsonFollowed<S>
where
    S: Followed<Caller = FollowCaller>,
{
    type Caller = FollowCaller;
    type Change = Value;

    async fn changed(&mut self) -> Woken {
        self.inner.changed().await
    }

    async fn read(
        &mut self,
        caller: &FollowCaller,
        after: Option<&Place>,
    ) -> Result<Read<Value>, NotRead> {
        let read = self.inner.read(caller, after).await?;
        let unavailable = |error| {
            tracing::error!(
                follow = %self.follow_id,
                why = "a change is not JSON",
                %error,
                "a followed thing broke its contract",
            );
            NotRead::Again(Some(SharedRefusal::Unavailable.into()))
        };
        let mut changes = Vec::with_capacity(read.changes.len());
        for row in read.changes {
            changes.push(Row {
                change: serde_json::to_value(row.change).map_err(unavailable)?,
                place: row.place,
            });
        }
        let then = match read.then {
            Then::ReadOn(place) => Then::ReadOn(place),
            Then::Rest {
                place,
                facts,
                look_again,
            } => {
                let mut encoded = Vec::with_capacity(facts.len());
                for fact in facts {
                    encoded.push(serde_json::to_value(fact).map_err(unavailable)?);
                }
                Then::Rest {
                    place,
                    facts: encoded,
                    look_again,
                }
            }
        };
        Ok(Read {
            start: read.start,
            changes,
            then,
        })
    }

    fn gathers(&self) -> Duration {
        self.inner.gathers()
    }
}

pub struct ReadyFollow {
    pub follow_id: String,
    pub after: Option<String>,
    pub source: FollowSource,
    pub check: Option<FollowGuard>,
}

impl ReadyFollow {
    pub fn new<S>(follow_id: String, after: Option<String>, source: S) -> Self
    where
        S: Followed<Caller = AuthenticatedSession>,
    {
        let source = FollowSource(Box::new(JsonFollowed {
            follow_id: follow_id.clone(),
            inner: UnguardedFollowed {
                follow_id: follow_id.clone(),
                source,
            },
        }));
        Self {
            follow_id,
            after,
            source,
            check: None,
        }
    }

    pub fn guarded<P, S, C>(
        follow_id: String,
        after: Option<String>,
        source: S,
        check: C,
    ) -> Self
    where
        P: Send + Sync + 'static,
        S: Followed<Caller = Admitted<P>>,
        C: FollowCheck<Proof = P>,
    {
        let source = FollowSource(Box::new(JsonFollowed {
            follow_id: follow_id.clone(),
            inner: GuardedFollowed::<P, S> {
                follow_id: follow_id.clone(),
                source,
                proof: PhantomData,
            },
        }));
        Self {
            follow_id,
            after,
            source,
            check: Some(FollowGuard(Arc::new(ErasedCheck(check)))),
        }
    }
}

pub fn none_is_null(params: &Value, options: &[&str]) -> Result<(), &'static str> {
    let is_null = |name: &&str| params.get(*name).is_some_and(Value::is_null);
    if options.iter().any(is_null) {
        return Err(SharedRefusal::InvalidRequest.code());
    }
    Ok(())
}

pub fn not_admitted(code: &'static str) -> NotRead {
    let refusal = nessa_gateway_follows::Refusal {
        code,
        details: None,
    };
    if SharedRefusal::passes(code) {
        NotRead::Again(Some(refusal))
    } else {
        NotRead::Refused(refusal)
    }
}

pub trait OpensFollows: Send + Sync {
    fn methods(&self) -> &'static [&'static str];

    fn open(&self, ask: FollowAsk) -> Result<ReadyFollow, &'static str>;
}

#[derive(Clone, Default)]
pub struct FollowOpeners {
    by_method: BTreeMap<&'static str, Arc<dyn OpensFollows>>,
}

impl FollowOpeners {
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn and(mut self, opener: Arc<dyn OpensFollows>) -> Self {
        for &method in opener.methods() {
            assert!(
                self.by_method.insert(method, opener.clone()).is_none(),
                "{method} has two follow openers"
            );
        }
        self
    }

    pub fn answers(&self, method: &str) -> bool {
        self.by_method.contains_key(method)
    }

    pub fn method(&self, name: &str) -> Option<&'static str> {
        self.by_method.get_key_value(name).map(|(&method, _)| method)
    }

    pub fn open(&self, ask: FollowAsk) -> Option<Result<ReadyFollow, &'static str>> {
        let opener = self.by_method.get(ask.method)?;
        Some(opener.open(ask))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::connection::ConnectionIds;
    use crate::testing::person;
    use serde::Serialize;
    use serde_json::json;

    #[derive(Serialize)]
    struct SampleChange {
        name: String,
    }

    struct SampleFollowed {
        gathers: Duration,
    }

    #[async_trait]
    impl Followed for SampleFollowed {
        type Caller = AuthenticatedSession;
        type Change = SampleChange;

        async fn changed(&mut self) -> Woken {
            Woken::Changed
        }

        async fn read(
            &mut self,
            caller: &AuthenticatedSession,
            after: Option<&Place>,
        ) -> Result<Read<SampleChange>, NotRead> {
            Ok(Read {
                start: after.is_none(),
                changes: vec![Row {
                    change: SampleChange {
                        name: caller.context().principal_id().as_str().to_owned(),
                    },
                    place: Some(Place::new("p1")),
                }],
                then: Then::Rest {
                    place: Some(Place::new("p1")),
                    facts: vec![SampleChange {
                        name: "fact".to_owned(),
                    }],
                    look_again: Some(Duration::from_secs(2)),
                },
            })
        }

        fn gathers(&self) -> Duration {
            self.gathers
        }
    }

    struct SampleProof {
        label: String,
    }

    struct GuardedSampleFollowed {
        gathers: Duration,
    }

    #[async_trait]
    impl Followed for GuardedSampleFollowed {
        type Caller = Admitted<SampleProof>;
        type Change = SampleChange;

        async fn changed(&mut self) -> Woken {
            Woken::Changed
        }

        async fn read(
            &mut self,
            caller: &Admitted<SampleProof>,
            after: Option<&Place>,
        ) -> Result<Read<SampleChange>, NotRead> {
            Ok(Read {
                start: after.is_none(),
                changes: vec![Row {
                    change: SampleChange {
                        name: format!(
                            "{}:{}",
                            caller.session.context().principal_id().as_str(),
                            caller.proof.label
                        ),
                    },
                    place: Some(Place::new("g1")),
                }],
                then: Then::Rest {
                    place: Some(Place::new("g1")),
                    facts: Vec::new(),
                    look_again: None,
                },
            })
        }

        fn gathers(&self) -> Duration {
            self.gathers
        }
    }

    struct SampleCheck {
        label: &'static str,
    }

    #[async_trait]
    impl FollowCheck for SampleCheck {
        type Proof = SampleProof;

        async fn check(&self, _session: &AuthenticatedSession) -> Result<SampleProof, NotRead> {
            Ok(SampleProof {
                label: self.label.to_owned(),
            })
        }
    }

    struct SampleOpener;

    impl OpensFollows for SampleOpener {
        fn methods(&self) -> &'static [&'static str] {
            &["sample.follow", "sample.guarded"]
        }

        fn open(&self, ask: FollowAsk) -> Result<ReadyFollow, &'static str> {
            let follow_id = ask
                .params
                .get("followId")
                .and_then(Value::as_str)
                .ok_or(SharedRefusal::InvalidRequest.code())?
                .to_owned();
            if ask.method == "sample.guarded" {
                return Ok(ReadyFollow::guarded(
                    follow_id,
                    None,
                    GuardedSampleFollowed {
                        gathers: Duration::from_millis(25),
                    },
                    SampleCheck { label: "granted" },
                ));
            }
            Ok(ReadyFollow::new(
                follow_id,
                None,
                SampleFollowed {
                    gathers: Duration::from_millis(50),
                },
            ))
        }
    }

    #[tokio::test]
    async fn follow_openers_dispatches_unguarded_sources() {
        let openers = FollowOpeners::new().and(Arc::new(SampleOpener));
        assert!(openers.answers("sample.follow"));
        assert!(!openers.answers("other.follow"));
        let method = openers.method("sample.follow").unwrap();
        let session = person("user-1", "org-1");
        let ask = FollowAsk {
            connection: ConnectionIds::default().next(),
            person: session.context().principal_id().clone(),
            session: session.clone(),
            app: None,
            method,
            params: json!({ "followId": "f1" }),
        };
        let mut ready = openers.open(ask).unwrap().unwrap();
        assert_eq!(ready.follow_id, "f1");
        assert!(ready.check.is_none());
        assert_eq!(ready.source.gathers(), Duration::from_millis(50));
        assert_eq!(ready.source.changed().await, Woken::Changed);
        let caller = FollowCaller::unguarded(session);
        let read = ready.source.read(&caller, None).await.unwrap();
        assert!(read.start);
        assert_eq!(read.changes.len(), 1);
        assert_eq!(read.changes[0].change, json!({ "name": "user-1" }));
        assert_eq!(read.changes[0].place, Some(Place::new("p1")));
        assert_eq!(
            read.then,
            Then::Rest {
                place: Some(Place::new("p1")),
                facts: vec![json!({ "name": "fact" })],
                look_again: Some(Duration::from_secs(2)),
            }
        );
    }

    #[tokio::test]
    async fn ready_follow_guarded_passes_typed_proof_to_source() {
        let openers = FollowOpeners::new().and(Arc::new(SampleOpener));
        let method = openers.method("sample.guarded").unwrap();
        let session = person("user-2", "org-1");
        let ask = FollowAsk {
            connection: ConnectionIds::default().next(),
            person: session.context().principal_id().clone(),
            session: session.clone(),
            app: None,
            method,
            params: json!({ "followId": "f2" }),
        };
        let mut ready = openers.open(ask).unwrap().unwrap();
        assert_eq!(ready.follow_id, "f2");
        assert_eq!(ready.source.gathers(), Duration::from_millis(25));
        let guard = ready.check.expect("guarded follow carries a guard");
        let caller = guard.admit(session).await.unwrap();
        let read = ready.source.read(&caller, None).await.unwrap();
        assert!(read.start);
        assert_eq!(read.changes.len(), 1);
        assert_eq!(read.changes[0].change, json!({ "name": "user-2:granted" }));
        assert_eq!(read.changes[0].place, Some(Place::new("g1")));
    }

    #[test]
    fn none_is_null_rejects_null_and_accepts_absent_or_present() {
        assert_eq!(
            none_is_null(&json!({ "after": null }), &["after"]),
            Err(SharedRefusal::InvalidRequest.code())
        );
        assert_eq!(none_is_null(&json!({ "after": "p1" }), &["after"]), Ok(()));
        assert_eq!(none_is_null(&json!({}), &["after"]), Ok(()));
    }

    #[test]
    fn not_admitted_distinguishes_passing_and_refused_codes() {
        assert!(matches!(
            not_admitted(SharedRefusal::Unavailable.code()),
            NotRead::Again(Some(refusal)) if refusal.code == SharedRefusal::Unavailable.code()
        ));
        assert!(matches!(
            not_admitted(SharedRefusal::NotAllowed.code()),
            NotRead::Refused(refusal) if refusal.code == SharedRefusal::NotAllowed.code()
        ));
    }

    #[test]
    #[should_panic(expected = "sample.follow has two follow openers")]
    fn duplicate_follow_method_panics() {
        let _ = FollowOpeners::new()
            .and(Arc::new(SampleOpener))
            .and(Arc::new(SampleOpener));
    }
}
