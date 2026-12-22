use nessa_builders::application::DraftAsk;
use nessa_builders::domain::{BuildersProblem, PagesProblem};
use nessa_builders::infrastructure::stand_in::{Fault, StandInShelf};
use nessa_cloud_contract::PageKind;

use super::support::{caller, two_builders, Nessa, TwoBuilders, BOTH};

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

async fn may_go(nessa: &Nessa, page: &str, release: &str) -> Result<(), BuildersProblem> {
    let read = nessa.read(page).await;
    nessa.builders.draft_may_go_live(&read, release).await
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
        may_go(&both.dana, &both.page, &first).await.unwrap();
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
        may_go(&both.dana, &both.page, &both.first).await.unwrap();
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
                .take_in(&caller(), "two", &both.page, None)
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
            .take_in(&caller(), "same", &both.page, None)
            .await
            .unwrap();
        assert_eq!(
            builders.take_in(&caller(), "same", &other, None).await,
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
            maya.builders.take_in(&me, "one", &both.page, None),
            maya.builders.take_in(&me, "two", &both.page, None),
        );
        assert_eq!(one.unwrap(), two.unwrap());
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
            .take_in(&caller(), "merge", &both.page, Some(2))
            .await
            .unwrap();
        maya_publishes(&both, b"first+maya+maya").await;
        let taken = builders
            .take_in(&caller(), "next", &both.page, None)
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
            .take_in(&caller(), "merge", &both.page, Some(2))
            .await
            .unwrap();
        both.dana.shelf.remove("app");
        let taken = builders
            .take_in(&caller(), "again", &both.page, None)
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
