use std::sync::Arc;

use nessa_auth_ports::application::session::AuthenticatedSession;
use nessa_builders::application::{BuildersParts, Caller, PageBuilders, Pages};
use nessa_builders::domain::{digest_of, BuildersProblem, PageHosts, PagesProblem};
use nessa_builders::infrastructure::stand_in::{
    Fault, StandInMaker, StandInPages, StandInService, StandInShelf, StandInWire,
};
use nessa_builders::infrastructure::{DurableBuildersAudit, SqlReleaseRecords, SCHEMA};
use nessa_cloud_contract::{PageKind as CloudPageKind, PageRole as CloudPageRole};
use nessa_contract_cloud::shapes::{
    Page, PageDraft, PageLive, PageOptions, PageRole, PageState, PageSummary,
};
use nessa_product_values::shapes::{PageAccess, PageKind};

use crate::nessa_cloud::builders::BuildersGate;
use serde_json::{json, Value};

use super::front::{signed_in, Front};
use crate::{PageBuilderRoutes, PageBuilding, PageViews};
use nessa_publish::{
    application::{Builders, By},
    domain::PageProblem,
};

struct Views(Arc<StandInPages>);

#[async_trait::async_trait]
impl PageViews for Views {
    async fn view(&self, _caller: &Caller, page: &str) -> Result<Page, BuildersProblem> {
        let read = Pages::page(self.0.as_ref(), page)
            .await
            .map_err(|_| BuildersProblem::Pages(PagesProblem::Unavailable))?;
        Ok(Page {
            summary: PageSummary {
                page_id: read.page,
                artifact_id: None,
                kind: PageKind::App,
                title: read.address,
                url: read.url,
                link: None,
                state: PageState::Live,
                access: PageAccess::Public,
                role: PageRole::Owner,
                release: None,
                artifact_version: None,
                published_at_ms: None,
                revision: read.revision,
                seen: read.revision,
            },
            options: PageOptions {
                copies: true,
                searchable: true,
            },
            live: PageLive {
                together: false,
                anyone: None,
                follows: None,
                revision: 1,
            },
            access_fixed: None,
            badge: false,
            draft: read.draft.map(|draft| PageDraft {
                release: draft.release,
                url: draft.url,
                artifact_id: None,
                artifact_version: None,
                by: Some(draft.by),
                at_ms: draft.at_ms,
                has_live: true,
            }),
        })
    }
}

struct Building {
    builders: Arc<PageBuilders>,
    pages: Arc<StandInPages>,
    shelf: Arc<StandInShelf>,
}

#[async_trait::async_trait]
impl PageBuilding for Building {
    async fn for_one_sign_in(&self) -> PageBuilderRoutes {
        PageBuilderRoutes {
            builders: self
                .builders
                .asking(Arc::new(StandInWire::pages(self.pages.clone()))),
            views: Arc::new(Views(self.pages.clone())),
        }
    }

    async fn may_open_up(
        &self,
        caller: &nessa_builders::application::Caller,
        page: &str,
    ) -> Result<(), BuildersProblem> {
        use nessa_builders::application::Shelf as _;
        self.shelf.may_open_up(caller, page).await
    }
}

pub(super) struct Gateway {
    front: Front,
    session: AuthenticatedSession,
    pages: Arc<StandInPages>,
    shelf: Arc<StandInShelf>,
    pub(super) builders: Arc<PageBuilders>,
    disk: tempfile::TempDir,
}

