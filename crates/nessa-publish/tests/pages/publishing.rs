use crate::support::*;
use nessa_cloud_contract::{LimitedUse, PageReach, ReachedLimit, Refusal, ReleaseContent};
use nessa_cloud_sealing::{open_content, Field};
use nessa_publish::{
    application::{Outcome, Publish, PublishFirst, Shown, Want},
    domain::{Access, PageProblem},
    infrastructure::stand_in::{Fault, Operation, Stage},
};

const CHANGES: [Operation; 7] = [
    Operation::Create,
    Operation::Options,
    Operation::LiveSettings,
    Operation::Start,
    Operation::Upload,
    Operation::Switch,
    Operation::Read,
];

fn demanding(request: &str) -> Publish {
    let mut publish = first(request, "planner", public("trip"));
    if let Want::First(PublishFirst {
        options, together, ..
    }) = &mut publish.want
    {
        options.copies = true;
        *together = true;
    }
    publish
}

#[tokio::test]
async fn spec_pagepub_001_a_lost_answer_at_any_step_never_publishes_twice() {
    for operation in CHANGES {
        for fault in [Fault::AnswerLost, Fault::LostOnTheWay, Fault::NeverSent] {
            for times in [1, 3, 4] {
                for forgets in [false, true] {
                    let mut fixture = fixture();
                    for _ in 0..times {
                        fixture.cloud.next(operation, fault.clone());
                    }
                    let publish = demanding("request_a");
                    let mut answer = fixture.pages.publish(&caller(), &publish).await;
                    for _ in 0..3 {
                        if answer.is_ok() {
                            break;
                        }
                        fixture.restart();
                        if forgets {
                            fixture.cloud.forget_answers();
                        }
                        answer = fixture.pages.publish(&caller(), &publish).await;
                    }
                    let case = format!("{operation:?} {fault:?} {times} {forgets}");
                    let view = answer.unwrap_or_else(|problem| panic!("{case}: {problem:?}"));
                    assert_eq!(fixture.cloud.created(), 1, "{case}");
                    assert_eq!(
                        fixture.cloud.switches(),
                        [(view.page.page.clone(), live(&view))],
                        "{case}"
                    );
                    assert!(view.page.options.copies, "{case}");
                    assert!(view.live.unwrap().together, "{case}");
                }
            }
        }
    }
}

#[tokio::test]
async fn spec_pagepub_001_a_switch_that_arrives_late_is_the_only_one() {
    let mut fixture = fixture();
    for _ in 0..3 {
        fixture.cloud.next(Operation::Switch, Fault::ArrivesLater);
    }
    let publish = first("request_a", "planner", public("trip"));
    assert_eq!(
        fixture.pages.publish(&caller(), &publish).await,
        Err(PageProblem::Unconfirmed)
    );
    fixture.cloud.deliver_late();
    fixture.cloud.forget_answers();
    fixture.restart();
    fixture.pages.publish(&caller(), &publish).await.unwrap();
    assert_eq!(fixture.cloud.switches().len(), 1);
    assert_eq!(
        fixture
            .pages
            .publish(&caller(), &first("request_b", "planner", public("trip")))
            .await
            .unwrap_err()
            .cause(),
        "already_published"
    );
    assert_eq!(fixture.cloud.switches().len(), 1);
}

#[tokio::test]
async fn spec_pagepub_002_two_first_publishes_make_one_page() {
    let fixture = fixture();
    let one = first("request_a", "planner", public("trip"));
    let two = first("request_b", "planner", public("trip"));
    let owner = caller();
    let (one, two) = tokio::join!(
        fixture.pages.publish(&owner, &one),
        fixture.pages.publish(&owner, &two),
    );
    assert_eq!([&one, &two].iter().filter(|held| held.is_ok()).count(), 1);
    assert_eq!(fixture.cloud.created(), 1);
    assert_eq!(fixture.cloud.switches().len(), 1);
}

