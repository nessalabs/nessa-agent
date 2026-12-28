use super::*;
use crate::application::{
    DirectoryAnswerer, DirectoryApproval, DirectoryChange, DirectoryGrantStore,
};
use crate::domain::{
    DirectoryCapabilities, DirectoryCapability, DirectoryGrant, DirectoryResource,
    DirectorySubjectKind,
};
use crate::infrastructure::{
    CedarDirectoryPolicyEvaluator, LocalDirectoryFiles, SqliteDirectoryGrants,
};
use nessa_auth_ports::application::ports::Clock;
use std::os::unix::fs::{symlink, PermissionsExt};

struct Ticks(std::sync::atomic::AtomicU64);
impl Clock for Ticks {
    fn unix_milliseconds(&self) -> u64 {
        self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
    }
}

struct Shared {
    access: DirectoryAccess,
    peer: DirectorySubject,
    root: String,
    _dir: tempfile::TempDir,
}

pub(in crate::application::service::tools) const FILES: LocalDirectoryFiles = LocalDirectoryFiles;

pub(in crate::application::service::tools) fn grants_in(
    base: &std::path::Path,
) -> impl DirectoryGrantStore {
    let store = base.join("store");
    std::fs::create_dir(&store).unwrap();
    std::fs::set_permissions(&store, std::fs::Permissions::from_mode(0o700)).unwrap();
    SqliteDirectoryGrants::open(
        &store.join("directory-grants.sqlite3"),
        Arc::new(Ticks(1.into())),
    )
    .unwrap()
}

pub(in crate::application::service::tools) fn access_over(
    grants: Arc<dyn DirectoryGrantStore>,
) -> DirectoryAccess {
    DirectoryAccess::new(grants, Arc::new(CedarDirectoryPolicyEvaluator))
}

fn shared(capabilities: &[DirectoryCapability]) -> Shared {
    let dir = tempfile::tempdir().unwrap();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    let access = access_over(Arc::new(grants_in(&base)));
    let root = base.join("shared");
    std::fs::create_dir(&root).unwrap();
    std::fs::write(root.join("a.txt"), b"inside").unwrap();
    std::fs::write(base.join("secret"), b"outside").unwrap();
    let root = root.to_str().unwrap().to_owned();
    let peer = DirectorySubject::new(DirectorySubjectKind::Receiver, "peer".into()).unwrap();
    let share = |path: &str, request: &str| {
        access
            .share(
                &peer,
                &DirectoryResource::from_canonical("local".into(), path.into()).unwrap(),
                &DirectoryGrant::new(DirectoryCapabilities::new(capabilities).unwrap(), vec![])
                    .unwrap(),
                &DirectoryChange {
                    initiator: "owner".into(),
                    surface: "desktop".into(),
                    request: request.into(),
                },
            )
            .unwrap()
    };
    share(&root, "share");
    Shared {
        access,
        peer,
        root,
        _dir: dir,
    }
}

fn call() -> DirectoryCall {
    DirectoryCall {
        conversation: "chat".into(),
        call: "call-1".into(),
        initiator: "peer".into(),
        surface: "peer".into(),
    }
}

impl Shared {
    fn run(
        &self,
        request: DirectoryToolRequest,
        owner_approved: bool,
    ) -> Result<DirectoryToolAnswer, String> {
        Walk::new(
            &self.access,
            &LocalDirectoryFiles,
            &self.peer,
            request.path(),
        )?
        .finish(
            &self.access,
            &self.peer,
            request,
            approval(owner_approved),
            &call(),
        )
    }
}

fn approval(by_owner: bool) -> DirectoryApproval {
    if !by_owner {
        return DirectoryApproval::not_asked();
    }
    DirectoryApproval {
        review: "review-1".into(),
        answer: "allowed",
        answerer: Some(DirectoryAnswerer {
            principal: "owner".into(),
            owner: true,
        }),
    }
}

fn read(path: &str) -> DirectoryToolRequest {
    DirectoryToolRequest::Read { path: path.into() }
}

fn write(path: &str) -> DirectoryToolRequest {
    DirectoryToolRequest::Write {
        path: path.into(),
        content: "new".into(),
    }
}

