use std::sync::Arc;

use nessa_builders::application::{Action, How, Locked, Outcome, Place, TakenHow};
use nessa_builders::domain::{digest_of, BuildersProblem, PagesProblem};
use nessa_builders::infrastructure::stand_in::{Fault, StandInKeys, StandInService};
use nessa_cloud_contract::{
    InviteRole, KeyRef, PageKind, PageReach, PrivateIndex, PublicFile, ReleaseContent, StoredFile,
};

use super::support::{caller, two_builders, Nessa, Via, BOTH};

fn file(path: &str, bytes: &[u8]) -> PublicFile {
    PublicFile {
        digest: digest_of(bytes),
        bytes: bytes.len() as u64,
        path: path.to_owned(),
        media_type: "text/html".into(),
    }
}

fn publish(service: &StandInService, page: &str, content: ReleaseContent, files: Vec<Vec<u8>>) {
    let release = service
        .start_release(page, "user_dana", "request-of-dana", content, files)
        .unwrap();
    let mut revision = 0;
    service.change(page, |page| revision = page.revision);
    service
        .switch(page, "user_dana", revision, &release)
        .unwrap();
}

#[tokio::test]
async fn spec_pagebuild_009_the_first_time_makes_the_artifact() {
    for via in BOTH {
        let both = two_builders(via).await;
        let taken = both
            .maya
            .builders
            .take_in(&caller(), "take", &both.page, PageReach::Public, None)
            .await
            .unwrap();

        assert_eq!(taken.release, both.first);
        assert_eq!(taken.filed.version, 1);
        assert_eq!(
            both.maya.shelf.versions_of(&taken.filed.artifact),
            [b"first".to_vec()]
        );
        assert_eq!(
            both.maya.shelf.linked(&both.page),
            Some(taken.filed.artifact)
        );
    }
}

#[tokio::test]
async fn spec_pagebuild_009_it_becomes_the_next_version() {
    for via in BOTH {
        let both = two_builders(via).await;
        let hers = both
            .maya
            .builders
            .take_in(&caller(), "one", &both.page, PageReach::Public, None)
            .await
            .unwrap()
            .filed
            .artifact;
        both.dana.shelf.edit("app", b"second");
        both.dana.publish(&both.page, "app", 2).await.unwrap();

        let taken = both
            .maya
            .builders
            .take_in(&caller(), "two", &both.page, PageReach::Public, None)
            .await
            .unwrap();
        assert_eq!(
            (taken.filed.artifact.clone(), taken.filed.version),
            (hers, 2)
        );

        both.maya.shelf.edit(&taken.filed.artifact, b"second+maya");
        let nothing_new = both
            .maya
            .builders
            .take_in(&caller(), "three", &both.page, PageReach::Public, None)
            .await
            .unwrap();
        assert_eq!(nothing_new.filed.version, 2);
        assert_eq!(both.maya.shelf.versions_of(&taken.filed.artifact).len(), 3);
    }
}

#[tokio::test]
async fn spec_pagebuild_009_the_same_request_again() {
    for via in BOTH {
        let both = two_builders(via).await;
        let once = both
            .maya
            .builders
            .take_in(&caller(), "one", &both.page, PageReach::Public, None)
            .await
            .unwrap();
        let again = both
            .maya
            .builders
            .take_in(&caller(), "one", &both.page, PageReach::Public, None)
            .await
            .unwrap();
        assert_eq!(once, again);

        both.dana.shelf.edit("app", b"second");
        both.dana.publish(&both.page, "app", 2).await.unwrap();
        both.maya.shelf.edit(&once.filed.artifact, b"first+maya");
        let merged = both
            .maya
            .builders
            .take_in(&caller(), "two", &both.page, PageReach::Public, Some(2))
            .await
            .unwrap();
        let again = both
            .maya
            .builders
            .take_in(&caller(), "two", &both.page, PageReach::Public, Some(2))
            .await
            .unwrap();
        assert_eq!(merged, again);
        assert_eq!(merged.filed.version, 3);
    }
}