impl Gateway {
    pub(super) async fn of(service: &Arc<StandInService>, account: &str) -> Self {
        let disk = tempfile::tempdir().unwrap();
        let private = disk.path().join("private");
        nessa_local_storage::create_directory(&private).unwrap();
        let records = SqlReleaseRecords::new(
            nessa_data::SqlStore::sqlite(
                &private.join("records.db"),
                SCHEMA,
                nessa_deployment::Epoch::new(1).unwrap(),
            )
            .unwrap(),
        );
        let pages = service.as_account(account);
        let shelf = StandInShelf::new();
        let builders = Arc::new(PageBuilders::new(BuildersParts {
            pages: Arc::new(StandInWire::pages(pages.clone())),
            shelf: shelf.clone(),
            records: Arc::new(records.clone()),
            requests: Arc::new(records.clone()),
            maker: StandInMaker::new(pages.clone(), shelf.clone(), Arc::new(records.clone())),
            audit: Arc::new(DurableBuildersAudit::new(
                disk.path().join("audit"),
                Arc::new(|| 7),
            )),
            hosts: PageHosts::new("https://nessa.page".parse().unwrap()),
            most_file_bytes: 1000,
        }));
        let front = Front {
            builders: Some(Arc::new(Building {
                builders: builders.clone(),
                pages: pages.clone(),
                shelf: shelf.clone(),
            })),
            ..Front::default()
        };
        let session = signed_in("person");
        Self {
            front,
            session,
            pages,
            shelf,
            builders,
            disk,
        }
    }

    async fn ask(&self, method: &str, params: Value) -> Result<Value, String> {
        let mut answer = self.front.answers(&self.session, method, params).await;
        if answer["ok"] == true {
            return Ok(answer["payload"].take());
        }
        Err(answer["error"]["code"].as_str().unwrap().to_owned())
    }

    async fn publish(&self, page: &str, artifact: &str, version: u32) -> Result<(), String> {
        let caller = nessa_publish::application::Caller {
            organization: "organization".into(),
            principal: "principal".into(),
            credential: "credential".into(),
            by: By::Person,
        };
        let read = Pages::page(self.pages.as_ref(), page).await.unwrap();
        let gate = self.gate();
        let has_live = gate
            .has_what_is_live(&caller, &read, artifact, version)
            .await
            .unwrap();
        if !has_live {
            return Err("behind".to_owned());
        }
        let bytes = self.shelf.versions_of(artifact)[version as usize - 1].clone();
        let content = StandInService::plain_content(CloudPageKind::App, &bytes);
        let release = self
            .pages
            .service()
            .start_release(
                page,
                self.pages.as_whom(),
                &format!("make-{artifact}-{version}"),
                content,
                vec![bytes.clone()],
            )
            .unwrap();
        gate.made(page, &release, &digest_of(&bytes)).await.unwrap();
        self.pages
            .service()
            .switch(page, self.pages.as_whom(), read.revision, &release)
            .unwrap();
        Ok(())
    }

    fn gate(&self) -> Arc<dyn Builders> {
        self.gate_for(&self.pages)
    }

    fn gate_for(&self, signed_in: &Arc<StandInPages>) -> Arc<dyn Builders> {
        let gate = BuildersGate::default();
        gate.bind(&self.builders);
        gate.asking(signed_in.clone())
    }

    fn audited(&self) -> String {
        let mut kept = String::new();
        for file in std::fs::read_dir(self.disk.path().join("audit")).unwrap() {
            kept.push_str(&std::fs::read_to_string(file.unwrap().path()).unwrap());
        }
        kept
    }
}

async fn owned_page() -> (Arc<StandInService>, String, Gateway) {
    let service = StandInService::new();
    let page = service.add_page(
        "trip-planner-dana",
        CloudPageKind::App,
        ("user_dana", "Dana"),
    );
    let dana = Gateway::of(&service, "user_dana").await;
    dana.shelf.put("app", Some(&page), b"first");
    dana.publish(&page, "app", 1).await.unwrap();
    (service, page, dana)
}

