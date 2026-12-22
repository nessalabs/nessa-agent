use nessa_builders::domain::{digest_of, BuildersProblem};
use nessa_builders::infrastructure::stand_in::Fault;
use nessa_cloud_contract::Mode;

use super::support::{caller, two_builders, Nessa, TwoBuilders, BOTH};

fn who(problem: BuildersProblem) -> nessa_builders::domain::Published {
    match problem {
        BuildersProblem::Behind(published) => *published,
        other => panic!("not behind: {other:?}"),
    }
}

async fn maya_takes_it_in(both: &TwoBuilders) -> String {
    let taken = both
        .maya
        .builders
        .take_in(&caller(), "take", &both.page, Mode::Public, None)
        .await
        .unwrap();
    taken.filed.artifact
}

#[tokio::test]
async fn spec_pagebuild_007_two_builders_publish_at_once() {
    for via in BOTH {
        let both = two_builders(via).await;
        let hers = maya_takes_it_in(&both).await;
        both.maya.shelf.edit(&hers, b"first+maya");
        both.dana.shelf.edit("app", b"first+dana");

        let seen_by_dana = both.dana.read(&both.page).await;
        let seen_by_maya = both.maya.read(&both.page).await;
        let mayas = both
            .maya
            .publish_over(&seen_by_maya, &hers, 2)
            .await
            .unwrap();
        let refused = who(both
            .dana
            .publish_over(&seen_by_dana, "app", 2)
            .await
            .unwrap_err());

        assert_eq!(refused.by.as_deref(), Some("Maya"));
        assert_eq!(refused.release, mayas);
        assert!(refused.at_ms.is_some());
        assert_eq!(both.service.live_bytes(&both.page).unwrap(), b"first+maya");
    }
}

#[tokio::test]
async fn spec_pagebuild_007_a_refreshed_window_is_still_behind() {
    for via in BOTH {
        let both = two_builders(via).await;
        let hers = maya_takes_it_in(&both).await;
        both.maya.shelf.edit(&hers, b"first+maya");
        both.dana.shelf.edit("app", b"first+dana");
        both.maya.publish(&both.page, &hers, 2).await.unwrap();

        let made = both.service.releases_made(&both.page);
        let refused = who(both.dana.publish(&both.page, "app", 2).await.unwrap_err());

        assert_eq!(refused.by.as_deref(), Some("Maya"));
        assert_eq!(both.service.releases_made(&both.page), made);
        assert_eq!(both.service.live_bytes(&both.page).unwrap(), b"first+maya");
    }
}

#[tokio::test]
async fn spec_pagebuild_007_publishes_after_taking_it_in() {
    for via in BOTH {
        let both = two_builders(via).await;
        let hers = maya_takes_it_in(&both).await;
        both.maya.shelf.edit(&hers, b"first+maya");
        both.dana.shelf.edit("app", b"first+dana");
        both.maya.publish(&both.page, &hers, 2).await.unwrap();

        both.dana
            .builders
            .take_in(&caller(), "take", &both.page, Mode::Public, Some(2))
            .await
            .unwrap();
        let standing = both
            .dana
            .builders
            .standing(&caller(), &both.page)
            .await
            .unwrap();
        assert_eq!(standing.merging, Some(2));
        assert!(standing.has_live && standing.published);
        let live = standing.live.unwrap();
        assert_eq!(live.by.as_deref(), Some("Maya"));
        assert!(live.person.is_some() && live.person != standing.you);
        let people = both.dana.builders.people(&both.page, None).await.unwrap();
        let named = |id: &Option<String>| {
            people
                .people
                .iter()
                .find(|one| Some(&one.member.member) == id.as_ref())
                .map(|one| one.member.name.clone())
        };
        assert_eq!(named(&live.person).as_deref(), Some("Maya"));
        assert_eq!(named(&standing.you).as_deref(), Some("Dana"));

        let merged = both.dana.shelf.edit("app", b"first+maya+dana");
        let standing = both
            .dana
            .builders
            .standing(&caller(), &both.page)
            .await
            .unwrap();
        assert_eq!(standing.merging, None);
        assert!(standing.has_live && !standing.published);
        both.dana.publish(&both.page, "app", merged).await.unwrap();
        assert_eq!(
            both.service.live_bytes(&both.page).unwrap(),
            b"first+maya+dana"
        );
        assert_eq!(
            both.dana.shelf.versions_of("app")[1],
            b"first+dana",
            "her own change is still there"
        );

        let refused = both.dana.publish(&both.page, "app", 2).await.unwrap_err();
        assert_eq!(who(refused).by.as_deref(), Some("Dana"));
    }
}

