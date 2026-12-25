use super::*;
use crate::application::{
    github_scope, new_mirror, GithubSource, IssueStore, MirrorExtras, SourceKind, SourceStore,
};
use crate::domain::{
    provider_text, tracker_title, ExternalIssue, GithubIssueRef, GithubRepo, Labels, ProjectId,
    ProviderFields, Status, WITHDRAWN_TITLE,
};
use nessa_auth::domain::{OrganizationId, Owner, PrincipalId};
use nessa_local_database::rusqlite::Connection;

const REPOSITORY: u64 = 7;

struct World {
    _directory: tempfile::TempDir,
    path: std::path::PathBuf,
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

fn scope() -> String {
    github_scope(REPOSITORY)
}

fn fields(title: &str, status: Status) -> ProviderFields {
    ProviderFields {
        title: tracker_title(title),
        text: provider_text("body", None),
        status,
        labels: Labels::default(),
    }
}

async fn world() -> World {
    let directory = tempfile::tempdir().unwrap();
    let private = directory.path().join("private");
    nessa_local_storage::create_directory(&private).unwrap();
    let path = private.join("issues.sqlite3");
    let store = LocalIssueStore::open(&path).unwrap();
    let row = store
        .put_source(
            owner(),
            project(),
            SourceKind::Github(GithubSource {
                repo_id: REPOSITORY,
                name: GithubRepo::parse("nessalabs/alpha").unwrap(),
            }),
            Some(0),
            1,
        )
        .await
        .unwrap()
        .unwrap();
    let binding = MirrorBinding {
        owner: owner(),
        project: project(),
        registration: GITHUB_REGISTRATION.to_owned(),
        version: row.version,
    };
    World {
        _directory: directory,
        path,
        store,
        binding,
    }
}

impl World {
    async fn legacy(&self, number: u64, status: Status, seen: Option<&str>) -> IssueId {
        let item = format!("nessalabs/alpha#{number}");
        let opened = self
            .store
            .create(
                owner(),
                new_mirror(&project(), &item, fields("Legacy", status), 5).unwrap(),
            )
            .await
            .unwrap()
            .unwrap();
        let connection = Connection::open(&self.path).unwrap();
        connection
            .execute(
                "INSERT INTO provider_adoptions (organization_id, owner_kind, owner_id, project, \
                 registration, scope, number, issue, item, seen) \
                 VALUES ('org', 'person', 'p', 'ch_a', ?6, ?1, ?2, ?3, ?4, ?5)",
                nessa_local_database::rusqlite::params![
                    scope(),
                    i64::try_from(number).unwrap(),
                    opened.id.as_str(),
                    item,
                    seen,
                    GITHUB_REGISTRATION
                ],
            )
            .unwrap();
        opened.id
    }

    async fn scope_row(&self) -> ScopeRow {
        self.store
            .mirror_scopes(self.binding.clone(), vec![scope()], 5)
            .await
            .unwrap()
            .unwrap()
            .rows
            .into_iter()
            .find(|row| row.scope == scope())
            .unwrap()
    }

    async fn put(&self, handle: &str, number: u64, title: &str, status: Status) -> MirrorWrite {
        self.put_in("nessalabs/alpha", handle, number, title, status)
            .await
    }

    async fn put_in(
        &self,
        repository: &str,
        handle: &str,
        number: u64,
        title: &str,
        status: Status,
    ) -> MirrorWrite {
        let item = format!("nessalabs/alpha#{number}");
        let link = self
            .store
            .mirror_links(self.binding.clone(), vec![handle.to_owned()])
            .await
            .unwrap()
            .pop();
        MirrorWrite::Share {
            handle: handle.to_owned(),
            item: item.clone(),
            version: format!("v-{title}"),
            extras: MirrorExtras {
                native: Some(format!(
                    "{{\"number\":{number},\"repository\":\"{repository}\"}}"
                )),
                url: None,
                state: Some("open".to_owned()),
                status: Some(status),
            },
            issue: Shared::for_read(link.as_ref(), &project(), &item, fields(title, status), 10)
                .unwrap(),
        }
    }