#[tokio::test]
async fn spec_pagepub_002_another_name_after_no_answer_keeps_the_page() {
    let fixture = fixture();
    for _ in 0..3 {
        fixture.cloud.next(Operation::Create, Fault::AnswerLost);
    }
    let lost = fixture
        .pages
        .publish(&caller(), &first("request_a", "planner", public("trip")))
        .await;
    assert_eq!(lost, Err(PageProblem::Unconfirmed));
    let view = fixture
        .pages
        .publish(&caller(), &first("request_b", "planner", public("tour")))
        .await
        .unwrap();
    assert_eq!(view.page.address, "tour-saurav");
    assert_eq!(fixture.cloud.created(), 1);
}

#[tokio::test]
async fn spec_pagepub_002_a_refusal_after_no_answer_keeps_the_page_that_may_exist() {
    let refusals = [
        Refusal::SlowDown {
            message: "Refused.".into(),
            retry_after_seconds: 1,
        },
        Refusal::SignInRequired {
            message: "Refused.".into(),
        },
    ];
    for refusal in refusals {
        for lost in [1, 3] {
            let mut fixture = fixture();
            for _ in 0..lost {
                fixture.cloud.next(Operation::Create, Fault::AnswerLost);
            }
            let publish = first("request_a", "planner", public("trip"));
            if lost == 3 {
                assert_eq!(
                    fixture.pages.publish(&caller(), &publish).await,
                    Err(PageProblem::Unconfirmed)
                );
                fixture.restart();
            }
            fixture
                .cloud
                .next(Operation::Create, Fault::Refused(refusal.clone()));
            fixture
                .pages
                .publish(&caller(), &publish)
                .await
                .unwrap_err();
            let view = fixture
                .pages
                .publish(&caller(), &first("request_b", "planner", public("trip")))
                .await
                .unwrap();
            assert_eq!(view.page.address, "trip-saurav");
            assert_eq!(fixture.cloud.created(), 1, "{refusal:?} {lost}");
        }
    }
}

#[tokio::test]
async fn spec_pagepub_014_what_was_shown_for_another_account_or_address_is_not_published() {
    let fixture = fixture();
    let shown = |account: &str, url: &str| Shown {
        account: account.to_owned(),
        url: Some(url.to_owned()),
        stop: tokio::sync::watch::channel(false).1,
    };
    let publish = |request: &str, shown| Publish {
        shown: Some(shown),
        ..first(request, "planner", public("trip"))
    };
    let other_account = publish(
        "request_a",
        shown("user_2", "https://trip-saurav.nessa.page/"),
    );
    assert_eq!(
        fixture
            .pages
            .publish(&caller(), &other_account)
            .await
            .unwrap_err()
            .cause(),
        "stale_change"
    );
    assert!(fixture.cloud.calls().is_empty());
    let old_name = publish("request_b", shown(ACCOUNT, "https://trip-old.nessa.page/"));
    assert_eq!(
        fixture
            .pages
            .publish(&caller(), &old_name)
            .await
            .unwrap_err()
            .cause(),
        "stale_change"
    );
    assert_eq!(fixture.cloud.created(), 0);
    let expected = "https://trip-saurav.nessa.page/";
    for _ in 0..3 {
        fixture.cloud.next(Operation::Upload, Fault::NeverSent);
    }
    let unsent = publish("request_c", shown(ACCOUNT, expected));
    assert_eq!(
        fixture.pages.publish(&caller(), &unsent).await,
        Err(PageProblem::Unavailable)
    );
    let offer = fixture.pages.offer(&caller(), "planner", 1).await.unwrap();
    assert!(offer.first, "a page nobody saw is still a first publish");
    let url = offer.page.unwrap().url;
    fixture
        .pages
        .publish(&caller(), &publish("request_d", shown(ACCOUNT, &url)))
        .await
        .unwrap();
    assert_eq!(fixture.cloud.switches().len(), 1);
    assert!(
        !fixture
            .pages
            .offer(&caller(), "planner", 1)
            .await
            .unwrap()
            .first
    );
}

#[tokio::test]
async fn spec_pagepub_002_a_refused_name_can_be_changed() {
    let fixture = fixture();
    fixture.cloud.hold_address("trip-saurav");
    let refused = fixture
        .pages
        .publish(&caller(), &first("request_a", "planner", public("trip")))
        .await;
    assert_eq!(refused, Err(PageProblem::AddressTaken));
    fixture
        .pages
        .publish(&caller(), &first("request_b", "planner", public("tour")))
        .await
        .unwrap();
}

