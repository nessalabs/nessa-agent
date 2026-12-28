use nessa_builders::application::{DraftAsk, KeptRequests};
use nessa_builders::domain::{digest_of, BuildersProblem, PagesProblem};
use nessa_builders::infrastructure::stand_in::{Fault, StandInShelf};
use nessa_cloud_contract::{PageKind, PageReach};

use super::support::{caller, open_records, two_builders, Nessa, TwoBuilders, BOTH};

fn ask(page: &str, version: u32, replaces: Option<&str>) -> DraftAsk {
    DraftAsk {
        page: page.to_owned(),
        artifact: "app".into(),
        version,
        replaces: replaces.map(str::to_owned),
    }
}

async fn maya_publishes(both: &TwoBuilders, bytes: &[u8]) -> String {
    let taken = both
        .maya
        .builders
        .take_in(
            &caller(),
            &format!("take-{}", bytes.len()),
            &both.page,
            PageReach::Public,
            None,
        )
        .await
        .unwrap();
    let version = both.maya.shelf.edit(&taken.filed.artifact, bytes);
    both.maya
        .publish(&both.page, &taken.filed.artifact, version)
        .await
        .unwrap()
}

async fn may_go(nessa: &Nessa, page: &str, release: &str) -> Result<bool, BuildersProblem> {
    let read = nessa.read(page).await;
    nessa.builders.draft_has_live(&read, release).await
}

#[tokio::test]
async fn spec_pagebuild_013_a_closed_or_replaced_draft_does_not_go_live() {
    for via in BOTH {
        let both = two_builders(via).await;
        both.dana.shelf.edit("app", b"first+dana");
        let builders = &both.dana.builders;
        let first = builders
            .publish_draft(&caller(), "one", &ask(&both.page, 2, None))
            .await
            .unwrap()
            .draft
            .unwrap()
            .release;
        assert_eq!(may_go(&both.dana, &both.page, &first).await, Ok(true));
        maya_publishes(&both, b"first+maya").await;

        both.dana.shelf.edit("app", b"first+dana+more");
        let second = builders
            .publish_draft(&caller(), "two", &ask(&both.page, 3, Some(&first)))
            .await
            .unwrap()
            .draft
            .unwrap()
            .release;
        assert_eq!(
            may_go(&both.dana, &both.page, &first).await,
            Err(BuildersProblem::AnotherDraft)
        );
        builders
            .close_draft(&caller(), "close", &both.page, &second)
            .await
            .unwrap();
        assert_eq!(
            may_go(&both.dana, &both.page, &second).await,
            Err(BuildersProblem::AnotherDraft)
        );
        assert_eq!(may_go(&both.dana, &both.page, &both.first).await, Ok(true));
    }
}

#[tokio::test]
async fn spec_pagebuild_009_an_answer_names_the_release_it_took() {
    for via in BOTH {
        let both = two_builders(via).await;
        let second = maya_publishes(&both, b"first+maya").await;
        let take = || async {
            both.dana
                .builders
                .take_in(&caller(), "two", &both.page, PageReach::Public, None)
                .await
                .unwrap()
        };
        let first_answer = take().await;
        assert_eq!(first_answer.release, second);
        maya_publishes(&both, b"first+maya+maya").await;
        assert_eq!(take().await, first_answer);
        both.dana.shelf.edit("app", b"dana goes on");
        assert_eq!(take().await, first_answer);
    }
}

#[tokio::test]
async fn spec_pagebuild_009_a_version_made_before_a_stop_keeps_its_release() {
    for via in BOTH {
        let both = two_builders(via).await;
        let maya = Nessa::of(&both.service, "user_maya", via);
        let take = |request: &'static str| {
            let (builders, page) = (&maya.builders, &both.page);
            async move {
                builders
                    .take_in(&caller(), request, page, PageReach::Public, None)
                    .await
            }
        };
        maya.shelf.stop_before_the_next_link();
        assert_eq!(take("one").await, Err(BuildersProblem::StorageUnavailable));
        let second = maya_publishes(&both, b"first+maya").await;
        both.service.remove_release(&both.page, &both.first);

        let taken = take("one").await.unwrap();
        assert_eq!(
            (taken.release, taken.filed.version),
            (both.first.clone(), 1)
        );
        let next = take("two").await.unwrap();
        assert_eq!((next.release, next.filed.version), (second, 2));
    }
}

#[tokio::test]
async fn spec_pagebuild_009_a_request_is_for_one_thing() {
    for via in BOTH {
        let both = two_builders(via).await;
        let other = both
            .service
            .add_page("other-dana", PageKind::App, ("user_maya", "Maya"));
        both.maya.shelf.put("other", None, b"other");
        both.maya.publish(&other, "other", 1).await.unwrap();
        let builders = &both.maya.builders;
        builders
            .take_in(&caller(), "same", &both.page, PageReach::Public, None)
            .await
            .unwrap();
        assert_eq!(
            builders
                .take_in(&caller(), "same", &other, PageReach::Public, None)
                .await,
            Err(BuildersProblem::RequestReused)
        );
        assert_eq!(both.maya.shelf.linked(&other), None);
    }
}

