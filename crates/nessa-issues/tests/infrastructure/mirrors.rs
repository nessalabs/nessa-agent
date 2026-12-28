use super::*;
use crate::application::{
    new_mirror, IssueStore, MirrorExtras, SourceKind, SourceStore, SyncOutcome,
};
use crate::domain::{
    provider_text, tracker_title, Labels, ProjectId, ProviderFields, Status, WITHDRAWN_TITLE,
};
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
    World {
        _directory: directory,
        store,
        binding,
    }
}

fn fields(title: &str, status: Status) -> ProviderFields {
    ProviderFields {
        title: tracker_title(title),
        text: provider_text("body", None),
        status,
        labels: Labels::default(),
    }
}

impl World {
    async fn scopes(&self, attested: &[&str]) -> Vec<ScopeRow> {
        self.store
            .mirror_scopes(
                self.binding.clone(),
                attested.iter().map(|scope| (*scope).to_owned()).collect(),
                5,
            )
            .await
            .unwrap()
            .unwrap()
            .rows
    }

    async fn scope(&self, scope: &str) -> ScopeRow {
        self.scopes_now()
            .await
            .into_iter()
            .find(|row| row.scope == scope)
            .unwrap()
    }

    async fn scopes_now(&self) -> Vec<ScopeRow> {
        let attested: Vec<String> = self
            .store
            .run({
                let binding = self.binding.clone();
                move |connection| scope_rows(connection, &binding)
            })
            .await
            .unwrap()
            .into_iter()
            .map(|row| row.scope)
            .collect();
        self.store
            .mirror_scopes(self.binding.clone(), attested, 5)
            .await
            .unwrap()
            .unwrap()
            .rows
    }

    async fn link(&self, handle: &str) -> Option<MirrorLinkRow> {
        self.store
            .mirror_links(self.binding.clone(), vec![handle.to_owned()])
            .await
            .unwrap()
            .pop()
    }

    async fn share(&self, handle: &str, item: &str, title: &str) -> MirrorWrite {
        self.share_as(handle, item, title, Status::Todo).await
    }

    async fn share_as(&self, handle: &str, item: &str, title: &str, status: Status) -> MirrorWrite {
        let link = self.link(handle).await;
        MirrorWrite::Share {
            handle: handle.to_owned(),
            item: item.to_owned(),
            version: format!("v-{title}"),
            extras: MirrorExtras {
                native: Some("{\"n\":1}".to_owned()),
                url: None,
                state: Some("open".to_owned()),
                status: Some(status),
            },
            issue: Shared::for_read(link.as_ref(), &project(), item, fields(title, status), 10)
                .unwrap(),
        }
    }

    async fn page(
        &self,
        scope: &str,
        next: &str,
        more: bool,
        writes: Vec<MirrorWrite>,
    ) -> Result<PageEffect, MirrorRefusal> {
        let row = self.scope(scope).await;
        self.store
            .commit_mirror_page(
                self.binding.clone(),
                MirrorPage {
                    scope: scope.to_owned(),
                    epoch: row.epoch,
                    scan: row.scanning,
                    from: row.next_from().map(str::to_owned),
                    next: Some(next.to_owned()),
                    more,
                    writes,
                    at: 20,
                },
            )
            .await
            .unwrap()
    }

    async fn status(&self, handle: &str) -> Status {
        let issue = self.link(handle).await.unwrap().issue.unwrap();
        self.store
            .read(owner(), issue)
            .await
            .unwrap()
            .unwrap()
            .status
    }

    async fn title(&self, handle: &str) -> String {
        let issue = self.link(handle).await.unwrap().issue.unwrap();
        self.store
            .read(owner(), issue)
            .await
            .unwrap()
            .unwrap()
            .title
            .as_str()
            .to_owned()
    }
}

#[tokio::test]
async fn spec_provider_024_saved_page() {
    let world = world().await;
    let rows = world.scopes(&["s1"]).await;
    assert!(rows[0].scanning && rows[0].epoch == 1 && rows[0].next_from().is_none());
    let write = world.share("h1", "i1", "First").await;
    let effect = world.page("s1", "c1", false, vec![write]).await.unwrap();
    assert_eq!(effect.opened.len(), 1);
    let row = world.scope("s1").await;
    assert!(!row.scanning);
    assert_eq!(row.cursor.as_deref(), Some("c1"));
    let issue = world
        .store
        .read(owner(), effect.opened[0].clone())
        .await
        .unwrap()
        .unwrap();
    assert!(issue.is_mirror());
    assert_eq!(issue.mirror_of.unwrap().reference(), "i1");
}