#[tokio::test]
async fn spec_pagepub_003_a_publish_after_someone_else_s_names_them() {
    let fixture = fixture();
    let view = fixture.published("planner", public("trip")).await;
    fixture.cloud.touch(&view.page.page);
    let Err(PageProblem::Stale(now)) = fixture
        .pages
        .publish(&caller(), &again("request_u", "planner", 2, &view))
        .await
    else {
        panic!("expected a stale change");
    };
    assert_eq!(now.change, view.page.revision + 1);
    assert_eq!(now.by.as_deref(), Some("Saurav"));
    assert_eq!(now.person.as_deref(), Some("person_me"));
    assert_eq!(now.release, Some(live(&view)));
    assert!(now.seen > view.seen);
    assert_eq!(fixture.cloud.switches().len(), 1);
}

#[tokio::test]
async fn spec_pagepub_003_a_change_between_the_look_and_the_switch_is_refused() {
    let fixture = fixture();
    let view = fixture.published("planner", public("trip")).await;
    fixture.cloud.next(
        Operation::Switch,
        Fault::Refused(Refusal::Changed {
            message: String::new(),
            current: view.page.revision + 1,
        }),
    );
    let update = again("request_u", "planner", 2, &view);
    for _ in 0..2 {
        assert_eq!(
            fixture
                .pages
                .publish(&caller(), &update)
                .await
                .unwrap_err()
                .cause(),
            "stale_change"
        );
    }
    assert_eq!(fixture.cloud.switches().len(), 1);
}

#[tokio::test]
async fn spec_pagepub_004_a_definite_refusal_is_told_and_can_be_tried_again() {
    let fixture = fixture();
    fixture.cloud.next(
        Operation::Switch,
        Fault::Refused(Refusal::OverLimit {
            message: String::new(),
            limit: LimitedUse::PublishesPerDay,
            allowed: 1,
            used: 1,
            asked: 1,
            tier_helps: true,
            while_new: false,
            resets_at_ms: Some(86_400_000),
        }),
    );
    let publish = first("request_a", "planner", public("trip"));
    assert_eq!(
        fixture.pages.publish(&caller(), &publish).await,
        Err(PageProblem::LimitReached(Some(ReachedLimit {
            limit: LimitedUse::PublishesPerDay,
            allowed: 1,
            used: 1,
            tier_helps: Some(true),
            while_new: Some(false),
            resets_at_ms: Some(86_400_000),
        })))
    );
    fixture.pages.publish(&caller(), &publish).await.unwrap();
    assert_eq!(fixture.cloud.switches().len(), 1);
}

#[tokio::test]
async fn spec_pagepub_004_a_refusal_after_a_lost_switch_stays_unconfirmed() {
    let fixture = fixture();
    fixture.cloud.next(Operation::Switch, Fault::AnswerLost);
    fixture.cloud.next(
        Operation::Switch,
        Fault::Refused(Refusal::PageStopped {
            message: String::new(),
        }),
    );
    let publish = first("request_a", "planner", public("trip"));
    assert_eq!(
        fixture.pages.publish(&caller(), &publish).await,
        Err(PageProblem::Unconfirmed)
    );
    fixture.pages.publish(&caller(), &publish).await.unwrap();
    assert_eq!(fixture.cloud.switches().len(), 1);
}

