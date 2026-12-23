//! Person and team shares in the grants file: one change per request, a
//! revision that only moves when the share does, a refused stale revision,
//! a cap per resource, a received list that pages, a team that cannot go
//! while a share names it, and the rows that reach a chat through its
//! project.
use crate::application::{
    ConversationError, ReceivedCursor, ResourceShareChange, ResourceShareTransition,
    ResourceShares, SharedTarget, MAX_RESOURCE_SHARES,
};
use crate::infrastructure::LocalConversationStore;
use crate::infrastructure::LocalShareRows;
use nessa_auth::application::group_admin::GroupResources;
use nessa_auth::application::resource_shares::{ShareRole, ShareRows, SharedKind, SharedResource};
use nessa_auth::domain::{GroupId, GroupRefusal, OrganizationId, Owner, OwnerRef, PrincipalId};
use nessa_local_database::rusqlite::Connection;
use std::path::PathBuf;

struct Opened {
    _directory: tempfile::TempDir,
    metadata: PathBuf,
    store: LocalConversationStore,
}

fn opened() -> Opened {
    let directory = tempfile::tempdir().unwrap();
    let private = directory.path().join("conversations");
    nessa_local_storage::create_directory(&private).unwrap();
    let metadata = private.join("metadata.sqlite3");
    let store = LocalConversationStore::open(&metadata)
        .unwrap()
        .with_access_policy(crate::conversation_test_support::access_policy());
    Opened {
        _directory: directory,
        metadata,
        store,
    }
}

fn org() -> OrganizationId {
    OrganizationId::new("org").unwrap()
}

fn person(name: &str) -> OwnerRef {
    OwnerRef::Person(PrincipalId::new(name).unwrap())
}

fn team(name: &str) -> OwnerRef {
    OwnerRef::Group(GroupId::new(name).unwrap())
}

fn target(id: &str) -> SharedTarget {
    SharedTarget {
        organization: org(),
        kind: SharedKind::Conversation,
        id: id.to_owned(),
    }
}

fn grant(id: &str, subject: OwnerRef, role: ShareRole, request: &str) -> ResourceShareChange {
    ResourceShareChange {
        target: target(id),
        subject,
        transition: ResourceShareTransition::Grant {
            role,
            ends_at_ms: None,
        },
        expected_revision: None,
        initiator: PrincipalId::new("boss").unwrap(),
        request: request.to_owned(),
        at_ms: 1_000,
        enterprise_subject: false,
    }
}

fn revoke(id: &str, subject: OwnerRef, request: &str) -> ResourceShareChange {
    ResourceShareChange {
        transition: ResourceShareTransition::Revoke,
        ..grant(id, subject, ShareRole::Read, request)
    }
}

#[tokio::test]
async fn a_request_changes_a_share_once_and_its_revision_moves_only_with_it() {
    let opened = opened();
    let store = &opened.store;
    let first = store
        .change_share(grant("c1", person("kai"), ShareRole::Read, "r1"))
        .await
        .unwrap();
    assert!(first.applied);
    let revision = first.revision.unwrap();
    assert_eq!(
        store
            .change_share(grant("c1", person("kai"), ShareRole::Use, "r1"))
            .await
            .unwrap(),
        first,
        "a retried request answers what it did the first time"
    );
    let boss = PrincipalId::new("boss").unwrap();
    assert_eq!(
        store.replayed(&target("c1"), &boss, "r1").await.unwrap(),
        Some(first),
        "the journal answers a request's receipt without writing"
    );
    assert_eq!(
        store.replayed(&target("c1"), &boss, "r2").await.unwrap(),
        None
    );
    let same = store
        .change_share(grant("c1", person("kai"), ShareRole::Read, "r2"))
        .await
        .unwrap();
    assert!(!same.applied);
    assert_eq!(same.revision, Some(revision));
    assert_eq!(
        store
            .change_share(grant("c1", person("kai"), ShareRole::Read, "r2"))
            .await
            .unwrap(),
        same,
        "a retried change that changed nothing answers the share's revision, not its own"
    );
    let listed = store.shares_of(&target("c1")).await.unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].role, ShareRole::Read);
    assert_eq!(listed[0].revision, revision);

    let raised = store
        .change_share(grant("c1", person("kai"), ShareRole::Comment, "r3"))
        .await
        .unwrap();
    assert!(raised.applied);
    assert!(raised.revision.unwrap() > revision);

    let gone = store
        .change_share(revoke("c1", person("kai"), "r4"))
        .await
        .unwrap();
    assert!(gone.applied);
    assert_eq!(gone.revision, None);
    assert!(store.shares_of(&target("c1")).await.unwrap().is_empty());
    let again = store
        .change_share(revoke("c1", person("kai"), "r5"))
        .await
        .unwrap();
    assert!(!again.applied);
}