    async fn page(&self, more: bool, writes: Vec<MirrorWrite>) -> PageEffect {
        let row = self.scope_row().await;
        self.store
            .commit_mirror_page(
                self.binding.clone(),
                MirrorPage {
                    scope: scope(),
                    epoch: row.epoch,
                    scan: row.scanning,
                    from: row.next_from().map(str::to_owned),
                    next: Some("c1".to_owned()),
                    more,
                    writes,
                    at: 20,
                },
            )
            .await
            .unwrap()
            .unwrap()
    }

    async fn linked(&self, handle: &str) -> Option<IssueId> {
        self.store
            .mirror_links(self.binding.clone(), vec![handle.to_owned()])
            .await
            .unwrap()
            .pop()
            .and_then(|row| row.issue)
    }

    async fn issue(&self, id: &IssueId) -> crate::domain::Issue {
        self.store.read(owner(), id.clone()).await.unwrap().unwrap()
    }
}

#[tokio::test]
async fn spec_provider_017_first_put_at_its_address_keeps_the_issue() {
    let world = world().await;
    let kept = world.legacy(3, Status::Todo, Some("open")).await;
    world.scope_row().await;
    let put = world
        .put("node-3", 3, "Renamed on GitHub", Status::Todo)
        .await;
    let effect = world.page(false, vec![put]).await;
    assert!(
        effect.opened.is_empty(),
        "an adopted issue is not opened again"
    );
    assert_eq!(world.linked("node-3").await, Some(kept.clone()));
    assert_eq!(world.issue(&kept).await.title.as_str(), "Renamed on GitHub");
}

#[tokio::test]
async fn spec_provider_017_another_number_never_adopts() {
    let world = world().await;
    let kept = world.legacy(3, Status::Todo, Some("open")).await;
    world.scope_row().await;
    let put = world.put("node-4", 4, "Other", Status::Todo).await;
    let effect = world.page(true, vec![put]).await;
    assert_eq!(effect.opened.len(), 1);
    assert_ne!(world.linked("node-4").await, Some(kept.clone()));
    assert_eq!(world.issue(&kept).await.title.as_str(), "Legacy");
}

#[tokio::test]
async fn spec_provider_017_scan_end_closes_only_unclaimed_adoptions() {
    let world = world().await;
    let claimed = world.legacy(3, Status::Todo, Some("open")).await;
    let unclaimed = world.legacy(9, Status::Todo, Some("open")).await;
    world.scope_row().await;
    let put = world.put("node-3", 3, "Still here", Status::Todo).await;
    let effect = world.page(true, vec![put]).await;
    assert!(
        effect.withdrawn.is_empty(),
        "nothing closes before the scan ends"
    );
    assert_eq!(world.issue(&unclaimed).await.title.as_str(), "Legacy");
    let effect = world.page(false, Vec::new()).await;
    assert_eq!(effect.withdrawn, vec![unclaimed.clone()]);
    let closed = world.issue(&unclaimed).await;
    assert_eq!(closed.title.as_str(), WITHDRAWN_TITLE);
    assert_eq!(closed.status, Status::Canceled);
    assert_eq!(world.issue(&claimed).await.title.as_str(), "Still here");
    let late = world.put("node-9", 9, "Came back", Status::Todo).await;
    let effect = world.page(false, vec![late]).await;
    assert_eq!(effect.opened.len(), 1, "a closed adoption is never claimed");
    assert_ne!(world.linked("node-9").await, Some(unclaimed));
}

#[tokio::test]
async fn spec_provider_017_a_revoked_scope_closes_its_pending_adoptions() {
    let world = world().await;
    let claimed = world.legacy(3, Status::Todo, Some("open")).await;
    let pending = world.legacy(9, Status::Todo, Some("open")).await;
    world.scope_row().await;
    let put = world.put("node-3", 3, "Still here", Status::Todo).await;
    world.page(true, vec![put]).await;
    let released = world
        .store
        .mirror_scopes(world.binding.clone(), Vec::new(), 30)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(released.withdrawn, 2, "the link and the pending adoption");
    let closed = world.issue(&pending).await;
    assert_eq!(closed.title.as_str(), WITHDRAWN_TITLE);
    assert_eq!(closed.status, Status::Canceled);
    assert_eq!(world.issue(&claimed).await.title.as_str(), WITHDRAWN_TITLE);
    world.scope_row().await;
    let late = world.put("node-9", 9, "Came back", Status::Todo).await;
    let effect = world.page(false, vec![late]).await;
    assert_eq!(effect.opened.len(), 1, "a closed adoption is never claimed");
    assert_ne!(world.linked("node-9").await, Some(pending));
}

#[tokio::test]
async fn an_adopted_issue_keeps_the_status_its_lead_set_when_github_did_not_move() {
    let world = world().await;
    let kept = world.legacy(3, Status::Backlog, Some("open")).await;
    world.scope_row().await;
    let put = world.put("node-3", 3, "Legacy", Status::Todo).await;
    world.page(false, vec![put]).await;
    assert_eq!(world.issue(&kept).await.status, Status::Backlog);
}

#[tokio::test]
async fn spec_provider_017_an_issue_reopened_here_stays_open_when_github_did_not_move() {
    let world = world().await;
    let kept = world.legacy(3, Status::Todo, Some("closed")).await;
    world.scope_row().await;
    let put = world.put("node-3", 3, "Legacy", Status::Canceled).await;
    world.page(false, vec![put]).await;
    assert_eq!(
        world.issue(&kept).await.status,
        Status::Todo,
        "GitHub was closed before the switch and still is"
    );
}

#[tokio::test]
async fn spec_provider_017_an_adopted_issue_follows_github_when_it_moved() {
    let world = world().await;
    let kept = world.legacy(3, Status::Todo, Some("open")).await;
    world.scope_row().await;
    let put = world.put("node-3", 3, "Legacy", Status::Canceled).await;
    world.page(false, vec![put]).await;
    assert_eq!(world.issue(&kept).await.status, Status::Canceled);
}

#[tokio::test]
async fn spec_provider_017_a_closed_github_issue_never_opens_a_mirror() {
    let world = world().await;
    world.scope_row().await;
    let closed = world.put("node-5", 5, "Old history", Status::Done).await;
    let effect = world.page(true, vec![closed]).await;
    assert!(effect.opened.is_empty(), "history stays on GitHub");
    assert_eq!(world.linked("node-5").await, None);
    let reopened = world.put("node-5", 5, "Back again", Status::Todo).await;
    let effect = world.page(false, vec![reopened]).await;
    assert_eq!(
        effect.opened.len(),
        1,
        "reopening it on GitHub brings it in"
    );
    assert_eq!(world.linked("node-5").await, Some(effect.opened[0].clone()));
}

#[tokio::test]
async fn an_unclaimed_adoption_still_reads_as_the_mirror_it_was() {
    let world = world().await;
    let kept = world.legacy(3, Status::Todo, Some("open")).await;
    let issue = world.issue(&kept).await;
    assert_eq!(
        issue
            .mirror_of
            .map(|item| (item.source(), item.reference())),
        Some((ExternalSource::Github, "nessalabs/alpha#3".to_owned()))
    );
}

#[tokio::test]
async fn a_github_mirror_names_its_github_issue_for_linked_work() {
    let world = world().await;
    world.scope_row().await;
    let put = world.put("node-4", 4, "New on GitHub", Status::Todo).await;
    let effect = world.page(false, vec![put]).await;
    let issue = world.issue(&effect.opened[0]).await;
    let github = ExternalIssue::Github(GithubIssueRef::parse("nessalabs/alpha#4").unwrap());
    assert_eq!(issue.mirror_of, Some(github.clone()));
    assert_eq!(issue.external, vec![github]);
}

#[tokio::test]
async fn a_renamed_repository_moves_the_mirror_reference_and_keeps_one_link() {
    let world = world().await;
    world.scope_row().await;
    let put = world.put("node-4", 4, "New on GitHub", Status::Todo).await;
    let effect = world.page(false, vec![put]).await;
    let id = effect.opened[0].clone();
    let edited = world
        .put("node-4", 4, "Edited on GitHub", Status::Todo)
        .await;
    world.page(false, vec![edited]).await;
    let renamed = world
        .put_in(
            "nessalabs/beta",
            "node-4",
            4,
            "Renamed repository",
            Status::Todo,
        )
        .await;
    world.page(false, vec![renamed]).await;
    let issue = world.issue(&id).await;
    let github = ExternalIssue::Github(GithubIssueRef::parse("nessalabs/beta#4").unwrap());
    assert_eq!(issue.mirror_of, Some(github.clone()));
    assert_eq!(issue.external, vec![github]);
    let source = world
        .store
        .source(owner(), project())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        source.syncing().map(|github| github.name.to_string()),
        Some("nessalabs/beta".to_owned()),
        "the project's source names the repository as GitHub now does"
    );
}