#[tokio::test]
async fn spec_pagebuild_009_two_windows_make_one_artifact() {
    for via in BOTH {
        let both = two_builders(via).await;
        let maya = Nessa::holding(
            &both.service,
            "user_maya",
            StandInShelf::waiting_for(2),
            via,
        );
        let me = caller();
        let (one, two) = tokio::join!(
            maya.builders
                .take_in(&me, "one", &both.page, PageReach::Public, None),
            maya.builders
                .take_in(&me, "two", &both.page, PageReach::Public, None),
        );
        assert_eq!(one.unwrap().filed, two.unwrap().filed);
        assert_eq!(maya.shelf.artifacts().len(), 1);
    }
}

#[tokio::test]
async fn spec_pagebuild_003_a_merge_still_waits_after_another_release() {
    for via in BOTH {
        let both = two_builders(via).await;
        both.dana.shelf.edit("app", b"first+dana");
        maya_publishes(&both, b"first+maya").await;
        let builders = &both.dana.builders;
        builders
            .take_in(&caller(), "merge", &both.page, PageReach::Public, Some(2))
            .await
            .unwrap();
        maya_publishes(&both, b"first+maya+maya").await;
        let taken = builders
            .take_in(&caller(), "next", &both.page, PageReach::Public, None)
            .await
            .unwrap();
        assert_eq!(taken.filed.version, 4);
        let standing = builders.standing(&caller(), &both.page).await.unwrap();
        assert_eq!(standing.merging, Some(2));
        both.dana.shelf.edit("app", b"all of it");
        let standing = builders.standing(&caller(), &both.page).await.unwrap();
        assert_eq!(standing.merging, None);
    }
}

#[tokio::test]
async fn spec_pagebuild_003_a_new_artifact_waits_for_no_merge() {
    for via in BOTH {
        let both = two_builders(via).await;
        both.dana.shelf.edit("app", b"first+dana");
        maya_publishes(&both, b"first+maya").await;
        let builders = &both.dana.builders;
        builders
            .take_in(&caller(), "merge", &both.page, PageReach::Public, Some(2))
            .await
            .unwrap();
        both.dana.shelf.remove("app");
        let taken = builders
            .take_in(&caller(), "again", &both.page, PageReach::Public, None)
            .await
            .unwrap();
        assert_ne!(taken.filed.artifact, "app");
        let standing = builders.standing(&caller(), &both.page).await.unwrap();
        assert_eq!(standing.merging, None);
        assert!(standing.has_live);
    }
}

#[tokio::test]
async fn spec_pagebuild_013_the_same_draft_after_someone_published() {
    for via in BOTH {
        let both = two_builders(via).await;
        both.dana.shelf.edit("app", b"first+dana");
        both.dana.pages.fail_next("set_draft", [Fault::AnswerLost]);
        let draft = ask(&both.page, 2, None);
        let me = caller();
        let send = || both.dana.builders.publish_draft(&me, "one", &draft);
        assert_eq!(
            send().await,
            Err(BuildersProblem::Pages(PagesProblem::Unconfirmed))
        );
        maya_publishes(&both, b"first+maya").await;
        send().await.unwrap();
        let shown = both.dana.read(&both.page).await.draft.unwrap();
        assert_eq!(shown.over.as_deref(), Some(both.first.as_str()));
    }
}

#[tokio::test]
async fn spec_pagebuild_012_the_same_copy_after_a_new_release() {
    for via in BOTH {
        let both = two_builders(via).await;
        both.service
            .change(&both.page, |page| page.options.copies = true);
        let copy = || async {
            both.maya
                .builders
                .copy(
                    &caller(),
                    "copy",
                    "https://trip-planner-dana.nessa.page",
                    &nessa_builders::application::Place::default(),
                )
                .await
                .unwrap()
        };
        let first = copy().await;
        assert_eq!(first.release, both.first);
        maya_publishes(&both, b"first+maya").await;
        assert_eq!(copy().await, first);
    }
}

#[tokio::test]
async fn spec_pagebuild_009_already_in_is_remembered() {
    for via in BOTH {
        let both = two_builders(via).await;
        let other = both
            .service
            .add_page("other-dana", PageKind::App, ("user_dana", "Dana"));
        let builders = &both.dana.builders;
        let take = |page: String| async move {
            builders
                .take_in(&caller(), "same", &page, PageReach::Public, None)
                .await
        };
        let first = take(both.page.clone()).await.unwrap();
        maya_publishes(&both, b"first+maya").await;
        assert_eq!(take(both.page.clone()).await.unwrap(), first);
        assert_eq!(both.dana.shelf.versions_of("app").len(), 1);
        assert_eq!(take(other).await, Err(BuildersProblem::RequestReused));
    }
}