#[tokio::test]
async fn a_change_made_against_a_stale_revision_is_refused() {
    let opened = opened();
    let store = &opened.store;
    let made = store
        .change_share(grant("c1", person("kai"), ShareRole::Read, "r1"))
        .await
        .unwrap();
    let stale = ResourceShareChange {
        expected_revision: Some(made.revision.unwrap() + 1),
        ..grant("c1", person("kai"), ShareRole::Use, "r2")
    };
    assert!(matches!(
        store.change_share(stale).await,
        Err(ConversationError::ShareGrantChanged)
    ));
    let missing = ResourceShareChange {
        expected_revision: Some(1),
        ..revoke("c1", person("ana"), "r3")
    };
    assert!(matches!(
        store.change_share(missing).await,
        Err(ConversationError::ShareGrantChanged)
    ));
    let current = ResourceShareChange {
        expected_revision: made.revision,
        ..grant("c1", person("kai"), ShareRole::Use, "r4")
    };
    assert!(store.change_share(current).await.unwrap().applied);
}

#[tokio::test]
async fn a_resource_holds_at_most_its_cap_of_shares() {
    let opened = opened();
    let store = &opened.store;
    for n in 0..MAX_RESOURCE_SHARES {
        assert!(
            store
                .change_share(grant(
                    "c1",
                    person(&format!("p{n}")),
                    ShareRole::Read,
                    &format!("r{n}"),
                ))
                .await
                .unwrap()
                .applied
        );
    }
    assert!(matches!(
        store
            .change_share(grant("c1", person("one-more"), ShareRole::Read, "over"))
            .await,
        Err(ConversationError::Capacity)
    ));
    assert!(
        store
            .change_share(grant("c1", person("p0"), ShareRole::Use, "change"))
            .await
            .unwrap()
            .applied,
        "a held share still changes at the cap"
    );
    assert!(
        store
            .change_share(grant("c2", person("one-more"), ShareRole::Read, "other"))
            .await
            .unwrap()
            .applied
    );
}

