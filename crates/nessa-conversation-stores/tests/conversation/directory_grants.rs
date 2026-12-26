use super::*;
use crate::application::{
    DirectoryAccess, DirectoryAnswerer, DirectoryApproval, DirectoryCall, DirectoryCommand,
    DirectoryOperation, MAX_PENDING_DIRECTORY_RECORDS,
};
use crate::domain::DirectoryCapabilities;
use crate::domain::DirectoryCapability;
use crate::infrastructure::CedarDirectoryPolicyEvaluator;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

struct TestClock(AtomicU64);
impl Clock for TestClock {
    fn unix_milliseconds(&self) -> u64 {
        self.0.fetch_add(1, Ordering::SeqCst)
    }
}

/// A private directory, as the store's opener requires.
struct Private {
    _dir: tempfile::TempDir,
    path: std::path::PathBuf,
}

impl Private {
    fn path(&self) -> &Path {
        &self.path
    }
}

fn private() -> Private {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("store");
    nessa_local_storage::create_directory(&path).unwrap();
    Private { _dir: dir, path }
}

fn store(root: &Path) -> SqliteDirectoryGrants {
    SqliteDirectoryGrants::open(
        &root.join("directory-grants.sqlite3"),
        Arc::new(TestClock(1.into())),
    )
    .unwrap()
}

fn receiver(id: &str) -> DirectorySubject {
    DirectorySubject::new(DirectorySubjectKind::Receiver, id.into()).unwrap()
}

fn folder(path: &str) -> DirectoryResource {
    DirectoryResource::from_canonical("local".into(), path.into()).unwrap()
}

fn grant(capabilities: &[DirectoryCapability], rules: Vec<DirectoryCommandRule>) -> DirectoryGrant {
    DirectoryGrant::new(DirectoryCapabilities::new(capabilities).unwrap(), rules).unwrap()
}

fn change(request: &str) -> DirectoryChange {
    DirectoryChange {
        initiator: "owner".into(),
        surface: "desktop".into(),
        request: request.into(),
    }
}

fn call() -> DirectoryCall {
    DirectoryCall {
        conversation: "chat".into(),
        call: "call-1".into(),
        initiator: "peer-person".into(),
        surface: "peer".into(),
    }
}

fn decisions(root: &Path) -> Vec<(String, String, bool, String, String)> {
    let connection = Connection::open(root.join("directory-grants.sqlite3")).unwrap();
    let mut statement = connection
        .prepare("SELECT operation, target, allowed, policy_ids, initiator FROM directory_decisions ORDER BY sequence")
        .unwrap();
    statement
        .query_map([], |row| {
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
                row.get(4)?,
            ))
        })
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

#[test]
fn a_revoked_subject_stays_constrained_and_is_refused_with_a_record() {
    let root = private();
    let grants = Arc::new(store(root.path()));
    let peer = receiver("peer");
    assert_eq!(grants.constraint(&peer), Ok(None));
    let access = DirectoryAccess::new(grants.clone(), Arc::new(CedarDirectoryPolicyEvaluator));
    let revision = access
        .share(
            &peer,
            &folder("/shared"),
            &grant(&[DirectoryCapability::Read], vec![]),
            &change("a"),
        )
        .unwrap();
    let read = DirectoryOperation::Read { within: true };
    assert!(
        access
            .decide_and_audit(&peer, &read, "notes.md", &call(), None)
            .allowed
    );
    let revoked = access.revoke(&peer, &change("b")).unwrap().unwrap();
    assert!(revoked > revision);
    assert_eq!(
        grants.constraint(&peer),
        Ok(Some(DirectoryConstraint::Revoked { revision: revoked }))
    );
    assert!(access.constrained(&peer));
    let refused = access.decide_and_audit(&peer, &read, "notes.md", &call(), None);
    assert!(!refused.allowed && refused.recorded);
    drop(refused);
    // Revoking again changes nothing.
    assert_eq!(access.revoke(&peer, &change("c")), Ok(None));
    let recorded = decisions(root.path());
    assert_eq!(recorded.len(), 2);
    assert!(recorded[0].2 && !recorded[1].2);
    assert_eq!(recorded[1].4, "peer-person");
}