#[tokio::test]
async fn someone_invited_builds_the_same_app_and_the_other_takes_it_in() {
    let (service, page, dana) = owned_page().await;
    let invited = dana
        .ask(
            "pages.invite",
            json!({"requestId": "invite", "pageId": page, "email": "maya@example.com", "role": "build"}),
        )
        .await
        .unwrap();
    assert_eq!(invited["person"]["state"], "invited");
    let maya_id = service.join(&page, "user_maya", "Maya", CloudPageRole::Build);

    let maya = Gateway::of(&service, "user_maya").await;
    let taken = maya
        .ask(
            "pages.createArtifact",
            json!({"requestId": "take", "pageId": page, "access": "public"}),
        )
        .await
        .unwrap();
    let hers = taken["artifactId"].as_str().unwrap().to_owned();
    let version = maya.shelf.edit(&hers, b"first+maya");
    dana.shelf.edit("app", b"first+dana");
    maya.publish(&page, &hers, version).await.unwrap();

    assert_eq!(
        dana.publish(&page, "app", 2).await,
        Err("behind".to_owned())
    );
    let standing = dana
        .ask("pages.getStanding", json!({"pageId": page}))
        .await
        .unwrap();
    assert_eq!(standing["hasLive"], false);
    assert_eq!(standing["live"]["by"], "Maya");
    assert_eq!(standing["live"]["personId"], maya_id.as_str());
    assert_ne!(standing["you"], standing["live"]["personId"]);

    let newest = standing["newest"].clone();
    assert_eq!(
        dana.ask(
            "pages.createArtifact",
            json!({"requestId": "plain", "pageId": page, "access": "public"})
        )
        .await
        .unwrap_err(),
        "unpublished_versions"
    );
    assert_eq!(
        dana.ask(
            "pages.createArtifact",
            json!({"requestId": "old", "pageId": page, "access": "public", "over": 1})
        )
        .await
        .unwrap_err(),
        "page_changed"
    );
    let merged = dana
        .ask(
            "pages.createArtifact",
            json!({"requestId": "merge", "pageId": page, "access": "public", "over": newest}),
        )
        .await
        .unwrap();
    assert_eq!(merged["artifactId"], "app");
    let standing = dana
        .ask("pages.getStanding", json!({"pageId": page}))
        .await
        .unwrap();
    assert_eq!(standing["merging"], newest);
    assert_eq!(standing["hasLive"], true);
}

#[tokio::test]
async fn the_gate_names_builders_forgets_deleted_pages_and_is_shut_without_an_answer() {
    let (_, page, dana) = owned_page().await;
    let gate = dana.gate();
    let everyone = gate.everyone(&page).await;
    assert_eq!(everyone[0].account, "user_dana");
    assert_eq!(everyone[0].name.as_deref(), Some("Dana"));

    let read = Pages::page(dana.pages.as_ref(), &page).await.unwrap();
    let nessa_cloud_contract::PageStanding::Live { release, .. } = &read.standing else {
        panic!("not live");
    };
    let same = gate.release_has_what_is_live(&read, release).await;
    assert_eq!(same, Ok(true));
    let unknown = gate.release_has_what_is_live(&read, "release_other").await;
    assert_eq!(unknown, Err(PageProblem::ReleaseNotFound));

    assert_eq!(dana.builders.records(&page).await.unwrap().len(), 1);
    gate.page_is_gone(&page).await.unwrap();
    assert_eq!(dana.builders.records(&page).await.unwrap().len(), 0);

    let shut = BuildersGate::default().asking(dana.pages.clone());
    let answer = shut.release_has_what_is_live(&read, release).await;
    assert_eq!(answer, Err(PageProblem::StorageUnavailable));
    drop(dana);
    let answer = gate.release_has_what_is_live(&read, release).await;
    assert_eq!(answer, Err(PageProblem::StorageUnavailable));
}

#[tokio::test]
async fn spec_pagebuild_024_the_gate_asks_as_the_sign_in_that_publishes() {
    let (service, page, dana) = owned_page().await;
    let read = Pages::page(dana.pages.as_ref(), &page).await.unwrap();
    let nessa_cloud_contract::PageStanding::Live { release, .. } = &read.standing else {
        panic!("not live");
    };
    let of_dana = dana.gate();
    let of_somebody_else = dana.gate_for(&service.as_account("user_ravi"));
    let same = of_dana.release_has_what_is_live(&read, release).await;
    assert_eq!(same, Ok(true));
    assert!(of_somebody_else.everyone(&page).await.is_empty());
    assert_eq!(of_dana.everyone(&page).await.len(), 1);
}