#[tokio::test]
async fn what_is_shared_with_a_person_and_their_teams_pages_in_order() {
    let opened = opened();
    let store = &opened.store;
    for (n, (id, subject)) in [
        ("c3", person("kai")),
        ("c1", team("design")),
        ("c2", person("kai")),
        ("c4", person("ana")),
        ("c5", team("sales")),
    ]
    .into_iter()
    .enumerate()
    {
        assert!(
            store
                .change_share(grant(id, subject, ShareRole::Read, &format!("r{n}")))
                .await
                .unwrap()
                .applied
        );
    }
    let subjects = [person("kai"), team("design")];
    let first = store.shared_with(&org(), &subjects, None, 2).await.unwrap();
    let ids = |shares: &[crate::application::ResourceShare]| {
        shares
            .iter()
            .map(|share| share.target.id.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(ids(&first), ["c1", "c2"]);
    let last = first.last().unwrap();
    let cursor = ReceivedCursor {
        kind: last.target.kind,
        id: last.target.id.clone(),
        subject: last.subject.clone(),
    };
    let rest = store
        .shared_with(&org(), &subjects, Some(&cursor), 2)
        .await
        .unwrap();
    assert_eq!(ids(&rest), ["c3"]);
    let elsewhere = OrganizationId::new("elsewhere").unwrap();
    assert!(store
        .shared_with(&elsewhere, &subjects, None, 2)
        .await
        .unwrap()
        .is_empty());
}

#[tokio::test]
async fn a_team_a_share_names_is_kept_until_the_share_goes() {
    let opened = opened();
    let store = &opened.store;
    let design = Owner::new(org(), team("design"));
    assert_eq!(store.keeps(&design).unwrap(), None);
    assert!(
        store
            .change_share(grant("c1", team("design"), ShareRole::Read, "r1"))
            .await
            .unwrap()
            .applied
    );
    assert_eq!(store.keeps(&design).unwrap(), Some(GroupRefusal::Shared));
    assert_eq!(
        store.keeps(&Owner::new(org(), team("sales"))).unwrap(),
        None
    );
    assert!(
        store
            .change_share(revoke("c1", team("design"), "r2"))
            .await
            .unwrap()
            .applied
    );
    assert_eq!(store.keeps(&design).unwrap(), None);
}

#[tokio::test]
async fn a_chat_is_reached_by_its_own_shares_and_its_projects() {
    let opened = opened();
    let store = &opened.store;
    let channels_path = opened.metadata.with_file_name("channels.sqlite3");
    drop(crate::infrastructure::LocalChannelStore::open(&channels_path).unwrap());
    Connection::open(&channels_path)
        .unwrap()
        .execute_batch(
            "PRAGMA foreign_keys = OFF; \
             INSERT INTO channel_conversations (conversation, channel) VALUES ('c1', 'p1');",
        )
        .unwrap();
    assert!(
        store
            .change_share(grant("c1", person("kai"), ShareRole::Read, "r1"))
            .await
            .unwrap()
            .applied
    );
    assert!(
        store
            .change_share(ResourceShareChange {
                target: SharedTarget {
                    kind: SharedKind::Channel,
                    ..target("p1")
                },
                ..grant("p1", team("design"), ShareRole::Comment, "r2")
            })
            .await
            .unwrap()
            .applied
    );
    assert!(
        store
            .change_share(grant("c2", person("ana"), ShareRole::Read, "r3"))
            .await
            .unwrap()
            .applied
    );
    let rows = LocalShareRows::new(
        &opened.metadata.with_extension("grants.sqlite3"),
        &channels_path,
    );
    let mut reached = rows
        .reaching(
            &org(),
            SharedResource {
                kind: SharedKind::Conversation,
                id: "c1",
            },
        )
        .unwrap()
        .into_iter()
        .map(|row| (row.subject, row.role))
        .collect::<Vec<_>>();
    reached.sort_by(|a, b| a.0.id().cmp(b.0.id()));
    assert_eq!(
        reached,
        [
            (team("design"), ShareRole::Comment),
            (person("kai"), ShareRole::Read)
        ]
    );
    let project = rows
        .reaching(
            &org(),
            SharedResource {
                kind: SharedKind::Channel,
                id: "p1",
            },
        )
        .unwrap();
    assert_eq!(project.len(), 1);
    assert!(rows
        .reaching(
            &OrganizationId::new("elsewhere").unwrap(),
            SharedResource {
                kind: SharedKind::Conversation,
                id: "c1",
            },
        )
        .unwrap()
        .is_empty());
}

#[tokio::test]
async fn a_share_with_an_end_is_replayed_after_the_end_and_refused_when_new() {
    let opened = opened();
    let store = &opened.store;
    let ending = |request: &str, at_ms: u64| ResourceShareChange {
        transition: ResourceShareTransition::Grant {
            role: ShareRole::Read,
            ends_at_ms: Some(2_000),
        },
        at_ms,
        ..grant("c1", person("kai"), ShareRole::Read, request)
    };
    let made = store.change_share(ending("r1", 1_000)).await.unwrap();
    assert!(made.applied);
    assert_eq!(
        store.change_share(ending("r1", 3_000)).await.unwrap(),
        made,
        "a retry after the end answers what the first request did"
    );
    assert!(matches!(
        store.change_share(ending("r2", 3_000)).await,
        Err(ConversationError::InvalidInput)
    ));
}

fn acme_link(issued: u64) -> nessa_auth::application::org_link::OrgLink {
    nessa_auth::application::org_link::OrgLink::restore(
        nessa_auth::application::org_link::OrgLinkParts {
            organization: OrganizationId::new("acme").unwrap(),
            organization_name: "Acme".to_owned(),
            keys: vec![nessa_auth::domain::pairing::DeviceKey::new([1; 32])],
            registration: format!("sealed-{issued}"),
            registration_issued_at_ms: issued,
            registered_until_ms: issued + 60_000,
            relay: Some("wss://relay.acme.test".to_owned()),
        },
    )
    .unwrap()
}

#[tokio::test]
async fn an_org_subject_is_shared_only_while_that_org_is_linked_and_unlink_drops_them_all() {
    use crate::application::OrgLinkStore;
    let opened = opened();
    let store = &opened.store;
    let boss = PrincipalId::new("boss").unwrap();
    assert!(matches!(
        store
            .change_share(grant("c1", person("org:acme/kai"), ShareRole::Read, "r1"))
            .await,
        Err(ConversationError::InvalidInput)
    ));
    store.link_org(acme_link(1), &boss, 10).await.unwrap();
    assert_eq!(store.org_link().await.unwrap(), Some(acme_link(1)));
    assert!(matches!(
        store
            .change_share(grant("c1", person("org:other/kai"), ShareRole::Read, "r2"))
            .await,
        Err(ConversationError::InvalidInput)
    ));
    for (subject, request) in [
        (person("org:acme/kai"), "r3"),
        (team("org:acme/platform"), "r4"),
        (person("ana"), "r5"),
    ] {
        assert!(
            store
                .change_share(grant("c1", subject, ShareRole::Read, request))
                .await
                .unwrap()
                .applied
        );
    }
    assert!(matches!(
        store
            .link_org(
                nessa_auth::application::org_link::OrgLink::restore(
                    nessa_auth::application::org_link::OrgLinkParts {
                        organization: OrganizationId::new("other").unwrap(),
                        ..acme_link(2).parts()
                    }
                )
                .unwrap(),
                &boss,
                11
            )
            .await,
        Err(ConversationError::IdempotencyConflict)
    ));
    store.link_org(acme_link(2), &boss, 12).await.unwrap();
    for stale in [acme_link(2), acme_link(1)] {
        assert!(matches!(
            store.link_org(stale, &boss, 13).await,
            Err(ConversationError::OrgLinkStale)
        ));
    }
    assert_eq!(store.org_link().await.unwrap(), Some(acme_link(2)));
    assert_eq!(store.unlink_org(&boss, 20).await.unwrap(), 2);
    assert_eq!(store.org_link().await.unwrap(), None);
    let left = store
        .shares_of(&target("c1"))
        .await
        .unwrap()
        .into_iter()
        .map(|share| share.subject)
        .collect::<Vec<_>>();
    assert_eq!(left, [person("ana")]);
    assert!(matches!(
        store
            .change_share(grant("c1", person("org:acme/kai"), ShareRole::Read, "r9"))
            .await,
        Err(ConversationError::InvalidInput)
    ));
    assert_eq!(store.shares_of(&target("c1")).await.unwrap().len(), 1);
    assert_eq!(store.unlink_org(&boss, 21).await.unwrap(), 0);
    type Row = (String, Option<i64>, Option<i64>, i64, String, i64);
    let journal: Vec<Row> = Connection::open(opened.metadata.with_extension("grants.sqlite3"))
        .unwrap()
        .prepare(
            "SELECT change, registration_issued_before_ms, registration_issued_after_ms, \
                 shares_removed, initiator, changed_at_ms FROM org_link_changes ORDER BY sequence",
        )
        .unwrap()
        .query_map([], |row| {
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
                row.get(4)?,
                row.get(5)?,
            ))
        })
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(
        journal,
        [
            ("link".into(), None, Some(1), 0, "boss".into(), 10),
            ("replace".into(), Some(1), Some(2), 0, "boss".into(), 12),
            ("unlink".into(), Some(2), None, 2, "boss".into(), 20),
        ]
    );
}