#[tokio::test]
async fn spec_provider_017_an_upgraded_store_turns_legacy_mirrors_into_adoptions() {
    let world = world().await;
    let kept = world
        .store
        .create(
            owner(),
            new_mirror(
                &project(),
                "nessalabs/alpha#3",
                fields("Legacy", Status::Done),
                5,
            )
            .unwrap(),
        )
        .await
        .unwrap()
        .unwrap();
    let before = world.binding.version;
    let World {
        _directory,
        path,
        store,
        ..
    } = world;
    drop(store);
    let connection = Connection::open(&path).unwrap();
    connection
        .execute_batch(&format!(
            "DROP TABLE provider_adoptions; \
             INSERT INTO issue_links (organization_id, owner_kind, owner_id, project, repo_id, \
             number, issue, role, seen, seen_updated_at, body_hash, reference) \
             VALUES ('org', 'person', 'p', 'ch_a', {REPOSITORY}, 3, '{}', 'mirror', 'closed', 10, \
             '', 'nessalabs/alpha#3'); \
             UPDATE issues SET external = '[{{\"source\":\"github\",\"reference\":\"nessalabs/alpha#3\"}},\
             {{\"source\":\"github\",\"reference\":\"nessalabs/alpha#8\"}}]' WHERE id = '{}'; \
             ALTER TABLE issues DROP COLUMN asked; ALTER TABLE entries DROP COLUMN asked; ALTER TABLE issues DROP COLUMN created_by_app; \
             ALTER TABLE entries DROP COLUMN author_app; \
             PRAGMA user_version = 7;",
            kept.id.as_str(),
            kept.id.as_str()
        ))
        .unwrap();
    drop(connection);
    drop(LocalIssueStore::open(&path).unwrap());
    let connection = Connection::open(&path).unwrap();
    let adoption: (String, String, i64, String, Option<String>) = connection
        .query_row(
            "SELECT registration, scope, number, issue, seen FROM provider_adoptions",
            [],
            |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                ))
            },
        )
        .unwrap();
    assert_eq!(
        adoption,
        (
            GITHUB_REGISTRATION.to_owned(),
            scope(),
            3,
            kept.id.as_str().to_owned(),
            Some("closed".to_owned())
        )
    );
    let mirrors: i64 = connection
        .query_row(
            "SELECT count(*) FROM issue_links WHERE role = 'mirror'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(mirrors, 0);
    let external: String = connection
        .query_row(
            "SELECT external FROM issues WHERE id = ?1",
            [kept.id.as_str()],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&external).unwrap(),
        serde_json::json!([{"source": "github", "reference": "nessalabs/alpha#8"}]),
        "the mirror's own reference is no longer stored"
    );
    let version: i64 = connection
        .query_row("SELECT source_version FROM project_sources", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(u64::try_from(version).unwrap(), before + 1);
}
