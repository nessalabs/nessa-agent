use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use nessa_auth::domain::{CredentialId, OrganizationId, PrincipalId};
use nessa_contract_people::methods::{
    FolderAsksAnswer, LinkedFoldersAdd, LinkedFoldersList, LinkedFoldersRemove,
};
use nessa_contract_people::methods::{FolderGrantsList, FolderGrantsRevoke, FolderGrantsSet};
use nessa_conversation::application::{
    DirectoryTarget, FolderGrantError, ReceiverAuthority, WalkRefusal,
};
use nessa_conversation::domain::{
    ChannelId, DirectoryCapabilities, DirectoryCapability, DirectoryConstraint, DirectoryGrant,
    DirectoryResource, DirectorySubject, DirectorySubjectKind, ReceiverBinding,
};
use nessa_gateway_frame::testing::{ask, Happened, Said};
use nessa_gateway_frame::testing::{owner, person};
use nessa_gateway_frame::Caller;
use nessa_gateway_people::{FolderAsk, FolderGrants, FoldersArea, LinkedFolders, WhoReaches};
use nessa_session_view::read_scope::ReadRefusal;
use serde_json::{json, Value};

#[derive(Debug, PartialEq)]
struct Asked {
    request: String,
    paired: bool,
    receiver: String,
    owned: bool,
    active: bool,
    folder: Option<(String, Vec<DirectoryCapability>)>,
}

#[derive(Default)]
struct Grants {
    fails: Option<FolderGrantError>,
    kept: Vec<(DirectorySubject, DirectoryConstraint)>,
    asked: Mutex<Vec<Asked>>,
    linked: Mutex<Vec<String>>,
}

impl Grants {
    fn heard(&self, what: String) -> Result<(), FolderGrantError> {
        self.linked.lock().unwrap().push(what);
        self.fails.map_or(Ok(()), Err)
    }
}

#[async_trait]
impl LinkedFolders for Grants {
    async fn link(
        &self,
        ask: FolderAsk<'_>,
        project: &ChannelId,
        path: String,
    ) -> Result<String, FolderGrantError> {
        self.heard(format!("{} links {path} to {project:?}", ask.request))?;
        Ok(format!("/whole{path}"))
    }

    async fn unlink(
        &self,
        ask: FolderAsk<'_>,
        _: &ChannelId,
        path: &str,
    ) -> Result<(), FolderGrantError> {
        self.heard(format!("{} unlinks {path}", ask.request))
    }

    async fn links(
        &self,
        _: FolderAsk<'_>,
        _: &ChannelId,
    ) -> Result<Vec<String>, FolderGrantError> {
        self.heard("lists".into())?;
        Ok(vec!["/work".into()])
    }

    async fn answer(
        &self,
        ask: FolderAsk<'_>,
        id: &str,
        allow: bool,
    ) -> Result<(), FolderGrantError> {
        self.heard(format!(
            "{} answers {id} {allow} {}",
            ask.request, ask.paired
        ))
    }
}

impl Grants {
    fn noted(
        &self,
        ask: FolderAsk<'_>,
        receiver: &str,
        target: DirectoryTarget,
        folder: Option<(String, Vec<DirectoryCapability>)>,
    ) -> Result<(), FolderGrantError> {
        assert_eq!(ask.caller.principal().as_str(), "ada");
        self.asked.lock().unwrap().push(Asked {
            request: ask.request,
            paired: ask.paired,
            receiver: receiver.to_owned(),
            owned: target.owned,
            active: target.active,
            folder,
        });
        self.fails.map_or(Ok(()), Err)
    }
}

#[async_trait]
impl FolderGrants for Grants {
    async fn share(
        &self,
        ask: FolderAsk<'_>,
        receiver: &str,
        target: DirectoryTarget,
        path: String,
        capabilities: Vec<DirectoryCapability>,
    ) -> Result<u64, FolderGrantError> {
        self.noted(ask, receiver, target, Some((path, capabilities)))?;
        Ok(7)
    }

    async fn revoke(
        &self,
        ask: FolderAsk<'_>,
        receiver: &str,
        target: DirectoryTarget,
    ) -> Result<Option<u64>, FolderGrantError> {
        self.noted(ask, receiver, target, None)?;
        Ok(Some(8))
    }

    async fn list(
        &self,
        ask: FolderAsk<'_>,
    ) -> Result<Vec<(DirectorySubject, DirectoryConstraint)>, FolderGrantError> {
        let nobody = DirectoryTarget {
            owned: false,
            active: false,
        };
        self.noted(ask, "", nobody, None)?;
        Ok(self.kept.clone())
    }
}