#[tokio::test]
async fn spec_pagebuild_009_unpublished_work_is_kept() {
    for via in BOTH {
        let both = two_builders(via).await;
        let hers = both
            .maya
            .builders
            .take_in(&caller(), "one", &both.page, PageReach::Public, None)
            .await
            .unwrap()
            .filed
            .artifact;
        both.dana.shelf.edit("app", b"second");
        both.dana.publish(&both.page, "app", 2).await.unwrap();
        both.maya.shelf.edit(&hers, b"first+maya");

        let refused = both
            .maya
            .builders
            .take_in(&caller(), "two", &both.page, PageReach::Public, None)
            .await
            .unwrap_err();
        assert_eq!(refused, BuildersProblem::UnpublishedVersions);
        let standing = both
            .maya
            .builders
            .standing(&caller(), &both.page)
            .await
            .unwrap();
        assert_eq!(standing.newest, Some(2));
        assert!(!standing.has_live && !standing.published);
    }
}

#[tokio::test]
async fn spec_pagebuild_009_a_draft_that_never_went_live_is_unpublished_work() {
    for via in BOTH {
        let both = two_builders(via).await;
        let hers = both
            .maya
            .builders
            .take_in(&caller(), "one", &both.page, PageReach::Public, None)
            .await
            .unwrap()
            .filed
            .artifact;
        both.maya.shelf.edit(&hers, b"first+maya");
        both.maya.make(&both.page, &hers, 2).await.unwrap();
        both.dana.shelf.edit("app", b"second");
        both.dana.publish(&both.page, "app", 2).await.unwrap();

        let refused = both
            .maya
            .builders
            .take_in(&caller(), "two", &both.page, PageReach::Public, None)
            .await
            .unwrap_err();
        assert_eq!(refused, BuildersProblem::UnpublishedVersions);
    }
}

#[tokio::test]
async fn spec_pagebuild_009_over_a_version_that_is_not_the_newest() {
    for via in BOTH {
        let both = two_builders(via).await;
        let hers = both
            .maya
            .builders
            .take_in(&caller(), "one", &both.page, PageReach::Public, None)
            .await
            .unwrap()
            .filed
            .artifact;
        both.dana.shelf.edit("app", b"second");
        both.dana.publish(&both.page, "app", 2).await.unwrap();
        both.maya.shelf.edit(&hers, b"first+maya");
        both.maya.shelf.edit(&hers, b"first+maya+more");

        let refused = both
            .maya
            .builders
            .take_in(&caller(), "two", &both.page, PageReach::Public, Some(2))
            .await
            .unwrap_err();
        assert_eq!(refused, BuildersProblem::NewerVersion { newest: 3 });
        assert_eq!(both.maya.shelf.versions_of(&hers).len(), 3);
    }
}

#[tokio::test]
async fn spec_pagebuild_009_an_edit_lands_meanwhile() {
    for via in BOTH {
        let both = two_builders(via).await;
        let hers = both
            .maya
            .builders
            .take_in(&caller(), "one", &both.page, PageReach::Public, None)
            .await
            .unwrap()
            .filed
            .artifact;
        both.dana.shelf.edit("app", b"second");
        both.dana.publish(&both.page, "app", 2).await.unwrap();
        both.maya.shelf.edit_before_next_add(b"first+agent");

        let refused = both
            .maya
            .builders
            .take_in(&caller(), "two", &both.page, PageReach::Public, None)
            .await
            .unwrap_err();
        assert_eq!(refused, BuildersProblem::NewerVersion { newest: 2 });
        assert_eq!(
            both.maya.shelf.versions_of(&hers),
            [b"first".to_vec(), b"first+agent".to_vec()]
        );
        let behind = both.maya.publish(&both.page, &hers, 2).await.unwrap_err();
        assert!(matches!(behind, BuildersProblem::Behind(_)));
    }
}

#[tokio::test]
async fn spec_pagebuild_009_a_page_with_nothing_live() {
    for via in BOTH {
        let service = StandInService::new();
        let page = service.add_page("trip-planner-dana", PageKind::App, ("user_dana", "Dana"));
        let dana = Nessa::of(&service, "user_dana", via);
        let refused = dana
            .builders
            .take_in(&caller(), "one", &page, PageReach::Public, None)
            .await
            .unwrap_err();
        assert_eq!(refused, BuildersProblem::ReleaseNotFound);
        let unknown = dana
            .builders
            .take_in(&caller(), "two", "page_none", PageReach::Public, None)
            .await
            .unwrap_err();
        assert_eq!(unknown, BuildersProblem::PageNotFound);
    }
}

struct PrivatePage {
    page: String,
    index: String,
    file: String,
}

