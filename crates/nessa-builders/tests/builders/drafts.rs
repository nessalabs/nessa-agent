use std::sync::Arc;

use nessa_builders::application::DraftAsk;
use nessa_builders::domain::{BuildersProblem, PagesProblem};
use nessa_builders::infrastructure::stand_in::Fault;
use nessa_cloud_contract::{PageReach, PageRecord as Page};
use tokio::sync::Barrier;

use super::support::{caller, two_builders, BOTH};

fn ask(page: &str, version: u32, replaces: Option<&str>) -> DraftAsk {
    DraftAsk {
        page: page.to_owned(),
        artifact: "app".into(),
        version,
        replaces: replaces.map(str::to_owned),
    }
}

#[tokio::test]
async fn spec_pagebuild_013_the_first_draft() {
    for via in BOTH {
        let both = two_builders(via).await;
        both.dana.shelf.edit("app", b"second");
        let page = both
            .dana
            .builders
            .publish_draft(&caller(), "one", &ask(&both.page, 2, None))
            .await
            .unwrap();
        let draft = page.draft.unwrap();
        assert_eq!(draft.over.as_deref(), Some(both.first.as_str()));
        assert_eq!(both.service.live_bytes(&both.page).unwrap(), b"first");

        let page = both.maya.read(&both.page).await;
        both.maya
            .builders
            .draft_may_go_live(&page, &draft.release)
            .await
            .unwrap();
        both.maya.switch(&page, &draft.release).await.unwrap();
        assert_eq!(both.service.live_bytes(&both.page).unwrap(), b"second");
        both.dana.shelf.edit("app", b"third");
        both.dana.publish(&both.page, "app", 3).await.unwrap();
    }
}

#[tokio::test]
async fn spec_pagebuild_013_a_draft_without_the_live_version_does_not_go_live() {
    for via in BOTH {
        let both = two_builders(via).await;
        both.dana.shelf.edit("app", b"second");
        let draft = both
            .dana
            .builders
            .publish_draft(&caller(), "one", &ask(&both.page, 2, None))
            .await
            .unwrap()
            .draft
            .unwrap();
        let hers = both
            .maya
            .builders
            .take_in(&caller(), "take", &both.page, PageReach::Public, None)
            .await
            .unwrap()
            .filed
            .artifact;
        both.maya.shelf.edit(&hers, b"first+maya");
        both.maya.publish(&both.page, &hers, 2).await.unwrap();

        let page = both.dana.read(&both.page).await;
        assert!(page.draft.is_some());
        let refused = both
            .dana
            .builders
            .draft_may_go_live(&page, &draft.release)
            .await
            .unwrap_err();
        assert!(
            matches!(refused, BuildersProblem::Behind(who) if who.by.as_deref() == Some("Maya"))
        );

        let has_live = |page: Page| {
            let dana = &both.dana.builders;
            let release = page.draft.as_ref().unwrap().release.clone();
            async move { dana.draft_has_live(&page, &release).await }
        };
        assert_eq!(has_live(page).await, Ok(false));

        let page = both
            .dana
            .builders
            .publish_draft(&caller(), "two", &ask(&both.page, 2, Some(&draft.release)))
            .await
            .unwrap();
        assert_eq!(page.draft.unwrap().over, None);

        both.service.take_down(&both.page);
        let page = both
            .dana
            .builders
            .publish_draft(&caller(), "three", &ask(&both.page, 2, None))
            .await
            .unwrap();
        assert_eq!(has_live(page).await, Ok(false));
    }
}

#[tokio::test]
async fn spec_pagebuild_013_replaces_the_one_seen() {
    for via in BOTH {
        let both = two_builders(via).await;
        both.dana.shelf.edit("app", b"second");
        both.dana.shelf.edit("app", b"third");
        let first = both
            .dana
            .builders
            .publish_draft(&caller(), "one", &ask(&both.page, 2, None))
            .await
            .unwrap()
            .draft
            .unwrap();
        let second = both
            .dana
            .builders
            .publish_draft(&caller(), "two", &ask(&both.page, 3, Some(&first.release)))
            .await
            .unwrap()
            .draft
            .unwrap();
        assert_ne!(first.release, second.release);
        assert_eq!(first.room, second.room);
    }
}

