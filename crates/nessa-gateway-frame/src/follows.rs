use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_auth::domain::PrincipalId;
use nessa_gateway_follows::{Followed, NotRead, Place, Read, Row, Then, Woken};
use nessa_product_values::SharedRefusal;
use nessa_types::app_identity::ExtensionAppId;
use serde_json::Value;

use crate::connection::ConnectionId;

#[derive(Clone)]
pub struct FollowAsk {
    pub connection: ConnectionId,
    pub session: AuthenticatedSession,
    pub person: PrincipalId,
    pub app: Option<ExtensionAppId>,
    pub method: &'static str,
    pub params: Value,
}

#[async_trait]
pub trait FollowCheck: Send + Sync + 'static {
    async fn check(&self, session: &AuthenticatedSession) -> Result<(), NotRead>;
}

pub struct FollowSource(Box<dyn Followed<Caller = AuthenticatedSession, Change = Value>>);

impl FollowSource {
    pub fn of<S>(source: S) -> Self
    where
        S: Followed<Caller = AuthenticatedSession>,
    {
        Self(Box::new(JsonFollowed(source)))
    }
}

#[async_trait]
impl Followed for FollowSource {
    type Caller = AuthenticatedSession;
    type Change = Value;

    async fn changed(&mut self) -> Woken {
        self.0.changed().await
    }

    async fn read(
        &mut self,
        caller: &AuthenticatedSession,
        after: Option<&Place>,
    ) -> Result<Read<Value>, NotRead> {
        self.0.read(caller, after).await
    }

    fn gathers(&self) -> Duration {
        self.0.gathers()
    }
}

struct JsonFollowed<S>(S);

#[async_trait]
impl<S> Followed for JsonFollowed<S>
where
    S: Followed<Caller = AuthenticatedSession>,
{
    type Caller = AuthenticatedSession;
    type Change = Value;

    async fn changed(&mut self) -> Woken {
        self.0.changed().await
    }

    async fn read(
        &mut self,
        caller: &AuthenticatedSession,
        after: Option<&Place>,
    ) -> Result<Read<Value>, NotRead> {
        let read = self.0.read(caller, after).await?;
        let unavailable = |_| NotRead::Again(Some(SharedRefusal::Unavailable.into()));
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
        self.0.gathers()
    }
}

pub struct ReadyFollow {
    pub follow_id: String,
    pub after: Option<String>,
    pub source: FollowSource,
    pub check: Option<Arc<dyn FollowCheck>>,
}

impl ReadyFollow {
    pub fn new(follow_id: String, after: Option<String>, source: FollowSource) -> Self {
        Self {
            follow_id,
            after,
            source,
            check: None,
        }
    }

    #[must_use]
    pub fn with_check(mut self, check: Arc<dyn FollowCheck>) -> Self {
        self.check = Some(check);
        self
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
    use nessa_product_values::ErrorCode;
    use serde::Serialize;
    use serde_json::json;

    #[derive(Serialize)]
    struct SampleChange {
        name: &'static str,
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
            _caller: &AuthenticatedSession,
            after: Option<&Place>,
        ) -> Result<Read<SampleChange>, NotRead> {
            Ok(Read {
                start: after.is_none(),
                changes: vec![Row {
                    change: SampleChange { name: "row" },
                    place: Some(Place::new("p1")),
                }],
                then: Then::Rest {
                    place: Some(Place::new("p1")),
                    facts: vec![SampleChange { name: "fact" }],
                    look_again: Some(Duration::from_secs(2)),
                },
            })
        }

        fn gathers(&self) -> Duration {
            self.gathers
        }
    }

    struct SampleCheck;

    #[async_trait]
    impl FollowCheck for SampleCheck {
        async fn check(&self, _session: &AuthenticatedSession) -> Result<(), NotRead> {
            Ok(())
        }
    }

    struct SampleOpener;

    impl OpensFollows for SampleOpener {
        fn methods(&self) -> &'static [&'static str] {
            &["sample.follow"]
        }

        fn open(&self, ask: FollowAsk) -> Result<ReadyFollow, &'static str> {
            let follow_id = ask
                .params
                .get("followId")
                .and_then(Value::as_str)
                .ok_or(SharedRefusal::InvalidRequest.code())?
                .to_owned();
            let source = FollowSource::of(SampleFollowed {
                gathers: Duration::from_millis(50),
            });
            Ok(ReadyFollow::new(follow_id, None, source).with_check(Arc::new(SampleCheck)))
        }
    }

    #[tokio::test]
    async fn follow_openers_dispatches_and_adapts_typed_sources() {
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
        assert!(ready.check.is_some());
        assert_eq!(ready.source.gathers(), Duration::from_millis(50));
        assert_eq!(ready.source.changed().await, Woken::Changed);
        let read = ready.source.read(&session, None).await.unwrap();
        assert!(read.start);
        assert_eq!(read.changes.len(), 1);
        assert_eq!(read.changes[0].change, json!({ "name": "row" }));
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

    #[test]
    #[should_panic(expected = "sample.follow has two follow openers")]
    fn duplicate_follow_method_panics() {
        let _ = FollowOpeners::new()
            .and(Arc::new(SampleOpener))
            .and(Arc::new(SampleOpener));
    }
}