#[derive(Default)]
struct Devices {
    asking: Option<ReceiverBinding>,
    unreadable: Option<(&'static str, ReadRefusal)>,
}

fn paired(credential: &str, by: &str, organization: &str, active: bool) -> ReceiverBinding {
    ReceiverBinding {
        receiver_id: format!("{credential}-device"),
        credential_id: CredentialId::new(credential).unwrap(),
        organization_id: OrganizationId::new(organization).unwrap(),
        owner_id: PrincipalId::new(by).unwrap(),
        access_epoch: 1,
        active,
    }
}

impl ReceiverAuthority for Devices {
    fn resolve<'a>(
        &'a self,
        credential: &'a CredentialId,
    ) -> Pin<Box<dyn Future<Output = Result<Option<ReceiverBinding>, ReadRefusal>> + Send + 'a>>
    {
        Box::pin(async move {
            if let Some((_, refusal)) = self
                .unreadable
                .as_ref()
                .filter(|(which, _)| *which == credential.as_str())
            {
                return Err(*refusal);
            }
            if credential == ada().credential() {
                return Ok(self.asking.clone());
            }
            Ok(match credential.as_str() {
                "phone" => Some(paired("phone", "ada", "acme", true)),
                "gone" => Some(paired("gone", "ada", "acme", false)),
                "stranger" => Some(paired("stranger", "kai", "acme", true)),
                "elsewhere" => Some(paired("elsewhere", "ada", "beta", true)),
                _ => None,
            })
        })
    }
}

fn ada() -> Caller {
    owner(person("ada", "acme"))
}

fn area(grants: Grants, devices: Devices) -> (FoldersArea, Arc<Grants>) {
    let grants = Arc::new(grants);
    let area = FoldersArea {
        grants: Some(grants.clone()),
        links: Some(grants.clone()),
        devices: Some(Arc::new(devices)),
        reaches: None,
    };
    (area, grants)
}

fn share(credential: &str) -> Value {
    json!({
        "requestId": "r1",
        "credentialId": credential,
        "path": "/work",
        "capabilities": ["read", "write"],
    })
}

fn revoke(credential: &str) -> Value {
    json!({"requestId": "r2", "credentialId": credential})
}

fn nothing(code: &'static str) -> Result<Value, Said> {
    Err((Happened::Nothing, code, None))
}

fn unknown(code: &'static str) -> Result<Value, Said> {
    Err((Happened::Unknown, code, None))
}

#[tokio::test]
async fn a_folder_is_shared_with_the_device_the_policy_is_told_of() {
    let devices = [
        ("phone", true, true),
        ("gone", true, false),
        ("stranger", false, true),
        ("elsewhere", false, true),
    ];
    for (credential, owned, active) in devices {
        let (area, grants) = area(Grants::default(), Devices::default());
        let shared = ask::<FolderGrantsSet>(&area, &ada(), share(credential)).await;
        assert_eq!(shared, Ok(json!({"revision": 7})));
        let revoked = ask::<FolderGrantsRevoke>(&area, &ada(), revoke(credential)).await;
        assert_eq!(revoked, Ok(json!({"revision": 8})));
        let asked = |request: &str, folder| Asked {
            request: request.to_owned(),
            paired: false,
            receiver: format!("{credential}-device"),
            owned,
            active,
            folder,
        };
        let both = vec![DirectoryCapability::Read, DirectoryCapability::Write];
        let expected = [
            asked("r1", Some(("/work".to_owned(), both))),
            asked("r2", None),
        ];
        assert_eq!(*grants.asked.lock().unwrap(), expected);
    }
}

