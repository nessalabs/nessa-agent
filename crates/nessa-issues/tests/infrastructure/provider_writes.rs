use super::*;
use crate::application::{
    new_mirror, MirrorExtras, MirrorPage, MirrorStore, MirrorWrite, Shared, SourceKind, SourceStore,
};
use crate::domain::{provider_text, tracker_title, Labels, ProjectId, ProviderFields, Status};
use nessa_auth_ports::domain::{OrganizationId, Owner, PrincipalId};

struct World {
    _directory: tempfile::TempDir,
    store: LocalIssueStore,
    binding: MirrorBinding,
}

fn owner() -> Owner {
    Owner::person(
        OrganizationId::new("org").unwrap(),
        PrincipalId::new("p").unwrap(),
    )
}

fn project() -> ProjectId {
    ProjectId::new("ch_a").unwrap()
}

async fn world() -> World {
    let directory = tempfile::tempdir().unwrap();
    let private = directory.path().join("private");
    nessa_local_storage::create_directory(&private).unwrap();
    let store = LocalIssueStore::open(&private.join("issues.sqlite3")).unwrap();
    let registration = uuid::Uuid::from_u128(7);
    let row = store
        .put_source(
            owner(),
            project(),
            SourceKind::Provider(registration),
            Some(0),
            1,
        )
        .await
        .unwrap()
        .unwrap();
    let binding = MirrorBinding {
        owner: owner(),
        project: project(),
        registration: registration.to_string(),
        version: row.version,
    };
    let scopes = store
        .mirror_scopes(binding.clone(), vec!["s".to_owned()], 5)
        .await
        .unwrap()
        .unwrap()
        .rows;
    let fields = ProviderFields {
        title: tracker_title("One"),
        text: provider_text("body", None),
        status: Status::Todo,
        labels: Labels::default(),
    };
    store
        .commit_mirror_page(
            binding.clone(),
            MirrorPage {
                scope: "s".to_owned(),
                epoch: scopes[0].epoch,
                scan: true,
                from: None,
                next: Some("c1".to_owned()),
                more: false,
                writes: vec![MirrorWrite::Share {
                    handle: "h1".to_owned(),
                    item: "1".to_owned(),
                    version: "v1".to_owned(),
                    extras: MirrorExtras {
                        native: None,
                        url: None,
                        state: None,
                        status: None,
                    },
                    issue: Shared::Open {
                        new: Box::new(new_mirror(&project(), "1", fields.clone(), 10).unwrap()),
                        fields: Box::new(fields),
                    },
                }],
                at: 10,
            },
        )
        .await
        .unwrap()
        .unwrap();
    World {
        _directory: directory,
        store,
        binding,
    }
}

fn receipt(intent: &str, run: &str, act: WriteAct) -> WriteReceipt {
    WriteReceipt {
        intent: intent.to_owned(),
        run: run.to_owned(),
        scope: "s".to_owned(),
        handle: "h1".to_owned(),
        version: "v1".to_owned(),
        writer: "p".to_owned(),
        act,
        permitted: true,
        decided_by: vec!["provider-comment-own-issue".to_owned()],
        at: 20,
    }
}

fn comment() -> WriteAct {
    WriteAct::Comment {
        body: "hello".to_owned(),
    }
}

fn react(target: Option<&str>, on: bool) -> WriteAct {
    WriteAct::React {
        target: target.map(str::to_owned),
        reaction: "+1".to_owned(),
        on,
    }
}

impl World {
    async fn journal(&self, receipt: WriteReceipt) -> Journaled {
        self.store
            .journal_write(self.binding.clone(), receipt)
            .await
            .unwrap()
    }

    async fn settle(&self, intent: &str, settled: WriteSettled) -> bool {
        self.store
            .settle_write(
                self.binding.clone(),
                WriteKey {
                    intent: intent.to_owned(),
                    run: "r1".to_owned(),
                    sent_at: 20,
                },
                settled,
                30,
            )
            .await
            .unwrap()
    }

    async fn state(&self, intent: &str, run: &str) -> (String, Option<String>) {
        let row = self
            .store
            .read_write(self.binding.clone(), intent.to_owned(), run.to_owned())
            .await
            .unwrap()
            .unwrap();
        (row.state, row.outcome)
    }
}