#[tokio::test]
async fn spec_pagebuild_013_someone_else_set_one() {
    for via in BOTH {
        let both = two_builders(via).await;
        both.maya.shelf.put("app", None, b"hers");
        let hers = both
            .maya
            .builders
            .publish_draft(&caller(), "one", &ask(&both.page, 1, None))
            .await
            .unwrap()
            .draft
            .unwrap();
        let made = both.service.releases_made(&both.page);
        let refused = both
            .dana
            .builders
            .publish_draft(&caller(), "one", &ask(&both.page, 1, None))
            .await
            .unwrap_err();
        assert_eq!(refused, BuildersProblem::AnotherDraft);
        assert_eq!(both.service.releases_made(&both.page), made);
        assert_eq!(
            both.maya.read(&both.page).await.draft.unwrap().release,
            hers.release
        );
    }
}

#[tokio::test]
async fn spec_pagebuild_013_the_same_draft_again() {
    for via in BOTH {
        let both = two_builders(via).await;
        both.dana.shelf.edit("app", b"second");
        for fault in [Fault::AnswerLost, Fault::Malformed] {
            both.dana.pages.fail_next("set_draft", [fault]);
            let lost = both
                .dana
                .builders
                .publish_draft(&caller(), "one", &ask(&both.page, 2, None))
                .await
                .unwrap_err();
            assert_eq!(lost, BuildersProblem::Pages(PagesProblem::Unconfirmed));
        }
        let page = both
            .dana
            .builders
            .publish_draft(&caller(), "one", &ask(&both.page, 2, None))
            .await
            .unwrap();
        assert!(page.draft.is_some());
        assert_eq!(both.service.releases_made(&both.page), 2);
    }
}

#[tokio::test]
async fn spec_pagebuild_013_the_same_draft_twice_at_once() {
    for via in BOTH {
        let both = two_builders(via).await;
        both.dana.shelf.edit("app", b"second");
        *both.dana.requests.finish_together.lock().unwrap() = Some(Arc::new(Barrier::new(2)));
        let (me, asked) = (caller(), ask(&both.page, 2, None));
        let again = || both.dana.builders.publish_draft(&me, "one", &asked);
        let (one, other) = tokio::join!(again(), again());
        let release = one.unwrap().draft.unwrap().release;
        assert_eq!(other.unwrap().draft.unwrap().release, release);
        assert_eq!(both.service.releases_made(&both.page), 3);
        assert_eq!(again().await.unwrap().draft.unwrap().release, release);
    }
}

#[tokio::test]
async fn spec_pagebuild_013_closing_an_older_draft() {
    for via in BOTH {
        let both = two_builders(via).await;
        both.dana.shelf.edit("app", b"second");
        both.dana.shelf.edit("app", b"third");
        let older = both
            .dana
            .builders
            .publish_draft(&caller(), "one", &ask(&both.page, 2, None))
            .await
            .unwrap()
            .draft
            .unwrap()
            .release;
        let newer = both
            .dana
            .builders
            .publish_draft(&caller(), "two", &ask(&both.page, 3, Some(&older)))
            .await
            .unwrap()
            .draft
            .unwrap()
            .release;

        let refused = both
            .maya
            .builders
            .close_draft(&caller(), "one", &both.page, &older)
            .await
            .unwrap_err();
        assert_eq!(refused, BuildersProblem::DraftNotFound);
        assert_eq!(
            both.maya.read(&both.page).await.draft.unwrap().release,
            newer
        );

        both.maya
            .pages
            .fail_next("close_draft", [Fault::AnswerLost]);
        let lost = both
            .maya
            .builders
            .close_draft(&caller(), "two", &both.page, &newer)
            .await
            .unwrap_err();
        assert_eq!(lost, BuildersProblem::Pages(PagesProblem::Unconfirmed));
        let page = both
            .maya
            .builders
            .close_draft(&caller(), "two", &both.page, &newer)
            .await
            .unwrap();
        assert_eq!(page.draft, None);
    }
}