#[tokio::test]
async fn spec_provider_024_stale_page() {
    let world = world().await;
    world.scopes(&["s1"]).await;
    world.page("s1", "c1", false, Vec::new()).await.unwrap();
    let stale = MirrorPage {
        scope: "s1".to_owned(),
        epoch: 1,
        scan: false,
        from: None,
        next: Some("c9".to_owned()),
        more: false,
        writes: Vec::new(),
        at: 20,
    };
    assert_eq!(
        world
            .store
            .commit_mirror_page(world.binding.clone(), stale.clone())
            .await
            .unwrap(),
        Err(MirrorRefusal::Fenced)
    );
    world
        .store
        .restart_scan(world.binding.clone(), "s1".to_owned(), 1)
        .await
        .unwrap()
        .unwrap();
    let late = MirrorPage {
        from: Some("c1".to_owned()),
        ..stale
    };
    assert_eq!(
        world
            .store
            .commit_mirror_page(world.binding.clone(), late)
            .await
            .unwrap(),
        Err(MirrorRefusal::Fenced)
    );
}

#[tokio::test]
async fn spec_provider_024_reclassified_withdrawn() {
    let world = world().await;
    world.scopes(&["s1"]).await;
    let write = world.share("h1", "i1", "First").await;
    world.page("s1", "c1", false, vec![write]).await.unwrap();
    let id = world.link("h1").await.unwrap().issue.unwrap();
    let effect = world
        .page(
            "s1",
            "c2",
            false,
            vec![MirrorWrite::Withdraw {
                handle: "h1".to_owned(),
                item: "i1".to_owned(),
                version: "v-local".to_owned(),
            }],
        )
        .await
        .unwrap();
    assert_eq!(effect.withdrawn, vec![id.clone()]);
    assert!(!world.link("h1").await.unwrap().shared);
    assert_eq!(world.status("h1").await, Status::Canceled);
    assert_eq!(world.title("h1").await, WITHDRAWN_TITLE);
    let back = world.share("h1", "i1", "Back").await;
    let effect = world.page("s1", "c3", false, vec![back]).await.unwrap();
    assert!(effect.opened.is_empty());
    let link = world.link("h1").await.unwrap();
    assert!(link.shared);
    assert_eq!(link.issue, Some(id));
    assert_eq!(world.status("h1").await, Status::Todo);
    assert_eq!(world.title("h1").await, "Back");
}

#[tokio::test]
async fn a_put_at_an_address_another_mirror_holds_withdraws_that_mirror() {
    let world = world().await;
    world.scopes(&["s1"]).await;
    let first = world.share("h1", "i1", "First").await;
    world.page("s1", "c1", false, vec![first]).await.unwrap();
    let second = world.share("h2", "i1", "Second").await;
    let effect = world.page("s1", "c2", false, vec![second]).await.unwrap();
    assert_eq!(effect.withdrawn.len(), 1);
    assert!(!world.link("h1").await.unwrap().shared);
    assert!(world.link("h2").await.unwrap().shared);
    let (cards, more) = world
        .store
        .mirror_cards(world.binding.clone(), 5)
        .await
        .unwrap();
    assert!(!more);
    assert_eq!(cards.len(), 1);
    assert_eq!(cards[0].state.as_deref(), Some("open"));
    assert_eq!(cards[0].issue.title.as_str(), "Second");
}