fn private_page(service: &Arc<StandInService>) -> PrivatePage {
    let page = service.add_page("k7x2m9qp4t3w", PageKind::Doc, ("user_dana", "Dana"));
    let locked = StandInKeys::lock(&page, Locked::File { path: "index.md" }, b"# Plan");
    let index = StandInKeys::lock(
        &page,
        Locked::Index,
        &serde_json::to_vec(&PrivateIndex {
            files: vec![file("index.md", &locked)],
        })
        .unwrap(),
    );
    let stored = |bytes: &[u8]| StoredFile {
        digest: digest_of(bytes),
        bytes: bytes.len() as u64,
    };
    let content = ReleaseContent::Private {
        key: KeyRef {
            key: "key_1".into(),
            version: 1,
        },
        index: digest_of(&index),
        files: vec![stored(&index), stored(&locked)],
    };
    publish(service, &page, content, vec![index.clone(), locked.clone()]);
    PrivatePage {
        index: digest_of(&index),
        file: digest_of(&locked),
        page,
    }
}

#[tokio::test]
async fn spec_pagebuild_010_a_private_page_is_opened_with_its_key() {
    for via in BOTH {
        let service = StandInService::new();
        let page = private_page(&service).page;
        let dana = Nessa::of(&service, "user_dana", via);

        let taken = dana
            .builders
            .take_in(&caller(), "one", &page, PageReach::Private, None)
            .await
            .unwrap();
        assert_eq!(
            dana.shelf.versions_of(&taken.filed.artifact),
            [b"# Plan".to_vec()]
        );

        let other = Nessa::of(&service, "user_dana", via);
        other.keys.refuse("locked");
        let refused = other
            .builders
            .take_in(&caller(), "one", &page, PageReach::Private, None)
            .await
            .unwrap_err();
        assert_eq!(refused, BuildersProblem::KeyMissing);
        assert!(other.shelf.artifacts().is_empty());
    }
}

#[tokio::test]
async fn spec_pagebuild_010_more_than_one_file() {
    for via in BOTH {
        let service = StandInService::new();
        let page = service.add_page("trip-planner-dana", PageKind::App, ("user_dana", "Dana"));
        let content = ReleaseContent::Public {
            files: vec![file("index.html", b"a"), file("app.js", b"b")],
        };
        publish(&service, &page, content, vec![b"a".to_vec(), b"b".to_vec()]);
        let dana = Nessa::of(&service, "user_dana", via);
        let refused = dana
            .builders
            .take_in(&caller(), "one", &page, PageReach::Public, None)
            .await
            .unwrap_err();
        assert_eq!(refused, BuildersProblem::NotOneFile);
        assert!(dana.shelf.artifacts().is_empty());
        assert!(dana.builders.records(&page).await.unwrap().is_empty());
    }
}

#[tokio::test]
async fn spec_pagebuild_010_too_large() {
    for via in BOTH {
        let service = StandInService::new();
        let page = service.add_page("trip-planner-dana", PageKind::App, ("user_dana", "Dana"));
        let large = vec![b'a'; 1001];
        publish(
            &service,
            &page,
            StandInService::plain_content(PageKind::App, &large),
            vec![large],
        );
        let dana = Nessa::of(&service, "user_dana", via);
        let refused = dana
            .builders
            .take_in(&caller(), "one", &page, PageReach::Public, None)
            .await
            .unwrap_err();
        assert_eq!(refused, BuildersProblem::TooLarge);
        assert!(!dana.pages.calls().iter().any(|(call, _)| *call == "file"));
    }
}

#[tokio::test]
async fn spec_pagebuild_010_wrong_bytes() {
    for via in BOTH {
        let both = two_builders(via).await;
        both.service.damage(&both.page);
        let refused = both
            .maya
            .builders
            .take_in(&caller(), "one", &both.page, PageReach::Public, None)
            .await
            .unwrap_err();
        assert_eq!(refused, BuildersProblem::Pages(PagesProblem::Malformed));
        assert!(both.maya.shelf.artifacts().is_empty());
    }
}

#[tokio::test]
async fn spec_pagebuild_010_wrong_bytes_on_a_private_page() {
    for via in BOTH {
        for damages_the_index in [true, false] {
            let service = StandInService::new();
            let private = private_page(&service);
            let damaged = if damages_the_index {
                &private.index
            } else {
                &private.file
            };
            service.damage_one(&private.page, damaged);
            let dana = Nessa::of(&service, "user_dana", via);
            let refused = dana
                .builders
                .take_in(&caller(), "one", &private.page, PageReach::Private, None)
                .await
                .unwrap_err();
            assert_eq!(refused, BuildersProblem::Pages(PagesProblem::Malformed));
            assert!(dana.shelf.artifacts().is_empty());
        }
    }
}