#[test]
fn one_folder_is_one_resource_and_subject_kinds_do_not_mix() {
    let root = private();
    let grants = store(root.path());
    let read = grant(&[DirectoryCapability::Read], vec![]);
    grants
        .share(&receiver("a"), &folder("/shared"), &read, &change("1"))
        .unwrap();
    grants
        .share(&receiver("b"), &folder("/shared"), &read, &change("2"))
        .unwrap();
    grants
        .share(&receiver("a"), &folder("/shared"), &read, &change("3"))
        .unwrap();
    let connection = Connection::open(root.path().join("directory-grants.sqlite3")).unwrap();
    let resources: i64 = connection
        .query_row("SELECT count(*) FROM directory_resources", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(resources, 1);
    let principal = DirectorySubject::new(DirectorySubjectKind::Principal, "a".into()).unwrap();
    assert_eq!(grants.constraint(&principal), Ok(None));
    assert_eq!(grants.list().unwrap().len(), 2);
}

#[test]
fn a_retried_request_answers_its_first_change_and_a_reused_id_conflicts() {
    let root = private();
    let grants = store(root.path());
    let read = grant(&[DirectoryCapability::Read], vec![]);
    let first = grants
        .share(&receiver("a"), &folder("/x"), &read, &change("same"))
        .unwrap();
    let again = grants
        .share(&receiver("a"), &folder("/x"), &read, &change("same"))
        .unwrap();
    assert_eq!(first, again);
    assert_eq!(
        grants.share(&receiver("a"), &folder("/y"), &read, &change("same")),
        Err(DirectoryStoreError::Conflict)
    );
    assert_eq!(
        grants.revoke(&receiver("a"), &change("same")),
        Err(DirectoryStoreError::Conflict)
    );
    // A revoke that found nothing is kept: its retry after a later share
    // answers the same and leaves that share live.
    assert_eq!(grants.revoke(&receiver("b"), &change("nothing")), Ok(None));
    assert_eq!(grants.constraint(&receiver("b")), Ok(None));
    grants
        .share(&receiver("b"), &folder("/z"), &read, &change("later"))
        .unwrap();
    assert_eq!(grants.revoke(&receiver("b"), &change("nothing")), Ok(None));
    assert!(matches!(
        grants.constraint(&receiver("b")),
        Ok(Some(DirectoryConstraint::Live { .. }))
    ));
    assert!(matches!(
        grants.constraint(&receiver("a")),
        Ok(Some(DirectoryConstraint::Live { resource, .. })) if resource.canonical_path() == "/x"
    ));
    assert_eq!(
        grants.share(&receiver("b"), &folder("/x"), &read, &change("same")),
        Err(DirectoryStoreError::Conflict)
    );
}

#[test]
fn command_rules_survive_reopen_and_a_denied_program_names_its_matcher() {
    let root = private();
    let rules = vec![
        DirectoryCommandRule::new(DirectoryRuleEffect::Deny, "rm".into(), vec![]).unwrap(),
        DirectoryCommandRule::new(DirectoryRuleEffect::Allow, "ls".into(), vec!["-*".into()])
            .unwrap(),
    ];
    let shared = grant(&[DirectoryCapability::Exec], rules);
    store(root.path())
        .share(&receiver("a"), &folder("/x"), &shared, &change("1"))
        .unwrap();
    let reopened = Arc::new(store(root.path()));
    assert!(matches!(
        reopened.constraint(&receiver("a")),
        Ok(Some(DirectoryConstraint::Live { grant, .. })) if grant == shared
    ));
    let access = DirectoryAccess::new(reopened, Arc::new(CedarDirectoryPolicyEvaluator));
    let rm = DirectoryOperation::Exec {
        within: true,
        enforced_boundary: true,
        approval: DirectoryApproval {
            review: "review-1".into(),
            answer: "allowed",
            answerer: Some(DirectoryAnswerer {
                principal: "owner".into(),
                owner: true,
            }),
        },
        command: DirectoryCommand::new("rm".into(), vec!["-rf".into()]).unwrap(),
    };
    let refused = access.decide_and_audit(&receiver("a"), &rm, "rm -rf", &call(), None);
    assert!(!refused.allowed);
    assert_eq!(refused.policy_ids, ["directory.command.0.forbid"]);
    let recorded = decisions(root.path());
    assert_eq!(recorded[0].1, "rm -rf");
    assert!(recorded[0].3.contains("directory.command.0.forbid"));
    let approval: String = Connection::open(root.path().join("directory-grants.sqlite3"))
        .unwrap()
        .query_row("SELECT approval FROM directory_decisions", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&approval).unwrap(),
        serde_json::json!({
            "review": "review-1",
            "answer": "allowed",
            "answerer": {"principal": "owner", "owner": true},
        })
    );
}