#[tokio::test]
async fn spec_pagebuild_009_what_was_made_is_found_first() {
    for via in BOTH {
        let both = two_builders(via).await;
        both.service
            .change(&both.page, |page| page.options.copies = true);
        let copy = || async {
            both.maya
                .builders
                .copy(
                    &caller(),
                    "copy",
                    "https://trip-planner-dana.nessa.page",
                    &nessa_builders::application::Place::default(),
                )
                .await
        };
        let take = || async {
            both.maya
                .builders
                .take_in(&caller(), "take", &both.page, PageReach::Public, None)
                .await
        };
        *both.maya.requests.forget_answers.lock().unwrap() = true;
        copy().await.unwrap();
        take().await.unwrap();
        *both.maya.requests.forget_answers.lock().unwrap() = false;
        both.service
            .change(&both.page, |page| page.options.copies = false);
        both.service.remove_release(&both.page, &both.first);
        assert_eq!(copy().await.unwrap().release, both.first);
        assert_eq!(take().await.unwrap().release, both.first);
        assert_eq!(both.maya.shelf.artifacts().len(), 2);
    }
}

#[tokio::test]
async fn spec_pagebuild_009_a_removed_release_does_not_block_a_request() {
    for via in BOTH {
        let both = two_builders(via).await;
        let maya = Nessa::of(&both.service, "user_maya", via);
        let take = || async {
            maya.builders
                .take_in(&caller(), "take", &both.page, PageReach::Public, None)
                .await
        };
        maya.shelf.refuse_next_filing();
        assert_eq!(take().await, Err(BuildersProblem::StorageUnavailable));
        let second = maya_publishes(&both, b"first+maya").await;
        both.service.remove_release(&both.page, &both.first);
        assert_eq!(take().await.unwrap().release, second);
    }
}

#[tokio::test]
async fn spec_pagebuild_012_a_removed_release_does_not_block_a_copy() {
    for via in BOTH {
        let both = two_builders(via).await;
        both.service
            .change(&both.page, |page| page.options.copies = true);
        let place = nessa_builders::application::Place::default();
        let me = caller();
        let copy = || {
            both.dana
                .builders
                .copy(&me, "copy", "https://trip-planner-dana.nessa.page", &place)
        };
        both.dana.shelf.refuse_next_filing();
        assert_eq!(copy().await, Err(BuildersProblem::StorageUnavailable));
        let second = maya_publishes(&both, b"first+maya").await;
        both.service.remove_release(&both.page, &both.first);
        assert_eq!(copy().await, Err(BuildersProblem::ReleaseNotFound));
        assert_eq!(copy().await.unwrap().release, second);
    }
}

#[tokio::test]
async fn spec_pagebuild_009_a_deleted_artifact_does_not_block_a_request() {
    for via in BOTH {
        let both = two_builders(via).await;
        maya_publishes(&both, b"first+maya").await;
        let take = || async {
            both.dana
                .builders
                .take_in(&caller(), "take", &both.page, PageReach::Public, None)
                .await
        };
        both.dana.shelf.refuse_next_filing();
        assert_eq!(take().await, Err(BuildersProblem::StorageUnavailable));
        both.dana.shelf.remove("app");
        assert_ne!(take().await.unwrap().filed.artifact, "app");
    }
}

#[tokio::test]
async fn spec_pagebuild_003_a_late_retry_does_not_move_the_merge() {
    for via in BOTH {
        let both = two_builders(via).await;
        both.dana.shelf.edit("app", b"first+dana");
        maya_publishes(&both, b"first+maya").await;
        let take = |request: &'static str, over: u32| {
            let builders = &both.dana.builders;
            let page = both.page.clone();
            async move {
                builders
                    .take_in(&caller(), request, &page, PageReach::Public, Some(over))
                    .await
            }
        };
        both.dana.shelf.refuse_next_filing();
        assert_eq!(
            take("late", 2).await,
            Err(BuildersProblem::StorageUnavailable)
        );
        both.dana.shelf.edit("app", b"first+dana+more");
        take("next", 3).await.unwrap();
        assert_eq!(
            take("late", 2).await,
            Err(BuildersProblem::NewerVersion { newest: 4 })
        );
        let standing = both
            .dana
            .builders
            .standing(&caller(), &both.page)
            .await
            .unwrap();
        assert_eq!(standing.merging, Some(3));
    }
}