const LINK: &str = "https://trip-planner-dana.nessa.page/#secret-name";

#[tokio::test]
async fn spec_pagebuild_011_the_name_after_the_hash_goes_nowhere() {
    for via in BOTH {
        let both = two_builders(via).await;
        for link in [
            LINK,
            "https://nessa.page/p/k7x2m9qp4t3w#secret-name",
            "https://trip-planner-dana.nessa.page/a?b=c#secret#name",
        ] {
            let _ = both
                .maya
                .builders
                .copy(&caller(), link, link, &Place::default())
                .await;
        }
        let sent = format!("{:?}", both.maya.pages.calls());
        assert!(sent.contains("trip-planner-dana") && sent.contains("k7x2m9qp4t3w"));
        assert!(!sent.contains("secret"));
        for record in both.maya.audit.records() {
            let action = format!("{:?}{:?}", record.action, record.outcome);
            assert!(!action.contains("secret") && !action.contains('#'));
        }
    }
}

#[tokio::test]
async fn spec_pagebuild_011_not_a_page_link() {
    for via in BOTH {
        let both = two_builders(via).await;
        for link in [
            "https://nessa.page",
            "https://nessa.page/other/k7x2m9qp4t3w",
            "https://example.com/p/k7x2m9qp4t3w",
            "https://trip-planner-dana.nessa.page.example.com",
            "https://trip-planner-dana.notnessa.page",
            "https://a.trip-planner-dana.nessa.page",
            "http://trip-planner-dana.nessa.page",
            "https://dana@trip-planner-dana.nessa.page",
            "https://trip-planner-dana.nessa.page:8443",
            "https://127.0.0.1/p/k7x2m9qp4t3w",
            "https://nessa.page/p/../../x",
            "trip-planner-dana",
        ] {
            let refused = both
                .maya
                .builders
                .copy(&caller(), "one", link, &Place::default())
                .await
                .unwrap_err();
            assert_eq!(refused, BuildersProblem::InvalidLink, "{link}");
        }
        assert!(both.maya.pages.calls().is_empty());
        assert!(both.maya.audit.records().is_empty());
    }
}

#[tokio::test]
async fn spec_pagebuild_012_a_copy_has_no_page() {
    for via in BOTH {
        let both = two_builders(via).await;
        both.service
            .change(&both.page, |page| page.options.copies = true);
        let place = Place {
            folder: Some("folder".into()),
            project: None,
        };
        let copied = both
            .maya
            .builders
            .copy(&caller(), "one", LINK, &place)
            .await
            .unwrap();
        assert_eq!(copied.release, both.first);
        assert_eq!(both.maya.shelf.linked(&both.page), None);
        assert_eq!(
            both.maya.shelf.artifacts(),
            [(
                copied.filed.artifact.clone(),
                "trip-planner-dana.html".to_owned(),
                place
            )]
        );
        assert!(both
            .maya
            .builders
            .records(&both.page)
            .await
            .unwrap()
            .is_empty());
    }
}

#[tokio::test]
async fn spec_pagebuild_012_a_place_that_is_gone_makes_nothing_and_can_be_tried_again() {
    for via in BOTH {
        let both = two_builders(via).await;
        both.service
            .change(&both.page, |page| page.options.copies = true);
        let me = caller();
        let place = Place {
            folder: Some("folder".into()),
            project: None,
        };
        let copy = || both.maya.builders.copy(&me, "one", LINK, &place);
        both.maya.shelf.lose_the_next_place();
        let refused = copy().await.unwrap_err();
        assert_eq!(refused, BuildersProblem::PlaceNotFound { project: false });
        assert!(both.maya.shelf.artifacts().is_empty());
        let records = both.maya.audit.records();
        let ended = format!("{:?}", records.last().unwrap().outcome);
        assert!(ended.contains("place_not_found"), "{ended}");
        let copied = copy().await.unwrap();
        assert_eq!(copy().await.unwrap(), copied);
        assert_eq!(both.maya.shelf.artifacts().len(), 1);
    }
}

#[tokio::test]
async fn spec_pagebuild_012_copies_are_off() {
    for via in BOTH {
        let both = two_builders(via).await;
        let refused = both
            .maya
            .builders
            .copy(&caller(), "one", LINK, &Place::default())
            .await
            .unwrap_err();
        assert_eq!(refused, BuildersProblem::Pages(PagesProblem::CopiesOff));
        assert!(both.maya.shelf.artifacts().is_empty());

        both.maya.pages.fail_next("page_to_copy", [Fault::Offline]);
        let away = both
            .maya
            .builders
            .copy(&caller(), "two", LINK, &Place::default())
            .await
            .unwrap_err();
        assert_eq!(away, BuildersProblem::Pages(PagesProblem::Unavailable));
    }
}