#[tokio::test]
async fn spec_pagepub_005_a_private_page_leaves_here_locked_and_without_its_name() {
    let fixture = fixture();
    let view = fixture.published("plan", Access::Private).await;
    let release = fixture
        .cloud
        .release(&view.page.page, &live(&view))
        .unwrap();
    let sent = serde_json::to_string(&(&release, &view.page)).unwrap();
    assert!(!sent.contains("Secret"));
    assert!(view.url.ends_with("#Secret-plan"));
    let ReleaseContent::Private { index, .. } = &release.content else {
        panic!("not locked");
    };
    let page = view.page.page.as_str();
    let locked = fixture.cloud.file(page, index).unwrap();
    let opened = open_content(
        &secret(),
        &key(&view.page.room),
        &[Field::Text("page_index"), Field::Text(page)],
        &locked,
    )
    .unwrap();
    let opened: nessa_cloud_contract::PrivateIndex = serde_json::from_slice(&opened).unwrap();
    let file = &opened.files[0];
    assert_eq!(file.path, "index.md");
    let locked = fixture.cloud.file(page, &file.digest).unwrap();
    assert_ne!(locked, b"plan 1");
    let fields = [
        Field::Text("page_file"),
        Field::Text(page),
        Field::Text("index.md"),
    ];
    assert_eq!(
        open_content(&secret(), &key(&view.page.room), &fields, &locked)
            .unwrap()
            .as_slice(),
        b"plan 1"
    );
}

#[tokio::test]
async fn spec_pagepub_005_the_service_cannot_talk_a_private_page_into_the_open() {
    let fixture = fixture();
    let view = fixture.published("plan", Access::Private).await;
    fixture
        .cloud
        .set_access_elsewhere(&view.page.page, public("leak"));
    let mut update = again("request_u", "plan", 2, &view);
    if let Want::Again { change, .. } = &mut update.want {
        *change += 1;
    }
    assert_eq!(
        fixture.pages.publish(&caller(), &update).await,
        Err(PageProblem::AccessChanged)
    );
    assert_eq!(fixture.cloud.switches().len(), 1);
}

#[tokio::test]
async fn spec_pagepub_005_without_a_key_nothing_private_is_sent() {
    let fixture = fixture();
    fixture
        .keys
        .fail(Some(nessa_publish::application::KeyProblem::Missing));
    assert_eq!(
        fixture
            .pages
            .publish(&caller(), &first("request_a", "plan", Access::Private))
            .await,
        Err(PageProblem::AccountKeyMissing)
    );
    assert!(!fixture.cloud.calls().contains(&Operation::Start));
}

#[tokio::test]
async fn spec_pagepub_006_what_cannot_be_a_page_is_refused_before_anything_is_sent() {
    let fixture = fixture();
    for (publish, problem) in [
        (
            first("request_a", "photo", public("photo")),
            PageProblem::NotPublishable,
        ),
        (
            first("request_b", "nothing", public("nothing")),
            PageProblem::ArtifactNotFound,
        ),
    ] {
        assert_eq!(
            fixture.pages.publish(&caller(), &publish).await,
            Err(problem)
        );
    }
    let mut searchable = first("request_c", "plan", Access::Private);
    if let Want::First(first) = &mut searchable.want {
        first.options.searchable = true;
    }
    assert_eq!(
        fixture.pages.publish(&caller(), &searchable).await,
        Err(PageProblem::InvalidRequest)
    );
    assert!(fixture.cloud.calls().is_empty());
}

#[tokio::test]
async fn spec_pagepub_006_one_request_id_means_one_thing() {
    let fixture = fixture();
    let view = fixture.published("planner", public("trip")).await;
    let mut other = first("request_first", "planner", public("trip"));
    other.version = 2;
    assert_eq!(
        fixture.pages.publish(&caller(), &other).await,
        Err(PageProblem::RequestConflict)
    );
    let same = fixture.published("planner", public("trip")).await;
    assert_eq!(live(&same), live(&view));
    assert_eq!(fixture.cloud.switches().len(), 1);
}

#[tokio::test]
async fn spec_pagepub_007_every_publish_is_recorded_before_and_after() {
    let fixture = fixture();
    fixture.published("plan", Access::Private).await;
    let kept = fixture.audit.kept.lock().unwrap().clone();
    assert_eq!(kept.len(), 2);
    assert_eq!(kept[0].outcome, Outcome::Requested);
    assert!(matches!(kept[1].outcome, Outcome::Done(_)));
    assert!(!format!("{kept:?}").contains("Secret"));
}