#[tokio::test]
async fn spec_provider_026_comment_applied() {
    let world = world().await;
    assert_eq!(
        world.journal(receipt("i1", "r1", comment())).await,
        Journaled::Send
    );
    assert_eq!(world.state("i1", "r1").await.0, "sent");
    assert!(
        world
            .settle(
                "i1",
                WriteSettled::Applied {
                    comment: Some("c9".to_owned())
                }
            )
            .await
    );
    assert_eq!(
        world.state("i1", "r1").await,
        ("applied".to_owned(), Some("c9".to_owned()))
    );
    assert!(!world.settle("i1", WriteSettled::Unknown).await);
    assert_eq!(
        world.journal(receipt("i1", "r1", comment())).await,
        Journaled::Replayed
    );
}

#[tokio::test]
async fn spec_provider_026_lost_to_restart() {
    let world = world().await;
    assert_eq!(
        world.journal(receipt("i1", "r1", comment())).await,
        Journaled::Send
    );
    assert_eq!(world.state("i1", "r2").await.0, "unknown");
    assert_eq!(
        world.journal(receipt("i2", "r2", comment())).await,
        Journaled::Send
    );
    assert!(
        !world
            .settle(
                "i1",
                WriteSettled::Applied {
                    comment: Some("late".to_owned())
                }
            )
            .await
    );
    assert_eq!(world.state("i1", "r1").await, ("unknown".to_owned(), None));
}

#[tokio::test]
async fn spec_provider_026_denied_sends_nothing() {
    let world = world().await;
    let mut denied = receipt("i1", "r1", comment());
    denied.permitted = false;
    assert_eq!(world.journal(denied).await, Journaled::Denied);
    assert_eq!(world.state("i1", "r1").await.0, "denied");
    assert!(!world.settle("i1", WriteSettled::Unknown).await);
}

#[tokio::test]
async fn spec_provider_026_one_reaction_per_target() {
    let world = world().await;
    assert_eq!(
        world.journal(receipt("a", "r1", react(None, true))).await,
        Journaled::Send
    );
    assert_eq!(
        world.journal(receipt("b", "r1", react(None, false))).await,
        Journaled::Busy
    );
    assert_eq!(
        world
            .journal(receipt("c", "r1", react(Some("c1"), true)))
            .await,
        Journaled::Send
    );
    assert!(world.settle("a", WriteSettled::Unknown).await);
    assert_eq!(
        world.journal(receipt("b", "r1", react(None, false))).await,
        Journaled::Send
    );
    assert_eq!(
        world.journal(receipt("d", "r2", react(None, true))).await,
        Journaled::Send
    );
    assert_eq!(world.state("b", "r2").await.0, "unknown");
}

#[tokio::test]
async fn spec_provider_026_changed_source() {
    let world = world().await;
    let issue = world
        .store
        .mirror_cards(world.binding.clone(), 10)
        .await
        .unwrap()
        .0[0]
        .issue
        .id
        .clone();
    let link = world
        .store
        .mirror_link(world.binding.clone(), issue.clone())
        .await
        .unwrap()
        .unwrap();
    assert_eq!((link.handle.as_str(), link.shared), ("h1", true));
    let stale = MirrorBinding {
        version: world.binding.version + 1,
        ..world.binding.clone()
    };
    assert_eq!(
        world.store.mirror_link(stale.clone(), issue).await.unwrap(),
        None
    );
    assert_eq!(
        world
            .store
            .journal_write(stale, receipt("i1", "r1", comment()))
            .await
            .unwrap(),
        Journaled::Denied
    );
    assert!(world
        .store
        .read_write(world.binding.clone(), "i1".to_owned(), "r1".to_owned())
        .await
        .unwrap()
        .is_none());
}

#[tokio::test]
async fn spec_provider_026_settle_only_its_own_receipt() {
    let world = world().await;
    assert_eq!(
        world.journal(receipt("i1", "r1", comment())).await,
        Journaled::Send
    );
    for (run, sent_at) in [("r2", 20), ("r1", 21)] {
        let settled = world
            .store
            .settle_write(
                world.binding.clone(),
                WriteKey {
                    intent: "i1".to_owned(),
                    run: run.to_owned(),
                    sent_at,
                },
                WriteSettled::Unknown,
                30,
            )
            .await
            .unwrap();
        assert!(!settled);
    }
    assert_eq!(world.state("i1", "r1").await.0, "sent");
}