#[tokio::test]
async fn spec_pagebuild_012_the_same_copy_again() {
    for via in BOTH {
        let both = two_builders(via).await;
        both.service
            .change(&both.page, |page| page.options.copies = true);
        let (me, place) = (caller(), Place::default());
        let copy = || both.maya.builders.copy(&me, "one", LINK, &place);
        let once = copy().await.unwrap();
        assert_eq!(copy().await.unwrap(), once);
        assert_eq!(both.maya.shelf.artifacts().len(), 1);
    }
}

#[tokio::test]
async fn spec_pagebuild_018_before_and_after() {
    for via in BOTH {
        let both = two_builders(via).await;
        both.maya
            .builders
            .take_in(&caller(), "one", &both.page, PageReach::Public, None)
            .await
            .unwrap();
        let records = both.maya.audit.records();
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].operation_id, records[1].operation_id);
        assert_eq!(records[0].caller, caller());
        assert_eq!(
            records[0].action,
            Action::TakeIn {
                page: both.page.clone(),
                access: PageReach::Public,
                over: None
            }
        );
        assert_eq!(records[0].outcome, Outcome::Requested);
        let done = |how| Outcome::Done {
            result: Some("artifact-1@1".into()),
            taken: Some(TakenHow {
                release: both.first.clone(),
                how,
            }),
            left: None,
        };
        assert_eq!(records[1].outcome, done(How::Made));
        both.maya
            .builders
            .take_in(&caller(), "two", &both.page, PageReach::Public, None)
            .await
            .unwrap();
        assert_eq!(both.maya.audit.outcomes().pop(), Some(done(How::AlreadyIn)));
    }
}

#[tokio::test]
async fn spec_pagebuild_018_audit_unavailable() {
    for via in BOTH {
        let both = two_builders(via).await;
        *both.maya.audit.fail_from.lock().unwrap() = Some(0);
        let refused = both
            .maya
            .builders
            .take_in(&caller(), "one", &both.page, PageReach::Public, None)
            .await
            .unwrap_err();
        assert_eq!(refused, BuildersProblem::AuditUnavailable);
        assert!(both.maya.pages.calls().is_empty());
        assert!(both.maya.shelf.artifacts().is_empty());
    }
}

#[tokio::test]
async fn spec_pagebuild_020_what_the_person_saw_goes_with_the_page() {
    for via in BOTH {
        let both = two_builders(via).await;
        let maya = &both.maya;
        let steps = [
            ("made", PageReach::Private),
            ("already", PageReach::Public),
            ("added", PageReach::Private),
        ];
        for (request, access) in steps {
            if request == "added" {
                both.dana.shelf.edit("app", b"second");
                both.dana.publish(&both.page, "app", 2).await.unwrap();
            }
            let other = match access {
                PageReach::Public => PageReach::Private,
                PageReach::Link | PageReach::Private => PageReach::Public,
            };
            both.service.change(&both.page, |page| page.reach = access);
            let late = maya
                .builders
                .take_in(
                    &caller(),
                    &format!("late-{request}"),
                    &both.page,
                    other,
                    None,
                )
                .await;
            assert_eq!(late, Err(PagesProblem::Changed.into()));
            maya.builders
                .take_in(&caller(), request, &both.page, access, None)
                .await
                .unwrap();
            assert_eq!(maya.shelf.seen_as(&both.page), Some(access), "{request}");
        }
    }
}

#[tokio::test]
async fn spec_pagebuild_021_someone_just_invited_can_start_building() {
    let both = two_builders(Via::Wire).await;
    both.dana
        .builders
        .invite(
            &caller(),
            "invite",
            &both.page,
            "user_lee@example.com",
            InviteRole::Build,
        )
        .await
        .unwrap();
    let lee = Nessa::of(&both.service, "user_lee", Via::Wire);
    let taken = lee
        .builders
        .take_in(&caller(), "take", &both.page, PageReach::Public, None)
        .await
        .unwrap();
    assert_eq!(taken.release, both.first);
    let nobody = Nessa::of(&both.service, "user_nobody", Via::Wire);
    let refused = nobody
        .builders
        .take_in(&caller(), "take", &both.page, PageReach::Public, None)
        .await;
    assert_eq!(refused, Err(BuildersProblem::PageNotFound));
}