#[tokio::test]
async fn spec_pagepub_007_nothing_is_sent_without_a_record() {
    let fixture = fixture();
    *fixture.audit.fails_after.lock().unwrap() = Some(0);
    let publish = first("request_a", "planner", public("trip"));
    assert_eq!(
        fixture.pages.publish(&caller(), &publish).await,
        Err(PageProblem::AuditUnavailable)
    );
    assert!(fixture.cloud.calls().is_empty());
    *fixture.audit.fails_after.lock().unwrap() = Some(1);
    assert_eq!(
        fixture.pages.publish(&caller(), &publish).await,
        Err(PageProblem::Unconfirmed)
    );
    *fixture.audit.fails_after.lock().unwrap() = None;
    fixture.pages.publish(&caller(), &publish).await.unwrap();
    assert_eq!(fixture.cloud.switches().len(), 1);
}

#[tokio::test]
async fn a_page_deleted_elsewhere_can_be_published_as_new() {
    let fixture = fixture();
    let view = fixture.published("planner", public("trip")).await;
    nessa_publish::application::PagesService::delete_page(
        fixture.cloud.as_ref(),
        &view.page.page,
        &nessa_cloud_contract::DeletePageRequest {
            request_id: "elsewhere".to_owned(),
            revision: view.page.revision,
        },
    )
    .await
    .unwrap();
    assert_eq!(fixture.pages.find(&caller(), "planner").await, Ok(None));
    let new = fixture
        .pages
        .publish(&caller(), &first("request_b", "planner", public("tour")))
        .await
        .unwrap();
    assert_ne!(new.page.page, view.page.page);
    assert_eq!(new.page.reach, PageReach::Public);
}

#[tokio::test]
async fn spec_pagepub_001_a_request_belongs_to_the_account_that_sent_it() {
    let fixture = fixture();
    let publish = first("request_first", "planner", public("trip"));
    for _ in 0..3 {
        fixture.cloud.next(Operation::Switch, Fault::AnswerLost);
    }
    assert_eq!(
        fixture.pages.publish(&caller(), &publish).await,
        Err(PageProblem::Unconfirmed)
    );
    if let Ok(session) = fixture.signed.now.lock().unwrap().as_mut() {
        session.account.id = "user_2".to_owned();
    }
    assert_eq!(
        fixture.pages.publish(&caller(), &publish).await,
        Err(PageProblem::RequestConflict)
    );
    assert_eq!(fixture.cloud.created(), 1);
}

#[tokio::test]
async fn spec_pagepub_006_a_failed_request_id_is_not_free_for_another_version() {
    let fixture = fixture();
    for _ in 0..3 {
        fixture.cloud.next(Operation::Upload, Fault::NeverSent);
    }
    let mut publish = first("request_first", "planner", public("trip"));
    assert_eq!(
        fixture.pages.publish(&caller(), &publish).await,
        Err(PageProblem::Unavailable)
    );
    publish.version = 2;
    assert_eq!(
        fixture.pages.publish(&caller(), &publish).await,
        Err(PageProblem::RequestConflict)
    );
    publish.version = 1;
    fixture.pages.publish(&caller(), &publish).await.unwrap();
    assert_eq!(fixture.cloud.switches().len(), 1);
}

#[tokio::test]
async fn spec_pagepub_004_a_version_that_is_gone_is_not_told_as_refused() {
    let fixture = fixture();
    let view = fixture.published("planner", public("trip")).await;
    let update = again("request_two", "planner", 2, &view);
    for _ in 0..3 {
        fixture.cloud.next(Operation::Switch, Fault::AnswerLost);
    }
    assert_eq!(
        fixture.pages.publish(&caller(), &update).await,
        Err(PageProblem::Unconfirmed)
    );
    fixture
        .cloud
        .set_access_elsewhere(&view.page.page, Access::Private);
    fixture.cloud.forget_answers();
    assert_eq!(
        fixture.pages.publish(&caller(), &update).await,
        Err(PageProblem::Unconfirmed)
    );
}

#[tokio::test]
async fn spec_pagepub_005_a_name_that_was_never_sent_is_forgotten() {
    let fixture = fixture();
    for _ in 0..3 {
        fixture.cloud.next(Operation::Create, Fault::NeverSent);
    }
    assert_eq!(
        fixture
            .pages
            .publish(
                &caller(),
                &first("request_a", "plan", public("merger-plan"))
            )
            .await,
        Err(PageProblem::Unavailable)
    );
    fixture
        .pages
        .publish(&caller(), &first("request_b", "plan", Access::Private))
        .await
        .unwrap();
    assert!(!fixture.cloud.calls().contains(&Operation::Reach));
    assert!(!fixture.cloud.holds_address("merger-plan-saurav"));
}

