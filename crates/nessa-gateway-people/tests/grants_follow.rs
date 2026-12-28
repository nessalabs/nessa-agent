use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};

use nessa_auth::application::session::AuthenticatedSession;
use nessa_auth::{domain::CredentialId, domain::OrganizationId, domain::PrincipalId};
use nessa_contract_people::methods::names::GRANTS_FOLLOW;
use nessa_conversation::application::{
    ConversationError, ConversationFuture, GrantHeld, GrantLogEntry, GrantLogPlace, GrantLogRead,
    HeldGrant, ReceiverAuthority, RevisionHold, ShareGrantChange, ShareGrantList,
    ShareGrantReceipt, ShareGrants,
};
use nessa_conversation::domain::{ReceiverBinding, ToolPolicy};
use nessa_gateway_follows::{Followed, NotRead, Place, Then, Woken};
use nessa_gateway_frame::testing::person;
use nessa_gateway_frame::{ConnectionIds, FollowAsk, FollowCaller, OpensFollows};
use nessa_gateway_people::{Grants, GrantsFollow};
use nessa_product_values::{ErrorCode, SharedRefusal};
use nessa_session_view::domain::ConversationId;
use nessa_session_view::read_scope::ReadRefusal;
use serde_json::json;
use tokio::sync::watch;

struct StubReceivers {
    answer: Result<Option<ReceiverBinding>, ReadRefusal>,
}

impl ReceiverAuthority for StubReceivers {
    fn resolve<'a>(
        &'a self,
        _credential_id: &'a CredentialId,
    ) -> Pin<Box<dyn Future<Output = Result<Option<ReceiverBinding>, ReadRefusal>> + Send + 'a>>
    {
        let answer = self.answer.clone();
        Box::pin(async move { answer })
    }
}

struct StubGrants {
    changes: watch::Sender<u64>,
    seen: Mutex<Vec<(String, Option<GrantLogPlace>)>>,
    reply: Mutex<Result<GrantLogRead, ConversationError>>,
}

impl StubGrants {
    fn answering(reply: Result<GrantLogRead, ConversationError>) -> Self {
        Self {
            changes: watch::channel(0).0,
            seen: Mutex::new(Vec::new()),
            reply: Mutex::new(reply),
        }
    }
}

impl ShareGrants for StubGrants {
    fn held_grant<'a>(
        &'a self,
        _id: &'a ConversationId,
        _receiver_id: &'a str,
    ) -> ConversationFuture<'a, Option<HeldGrant>> {
        Box::pin(async { Ok(None) })
    }

    fn change(&self, _change: ShareGrantChange) -> ConversationFuture<'_, ShareGrantReceipt> {
        Box::pin(async { Err(ConversationError::Metadata) })
    }

    fn grants<'a>(&'a self, _id: &'a ConversationId) -> ConversationFuture<'a, ShareGrantList> {
        Box::pin(async { Err(ConversationError::Metadata) })
    }

    fn policy_at<'a>(
        &'a self,
        _id: &'a ConversationId,
        _receiver_id: &'a str,
        _policy_revision: u64,
    ) -> ConversationFuture<'a, Option<ToolPolicy>> {
        Box::pin(async { Ok(None) })
    }

    fn hold_revision<'a>(
        &'a self,
        _id: &'a ConversationId,
        _receiver_id: &'a str,
        _policy_revision: u64,
    ) -> ConversationFuture<'a, RevisionHold> {
        Box::pin(async { Ok(RevisionHold::vacant()) })
    }

    fn grant_log_changes(&self) -> watch::Receiver<u64> {
        self.changes.subscribe()
    }

    fn grant_log_since<'a>(
        &'a self,
        receiver_id: &'a str,
        after: Option<GrantLogPlace>,
    ) -> ConversationFuture<'a, GrantLogRead> {
        self.seen
            .lock()
            .unwrap()
            .push((receiver_id.to_owned(), after));
        let reply = self.reply.lock().unwrap().clone();
        Box::pin(async move { reply })
    }
}

fn binding(session: &AuthenticatedSession) -> ReceiverBinding {
    ReceiverBinding {
        credential_id: session.context().credential_id().clone(),
        receiver_id: "receiver-1".into(),
        organization_id: OrganizationId::new("org-1").unwrap(),
        owner_id: PrincipalId::new("user-1").unwrap(),
        access_epoch: 1,
        active: true,
    }
}

fn ask(method: &'static str, params: serde_json::Value) -> FollowAsk {
    let session = person("user-1", "org-1");
    FollowAsk {
        connection: ConnectionIds::default().next(),
        person: session.context().principal_id().clone(),
        session,
        app: None,
        method,
        params,
    }
}