#[tokio::test]
async fn spec_provider_024_removal_evidence() {
    let world = world().await;
    world.scopes(&["s1", "s2"]).await;
    let first = world.share("h1", "i1", "First").await;
    world.page("s1", "c1", false, vec![first]).await.unwrap();
    world.page("s2", "d1", false, Vec::new()).await.unwrap();
    let id = world.link("h1").await.unwrap().issue;
    let moved = world.share("h1", "j1", "Moved").await;
    let effect = world.page("s2", "d2", false, vec![moved]).await.unwrap();
    assert_eq!(effect.rescans, vec!["s1".to_owned()]);
    let link = world.link("h1").await.unwrap();
    assert_eq!((link.scope.as_str(), link.issue), ("s2", id));
    let left = world.scope("s1").await;
    assert!(left.scanning && left.epoch == 2);
    world.page("s1", "c2", true, Vec::new()).await.unwrap();
    let effect = world
        .page(
            "s1",
            "c3",
            false,
            vec![MirrorWrite::Remove {
                handle: "h1".to_owned(),
            }],
        )
        .await
        .unwrap();
    assert!(effect.withdrawn.is_empty());
    assert!(world.link("h1").await.unwrap().shared);
}

#[tokio::test]
async fn spec_provider_024_cursor_expired_scan() {
    let world = world().await;
    world.scopes(&["s1", "s2"]).await;
    let a = world.share("h1", "i1", "A").await;
    let b = world.share("h2", "i2", "B").await;
    world.page("s1", "c1", false, vec![a, b]).await.unwrap();
    let c = world.share("h3", "k1", "C").await;
    world.page("s2", "d1", false, vec![c]).await.unwrap();
    world
        .store
        .restart_scan(world.binding.clone(), "s1".to_owned(), 1)
        .await
        .unwrap()
        .unwrap();
    let again = world.share("h1", "i1", "A").await;
    let effect = world.page("s1", "c2", true, vec![again]).await.unwrap();
    assert!(
        effect.withdrawn.is_empty(),
        "nothing closes before the scan ends"
    );
    assert!(world.link("h2").await.unwrap().shared);
    let effect = world.page("s1", "c3", false, Vec::new()).await.unwrap();
    assert_eq!(effect.withdrawn.len(), 1);
    assert!(world.link("h1").await.unwrap().shared);
    assert!(!world.link("h2").await.unwrap().shared);
    assert!(
        world.link("h3").await.unwrap().shared,
        "another scope's mirror stays"
    );
    let row = world.scope("s1").await;
    assert!(!row.scanning);
    assert_eq!(row.cursor.as_deref(), Some("c3"));
}

#[tokio::test]
async fn spec_provider_024_superseded_read() {
    let world = world().await;
    world.scopes(&["s1"]).await;
    world
        .page(
            "s1",
            "c1",
            false,
            vec![MirrorWrite::Place {
                handle: "h1".to_owned(),
                item: "i1".to_owned(),
                version: "v1".to_owned(),
            }],
        )
        .await
        .unwrap();
    let link = world.link("h1").await.unwrap();
    assert!(!link.shared && link.issue.is_none());
    let write = world.share("h1", "i1", "Later").await;
    let effect = world.page("s1", "c2", false, vec![write]).await.unwrap();
    assert_eq!(effect.opened.len(), 1);
    assert!(world.link("h1").await.unwrap().shared);
}

#[tokio::test]
async fn a_scope_no_longer_attested_is_released_and_its_mirrors_withdrawn() {
    let world = world().await;
    world.scopes(&["s1", "s2"]).await;
    let a = world.share("h1", "i1", "A").await;
    world.page("s1", "c1", false, vec![a]).await.unwrap();
    let rows = world.scopes(&["s2"]).await;
    assert_eq!(rows.len(), 1);
    assert!(!world.link("h1").await.unwrap().shared);
    assert_eq!(world.status("h1").await, Status::Canceled);
}

#[tokio::test]
async fn one_mirror_card_is_read_by_its_issue_while_shared() {
    let world = world().await;
    world.scopes(&["s1"]).await;
    let write = world.share("h1", "i1", "First").await;
    world.page("s1", "c1", false, vec![write]).await.unwrap();
    let id = world.link("h1").await.unwrap().issue.unwrap();
    let card = world
        .store
        .mirror_card(world.binding.clone(), id.clone())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(card.issue.title.as_str(), "First");
    world
        .page(
            "s1",
            "c2",
            false,
            vec![MirrorWrite::Withdraw {
                handle: "h1".to_owned(),
                item: "i1".to_owned(),
                version: "v-local".to_owned(),
            }],
        )
        .await
        .unwrap();
    assert!(world
        .store
        .mirror_card(world.binding.clone(), id)
        .await
        .unwrap()
        .is_none());
}