#[tokio::test]
async fn the_link_is_read_with_the_org_people_and_teams_that_hold_a_live_share_here_and_whether_that_is_all(
) {
    use crate::application::OrgLinkStore;
    let opened = opened();
    let store = &opened.store;
    let boss = PrincipalId::new("boss").unwrap();
    assert_eq!(store.org_link_shares(1_000, 8).await.unwrap(), None);
    store.link_org(acme_link(1), &boss, 10).await.unwrap();
    let ending = ResourceShareChange {
        transition: ResourceShareTransition::Grant {
            role: ShareRole::Read,
            ends_at_ms: Some(2_000),
        },
        ..grant("c3", person("org:acme/mo"), ShareRole::Read, "r5")
    };
    for change in [
        grant("c1", person("org:acme/kai"), ShareRole::Read, "r1"),
        grant("c2", person("org:acme/kai"), ShareRole::Comment, "r2"),
        grant("c1", team("org:acme/platform"), ShareRole::Read, "r3"),
        grant("c1", person("ana"), ShareRole::Read, "r4"),
        ending,
    ] {
        assert!(store.change_share(change).await.unwrap().applied);
    }
    let shared = |at_ms: u64, most: usize| async move {
        let held = store.org_link_shares(at_ms, most).await.unwrap().unwrap();
        assert_eq!(held.link, acme_link(1));
        (held.shared_with, held.complete)
    };
    assert_eq!(
        shared(1_500, 8).await,
        (vec![team("platform"), person("kai"), person("mo")], true)
    );
    assert_eq!(
        shared(2_000, 8).await,
        (vec![team("platform"), person("kai")], true)
    );
    assert_eq!(
        shared(2_000, 2).await,
        (vec![team("platform"), person("kai")], true)
    );
    assert_eq!(shared(2_000, 1).await, (vec![team("platform")], false));
    store.unlink_org(&boss, 20).await.unwrap();
    assert_eq!(store.org_link_shares(2_000, 8).await.unwrap(), None);
}

#[tokio::test]
async fn enterprise_subject_grants_without_org_link() {
    use crate::application::OrgLinkStore;
    let opened = opened();
    let store = &opened.store;
    let mut change = grant("c1", person("org:sibling/kai"), ShareRole::Read, "r-ent");
    change.enterprise_subject = true;
    change.transition = ResourceShareTransition::Grant {
        role: ShareRole::Read,
        ends_at_ms: Some(2_000),
    };
    let receipt = store.change_share(change).await.unwrap();
    assert!(receipt.applied);
    let page = store
        .shared_with(&org(), &[person("org:sibling/kai")], None, 10)
        .await
        .unwrap();
    assert_eq!(page.len(), 1);
    assert_eq!(page[0].ends_at_ms, Some(2_000));
    assert_eq!(store.org_link_shares(1_500, 8).await.unwrap(), None);
}