#[tokio::test]
async fn a_credential_no_device_is_paired_with_names_no_one() {
    let (area, grants) = area(Grants::default(), Devices::default());
    let no_devices = FoldersArea {
        grants: Some(grants.clone()),
        links: Some(grants.clone()),
        devices: None,
        reaches: None,
    };
    for (area, credential) in [(&area, "nobody"), (&no_devices, "phone")] {
        let shared = ask::<FolderGrantsSet>(area, &ada(), share(credential)).await;
        assert_eq!(shared, nothing("device_not_paired"));
        let revoked = ask::<FolderGrantsRevoke>(area, &ada(), revoke(credential)).await;
        assert_eq!(revoked, nothing("device_not_paired"));
    }
    let shared = ask::<FolderGrantsSet>(&area, &ada(), share("")).await;
    assert_eq!(shared, nothing("invalid_request"));
    assert!(grants.asked.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_pairing_that_cannot_be_read_stops_the_change() {
    let devices = Devices {
        unreadable: Some(("phone", ReadRefusal::Unverifiable)),
        ..Devices::default()
    };
    let (area, grants) = area(Grants::default(), devices);
    let shared = ask::<FolderGrantsSet>(&area, &ada(), share("phone")).await;
    assert_eq!(shared, nothing("unavailable"));
    assert!(grants.asked.lock().unwrap().is_empty());
}

#[tokio::test]
async fn the_policy_is_told_when_a_paired_device_asks() {
    let caller = ada();
    let mine = |organization, active| Devices {
        asking: Some(paired(
            caller.credential().as_str(),
            "ada",
            organization,
            active,
        )),
        ..Devices::default()
    };
    let (known, grants) = area(Grants::default(), mine("acme", true));
    let listed = ask::<FolderGrantsList>(&known, &caller, json!({})).await;
    assert_eq!(listed, Ok(json!({"items": []})));
    assert!(grants.asked.lock().unwrap()[0].paired);

    let (ended, _) = area(Grants::default(), mine("acme", false));
    let listed = ask::<FolderGrantsList>(&ended, &caller, json!({})).await;
    assert_eq!(listed, nothing("not_signed_in"));
    let (mismatched, _) = area(Grants::default(), mine("beta", true));
    let listed = ask::<FolderGrantsList>(&mismatched, &caller, json!({})).await;
    assert_eq!(listed, nothing("unavailable"));
}

#[tokio::test]
async fn spec_gwcall_002_a_folder_refusal_says_whether_it_happened() {
    use FolderGrantError as E;
    let both = [
        (E::Invalid, nothing("invalid_request")),
        (E::NotAllowed, nothing("not_allowed")),
        (E::NotRecorded, nothing("unavailable")),
        (E::Conflict, nothing("request_reused")),
        (E::Unavailable, unknown("unavailable")),
    ];
    let failing = |error| {
        let grants = Grants {
            fails: Some(error),
            ..Grants::default()
        };
        area(grants, Devices::default()).0
    };
    for (error, expected) in both {
        let area = failing(error);
        let shared = ask::<FolderGrantsSet>(&area, &ada(), share("phone")).await;
        assert_eq!(shared, expected, "{error:?}");
        let revoked = ask::<FolderGrantsRevoke>(&area, &ada(), revoke("phone")).await;
        assert_eq!(revoked, expected, "{error:?}");
    }
    let folders = [
        (WalkRefusal::Missing, "path_not_found"),
        (WalkRefusal::Special, "not_a_folder"),
        (WalkRefusal::Unsupported, "folder_not_supported"),
    ];
    for (folder, code) in folders {
        let area = failing(E::Unusable(folder));
        let shared = ask::<FolderGrantsSet>(&area, &ada(), share("phone")).await;
        assert_eq!(shared, nothing(code));
    }
    let area = failing(E::NotAllowed);
    let listed = ask::<FolderGrantsList>(&area, &ada(), json!({})).await;
    assert_eq!(listed, nothing("not_allowed"));
}

#[tokio::test]
async fn a_gateway_without_conversations_shares_no_folder() {
    let area = FoldersArea {
        grants: None,
        links: None,
        devices: Some(Arc::new(Devices::default())),
        reaches: None,
    };
    let unavailable = nothing("unavailable");
    let shared = ask::<FolderGrantsSet>(&area, &ada(), share("phone")).await;
    assert_eq!(shared, unavailable);
    let revoked = ask::<FolderGrantsRevoke>(&area, &ada(), revoke("phone")).await;
    assert_eq!(revoked, unavailable);
    let listed = ask::<FolderGrantsList>(&area, &ada(), json!({})).await;
    assert_eq!(listed, unavailable);
}

#[tokio::test]
async fn folder_grant_set_and_revoke_notify_who_reaches() {
    #[derive(Default)]
    struct Told(std::sync::atomic::AtomicUsize);

    impl WhoReaches for Told {
        fn may_have_changed(&self) {
            self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }
    }

    let told = Arc::new(Told::default());
    let (mut area, _) = area(Grants::default(), Devices::default());
    area.reaches = Some(told.clone());
    let shared = ask::<FolderGrantsSet>(&area, &ada(), share("phone")).await;
    assert_eq!(shared, Ok(json!({"revision": 7})));
    assert_eq!(told.0.load(std::sync::atomic::Ordering::SeqCst), 1);
    let revoked = ask::<FolderGrantsRevoke>(&area, &ada(), revoke("phone")).await;
    assert_eq!(revoked, Ok(json!({"revision": 8})));
    assert_eq!(told.0.load(std::sync::atomic::Ordering::SeqCst), 2);
}

#[tokio::test]
async fn grants_are_listed_after_the_last_one_seen() {
    let subject =
        |id: &str| DirectorySubject::new(DirectorySubjectKind::Receiver, id.to_owned()).unwrap();
    let resource = DirectoryResource::from_canonical("local".into(), "/work".into()).unwrap();
    let write = DirectoryCapabilities::new(&[DirectoryCapability::Write]).unwrap();
    let kept = vec![
        (
            subject("tablet"),
            DirectoryConstraint::Revoked { revision: 9 },
        ),
        (
            subject("phone"),
            DirectoryConstraint::Live {
                resource,
                grant: DirectoryGrant::new(write, Vec::new()).unwrap(),
                revision: 4,
            },
        ),
    ];
    let grants = Grants {
        kept,
        ..Grants::default()
    };
    let (area, _) = area(grants, Devices::default());
    let phone = json!({
        "receiverId": "phone",
        "revision": 4,
        "path": "/work",
        "capabilities": ["write"],
    });
    let tablet = json!({"receiverId": "tablet", "revision": 9, "capabilities": []});
    let listed = ask::<FolderGrantsList>(&area, &ada(), json!({})).await;
    assert_eq!(listed, Ok(json!({"items": [phone, tablet]})));
    let rest = ask::<FolderGrantsList>(&area, &ada(), json!({"after": "r:phone"})).await;
    assert_eq!(rest, Ok(json!({"items": [tablet]})));
    for after in ["phone", "x:phone", "r:", ""] {
        let refused = ask::<FolderGrantsList>(&area, &ada(), json!({ "after": after })).await;
        assert_eq!(refused, nothing("invalid_request"), "{after:?}");
    }
}

fn link(project: &str) -> Value {
    json!({"requestId": "r3", "projectId": project, "path": "/work"})
}

fn answer(allow: bool) -> Value {
    json!({"requestId": "r4", "askId": "one", "allow": allow})
}

#[tokio::test]
async fn a_folder_is_linked_to_a_project_and_taken_back() {
    let (area, grants) = area(Grants::default(), Devices::default());
    let linked = ask::<LinkedFoldersAdd>(&area, &ada(), link("ch_abcdefghij")).await;
    assert_eq!(linked, Ok(json!({"path": "/whole/work"})));
    let listed =
        ask::<LinkedFoldersList>(&area, &ada(), json!({"projectId": "ch_abcdefghij"})).await;
    assert_eq!(listed, Ok(json!({"items": [{"path": "/work"}]})));
    let unlinked = ask::<LinkedFoldersRemove>(&area, &ada(), link("ch_abcdefghij")).await;
    assert_eq!(unlinked, Ok(json!({})));
    let answered = ask::<FolderAsksAnswer>(&area, &ada(), answer(true)).await;
    assert_eq!(answered, Ok(json!({})));
    assert_eq!(grants.linked.lock().unwrap().len(), 4);
    assert_eq!(
        grants.linked.lock().unwrap()[3],
        "r4 answers one true false"
    );
    let nowhere = ask::<LinkedFoldersAdd>(&area, &ada(), link("default")).await;
    assert_eq!(nowhere, nothing("invalid_request"));
}

#[tokio::test]
async fn a_link_that_is_refused_says_why() {
    use FolderGrantError as E;
    let failing = |error| {
        let grants = Grants {
            fails: Some(error),
            ..Grants::default()
        };
        area(grants, Devices::default()).0
    };
    let area = failing(E::Gone);
    let answered = ask::<FolderAsksAnswer>(&area, &ada(), answer(false)).await;
    assert_eq!(answered, nothing("folder_ask_gone"));
    let folders = [
        (WalkRefusal::Missing, "path_not_found"),
        (WalkRefusal::NotFolder, "not_a_folder"),
        (WalkRefusal::Unsupported, "folder_not_supported"),
    ];
    for (folder, code) in folders {
        let area = failing(E::Unusable(folder));
        let linked = ask::<LinkedFoldersAdd>(&area, &ada(), link("ch_abcdefghij")).await;
        assert_eq!(linked, nothing(code));
        let answered = ask::<FolderAsksAnswer>(&area, &ada(), answer(true)).await;
        assert_eq!(answered, nothing(code));
    }
    let area = failing(E::NotAllowed);
    let listed =
        ask::<LinkedFoldersList>(&area, &ada(), json!({"projectId": "ch_abcdefghij"})).await;
    assert_eq!(listed, nothing("not_allowed"));
}