#[test]
fn open_validates_method_and_params() {
    let opener = GrantsFollow::new(None);
    assert_eq!(opener.methods(), &[GRANTS_FOLLOW]);

    let ready = opener
        .open(ask(
            GRANTS_FOLLOW,
            json!({ "followId": "g1", "after": "inc:3" }),
        ))
        .unwrap();
    assert_eq!(ready.follow_id, "g1");
    assert_eq!(ready.after.as_deref(), Some("inc:3"));
    assert!(ready.check.is_none());

    assert_eq!(
        opener
            .open(ask(
                GRANTS_FOLLOW,
                json!({ "followId": "g1", "after": null })
            ))
            .err(),
        Some(SharedRefusal::InvalidRequest.code())
    );
    assert_eq!(
        opener.open(ask(GRANTS_FOLLOW, json!({}))).err(),
        Some(SharedRefusal::InvalidRequest.code())
    );
    assert_eq!(
        opener
            .open(ask("other.follow", json!({ "followId": "g1" })))
            .err(),
        Some(SharedRefusal::NotSupported.code())
    );
}

#[tokio::test]
async fn read_returns_rows_and_parses_after_place() {
    let session = person("user-1", "org-1");
    let grants = Arc::new(StubGrants::answering(Ok(GrantLogRead {
        start: true,
        head: GrantLogPlace {
            incarnation: "inc-a".into(),
            position: 7,
        },
        entries: vec![
            GrantLogEntry {
                conversation_id: "chat-1".into(),
                held: Some(GrantHeld {
                    capabilities: "read+comment".into(),
                    policy_revision: 4,
                }),
                position: Some(5),
            },
            GrantLogEntry {
                conversation_id: "chat-2".into(),
                held: None,
                position: Some(7),
            },
        ],
    })));
    let receivers: Arc<dyn ReceiverAuthority> = Arc::new(StubReceivers {
        answer: Ok(Some(binding(&session))),
    });
    let opener = GrantsFollow::new(Some((receivers, grants.clone())));
    let mut ready = opener
        .open(ask(GRANTS_FOLLOW, json!({ "followId": "g1" })))
        .unwrap();

    let caller = FollowCaller::unguarded(session);
    let place = Place::new("inc-a:2");
    let read = ready.source.read(&caller, Some(&place)).await.unwrap();
    assert!(read.start);
    assert_eq!(read.changes.len(), 2);
    assert_eq!(
        read.changes[0].change,
        json!({
            "sessionId": "chat-1",
            "grant": { "capabilities": "read+comment", "revision": "4" }
        })
    );
    assert_eq!(read.changes[0].place, Some(Place::new("inc-a:5")));
    assert_eq!(read.changes[1].change, json!({ "sessionId": "chat-2" }));
    assert_eq!(
        read.then,
        Then::Rest {
            place: Some(Place::new("inc-a:7")),
            facts: Vec::new(),
            look_again: None,
        }
    );

    let seen = grants.seen.lock().unwrap().clone();
    assert_eq!(
        seen,
        vec![(
            "receiver-1".into(),
            Some(GrantLogPlace {
                incarnation: "inc-a".into(),
                position: 2,
            })
        )]
    );
}

#[tokio::test]
async fn read_maps_unconfigured_unpaired_and_refusals() {
    let session = person("user-1", "org-1");

    let mut unconfigured = Grants::new(None);
    assert_eq!(unconfigured.changed().await, Woken::Closed);
    assert_eq!(
        unconfigured.read(&session, None).await.err(),
        Some(NotRead::Refused(SharedRefusal::NotSupported.into()))
    );

    let grants: Arc<dyn ShareGrants> =
        Arc::new(StubGrants::answering(Err(ConversationError::Metadata)));

    let mut unpaired = Grants::new(Some((
        Arc::new(StubReceivers { answer: Ok(None) }),
        grants.clone(),
    )));
    assert_eq!(
        unpaired.read(&session, None).await.err(),
        Some(NotRead::Refused(SharedRefusal::NotAllowed.into()))
    );

    let mut unauthorized = Grants::new(Some((
        Arc::new(StubReceivers {
            answer: Err(ReadRefusal::Unauthorized),
        }),
        grants.clone(),
    )));
    assert_eq!(
        unauthorized.read(&session, None).await.err(),
        Some(NotRead::Refused(SharedRefusal::NotSignedIn.into()))
    );

    let mut unverifiable = Grants::new(Some((
        Arc::new(StubReceivers {
            answer: Err(ReadRefusal::Unverifiable),
        }),
        grants.clone(),
    )));
    assert_eq!(
        unverifiable.read(&session, None).await.err(),
        Some(NotRead::Again(Some(SharedRefusal::Busy.into())))
    );

    let mut unavailable = Grants::new(Some((
        Arc::new(StubReceivers {
            answer: Ok(Some(binding(&session))),
        }),
        grants,
    )));
    assert_eq!(
        unavailable.read(&session, None).await.err(),
        Some(NotRead::Again(Some(SharedRefusal::Unavailable.into())))
    );
}

#[tokio::test]
async fn changed_wakes_when_grant_log_updates() {
    let session = person("user-1", "org-1");
    let grants = Arc::new(StubGrants::answering(Err(ConversationError::Metadata)));
    let receivers: Arc<dyn ReceiverAuthority> = Arc::new(StubReceivers {
        answer: Ok(Some(binding(&session))),
    });
    let mut source = Grants::new(Some((receivers, grants.clone())));
    grants.changes.send_replace(1);
    assert_eq!(source.changed().await, Woken::Changed);
}