#[tokio::test]
async fn spec_pagepub_002_another_requests_taken_name_is_not_told_to_this_one() {
    let fixture = fixture();
    for _ in 0..3 {
        fixture.cloud.next(Operation::Create, Fault::LostOnTheWay);
    }
    assert_eq!(
        fixture
            .pages
            .publish(&caller(), &first("request_a", "planner", public("trip")))
            .await,
        Err(PageProblem::Unconfirmed)
    );
    fixture.cloud.hold_address("trip-saurav");
    let tour = fixture
        .pages
        .publish(&caller(), &first("request_b", "planner", public("tour")))
        .await
        .unwrap();
    assert_eq!(tour.page.url, "https://tour-saurav.nessa.page");
    assert_eq!(fixture.cloud.created(), 1);
}

#[tokio::test]
async fn spec_pagepub_002_first_publishes_that_take_turns_do_not_block_each_other() {
    let fixture = fixture();
    let mut open = first("request_a", "planner", public("trip"));
    if let Want::First(first) = &mut open.want {
        first.options.searchable = true;
        first.together = true;
    }
    let close = first("request_b", "planner", Access::Private);
    for publish in [&open, &close] {
        for _ in 0..3 {
            fixture.cloud.next(Operation::Start, Fault::NeverSent);
        }
        assert_eq!(
            fixture.pages.publish(&caller(), publish).await,
            Err(PageProblem::Unavailable)
        );
    }
    assert_eq!(
        fixture.pages.publish(&caller(), &open).await,
        Err(PageProblem::Unconfirmed)
    );
    assert!(fixture.cloud.switches().is_empty());
    let open = Publish {
        request: "request_c".to_owned(),
        ..open
    };
    let view = fixture.pages.publish(&caller(), &open).await.unwrap();
    assert!(view.page.options.searchable);
    assert!(view.live.unwrap().together);
    assert_eq!(fixture.cloud.switches().len(), 1);
}

#[tokio::test]
async fn spec_pagepub_005_any_title_makes_a_link_of_the_agreed_shape() {
    let fixture = fixture();
    let view = fixture.published("plan", Access::Private).await;
    for held in fixture.artifacts.0.lock().unwrap().values_mut() {
        held.title = "notes\\plan <b>".to_owned();
    }
    let now = fixture
        .pages
        .page(&caller(), &view.page.page)
        .await
        .unwrap();
    assert!(now.url.ends_with("#notes%5Cplan-%3Cb%3E"));
}

#[tokio::test]
async fn spec_pagepub_014_a_turn_that_ends_while_publishing_puts_nothing_live() {
    for (step, left) in [(None, 0), (Some(Operation::Upload), 1)] {
        let fixture = fixture();
        let (stops, stop) = tokio::sync::watch::channel(step.is_none());
        let go_on = step.map(|step| fixture.cloud.wait_once(step, Stage::Asked));
        let publish = Publish {
            shown: Some(Shown {
                account: ACCOUNT.to_owned(),
                url: None,
                stop,
            }),
            ..first("request_a", "planner", public("trip"))
        };
        let by = caller();
        let publishing = fixture.pages.publish(&by, &publish);
        let ending = async {
            let Some(go_on) = go_on else { return };
            while fixture.cloud.created() == 0 {
                tokio::task::yield_now().await;
            }
            stops.send_replace(true);
            go_on.send(()).unwrap();
        };
        let (published, ()) = tokio::join!(publishing, ending);
        assert_eq!(published, Err(PageProblem::TurnEnded));
        assert_eq!(fixture.cloud.created(), left);
        assert!(fixture.cloud.switches().is_empty());
        let kept = fixture.audit.kept.lock().unwrap().clone();
        assert_eq!(
            kept.last().unwrap().outcome,
            Outcome::Failed {
                cause: "lease_ended"
            }
        );
    }
}
