#[path = "support/asking.rs"]
mod asking;

use std::sync::{Arc, Mutex};

use asking::{ask, Happened, Said};
use async_trait::async_trait;
use nessa_auth::application::ports::{
    AccessAdmission, AccessError, AccessHold, AccessReader, PortFuture,
};
use nessa_auth::domain::{
    CredentialId, MembershipRole, OrganizationId, Owner, OwnerRef, PrincipalId,
};
use nessa_conversation::application::{
    ChannelError, ConversationCaller, OwnerTransferred, TransferredWork,
};
use nessa_conversation::domain::ProfileId;
use nessa_gateway_frame::testing::{owner, person, SignedIn};
use nessa_gateway_people::{OwnerTransfers, TransferArea};
use nessa_protocol::product::methods::OwnerTransfer;
use serde_json::{json, Value};

const PROJECT: &str = "ch_aaaaaaaaaa";
const CHAT: &str = "00000000-0000-4000-8000-000000000001";

struct Admission(Option<Arc<()>>);

impl AccessAdmission for Admission {
    fn hold<'a>(&'a self, credential: &'a CredentialId) -> PortFuture<'a, AccessHold> {
        Box::pin(async move {
            let kept = self.0.clone().ok_or(AccessError::CredentialRevoked)?;
            let ada = SignedIn::now("ada", "acme", MembershipRole::Admin);
            Ok(AccessHold::held(ada.read(credential).await?, kept))
        })
    }
}

type Asked = (
    String,
    String,
    TransferredWork,
    String,
    Option<ProfileId>,
    usize,
);

struct Transfers {
    fails: Option<ChannelError>,
    fence: Arc<()>,
    asked: Mutex<Vec<Asked>>,
}

#[async_trait]
impl OwnerTransfers for Transfers {
    async fn transfer(
        &self,
        caller: ConversationCaller,
        work: TransferredWork,
        to: Owner,
        profile: Option<ProfileId>,
    ) -> Result<OwnerTransferred, ChannelError> {
        assert_eq!(to.organization().as_str(), "acme");
        self.asked.lock().unwrap().push((
            caller.principal_id.as_str().to_owned(),
            caller.action_id,
            work,
            to.subject().id().to_owned(),
            profile,
            Arc::strong_count(&self.fence),
        ));
        if let Some(error) = self.fails {
            return Err(error);
        }
        let organization = OrganizationId::new("acme").unwrap();
        Ok(OwnerTransferred {
            from: Owner::new(
                organization,
                OwnerRef::Person(PrincipalId::new("ada").unwrap()),
            ),
            to,
            conversations: 2,
        })
    }
}

fn world(fails: Option<ChannelError>) -> (TransferArea, Arc<Transfers>) {
    let fence = Arc::new(());
    let transfers = Arc::new(Transfers {
        fails,
        fence: fence.clone(),
        asked: Mutex::default(),
    });
    let area = TransferArea {
        transfers: Some(transfers.clone()),
        admission: Some(Arc::new(Admission(Some(fence)))),
    };
    (area, transfers)
}

async fn give(area: &TransferArea, params: Value) -> Result<Value, Said> {
    ask::<OwnerTransfer>(area, &owner(person("ada", "acme")), params).await
}

fn project_to(kind: &str, id: &str) -> Value {
    json!({ "requestId": "r1", "channelId": PROJECT, "to": { "kind": kind, "id": id } })
}

fn nothing(code: &'static str) -> Result<Value, Said> {
    Err((Happened::Nothing, code, None))
}

fn unknown(code: &'static str) -> Result<Value, Said> {
    Err((Happened::Unknown, code, None))
}

#[tokio::test]
async fn work_goes_to_a_team_while_its_membership_is_held_still() {
    let (area, transfers) = world(None);
    let given = give(&area, project_to("group", "team")).await;
    assert_eq!(
        given.unwrap(),
        json!({
            "from": { "kind": "person", "id": "ada" },
            "to": { "kind": "group", "id": "team" },
            "conversations": 2,
        })
    );
    let chat = json!({
        "requestId": "r2",
        "conversationId": CHAT,
        "to": { "kind": "person", "id": "ada" },
        "profileId": "pf_aaaaaaaaaa",
    });
    give(&area, chat).await.unwrap();

    let asked = transfers.asked.lock().unwrap();
    let (by, request, work, to, profile, held) = &asked[0];
    assert_eq!(
        (by.as_str(), request.as_str(), to.as_str()),
        ("ada", "r1", "team")
    );
    assert!(matches!(work, TransferredWork::Channel(id) if id.as_str() == PROJECT));
    assert_eq!((profile, *held), (&None, 3));
    let (_, _, work, to, profile, held) = &asked[1];
    assert!(matches!(work, TransferredWork::Conversation(id) if id.to_string() == CHAT));
    assert_eq!(to, "ada");
    assert_eq!(*profile, ProfileId::new("pf_aaaaaaaaaa"));
    assert_eq!(*held, 2);
}

#[tokio::test]
async fn work_that_is_not_named_well_goes_nowhere() {
    let (area, transfers) = world(None);
    let to = json!({ "kind": "person", "id": "ada" });
    for params in [
        json!({ "requestId": "r1", "to": to }),
        json!({ "requestId": "r1", "to": to, "channelId": PROJECT, "conversationId": CHAT }),
        json!({ "requestId": "r1", "to": to, "channelId": "default" }),
        json!({ "requestId": "r1", "to": to, "conversationId": "one" }),
        json!({ "requestId": "r1", "to": to, "channelId": PROJECT, "profileId": "none" }),
        project_to("robot", "ada"),
        project_to("person", ""),
    ] {
        assert_eq!(give(&area, params).await, nothing("invalid_request"));
    }
    assert!(transfers.asked.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_team_gets_nothing_when_its_membership_cannot_be_held() {
    let (mut area, transfers) = world(None);
    for admission in [
        None,
        Some(Arc::new(Admission(None)) as Arc<dyn AccessAdmission>),
    ] {
        area.admission = admission;
        let given = give(&area, project_to("group", "team")).await;
        assert_eq!(given, nothing("temporarily_unavailable"));
    }
    assert!(transfers.asked.lock().unwrap().is_empty());
    give(&area, project_to("person", "ada")).await.unwrap();
}

#[tokio::test]
async fn every_refusal_says_whether_the_work_may_have_moved() {
    for (error, told) in [
        (ChannelError::InvalidInput, nothing("invalid_request")),
        (ChannelError::Forbidden, nothing("forbidden")),
        (
            ChannelError::NotConfigured,
            nothing("conversations_not_configured"),
        ),
        (
            ChannelError::RequestConflict,
            nothing("channel_request_conflict"),
        ),
        (ChannelError::HoldsIssues, nothing("channel_holds_issues")),
        (ChannelError::OwnerRequired, nothing("owner_required")),
        (
            ChannelError::ProfileNotUsable,
            nothing("profile_not_usable"),
        ),
        (
            ChannelError::Storage,
            unknown("channel_storage_unavailable"),
        ),
        (
            ChannelError::Unavailable,
            unknown("temporarily_unavailable"),
        ),
    ] {
        let (area, _) = world(Some(error));
        assert_eq!(give(&area, project_to("person", "ada")).await, told);
    }
}

#[tokio::test]
async fn a_gateway_without_chats_gives_nothing_away() {
    let (mut area, _) = world(None);
    area.transfers = None;
    let given = give(&area, project_to("person", "ada")).await;
    assert_eq!(given, nothing("conversations_not_configured"));
}