#[tokio::test]
async fn spec_pagebuild_007_a_name_that_cannot_be_read() {
    for via in BOTH {
        let both = two_builders(via).await;
        let hers = maya_takes_it_in(&both).await;
        both.maya.shelf.edit(&hers, b"first+maya");
        both.dana.shelf.edit("app", b"first+dana");
        let mayas = both.maya.publish(&both.page, &hers, 2).await.unwrap();

        both.dana.pages.fail_next("members", [Fault::Offline]);
        let refused = who(both.dana.publish(&both.page, "app", 2).await.unwrap_err());
        assert_eq!((refused.by, refused.release), (None, mayas.clone()));

        both.dana.pages.fail_next("release", [Fault::Malformed]);
        let refused = who(both.dana.publish(&both.page, "app", 2).await.unwrap_err());
        assert_eq!((refused.by, refused.release), (None, mayas));
    }
}

#[tokio::test]
async fn spec_pagebuild_007_a_page_taken_down_still_has_its_last_version() {
    for via in BOTH {
        let both = two_builders(via).await;
        let hers = maya_takes_it_in(&both).await;
        both.maya.shelf.edit(&hers, b"first+maya");
        both.maya.publish(&both.page, &hers, 2).await.unwrap();
        both.service.take_down(&both.page);
        both.dana.shelf.edit("app", b"first+dana");

        let refused = who(both.dana.publish(&both.page, "app", 2).await.unwrap_err());
        assert_eq!(refused.by.as_deref(), Some("Maya"));
        assert_eq!(refused.at_ms, None);
    }
}

#[tokio::test]
async fn spec_pagebuild_008_written_before_the_switch() {
    for via in BOTH {
        let both = two_builders(via).await;
        both.dana.shelf.edit("app", b"second");
        let read = both.dana.read(&both.page).await;
        let release = both.dana.make(&both.page, "app", 2).await.unwrap();

        both.dana
            .builders
            .may_go_live(&caller(), &read, "app", 2)
            .await
            .unwrap();
        both.dana.switch(&read, &release).await.unwrap();
        both.dana.shelf.edit("app", b"third");
        both.dana.publish(&both.page, "app", 3).await.unwrap();
    }
}

#[tokio::test]
async fn spec_pagebuild_008_a_lost_answer_is_not_behind() {
    for via in BOTH {
        let both = two_builders(via).await;
        both.dana.shelf.edit("app", b"second");
        let read = both.dana.read(&both.page).await;
        let release = both.dana.make(&both.page, "app", 2).await.unwrap();
        both.service
            .switch(&both.page, "user_dana", read.revision, &release)
            .unwrap();
        let made = both.service.releases_made(&both.page);

        let again = both.dana.publish(&both.page, "app", 2).await.unwrap();
        assert_eq!(again, release);
        assert_eq!(both.service.releases_made(&both.page), made);
    }
}

#[tokio::test]
async fn spec_pagebuild_008_the_record_survives_a_restart() {
    for via in BOTH {
        let both = two_builders(via).await;
        let dana: Nessa = both.dana.restarted(via);
        dana.shelf.edit("app", b"second");
        dana.publish(&both.page, "app", 2).await.unwrap();

        let kept = dana.builders.records(&both.page).await.unwrap();
        let first = kept
            .iter()
            .find(|record| record.release == both.first)
            .unwrap();
        assert_eq!(first.digest, digest_of(b"first"));
        assert_eq!(kept.len(), 2);

        dana.builders.forget_page(&both.page).await.unwrap();
        assert!(dana.builders.records(&both.page).await.unwrap().is_empty());
    }
}

#[tokio::test]
async fn spec_pagebuild_008_a_record_that_cannot_be_written() {
    for via in BOTH {
        let both = two_builders(via).await;
        both.dana.shelf.edit("app", b"second");
        *both.dana.records.broken.lock().unwrap() = true;

        let refused = both.dana.publish(&both.page, "app", 2).await.unwrap_err();
        assert_eq!(refused, BuildersProblem::StorageUnavailable);
        assert_eq!(both.service.live_bytes(&both.page).unwrap(), b"first");
    }
}