#[tokio::test]
async fn people_are_listed_changed_and_removed() {
    let (service, page, dana) = owned_page().await;
    service.join(&page, "user_maya", "Maya", CloudPageRole::Build);
    let listed = dana
        .ask("pages.listPeople", json!({"pageId": page}))
        .await
        .unwrap();
    let maya = listed["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|person| person["name"] == "Maya")
        .unwrap()
        .clone();
    let changed = dana
        .ask(
            "pages.setRole",
            json!({"requestId": "role", "pageId": page, "personId": maya["personId"], "ifPersonRevision": maya["revision"], "role": "view"}),
        )
        .await
        .unwrap();
    assert_eq!(changed["person"]["role"], "view");
    let old = dana
        .ask(
            "pages.removePerson",
            json!({"requestId": "old", "pageId": page, "personId": maya["personId"], "ifPersonRevision": maya["revision"]}),
        )
        .await;
    assert_eq!(old.unwrap_err(), "page_changed");
    let removed = dana
        .ask(
            "pages.removePerson",
            json!({"requestId": "gone", "pageId": page, "personId": maya["personId"], "ifPersonRevision": changed["person"]["revision"]}),
        )
        .await
        .unwrap();
    assert_eq!(removed["personId"], maya["personId"]);
}

#[tokio::test]
async fn an_address_that_is_no_email_is_refused_before_it_is_sent() {
    let (_, page, dana) = owned_page().await;
    for email in [
        "",
        "maya",
        "@example.com",
        "maya@",
        "a b@example.com",
        "a@b@c",
    ] {
        let refused = dana
            .ask(
                "pages.invite",
                json!({"requestId": "invite", "pageId": page, "email": email, "role": "build"}),
            )
            .await;
        assert_eq!(refused.unwrap_err(), "invalid_request", "{email}");
    }
    assert!(!dana.pages.calls().iter().any(|(name, _)| *name == "invite"));
}

#[tokio::test]
async fn a_copy_keeps_the_name_in_the_link_on_this_computer() {
    let (service, page, _) = owned_page().await;
    service.change(&page, |page| page.options.copies = true);
    let reader = Gateway::of(&service, "user_someone").await;
    let copied = reader
        .ask(
            "pages.copy",
            json!({"requestId": "copy", "url": "https://trip-planner-dana.nessa.page/#secret-name", "place": {}}),
        )
        .await
        .unwrap();
    assert!(copied["artifactId"].is_string());
    assert!(!reader.audited().contains("secret-name"));
    assert!(reader.audited().contains("trip-planner-dana"));
    assert!(reader
        .pages
        .calls()
        .iter()
        .all(|(_, asked)| !asked.contains("secret-name")));
}

#[tokio::test]
async fn a_draft_opens_and_closes() {
    let (_, page, dana) = owned_page().await;
    dana.shelf.edit("app", b"second");
    let opened = dana
        .ask(
            "pages.publishDraft",
            json!({"requestId": "draft", "pageId": page, "artifactId": "app", "version": 2}),
        )
        .await
        .unwrap();
    let release = opened["page"]["draft"]["release"].clone();
    assert!(release.is_string());
    let closed = dana
        .ask(
            "pages.closeDraft",
            json!({"requestId": "close", "pageId": page, "release": release}),
        )
        .await
        .unwrap();
    assert!(closed["page"].get("draft").is_none());
}

#[tokio::test]
async fn an_earlier_save_is_listed_and_put_back() {
    let (service, page, dana) = owned_page().await;
    let save = service.add_save(&page);
    let listed = dana
        .ask("pages.listSaves", json!({"pageId": page}))
        .await
        .unwrap();
    assert_eq!(listed["items"][0]["saveId"], save.as_str());
    let live = Pages::live_page(dana.pages.as_ref(), &page).await.unwrap();
    let put = dana
        .ask(
            "pages.restoreSave",
            json!({"requestId": "back", "pageId": page, "saveId": save, "ifLiveRevision": live.revision}),
        )
        .await
        .unwrap();
    assert_eq!(put["page"]["summary"]["pageId"], page.as_str());
}

#[tokio::test]
async fn an_answer_that_got_lost_is_unconfirmed_and_a_read_is_unavailable() {
    let (_, page, dana) = owned_page().await;
    dana.pages.fail_next("invite", [Fault::AnswerLost]);
    let lost = dana
        .ask(
            "pages.invite",
            json!({"requestId": "invite", "pageId": page, "email": "maya@example.com", "role": "build"}),
        )
        .await;
    assert_eq!(lost.unwrap_err(), "publish_unconfirmed");
    dana.pages.fail_next("members", [Fault::Offline]);
    let unread = dana.ask("pages.listPeople", json!({"pageId": page})).await;
    assert_eq!(unread.unwrap_err(), "cloud_unreachable");
}

#[tokio::test]
async fn a_long_name_still_fits_the_answer() {
    let (service, page, dana) = owned_page().await;
    let name = "名".repeat(200);
    service.join(&page, "user_maya", &name, CloudPageRole::Build);
    let listed = dana
        .ask("pages.listPeople", json!({"pageId": page}))
        .await
        .unwrap();
    let shown = listed["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|person| person["name"].as_str())
        .find(|shown| shown.starts_with('名'))
        .unwrap()
        .to_owned();
    assert_eq!(shown.len(), 318);
    assert!(name.starts_with(&shown));
}

#[tokio::test]
async fn an_id_that_is_none_is_refused_before_it_is_recorded() {
    let (_, _, dana) = owned_page().await;
    for (method, params) in [
        (
            "pages.createArtifact",
            json!({"requestId": "one", "pageId": "maya@example.com", "access": "public"}),
        ),
        (
            "pages.removePerson",
            json!({"requestId": "one", "pageId": "page_1", "personId": "maya@example.com", "ifPersonRevision": 1}),
        ),
        (
            "pages.copy",
            json!({"requestId": "one", "url": "https://trip-planner-dana.nessa.page", "place": {"folderId": "maya@example.com"}}),
        ),
    ] {
        assert_eq!(
            dana.ask(method, params).await.unwrap_err(),
            "invalid_request"
        );
    }
    assert!(!dana.disk.path().join("audit").exists());
}

#[tokio::test]
async fn a_page_whose_artifact_is_gone_is_not_opened_to_more_people() {
    let (service, page, dana) = owned_page().await;
    let save = service.add_save(&page);
    service.join(&page, "user_maya", "Maya", CloudPageRole::View);
    let listed = dana.ask("pages.listPeople", json!({"pageId": page})).await;
    let listed = listed.unwrap()["items"].take();
    let mut people = listed.as_array().unwrap().iter();
    let maya = people.find(|person| person["name"] == "Maya").unwrap();
    let live = Pages::live_page(dana.pages.as_ref(), &page).await.unwrap();
    dana.shelf.close_to_everyone();
    for (method, params) in [
        (
            "pages.invite",
            json!({"requestId": "invite", "pageId": page, "email": "ben@example.com", "role": "view"}),
        ),
        (
            "pages.setRole",
            json!({"requestId": "role", "pageId": page, "personId": maya["personId"], "ifPersonRevision": maya["revision"], "role": "build"}),
        ),
        (
            "pages.restoreSave",
            json!({"requestId": "back", "pageId": page, "saveId": save, "ifLiveRevision": live.revision}),
        ),
    ] {
        let refused = dana.ask(method, params).await.unwrap_err();
        assert_eq!(refused, "artifact_not_found", "{method}");
    }
}