#[tokio::test]
async fn a_mirror_sync_outcome_is_saved_on_its_source_version_only() {
    let world = world().await;
    world
        .store
        .mirror_synced(world.binding.clone(), SyncOutcome::Paging, 30)
        .await
        .unwrap()
        .unwrap();
    world
        .store
        .mirror_synced(world.binding.clone(), SyncOutcome::Complete, 40)
        .await
        .unwrap()
        .unwrap();
    let row = world
        .store
        .source(owner(), project())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        (row.outcome, row.synced_at, row.attempted_at),
        (Some(SyncOutcome::Complete), Some(40), Some(40))
    );
    let stale = MirrorBinding {
        version: world.binding.version + 1,
        ..world.binding.clone()
    };
    assert_eq!(
        world
            .store
            .mirror_synced(stale, SyncOutcome::Unauthorized, 50)
            .await
            .unwrap(),
        Err(MirrorRefusal::Fenced)
    );
}

#[tokio::test]
async fn a_changed_source_fences_every_mirror_write() {
    let world = world().await;
    world.scopes(&["s1"]).await;
    world
        .store
        .put_source(
            owner(),
            project(),
            SourceKind::Nessa,
            Some(world.binding.version),
            2,
        )
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        world
            .store
            .mirror_scopes(world.binding.clone(), vec!["s1".to_owned()], 5)
            .await
            .unwrap(),
        Err(MirrorRefusal::Fenced)
    );
    let page = MirrorPage {
        scope: "s1".to_owned(),
        epoch: 1,
        scan: true,
        from: None,
        next: None,
        more: false,
        writes: Vec::new(),
        at: 20,
    };
    assert_eq!(
        world
            .store
            .commit_mirror_page(world.binding.clone(), page)
            .await
            .unwrap(),
        Err(MirrorRefusal::Fenced)
    );
}

#[tokio::test]
async fn spec_provider_024_reselect_full_scan() {
    let world = world().await;
    world.scopes(&["s1"]).await;
    let a = world.share("h1", "i1", "A").await;
    let b = world.share("h2", "i2", "B").await;
    world.page("s1", "c1", false, vec![a, b]).await.unwrap();
    let id = world.link("h1").await.unwrap().issue;
    let nessa = world
        .store
        .put_source(
            owner(),
            project(),
            SourceKind::Nessa,
            Some(world.binding.version),
            2,
        )
        .await
        .unwrap()
        .unwrap();
    let registration = uuid::Uuid::parse_str(&world.binding.registration).unwrap();
    let again = world
        .store
        .put_source(
            owner(),
            project(),
            SourceKind::Provider(registration),
            Some(nessa.version),
            3,
        )
        .await
        .unwrap()
        .unwrap();
    let world = World {
        binding: MirrorBinding {
            version: again.version,
            ..world.binding.clone()
        },
        ..world
    };
    let rows = world.scopes(&["s1"]).await;
    assert!(
        rows[0].scanning && rows[0].next_from().is_none(),
        "the new selection scans"
    );
    assert!(
        world.link("h2").await.unwrap().shared,
        "saved mirrors serve while it scans"
    );
    let a = world.share("h1", "i1", "A").await;
    world.page("s1", "c9", false, vec![a]).await.unwrap();
    assert_eq!(
        world.link("h1").await.unwrap().issue,
        id,
        "same id after the swap"
    );
    assert!(
        !world.link("h2").await.unwrap().shared,
        "what the scan did not put closes"
    );
}

#[test]
fn a_new_mirror_names_its_item_and_opens_a_lead_only_status_as_todo() {
    let new = new_mirror(&project(), "item-1", fields("T", Status::Working), 3).unwrap();
    assert_eq!(new.issue.status, Status::Todo);
    assert_eq!(new.issue.mirror_of.unwrap().reference(), "item-1");
}

fn withdraw_at(handle: &str, item: &str) -> MirrorWrite {
    MirrorWrite::Withdraw {
        handle: handle.to_owned(),
        item: item.to_owned(),
        version: "v-local".to_owned(),
    }
}