#[test]
fn a_granted_read_runs_inside_the_folder_and_nowhere_else() {
    let shared = shared(&[DirectoryCapability::Read]);
    assert_eq!(
        shared.run(read("a.txt"), false),
        Ok(DirectoryToolAnswer::Read(b"inside".to_vec()))
    );
    assert!(matches!(
        shared.run(DirectoryToolRequest::List { path: String::new() }, false),
        Ok(DirectoryToolAnswer::Listed(entries)) if entries.len() == 1
    ));
    symlink("../secret", format!("{}/link", shared.root)).unwrap();
    for path in ["../secret", "link"] {
        let refused = shared.run(read(path), false).unwrap_err();
        assert!(
            refused.starts_with("the folder grant does not allow this"),
            "{refused}"
        );
    }
}

#[test]
fn a_write_needs_the_grant_and_the_owner() {
    let reader = shared(&[DirectoryCapability::Read]);
    assert!(reader.run(write("a.txt"), true).is_err());
    let writer = shared(&[DirectoryCapability::Read, DirectoryCapability::Write]);
    assert!(writer.run(write("a.txt"), false).is_err());
    assert_eq!(
        std::fs::read(format!("{}/a.txt", writer.root)).unwrap(),
        b"inside"
    );
    assert_eq!(
        writer.run(write("a.txt"), true),
        Ok(DirectoryToolAnswer::Written)
    );
    assert_eq!(
        std::fs::read(format!("{}/a.txt", writer.root)).unwrap(),
        b"new"
    );
}

#[test]
fn nothing_runs_under_a_grant_changed_after_the_walk() {
    let shared = shared(&[DirectoryCapability::Read, DirectoryCapability::Write]);
    let walk = Walk::new(&shared.access, &LocalDirectoryFiles, &shared.peer, "a.txt").unwrap();
    let change = |request: &str| DirectoryChange {
        initiator: "owner".into(),
        surface: "desktop".into(),
        request: request.into(),
    };
    shared
        .access
        .revoke(&shared.peer, &change("revoke"))
        .unwrap();
    let elsewhere = std::path::Path::new(&shared.root).with_file_name("elsewhere");
    std::fs::create_dir(&elsewhere).unwrap();
    shared
        .access
        .share(
            &shared.peer,
            &DirectoryResource::from_canonical("local".into(), elsewhere.to_str().unwrap().into())
                .unwrap(),
            &DirectoryGrant::new(
                DirectoryCapabilities::new(&[DirectoryCapability::Write]).unwrap(),
                vec![],
            )
            .unwrap(),
            &change("share again"),
        )
        .unwrap();
    assert_eq!(
        walk.finish(
            &shared.access,
            &shared.peer,
            write("a.txt"),
            approval(true),
            &call()
        ),
        Err("grant_changed".to_owned())
    );
    assert_eq!(
        std::fs::read(format!("{}/a.txt", shared.root)).unwrap(),
        b"inside"
    );
}

#[test]
fn a_subject_never_granted_is_refused() {
    let shared = shared(&[DirectoryCapability::Read]);
    let stranger = DirectorySubject::new(DirectorySubjectKind::Receiver, "other".into()).unwrap();
    let walk = Walk::new(&shared.access, &LocalDirectoryFiles, &stranger, "a.txt").unwrap();
    assert!(walk
        .finish(
            &shared.access,
            &stranger,
            read("a.txt"),
            approval(false),
            &call()
        )
        .is_err());
}

#[test]
fn the_owner_is_shown_as_much_of_a_write_as_the_review_holds_once_escaped() {
    let app = McpAppRef {
        execution_id: "execution".into(),
        tool_id: "call".into(),
        instance_id: DIRECTORY_TOOL_SERVER.into(),
    };
    let review = new_review_id();
    let shown = |content: &str| {
        let shown = shown_write(&review, &app, "notes.txt", content).expect("shown");
        assert!(fits(
            &review,
            ReviewAsk::WriteFolder,
            &app,
            DIRECTORY_TOOL_SERVER,
            "directory_write",
            &shown
        ));
        let shown: serde_json::Value = serde_json::from_str(&shown).unwrap();
        assert_eq!(shown["bytes"], content.len());
        shown["content"].as_str().unwrap().len()
    };
    assert_eq!(shown(&"a".repeat(10_000)), MAX_SHOWN_WRITE_BYTES);
    let escaped = shown(&"\\".repeat(MAX_SHOWN_WRITE_BYTES));
    assert!(
        escaped > 0 && escaped < MAX_SHOWN_WRITE_BYTES,
        "backslashes are cut to what fits, not refused"
    );
    assert_eq!(shown(&"é".repeat(3000)) % 2, 0, "cut on a character");
    assert!(shown_write(&review, &app, &"\u{1}".repeat(4096), "").is_none());
}