#[test]
fn a_file_at_another_version_is_refused_and_left_as_it_was() {
    let root = private();
    let path = root.path().join("directory-grants.sqlite3");
    {
        let connection = Connection::open(&path).unwrap();
        connection
            .execute_batch("CREATE TABLE other (x INTEGER); PRAGMA user_version = 9;")
            .unwrap();
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
    }
    let before = std::fs::read(&path).unwrap();
    assert!(SqliteDirectoryGrants::open(&path, Arc::new(TestClock(1.into()))).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), before);
}

/// The real store, whose decision log can be taken down.
struct Flaky {
    inner: SqliteDirectoryGrants,
    down: AtomicBool,
}
impl DirectoryGrantStore for Flaky {
    fn constraint(
        &self,
        subject: &DirectorySubject,
    ) -> Result<Option<DirectoryConstraint>, DirectoryStoreError> {
        self.inner.constraint(subject)
    }
    fn share(
        &self,
        subject: &DirectorySubject,
        resource: &DirectoryResource,
        grant: &DirectoryGrant,
        change: &DirectoryChange,
    ) -> Result<i64, DirectoryStoreError> {
        self.inner.share(subject, resource, grant, change)
    }
    fn revoke(
        &self,
        subject: &DirectorySubject,
        change: &DirectoryChange,
    ) -> Result<Option<i64>, DirectoryStoreError> {
        self.inner.revoke(subject, change)
    }
    fn record(&self, record: &DirectoryDecisionRecord) -> Result<(), DirectoryStoreError> {
        if self.down.load(Ordering::SeqCst) {
            return Err(DirectoryStoreError::Unavailable);
        }
        self.inner.record(record)
    }
    fn list(&self) -> Result<Vec<(DirectorySubject, DirectoryConstraint)>, DirectoryStoreError> {
        self.inner.list()
    }
}

#[test]
fn an_unrecorded_decision_refuses_and_is_written_later_with_its_initiator() {
    let root = private();
    let flaky = Arc::new(Flaky {
        inner: store(root.path()),
        down: AtomicBool::new(false),
    });
    let access = DirectoryAccess::new(flaky.clone(), Arc::new(CedarDirectoryPolicyEvaluator));
    access
        .share(
            &receiver("a"),
            &folder("/x"),
            &grant(&[DirectoryCapability::Read], vec![]),
            &change("1"),
        )
        .unwrap();
    flaky.down.store(true, Ordering::SeqCst);
    let read = DirectoryOperation::Read { within: true };
    let refused = access.decide_and_audit(&receiver("a"), &read, "a.md", &call(), None);
    assert!(!refused.allowed && !refused.recorded);
    assert!(refused.refusal().unwrap().starts_with("not_recorded"));
    drop(refused);
    assert!(decisions(root.path()).is_empty());
    flaky.down.store(false, Ordering::SeqCst);
    let mut later = call();
    later.initiator = "someone-else".into();
    assert!(
        access
            .decide_and_audit(&receiver("a"), &read, "b.md", &later, None)
            .allowed
    );
    let recorded = decisions(root.path());
    assert_eq!(recorded.len(), 2);
    assert_eq!(
        (recorded[0].1.as_str(), recorded[0].4.as_str()),
        ("a.md", "peer-person")
    );
    assert_eq!(recorded[1].1, "b.md");
}