#[tokio::test]
async fn spec_pagebuild_003_a_refused_merge_does_not_wait() {
    for via in BOTH {
        let both = two_builders(via).await;
        both.dana.shelf.edit("app", b"first+dana");
        maya_publishes(&both, b"first+maya").await;
        both.dana.shelf.edit_before_next_add(b"first+dana+more");
        let builders = &both.dana.builders;
        assert_eq!(
            builders
                .take_in(&caller(), "merge", &both.page, PageReach::Public, Some(2))
                .await,
            Err(BuildersProblem::NewerVersion { newest: 3 })
        );
        let standing = builders.standing(&caller(), &both.page).await.unwrap();
        assert_eq!(standing.merging, None);
    }
}

#[tokio::test]
async fn spec_pagebuild_009_a_forgotten_request_is_not_answered_with_another_release() {
    for via in BOTH {
        let both = two_builders(via).await;
        let maya = &both.maya;
        let take = || async {
            maya.builders
                .take_in(&caller(), "take", &both.page, PageReach::Public, None)
                .await
        };
        take().await.unwrap();
        for one in 0..2_000 {
            maya.requests
                .begin(&format!("other-{one}"), "ask", "plan")
                .await
                .unwrap();
        }
        assert_eq!(take().await, Err(BuildersProblem::RequestReused));
    }
}

#[tokio::test]
async fn spec_pagebuild_002_an_old_release_that_was_removed_was_still_live() {
    for via in BOTH {
        let both = two_builders(via).await;
        let dana = &both.dana.builders;
        assert!(
            dana.standing(&caller(), &both.page)
                .await
                .unwrap()
                .published
        );
        let take = |request: &'static str| {
            let page = both.page.clone();
            async move {
                dana.take_in(&caller(), request, &page, PageReach::Public, None)
                    .await
            }
        };
        dana.made(&both.page, &both.first, &digest_of(b"first"))
            .await
            .unwrap();
        let second = maya_publishes(&both, b"first+maya").await;
        both.service.remove_release(&both.page, &both.first);
        assert!(
            dana.standing(&caller(), &both.page)
                .await
                .unwrap()
                .published
        );
        assert_eq!(take("two").await.unwrap().filed.version, 2);
        maya_publishes(&both, b"first+maya+maya").await;
        both.service.remove_release(&both.page, &second);
        assert_eq!(take("three").await.unwrap().filed.version, 3);
        let standing = dana.standing(&caller(), &both.page).await.unwrap();
        assert_eq!(standing.merging, None);
    }
}

#[tokio::test]
async fn spec_pagebuild_002_what_is_already_in_needs_no_list_of_releases() {
    for via in BOTH {
        let both = two_builders(via).await;
        both.dana.pages.fail_next("releases", [Fault::Offline]);
        both.dana
            .builders
            .take_in(&caller(), "one", &both.page, PageReach::Public, None)
            .await
            .unwrap();
    }
}

#[tokio::test]
async fn spec_pagebuild_009_a_refused_request_can_be_decided_again() {
    for via in BOTH {
        let both = two_builders(via).await;
        maya_publishes(&both, b"first+maya").await;
        let take = || async {
            both.dana
                .builders
                .take_in(&caller(), "take", &both.page, PageReach::Public, None)
                .await
        };
        both.dana.shelf.edit_before_next_add(b"first+dana");
        assert_eq!(
            take().await,
            Err(BuildersProblem::NewerVersion { newest: 2 })
        );
        assert_eq!(take().await, Err(BuildersProblem::UnpublishedVersions));
    }
}

#[tokio::test]
async fn spec_pagebuild_013_a_refused_draft_can_be_decided_again() {
    for via in BOTH {
        let both = two_builders(via).await;
        both.dana.shelf.edit("app", b"first+dana");
        let builders = &both.dana.builders;
        let draft = ask(&both.page, 2, None);
        let me = caller();
        let send = || builders.publish_draft(&me, "one", &draft);
        both.dana.pages.fail_next("set_draft", [Fault::Offline]);
        send().await.unwrap_err();
        both.dana.shelf.edit("app", b"first+dana+more");
        let other = builders
            .publish_draft(&caller(), "two", &ask(&both.page, 3, None))
            .await
            .unwrap()
            .draft
            .unwrap()
            .release;
        assert_eq!(send().await, Err(BuildersProblem::AnotherDraft));
        builders
            .close_draft(&caller(), "close", &both.page, &other)
            .await
            .unwrap();
        maya_publishes(&both, b"first+maya").await;
        let shown = send().await.unwrap().draft.unwrap();
        assert_eq!(shown.over, None);
    }
}

#[tokio::test]
async fn the_newest_requests_are_remembered() {
    let disk = tempfile::tempdir().unwrap();
    let kept = open_records(&disk);
    for one in 0..=2_000 {
        kept.begin(&one.to_string(), "ask", "plan").await.unwrap();
    }
    assert_eq!(kept.find("0").await.unwrap(), None);
    assert!(kept.find("1").await.unwrap().is_some());
}