#[tokio::test]
async fn a_local_only_put_from_another_scope_moves_the_link_and_rescans_the_scope_it_left() {
    let world = world().await;
    world.scopes(&["s1", "s2"]).await;
    let write = world.share("h1", "a", "First").await;
    world.page("s1", "c1", false, vec![write]).await.unwrap();
    world.page("s2", "d1", false, Vec::new()).await.unwrap();
    let before = world.scope("s1").await.epoch;
    let effect = world
        .page("s2", "d2", false, vec![withdraw_at("h1", "b")])
        .await
        .unwrap();
    assert_eq!(effect.rescans, vec!["s1".to_owned()]);
    let link = world.link("h1").await.unwrap();
    assert_eq!(
        (link.scope.as_str(), link.item.as_str(), link.shared),
        ("s2", "b", false)
    );
    assert!(world.scope("s1").await.epoch > before);
}

#[tokio::test]
async fn a_local_only_put_frees_its_address_from_another_mirror() {
    let world = world().await;
    world.scopes(&["s1"]).await;
    let write = world.share("h1", "x", "First").await;
    world.page("s1", "c1", false, vec![write]).await.unwrap();
    let id = world.link("h1").await.unwrap().issue.unwrap();
    let effect = world
        .page("s1", "c2", false, vec![withdraw_at("h2", "x")])
        .await
        .unwrap();
    assert_eq!(effect.withdrawn, vec![id]);
    assert!(!world.link("h1").await.unwrap().shared);
    assert!(world.link("h2").await.is_none());
}

#[tokio::test]
async fn only_a_status_change_the_provider_made_moves_the_mirror() {
    let world = world().await;
    world.scopes(&["s1"]).await;
    let write = world.share_as("h1", "x", "One", Status::Working).await;
    world.page("s1", "c1", false, vec![write]).await.unwrap();
    assert_eq!(world.status("h1").await, Status::Todo);
    let write = world.share_as("h1", "x", "Two", Status::Working).await;
    world.page("s1", "c2", false, vec![write]).await.unwrap();
    assert_eq!(world.status("h1").await, Status::Todo);
    let write = world.share_as("h1", "x", "Three", Status::Done).await;
    world.page("s1", "c3", false, vec![write]).await.unwrap();
    assert_eq!(world.status("h1").await, Status::Done);
    let write = world.share_as("h1", "x", "Four", Status::Canceled).await;
    world.page("s1", "c4", false, vec![write]).await.unwrap();
    assert_eq!(world.status("h1").await, Status::Canceled);
    let write = world.share_as("h1", "x", "Five", Status::Backlog).await;
    world.page("s1", "c5", false, vec![write]).await.unwrap();
    assert_eq!(world.status("h1").await, Status::Backlog);
    let write = world.share_as("h1", "x", "Six", Status::Working).await;
    world.page("s1", "c6", false, vec![write]).await.unwrap();
    assert_eq!(world.status("h1").await, Status::Todo);
}

#[tokio::test]
async fn a_new_provider_version_with_the_same_fields_renews_the_issue() {
    let world = world().await;
    world.scopes(&["s1"]).await;
    let write = world.share("h1", "x", "One").await;
    world.page("s1", "c1", false, vec![write]).await.unwrap();
    let issue = world.link("h1").await.unwrap().issue.unwrap();
    let before = world
        .store
        .read(owner(), issue.clone())
        .await
        .unwrap()
        .unwrap();

    let same = world.share("h1", "x", "One").await;
    world.page("s1", "c2", false, vec![same]).await.unwrap();
    let unchanged = world
        .store
        .read(owner(), issue.clone())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        unchanged.version, before.version,
        "the same version changes nothing"
    );

    let MirrorWrite::Share {
        handle,
        item,
        extras,
        issue: shared,
        ..
    } = world.share("h1", "x", "One").await
    else {
        panic!("a share stays a share");
    };
    let moved = MirrorWrite::Share {
        handle,
        item,
        version: "v-One-commented".to_owned(),
        extras,
        issue: shared,
    };
    world.page("s1", "c3", false, vec![moved]).await.unwrap();
    let renewed = world.store.read(owner(), issue).await.unwrap().unwrap();
    assert_eq!(renewed.version, before.version + 1);
    assert_eq!(renewed.title, before.title);
    assert_eq!(
        renewed.updated_at, before.updated_at,
        "a renew is not an edit"
    );
    assert_eq!(world.link("h1").await.unwrap().version, "v-One-commented");
}