#[test]
fn kept_records_are_bounded() {
    let root = private();
    let flaky = Arc::new(Flaky {
        inner: store(root.path()),
        down: AtomicBool::new(true),
    });
    let access = DirectoryAccess::new(flaky.clone(), Arc::new(CedarDirectoryPolicyEvaluator));
    for index in 0..MAX_PENDING_DIRECTORY_RECORDS + 3 {
        let _ = access.decide_and_audit(
            &receiver("a"),
            &DirectoryOperation::Tool,
            &index.to_string(),
            &call(),
            None,
        );
    }
    flaky.down.store(false, Ordering::SeqCst);
    let _ = access.decide_and_audit(
        &receiver("a"),
        &DirectoryOperation::Tool,
        "last",
        &call(),
        None,
    );
    let recorded = decisions(root.path());
    assert_eq!(recorded.len(), MAX_PENDING_DIRECTORY_RECORDS + 1);
    assert_eq!(recorded[0].1, "3");
}

#[test]
fn a_revoke_waits_for_a_decision_s_effect() {
    let root = private();
    let grants = Arc::new(store(root.path()));
    let access = Arc::new(DirectoryAccess::new(
        grants,
        Arc::new(CedarDirectoryPolicyEvaluator),
    ));
    access
        .share(
            &receiver("a"),
            &folder("/x"),
            &grant(&[DirectoryCapability::Read], vec![]),
            &change("1"),
        )
        .unwrap();
    let decided = access.decide_and_audit(
        &receiver("a"),
        &DirectoryOperation::Read { within: true },
        "a.md",
        &call(),
        None,
    );
    let done = Arc::new(AtomicBool::new(false));
    let revoking = {
        let (access, done) = (access.clone(), done.clone());
        std::thread::spawn(move || {
            access.revoke(&receiver("a"), &change("2")).unwrap();
            done.store(true, Ordering::SeqCst);
        })
    };
    std::thread::sleep(std::time::Duration::from_millis(100));
    assert!(
        !done.load(Ordering::SeqCst),
        "the revoke landed during the effect"
    );
    assert!(decided.allowed);
    drop(decided);
    revoking.join().unwrap();
    assert!(done.load(Ordering::SeqCst));
}

#[test]
fn a_file_from_before_projects_keeps_its_grants() {
    let root = private();
    let path = root.path().join("directory-grants.sqlite3");
    drop(nessa_local_storage::open(&path, nessa_local_storage::OpenMode::OpenOrCreate).unwrap());
    let before = Connection::open(&path).unwrap();
    before
        .execute_batch(include_str!("directory_grants_1.sql"))
        .unwrap();
    before
        .execute_batch(
            "INSERT INTO directory_resources VALUES (1, 'local', '/work');
             INSERT INTO directory_grant_changes VALUES
                 (1, 'receiver', 'phone', 'none', 'read', 'owner', 'desktop', 'r1', 1),
                 (2, 'receiver', 'old', 'read', 'none', 'owner', 'desktop', 'r2', 2);
             INSERT INTO directory_grants VALUES
                 ('receiver', 'phone', 1, 1, '[]', 1),
                 ('receiver', 'old', NULL, NULL, NULL, 2);",
        )
        .unwrap();
    drop(before);
    let store = store(root.path());
    assert!(matches!(
        store.constraint(&receiver("phone")).unwrap(),
        Some(DirectoryConstraint::Live { resource, revision: 1, .. })
            if resource.canonical_path() == "/work"
    ));
    assert_eq!(
        store.constraint(&receiver("old")).unwrap(),
        Some(DirectoryConstraint::Revoked { revision: 2 })
    );
    let project = DirectorySubject::new(DirectorySubjectKind::Project, "p:1".into()).unwrap();
    store
        .share(
            &project,
            &folder("/work"),
            &grant(&[DirectoryCapability::Write], Vec::new()),
            &change("link"),
        )
        .unwrap();
    assert!(matches!(
        store.constraint(&project).unwrap(),
        Some(DirectoryConstraint::Live { revision: 3, .. })
    ));
}
