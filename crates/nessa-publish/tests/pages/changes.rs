use std::future::Future;

use crate::support::*;
use nessa_cloud_contract::{
    AnyoneMay, LivePage, PageOptions, PageReach, PageRole, PageStanding, Refusal, ReleaseContent,
    ServiceFeature,
};
use nessa_publish::{
    application::{
        After, ArtifactProblem, ChangeAsk, KeyProblem, LiveSettings, Outcome, PageView, Session,
        SetAccess, SharedContent, Want,
    },
    domain::{Access, Page, PageProblem, PageRecord},
    infrastructure::stand_in::{Fault, Operation, Stage},
};

const LOSSES: [Fault; 3] = [Fault::AnswerLost, Fault::LostOnTheWay, Fault::NeverSent];

#[tokio::test]
async fn spec_pagepub_008_an_earlier_release_goes_live_once() {
    for fault in LOSSES {
        for times in [1, 3] {
            let mut fixture = fixture();
            let one = fixture.published("planner", public("trip")).await;
            let two = fixture
                .pages
                .publish(&caller(), &again("request_two", "planner", 2, &one))
                .await
                .unwrap();
            for _ in 0..times {
                fixture.cloud.next(Operation::Switch, fault.clone());
            }
            let back = ask("request_back", &two);
            let mut answer = fixture
                .pages
                .restore(&caller(), &back, &earlier(&live(&one)))
                .await;
            if times == 3 {
                assert_eq!(
                    answer.unwrap_err(),
                    match fault {
                        Fault::NeverSent => PageProblem::Unavailable,
                        _ => PageProblem::Unconfirmed,
                    }
                );
                fixture.restart();
                fixture.cloud.forget_answers();
                answer = fixture
                    .pages
                    .restore(&caller(), &back, &earlier(&live(&one)))
                    .await;
            }
            let view = answer.unwrap();
            assert_eq!(live(&view), live(&one));
            assert_eq!(view.artifact_version, Some(1));
            assert_eq!(fixture.cloud.switches().len(), 3);
        }
    }
}

#[tokio::test]
async fn spec_pagepub_008_a_release_nobody_saw_cannot_be_restored() {
    let fixture = fixture();
    let view = fixture.published("planner", public("trip")).await;
    assert_eq!(
        fixture
            .pages
            .restore(
                &caller(),
                &ask("request_back", &view),
                &earlier("release_none")
            )
            .await,
        Err(PageProblem::ReleaseNotFound)
    );
}

#[tokio::test]
async fn spec_pagepub_009_a_page_change_with_a_lost_answer_is_told_as_it_is() {
    for fault in LOSSES {
        for operation in [Operation::TakeDown, Operation::Options] {
            for forgets in [false, true] {
                let fixture = fixture();
                let view = fixture.published("planner", public("trip")).await;
                for _ in 0..3 {
                    fixture.cloud.next(operation, fault.clone());
                }
                let change = ask("request_change", &view);
                let options = PageOptions {
                    copies: true,
                    searchable: true,
                };
                let mut answers = Vec::new();
                for _ in 0..2 {
                    answers.push(match operation {
                        Operation::TakeDown => fixture.pages.take_down(&caller(), &change).await,
                        _ => {
                            fixture
                                .pages
                                .set_options(&caller(), &change, &options)
                                .await
                        }
                    });
                    if forgets {
                        fixture.cloud.forget_answers();
                    }
                }
                assert!(answers[0].is_err());
                let after = answers[1].as_ref().unwrap();
                assert_eq!(after.page.revision, view.page.revision + 1);
                match operation {
                    Operation::TakeDown => assert!(matches!(
                        after.page.standing,
                        PageStanding::TakenDown { .. }
                    )),
                    _ => assert_eq!(after.page.options, options),
                }
            }
        }
    }
}

#[tokio::test]
async fn spec_pagepub_009_a_refusal_after_no_answer_is_not_told_as_a_refusal() {
    for operation in [
        Operation::TakeDown,
        Operation::Options,
        Operation::LiveSettings,
        Operation::Delete,
        Operation::Reach,
    ] {
        let fixture = fixture();
        let view = fixture.published("planner", public("trip")).await;
        fixture.cloud.next(operation, Fault::AnswerLost);
        fixture.cloud.next(
            operation,
            Fault::Refused(Refusal::SignInRequired {
                message: "Refused.".into(),
            }),
        );
        let owner = caller();
        let request = ask("request_change", &view);
        let told = match operation {
            Operation::TakeDown => fixture.pages.take_down(&owner, &request).await.map(drop),
            Operation::Options => {
                let options = PageOptions {
                    copies: true,
                    searchable: false,
                };
                fixture
                    .pages
                    .set_options(&owner, &request, &options)
                    .await
                    .map(drop)
            }
            Operation::LiveSettings => {
                let live = ChangeAsk {
                    change: view.live.as_ref().unwrap().revision,
                    ..request
                };
                let settings = LiveSettings {
                    together: true,
                    anyone: None,
                };
                fixture
                    .pages
                    .set_live(&owner, &live, settings)
                    .await
                    .map(drop)
            }
            Operation::Delete => fixture.pages.delete(&owner, &request).await,
            _ => {
                let set = SetAccess {
                    ask: request,
                    access: Access::Private,
                };
                let told = fixture.pages.set_access(&owner, &set).await.map(drop);
                fixture.pages.set_access(&owner, &set).await.unwrap();
                told
            }
        };
        assert_eq!(told, Err(PageProblem::Unconfirmed), "{operation:?}");
    }
}

#[tokio::test]
async fn an_old_cursor_is_an_invalid_request() {
    let fixture = fixture();
    fixture.cloud.next(
        Operation::ListPages,
        Fault::Refused(Refusal::CursorExpired {
            message: "Refused.".into(),
        }),
    );
    assert_eq!(
        fixture.pages.list(&caller(), Some("old")).await,
        Err(PageProblem::InvalidRequest)
    );
}

#[tokio::test]
async fn spec_pagepub_009_a_change_decided_on_an_old_page_changes_nothing() {
    let fixture = fixture();
    let view = fixture.published("planner", public("trip")).await;
    fixture.cloud.touch(&view.page.page);
    let old = ask("request_old", &view);
    for answer in [
        fixture.pages.take_down(&caller(), &old).await.map(|_| ()),
        fixture
            .pages
            .delete(&caller(), &ask("request_delete", &view))
            .await,
        fixture
            .pages
            .set_access(
                &caller(),
                &SetAccess {
                    ask: ask("request_access", &view),
                    access: Access::Private,
                },
            )
            .await
            .map(|_| ()),
    ] {
        assert_eq!(answer.unwrap_err().cause(), "page_changed");
    }
    let now = fixture
        .pages
        .page(&caller(), &view.page.page)
        .await
        .unwrap();
    assert_eq!(now.page.revision, view.page.revision + 1);
}

#[tokio::test]
async fn spec_pagepub_009_delete_is_finished_after_a_lost_answer() {
    for fault in LOSSES {
        let fixture = fixture();
        let view = fixture.published("planner", public("trip")).await;
        for _ in 0..3 {
            fixture.cloud.next(Operation::Delete, fault.clone());
        }
        let delete = ask("request_delete", &view);
        assert!(fixture.pages.delete(&caller(), &delete).await.is_err());
        fixture.pages.delete(&caller(), &delete).await.unwrap();
        assert_eq!(fixture.pages.find(&caller(), "planner").await, Ok(None));
    }
}

#[tokio::test]
async fn spec_pagepub_010_a_new_access_publishes_the_same_version_once() {
    for (operation, fault) in [Operation::Reach, Operation::Start, Operation::Switch]
        .into_iter()
        .flat_map(|operation| LOSSES.map(|fault| (operation, fault)))
    {
        for (from, to) in [
            (public("trip"), Access::Private),
            (public("trip"), Access::Link),
            (Access::Private, public("trip")),
            (Access::Private, Access::Link),
            (Access::Link, public("trip")),
            (Access::Link, Access::Private),
        ] {
            let was_public = [&from, &to].into_iter().any(|one| *one == public("trip"));
            let mut fixture = fixture();
            let view = fixture.published("planner", from).await;
            for _ in 0..3 {
                fixture.cloud.next(operation, fault.clone());
            }
            let set = SetAccess {
                ask: ask("request_access", &view),
                access: to,
            };
            assert!(fixture.pages.set_access(&caller(), &set).await.is_err());
            fixture.restart();
            fixture.cloud.forget_answers();
            let after = fixture.pages.set_access(&caller(), &set).await.unwrap();
            assert_ne!(after.page.reach, view.page.reach);
            assert_eq!(after.artifact_version, Some(1));
            assert_eq!(fixture.cloud.switches().len(), 2);
            let release = fixture
                .cloud
                .release(&after.page.page, &live(&after))
                .unwrap();
            assert_eq!(
                matches!(release.content, ReleaseContent::Private { .. }),
                after.page.reach != PageReach::Public
            );
            assert_eq!(after.record.unwrap().was_public, was_public);
        }
    }
}

#[tokio::test]
async fn spec_pagepub_010_nothing_moves_when_the_version_is_not_here() {
    let fixture = fixture();
    let view = fixture.published("planner", public("trip")).await;
    fixture.artifacts.0.lock().unwrap().clear();
    let set = SetAccess {
        ask: ask("request_access", &view),
        access: Access::Private,
    };
    assert_eq!(
        fixture.pages.set_access(&caller(), &set).await,
        Err(PageProblem::ArtifactNotFound)
    );
    assert!(!fixture.cloud.calls().contains(&Operation::Reach));
}

#[tokio::test]
async fn spec_pagepub_011_live_settings_have_their_own_change_number() {
    let fixture = fixture();
    let view = fixture.published("planner", public("trip")).await;
    let mut change = ask("request_live", &view);
    change.change = view.live.unwrap().revision;
    let settings = LiveSettings {
        together: true,
        anyone: Some(AnyoneMay::Edit),
    };
    let after = fixture
        .pages
        .set_live(&caller(), &change, settings)
        .await
        .unwrap();
    assert_eq!(after.page.revision, view.page.revision);
    assert_eq!(after.live.unwrap().anyone, Some(AnyoneMay::Edit));
    change.request = "request_other".to_owned();
    assert_eq!(
        fixture
            .pages
            .set_live(
                &caller(),
                &change,
                LiveSettings {
                    together: false,
                    anyone: None
                }
            )
            .await
            .unwrap_err()
            .cause(),
        "page_changed"
    );
}

#[tokio::test]
async fn spec_pagepub_020_only_someone_who_can_read_it_opens_a_page_to_more_people() {
    let fixture = fixture();
    let view = fixture.published("planner", Access::Private).await;
    let live = |request: &str, view: &PageView| ChangeAsk {
        change: view.live.as_ref().unwrap().revision,
        ..ask(request, view)
    };
    let refused = Err(PageProblem::ArtifactNotFound);
    let open = LiveSettings {
        together: true,
        anyone: None,
    };
    let other = another_admin();
    let pages = &fixture.pages;
    let on = live("request_on", &view);
    assert_eq!(pages.set_live(&other, &on, open).await, refused);
    let down = pages.take_down(&other, &ask("request_down", &view)).await;
    let down = down.unwrap();
    for (request, access) in [
        ("request_open", public("trip")),
        ("request_link", Access::Link),
    ] {
        let ask = ask(request, &down);
        let opened = SetAccess { ask, access };
        assert_eq!(pages.set_access(&other, &opened).await, refused);
        assert_eq!(pages.set_access(&other, &opened).await, refused);
    }
    assert!(!fixture.cloud.calls().contains(&Operation::Reach));
}

#[tokio::test]
async fn spec_pagepub_020_someone_who_cannot_read_it_may_still_close_it() {
    let fixture = fixture();
    let mut view = fixture.published("planner", public("trip")).await;
    for (who, together) in [(caller(), true), (another_admin(), false)] {
        let ask = ChangeAsk {
            change: view.live.as_ref().unwrap().revision,
            ..ask(&format!("request_{together}"), &view)
        };
        let settings = LiveSettings {
            together,
            anyone: Some(AnyoneMay::View),
        };
        view = fixture.pages.set_live(&who, &ask, settings).await.unwrap();
        assert_eq!(view.live.as_ref().unwrap().together, together);
    }
}

#[tokio::test]
async fn spec_pagepub_012_an_answer_from_before_a_change_never_has_the_higher_number() {
    let mut fixture = fixture();
    let view = fixture.published("planner", public("trip")).await;
    let read = fixture
        .pages
        .page(&caller(), &view.page.page)
        .await
        .unwrap();
    assert!(read.seen > view.seen);
    fixture.restart();
    let down = fixture
        .pages
        .take_down(&caller(), &ask("request_down", &read))
        .await
        .unwrap();
    assert!(down.seen > read.seen);
    let listed = fixture.pages.list(&caller(), None).await.unwrap();
    assert!(listed.pages[0].seen > down.seen);
}

#[tokio::test]
async fn spec_pagepub_012_a_slow_answer_never_has_a_higher_number_than_a_newer_page() {
    for operation in [Operation::Read, Operation::ListPages] {
        for stage in [Stage::Asked, Stage::Answered] {
            let fixture = fixture();
            let view = fixture.published("planner", public("trip")).await;
            let page = &view.page.page;
            let go_on = fixture.cloud.wait_once(operation, stage);
            let owner = caller();
            let slow = async {
                match operation {
                    Operation::Read => fixture.pages.page(&owner, page).await.unwrap(),
                    _ => fixture.pages.list(&owner, None).await.unwrap().pages[0].clone(),
                }
            };
            let quick = async {
                let mut quick = vec![fixture.pages.page(&owner, page).await.unwrap()];
                fixture.cloud.touch(page);
                if stage == Stage::Answered {
                    quick.push(fixture.pages.page(&owner, page).await.unwrap());
                }
                go_on.send(()).unwrap();
                quick
            };
            let (slow, mut told) = tokio::join!(slow, quick);
            told.push(slow);
            told.sort_by_key(|view| view.seen);
            let changes: Vec<u64> = told.iter().map(|view| view.page.revision).collect();
            assert!(changes.is_sorted(), "{operation:?} {stage:?} {changes:?}");
        }
    }
}

#[tokio::test]
async fn spec_pagepub_009_a_change_somebody_else_made_is_not_told_as_ones_own() {
    let fixture = fixture();
    let owner = caller();
    let view = fixture.published("planner", public("trip")).await;
    let settings = LiveSettings {
        together: true,
        anyone: None,
    };
    let mut live = ask("request_live", &view);
    live.change = view.live.as_ref().unwrap().revision;
    fixture
        .pages
        .set_live(&owner, &live, settings)
        .await
        .unwrap();
    live.request = "request_live_too".to_owned();
    let told = fixture.pages.set_live(&owner, &live, settings).await;
    assert_eq!(told.unwrap_err().cause(), "page_changed");
    let down = ask("request_down", &view);
    fixture.pages.take_down(&owner, &down).await.unwrap();
    let down = ask("request_down_too", &view);
    let told = fixture.pages.take_down(&owner, &down).await;
    assert_eq!(told.unwrap_err().cause(), "page_changed");
}

#[tokio::test]
async fn lists_go_on_where_they_stopped() {
    let fixture = fixture();
    let mut view = fixture.published("planner", public("trip")).await;
    for version in [2, 3, 2, 3] {
        view = fixture
            .pages
            .publish(
                &caller(),
                &again(
                    &format!("request_{}", view.page.revision),
                    "planner",
                    version,
                    &view,
                ),
            )
            .await
            .unwrap();
    }
    let mut after = None;
    let mut versions = Vec::new();
    loop {
        let listed = fixture
            .pages
            .releases(&view.page.page, after.as_deref())
            .await
            .unwrap();
        versions.extend(
            listed
                .releases
                .iter()
                .map(|one| one.artifact_version.unwrap()),
        );
        match listed.next {
            Some(next) => after = Some(next),
            None => break,
        }
    }
    assert_eq!(versions, [3, 2, 3, 2, 1]);
    let visits = fixture.pages.visits(&view.page.page).await.unwrap();
    assert!(visits[0].start_ms > visits[1].start_ms);
}

#[tokio::test]
async fn the_real_client_does_what_the_stand_in_does() {
    let cloud = std::sync::Arc::new(nessa_publish::infrastructure::stand_in::PagesStandIn::new(
        ACCOUNT,
        Some("saurav"),
    ));
    let service = served(cloud.clone()).await;
    let fixture = fixture_with(|_| service);
    cloud.next(Operation::Create, Fault::AnswerLost);
    cloud.next(Operation::Switch, Fault::AnswerLost);
    let view = fixture.published("plan", Access::Private).await;
    assert_eq!((cloud.created(), cloud.switches().len()), (1, 1));
    let set = SetAccess {
        ask: ask("request_access", &view),
        access: public("plan"),
    };
    let view = fixture.pages.set_access(&caller(), &set).await.unwrap();
    assert_eq!(view.page.url, "https://plan-saurav.nessa.page");
    let mut change = ask("request_live", &view);
    change.change = view.live.unwrap().revision;
    let settings = LiveSettings {
        together: true,
        anyone: None,
    };
    let view = fixture
        .pages
        .set_live(&caller(), &change, settings)
        .await
        .unwrap();
    let options = PageOptions {
        copies: true,
        searchable: true,
    };
    let view = fixture
        .pages
        .set_options(&caller(), &ask("request_options", &view), &options)
        .await
        .unwrap();
    assert_eq!(
        fixture
            .pages
            .list(&caller(), None)
            .await
            .unwrap()
            .pages
            .len(),
        1
    );
    assert_eq!(
        fixture
            .pages
            .releases(&view.page.page, None)
            .await
            .unwrap()
            .releases
            .len(),
        1
    );
    assert_eq!(
        fixture.pages.visits(&view.page.page).await.unwrap().len(),
        2
    );
    let view = fixture
        .pages
        .take_down(&caller(), &ask("request_down", &view))
        .await
        .unwrap();
    let back = ask("request_back", &view);
    let release = &fixture
        .pages
        .releases(&view.page.page, None)
        .await
        .unwrap()
        .releases[0]
        .release;
    let view = fixture
        .pages
        .restore(&caller(), &back, &earlier(release))
        .await
        .unwrap();
    fixture
        .pages
        .delete(&caller(), &ask("request_delete", &view))
        .await
        .unwrap();
    assert_eq!(
        fixture.pages.page(&caller(), &view.page.page).await,
        Err(PageProblem::PageNotFound)
    );
}

#[tokio::test]
async fn an_account_that_is_not_ready_sends_nothing() {
    let fixture = fixture();
    for (held, problem) in [
        (
            nessa_publish::application::AccountProblem::Locked,
            PageProblem::Locked,
        ),
        (
            nessa_publish::application::AccountProblem::NotConnected,
            PageProblem::NotConnected,
        ),
    ] {
        *fixture.signed.now.lock().unwrap() = Err(held);
        assert_eq!(fixture.pages.list(&caller(), None).await, Err(problem));
    }
    assert!(fixture.cloud.calls().is_empty());
}

#[tokio::test]
async fn a_public_page_with_a_taken_name_moves_nowhere() {
    let fixture = fixture();
    let view = fixture.published("plan", Access::Private).await;
    fixture.cloud.next(
        Operation::Reach,
        Fault::Refused(Refusal::AddressTaken {
            message: String::new(),
            address: "plan-saurav".to_owned(),
        }),
    );
    let set = SetAccess {
        ask: ask("request_access", &view),
        access: public("plan"),
    };
    assert_eq!(
        fixture.pages.set_access(&caller(), &set).await,
        Err(PageProblem::AddressTaken)
    );
    let now = fixture
        .pages
        .page(&caller(), &view.page.page)
        .await
        .unwrap();
    assert_eq!(now.page, view.page);
    let update = again("request_two", "plan", 2, &now);
    let now = fixture.pages.publish(&caller(), &update).await.unwrap();
    assert_eq!(now.page.reach, PageReach::Private);
    assert!(!now.record.unwrap().was_public);
}

#[tokio::test]
async fn spec_pagepub_010_choosing_the_access_here_ends_a_disagreement() {
    let fixture = fixture();
    let view = fixture.published("plan", Access::Private).await;
    fixture
        .cloud
        .set_access_elsewhere(&view.page.page, public("plan"));
    let now = fixture
        .pages
        .page(&caller(), &view.page.page)
        .await
        .unwrap();
    let mut update = again("request_two", "plan", 2, &now);
    assert_eq!(
        fixture.pages.publish(&caller(), &update).await,
        Err(PageProblem::AccessChanged)
    );
    let set = SetAccess {
        ask: ask("request_access", &now),
        access: public("plan"),
    };
    let chosen = fixture.pages.set_access(&caller(), &set).await.unwrap();
    assert_eq!(chosen.page, now.page);
    update.request = "request_three".to_owned();
    fixture.pages.publish(&caller(), &update).await.unwrap();
}

#[tokio::test]
async fn spec_pagepub_013_an_app_with_shared_content_keeps_its_access() {
    let fixture = fixture();
    let view = fixture.published("planner", public("trip")).await;
    assert!(!view.access_fixed);
    fixture.cloud.write_content(&view.page.page);
    let used = fixture
        .pages
        .page(&caller(), &view.page.page)
        .await
        .unwrap();
    assert!(used.access_fixed);
    let set = SetAccess {
        ask: ask("request_access", &used),
        access: Access::Private,
    };
    assert_eq!(
        fixture.pages.set_access(&caller(), &set).await,
        Err(PageProblem::SharedContentStays)
    );
    let now = fixture
        .pages
        .page(&caller(), &view.page.page)
        .await
        .unwrap();
    assert_eq!(now.page, used.page);
}

#[tokio::test]
async fn spec_pagepub_010_nothing_moves_without_a_key_for_a_private_page() {
    let fixture = fixture();
    let view = fixture.published("planner", public("trip")).await;
    fixture.keys.fail(Some(KeyProblem::Missing));
    let set = SetAccess {
        ask: ask("request_access", &view),
        access: Access::Private,
    };
    assert_eq!(
        fixture.pages.set_access(&caller(), &set).await,
        Err(PageProblem::AccountKeyMissing)
    );
    assert!(!fixture.cloud.calls().contains(&Operation::Reach));
}

#[tokio::test]
async fn spec_pagepub_010_a_key_lost_after_the_move_is_finished_by_the_same_request() {
    let fixture = fixture();
    let view = fixture.published("planner", public("trip")).await;
    *fixture.keys.not_had.lock().unwrap() = Some(KeyProblem::Unavailable);
    let set = SetAccess {
        ask: ask("request_access", &view),
        access: Access::Private,
    };
    for _ in 0..2 {
        assert_eq!(
            fixture.pages.set_access(&caller(), &set).await,
            Err(PageProblem::Unconfirmed)
        );
        assert_eq!(fixture.cloud.switches().len(), 1);
    }
    fixture.keys.fail(None);
    let after = fixture.pages.set_access(&caller(), &set).await.unwrap();
    assert_eq!(after.page.reach, PageReach::Private);
    assert_eq!(fixture.cloud.switches().len(), 2);
}

async fn asked_but_never_sent(fixture: &Fixture, from: Access, to: Access) -> SetAccess {
    let view = fixture.published("planner", from).await;
    let set = SetAccess {
        ask: ask("request_access", &view),
        access: to,
    };
    for _ in 0..3 {
        fixture.cloud.next(Operation::Reach, Fault::NeverSent);
    }
    assert_eq!(
        fixture.pages.set_access(&caller(), &set).await,
        Err(PageProblem::Unavailable)
    );
    set
}

fn moves(fixture: &Fixture) -> usize {
    let calls = fixture.cloud.calls();
    calls.iter().filter(|one| **one == Operation::Reach).count()
}

type Stop<'a> = &'a dyn Fn(&Fixture, &str);

#[tokio::test]
async fn spec_pagepub_010_a_request_sent_again_moves_nothing_that_could_not_go_live() {
    let without_key = |fixture: &Fixture, _: &str| fixture.keys.fail(Some(KeyProblem::Missing));
    let without_version = |fixture: &Fixture, _: &str| fixture.artifacts.0.lock().unwrap().clear();
    let with_content = |fixture: &Fixture, page: &str| fixture.cloud.write_content(page);
    let stops: [Stop<'_>; 3] = [&without_key, &without_version, &with_content];
    for stop in stops {
        let fixture = fixture();
        let set = asked_but_never_sent(&fixture, public("trip"), Access::Private).await;
        let before = moves(&fixture);
        stop(&fixture, &set.ask.page);
        assert_eq!(
            fixture.pages.set_access(&caller(), &set).await,
            Err(PageProblem::Unconfirmed)
        );
        assert_eq!(moves(&fixture), before);
    }
}

#[tokio::test]
async fn spec_pagepub_010_a_request_sent_again_goes_on_once_nothing_stops_it() {
    let fixture = fixture();
    let set = asked_but_never_sent(&fixture, public("trip"), Access::Private).await;
    let after = fixture.pages.set_access(&caller(), &set).await.unwrap();
    assert_eq!(after.page.reach, PageReach::Private);
    assert_eq!(fixture.cloud.switches().len(), 2);
}

#[tokio::test]
async fn spec_pagepub_010_opening_a_page_needs_no_key_when_sent_again() {
    let fixture = fixture();
    let set = asked_but_never_sent(&fixture, Access::Private, public("trip")).await;
    fixture.keys.fail(Some(KeyProblem::Missing));
    let told = fixture.pages.set_access(&caller(), &set).await;
    assert_eq!(told.map(|after| after.page.reach), Ok(PageReach::Public));
}

#[tokio::test]
async fn spec_pagepub_010_a_refusal_after_the_move_is_not_told_as_nothing_changed() {
    let fixture = fixture();
    let view = fixture.published("planner", public("trip")).await;
    let paused = Refusal::FeaturePaused {
        message: "Refused.".to_owned(),
        feature: ServiceFeature::Publishing,
        for_everyone: false,
    };
    fixture.cloud.next(Operation::Start, Fault::Refused(paused));
    let set = SetAccess {
        ask: ask("request_access", &view),
        access: Access::Private,
    };
    assert_eq!(
        fixture.pages.set_access(&caller(), &set).await,
        Err(PageProblem::Unconfirmed)
    );
    let ends: Vec<_> = fixture
        .audit
        .kept
        .lock()
        .unwrap()
        .iter()
        .filter(|record| record.operation == "request_access")
        .filter(|record| record.outcome != Outcome::Requested)
        .map(|record| record.outcome.clone())
        .collect();
    assert_eq!(
        ends,
        [
            Outcome::Done(After {
                change: Some(view.page.revision + 1),
                release: None
            }),
            Outcome::Failed {
                cause: "publishing_paused"
            },
        ]
    );
    let after = fixture.pages.set_access(&caller(), &set).await.unwrap();
    assert_eq!(after.page.reach, PageReach::Private);
    assert_eq!(after.artifact_version, Some(1));
}

#[tokio::test]
async fn spec_pagepub_012_a_repeated_change_shows_the_page_as_it_is_now() {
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
    fixture.cloud.touch(&view.page.page);
    let read = fixture
        .pages
        .page(&caller(), &view.page.page)
        .await
        .unwrap();
    let told = fixture.pages.publish(&caller(), &update).await.unwrap();
    assert!(told.seen > read.seen);
    assert_eq!(told.page, read.page);
}

#[tokio::test]
async fn spec_pagepub_005_a_move_that_did_not_happen_opens_nothing_later() {
    for (fault, problem) in [
        (Fault::NeverSent, PageProblem::Unavailable),
        (Fault::LostOnTheWay, PageProblem::Unconfirmed),
    ] {
        let fixture = fixture();
        let view = fixture.published("plan", Access::Private).await;
        for _ in 0..3 {
            fixture.cloud.next(Operation::Reach, fault.clone());
        }
        let set = SetAccess {
            ask: ask("request_access", &view),
            access: public("plan"),
        };
        assert_eq!(
            fixture.pages.set_access(&caller(), &set).await,
            Err(problem)
        );
        fixture.cloud.touch(&view.page.page);
        fixture
            .cloud
            .set_access_elsewhere(&view.page.page, public("leak"));
        let now = fixture
            .pages
            .page(&caller(), &view.page.page)
            .await
            .unwrap();
        let update = again("request_two", "plan", 2, &now);
        assert_eq!(
            fixture.pages.publish(&caller(), &update).await,
            Err(PageProblem::AccessChanged)
        );
        assert_eq!(fixture.cloud.switches().len(), 1);
    }
}

#[tokio::test]
async fn spec_pagepub_006_a_used_request_id_changes_nothing_else() {
    let fixture = fixture();
    let view = fixture.published("planner", public("trip")).await;
    let used = ask("request_first", &view);
    let changes = || {
        let calls = fixture.cloud.calls().into_iter();
        calls
            .filter(|call| !matches!(call, Operation::Read | Operation::Live))
            .count()
    };
    let before = changes();
    let conflict = Err(PageProblem::RequestConflict);
    let pages = &fixture.pages;
    assert_eq!(pages.take_down(&caller(), &used).await, conflict);
    assert_eq!(
        pages
            .set_options(&caller(), &used, &view.page.options)
            .await,
        conflict
    );
    let settings = LiveSettings {
        together: true,
        anyone: None,
    };
    assert_eq!(pages.set_live(&caller(), &used, settings).await, conflict);
    assert_eq!(
        pages
            .restore(&caller(), &used, &earlier(&live(&view)))
            .await,
        conflict
    );
    let set = SetAccess {
        ask: used.clone(),
        access: Access::Private,
    };
    assert_eq!(pages.set_access(&caller(), &set).await, conflict);
    assert_eq!(
        pages.delete(&caller(), &used).await,
        Err(PageProblem::RequestConflict)
    );
    assert_eq!(changes(), before);
}

#[tokio::test]
async fn spec_pagepub_009_a_private_page_cannot_be_made_searchable() {
    let fixture = fixture();
    let view = fixture.published("plan", Access::Private).await;
    let options = PageOptions {
        copies: false,
        searchable: true,
    };
    assert_eq!(
        fixture
            .pages
            .set_options(&caller(), &ask("request_options", &view), &options)
            .await,
        Err(PageProblem::InvalidRequest)
    );
    assert!(!fixture.cloud.calls().contains(&Operation::Options));
}

#[tokio::test]
async fn spec_pagepub_004_a_repeat_that_reaches_nobody_does_not_say_nothing_was_sent() {
    let options = PageOptions {
        copies: true,
        searchable: false,
    };
    let settings = LiveSettings {
        together: true,
        anyone: None,
    };
    for operation in [
        Operation::TakeDown,
        Operation::Options,
        Operation::LiveSettings,
        Operation::Reach,
        Operation::Delete,
        Operation::Switch,
    ] {
        for after in [Fault::NeverSent, Fault::Refused(slow_down())] {
            let mut fixture = fixture();
            let view = fixture.published("planner", public("trip")).await;
            for _ in 0..3 {
                fixture.cloud.next(operation, Fault::AnswerLost);
            }
            for _ in 0..3 {
                fixture.cloud.next(operation, after.clone());
            }
            for _ in 0..2 {
                let pages = &fixture.pages;
                let asked = match operation {
                    Operation::LiveSettings => ChangeAsk {
                        change: view.live.as_ref().unwrap().revision,
                        ..ask("request_two", &view)
                    },
                    _ => ask("request_two", &view),
                };
                let set = SetAccess {
                    ask: asked.clone(),
                    access: Access::Private,
                };
                let told = match operation {
                    Operation::TakeDown => pages.take_down(&caller(), &asked).await.map(|_| ()),
                    Operation::Options => pages
                        .set_options(&caller(), &asked, &options)
                        .await
                        .map(|_| ()),
                    Operation::LiveSettings => pages
                        .set_live(&caller(), &asked, settings)
                        .await
                        .map(|_| ()),
                    Operation::Reach => pages.set_access(&caller(), &set).await.map(|_| ()),
                    Operation::Delete => pages.delete(&caller(), &asked).await,
                    _ => pages
                        .publish(&caller(), &again("request_two", "planner", 2, &view))
                        .await
                        .map(|_| ()),
                };
                assert_eq!(told, Err(PageProblem::Unconfirmed), "{operation:?}");
                fixture.restart();
            }
        }
    }
}

#[tokio::test]
async fn spec_pagepub_004_a_published_request_that_cannot_look_is_unconfirmed() {
    let fixture = fixture();
    fixture.published("planner", public("trip")).await;
    for _ in 0..3 {
        fixture.cloud.next(Operation::Read, Fault::NeverSent);
    }
    let same = first("request_first", "planner", public("trip"));
    assert_eq!(
        fixture.pages.publish(&caller(), &same).await,
        Err(PageProblem::Unconfirmed)
    );
    fixture.pages.publish(&caller(), &same).await.unwrap();
}

#[tokio::test]
async fn spec_pagepub_004_a_change_covered_by_others_is_not_told_as_refused() {
    let fixture = fixture();
    let view = fixture.published("planner", public("trip")).await;
    let down = ask("request_down", &view);
    for _ in 0..3 {
        fixture.cloud.next(Operation::TakeDown, Fault::AnswerLost);
    }
    assert_eq!(
        fixture.pages.take_down(&caller(), &down).await,
        Err(PageProblem::Unconfirmed)
    );
    fixture.cloud.forget_answers();
    fixture.cloud.touch(&view.page.page);
    assert_eq!(
        fixture.pages.take_down(&caller(), &down).await,
        Err(PageProblem::Unconfirmed)
    );
}

#[tokio::test]
async fn spec_pagepub_008_somebody_elses_restore_is_not_this_one() {
    let fixture = fixture();
    let one = fixture.published("planner", public("trip")).await;
    let two = fixture
        .pages
        .publish(&caller(), &again("request_two", "planner", 2, &one))
        .await
        .unwrap();
    fixture
        .cloud
        .restore_before_next_switch(&live(&one), &live(&two));
    let told = fixture
        .pages
        .restore(&caller(), &ask("request_back", &two), &earlier(&live(&one)))
        .await;
    assert_eq!(told.unwrap_err().cause(), "page_changed");
}

#[tokio::test]
async fn spec_pagepub_010_a_page_opened_elsewhere_under_another_name_is_not_this_change() {
    let fixture = fixture();
    let view = fixture.published("planner", Access::Private).await;
    for _ in 0..3 {
        fixture.cloud.next(Operation::Reach, Fault::LostOnTheWay);
    }
    let set = SetAccess {
        ask: ask("request_access", &view),
        access: public("trip"),
    };
    assert_eq!(
        fixture.pages.set_access(&caller(), &set).await,
        Err(PageProblem::Unconfirmed)
    );
    fixture
        .cloud
        .set_access_elsewhere(&view.page.page, public("leak"));
    let told = fixture.pages.set_access(&caller(), &set).await;
    assert_eq!(told.unwrap_err().cause(), "page_changed");
    assert_eq!(fixture.cloud.switches().len(), 1);
    let now = fixture
        .pages
        .page(&caller(), &view.page.page)
        .await
        .unwrap();
    let update = again("request_update", "planner", 2, &now);
    assert_eq!(
        fixture.pages.publish(&caller(), &update).await,
        Err(PageProblem::AccessChanged)
    );
}

#[tokio::test]
async fn a_title_that_cannot_be_looked_up_hides_no_page() {
    let fixture = fixture();
    let view = fixture.published("plan", Access::Private).await;
    *fixture.artifacts.1.lock().unwrap() = Some(ArtifactProblem::Unavailable);
    let listed = fixture.pages.list(&caller(), None).await.unwrap();
    assert_eq!(listed.pages[0].title, None);
    let down = fixture
        .pages
        .take_down(&caller(), &ask("request_down", &view))
        .await
        .unwrap();
    assert!(matches!(down.page.standing, PageStanding::TakenDown { .. }));
}

fn slow_down() -> Refusal {
    Refusal::SlowDown {
        message: "Refused.".to_owned(),
        retry_after_seconds: 1,
    }
}

#[tokio::test]
async fn spec_pagepub_005_an_old_answer_does_not_open_a_page_that_is_private_again() {
    let fixture = fixture();
    let view = fixture.published("plan", Access::Private).await;
    for _ in 0..3 {
        fixture.cloud.next(Operation::Reach, Fault::AnswerLost);
    }
    let open = SetAccess {
        ask: ask("request_open", &view),
        access: public("plan"),
    };
    assert_eq!(
        fixture.pages.set_access(&caller(), &open).await,
        Err(PageProblem::Unconfirmed)
    );
    let now = fixture
        .pages
        .page(&caller(), &view.page.page)
        .await
        .unwrap();
    assert_eq!(now.page.reach, PageReach::Public);
    let close = SetAccess {
        ask: ask("request_close", &now),
        access: Access::Private,
    };
    let closed = fixture.pages.set_access(&caller(), &close).await.unwrap();
    assert_eq!(
        fixture.pages.set_access(&caller(), &open).await,
        Err(PageProblem::Unconfirmed)
    );
    fixture
        .cloud
        .set_access_elsewhere(&view.page.page, public("leak"));
    let now = fixture
        .pages
        .page(&caller(), &view.page.page)
        .await
        .unwrap();
    assert!(now.page.revision > closed.page.revision);
    let update = again("request_update", "plan", 2, &now);
    assert_eq!(
        fixture.pages.publish(&caller(), &update).await,
        Err(PageProblem::AccessChanged)
    );
}

#[tokio::test]
async fn spec_pagepub_005_a_closing_nobody_confirmed_still_stops_open_files() {
    for fault in [Fault::AnswerLost, Fault::LostOnTheWay, Fault::ArrivesLater] {
        let mut fixture = fixture();
        let view = fixture.published("plan", public("plan")).await;
        for _ in 0..3 {
            fixture.cloud.next(Operation::Reach, fault.clone());
        }
        let close = SetAccess {
            ask: ask("request_close", &view),
            access: Access::Private,
        };
        assert_eq!(
            fixture.pages.set_access(&caller(), &close).await,
            Err(PageProblem::Unconfirmed)
        );
        fixture.restart();
        fixture.cloud.deliver_late();
        fixture
            .cloud
            .set_access_elsewhere(&view.page.page, public("plan"));
        let now = fixture
            .pages
            .page(&caller(), &view.page.page)
            .await
            .unwrap();
        assert_eq!(now.page.reach, PageReach::Public);
        let update = again("request_update", "plan", 2, &now);
        assert_eq!(
            fixture.pages.publish(&caller(), &update).await,
            Err(PageProblem::AccessChanged)
        );
        let keep = SetAccess {
            ask: ask("request_keep", &now),
            access: public("plan"),
        };
        let kept = fixture.pages.set_access(&caller(), &keep).await.unwrap();
        let update = again("request_again", "plan", 2, &kept);
        fixture.pages.publish(&caller(), &update).await.unwrap();
    }
}

#[tokio::test]
async fn spec_pagepub_005_a_closing_that_never_left_waits_for_the_person() {
    let fixture = fixture();
    let view = fixture.published("planner", public("trip")).await;
    for _ in 0..3 {
        fixture.cloud.next(Operation::Reach, Fault::NeverSent);
    }
    let close = SetAccess {
        ask: ask("request_close", &view),
        access: Access::Private,
    };
    assert_eq!(
        fixture.pages.set_access(&caller(), &close).await,
        Err(PageProblem::Unavailable)
    );
    let update = again("request_update", "planner", 2, &view);
    assert_eq!(
        fixture.pages.publish(&caller(), &update).await,
        Err(PageProblem::AccessChanged)
    );
    let closed = fixture.pages.set_access(&caller(), &close).await.unwrap();
    assert_eq!(closed.page.reach, PageReach::Private);
    assert_eq!(closed.artifact_version, Some(1));
}

async fn never_live(fixture: &Fixture, request: &str, access: Access) -> PageView {
    for _ in 0..3 {
        fixture.cloud.next(Operation::Start, Fault::NeverSent);
    }
    assert_eq!(
        fixture
            .pages
            .publish(&caller(), &first(request, "plan", access))
            .await,
        Err(PageProblem::Unavailable)
    );
    fixture
        .pages
        .find(&caller(), "plan")
        .await
        .unwrap()
        .unwrap()
}

#[tokio::test]
async fn spec_pagepub_005_a_failed_first_publish_never_takes_the_services_word() {
    let fixture = fixture();
    let made = never_live(&fixture, "request_a", Access::Private).await;
    fixture
        .cloud
        .set_access_elsewhere(&made.page.page, public("leak"));
    for _ in 0..3 {
        fixture.cloud.next(Operation::Reach, Fault::NeverSent);
    }
    let private = first("request_b", "plan", Access::Private);
    assert_eq!(
        fixture.pages.publish(&caller(), &private).await,
        Err(PageProblem::Unavailable)
    );
    let now = fixture
        .pages
        .page(&caller(), &made.page.page)
        .await
        .unwrap();
    assert_eq!(now.page.reach, PageReach::Public);
    let update = again("request_c", "plan", 1, &now);
    assert_eq!(
        fixture.pages.publish(&caller(), &update).await,
        Err(PageProblem::AccessChanged)
    );
    let view = fixture.pages.publish(&caller(), &private).await.unwrap();
    assert_eq!(view.page.reach, PageReach::Private);
}

#[tokio::test]
async fn spec_pagepub_005_choosing_private_ends_an_opening_that_arrives_late() {
    let fixture = fixture();
    let made = never_live(&fixture, "request_a", Access::Private).await;
    fixture.cloud.next(Operation::Reach, Fault::ArrivesLater);
    for _ in 0..2 {
        fixture.cloud.next(Operation::Reach, Fault::LostOnTheWay);
    }
    assert_eq!(
        fixture
            .pages
            .publish(&caller(), &first("request_b", "plan", public("trip")))
            .await,
        Err(PageProblem::Unconfirmed)
    );
    never_live(&fixture, "request_c", Access::Private).await;
    fixture.cloud.deliver_late();
    let now = fixture
        .pages
        .page(&caller(), &made.page.page)
        .await
        .unwrap();
    assert_eq!(now.page.reach, PageReach::Public);
    let update = again("request_d", "plan", 1, &now);
    assert_eq!(
        fixture.pages.publish(&caller(), &update).await,
        Err(PageProblem::AccessChanged)
    );
    assert!(fixture.cloud.switches().is_empty());
}

#[tokio::test]
async fn spec_pagepub_010_a_first_publish_says_here_which_it_should_be() {
    let fixture = fixture();
    let made = never_live(&fixture, "request_a", public("trip")).await;
    fixture
        .cloud
        .set_access_elsewhere(&made.page.page, Access::Private);
    let private = first("request_b", "plan", Access::Private);
    let view = fixture.pages.publish(&caller(), &private).await.unwrap();
    let update = again("request_c", "plan", 2, &view);
    fixture.pages.publish(&caller(), &update).await.unwrap();
}

#[tokio::test]
async fn spec_pagepub_010_an_opening_another_change_settled_is_still_finished() {
    let fixture = fixture();
    let view = fixture.published("planner", Access::Private).await;
    for _ in 0..3 {
        fixture.cloud.next(Operation::Reach, Fault::AnswerLost);
    }
    let open = SetAccess {
        ask: ask("request_open", &view),
        access: public("trip"),
    };
    assert_eq!(
        fixture.pages.set_access(&caller(), &open).await,
        Err(PageProblem::Unconfirmed)
    );
    let old = again("request_update", "planner", 2, &view);
    let told = fixture.pages.publish(&caller(), &old).await;
    assert_eq!(told.unwrap_err().cause(), "page_changed");
    let opened = fixture.pages.set_access(&caller(), &open).await.unwrap();
    assert_eq!(opened.artifact_version, Some(1));
    assert_eq!(opened.page.reach, PageReach::Public);
}

#[tokio::test]
async fn spec_pagepub_010_options_settle_an_opening_that_was_not_confirmed() {
    let fixture = fixture();
    let view = fixture.published("planner", Access::Private).await;
    for _ in 0..3 {
        fixture.cloud.next(Operation::Reach, Fault::AnswerLost);
    }
    let open = SetAccess {
        ask: ask("request_open", &view),
        access: public("trip"),
    };
    assert_eq!(
        fixture.pages.set_access(&caller(), &open).await,
        Err(PageProblem::Unconfirmed)
    );
    let now = fixture
        .pages
        .page(&caller(), &view.page.page)
        .await
        .unwrap();
    let options = PageOptions {
        copies: true,
        searchable: true,
    };
    let listed = fixture
        .pages
        .set_options(&caller(), &ask("request_options", &now), &options)
        .await
        .unwrap();
    let update = again("request_update", "planner", 2, &listed);
    fixture.pages.publish(&caller(), &update).await.unwrap();
}

#[tokio::test]
async fn spec_pagepub_005_an_old_first_publish_never_opens_a_page_made_private_since() {
    let fixture = fixture();
    let made = never_live(&fixture, "request_a", public("trip")).await;
    let close = SetAccess {
        ask: ask("request_b", &made),
        access: Access::Private,
    };
    fixture.pages.set_access(&caller(), &close).await.unwrap();
    let old = first("request_a", "plan", public("trip"));
    assert_eq!(
        fixture.pages.publish(&caller(), &old).await,
        Err(PageProblem::Unconfirmed)
    );
    let now = fixture
        .pages
        .page(&caller(), &made.page.page)
        .await
        .unwrap();
    assert_eq!(now.page.reach, PageReach::Private);
    assert!(fixture.cloud.switches().is_empty());
    let new = first("request_c", "plan", public("trip"));
    let view = fixture.pages.publish(&caller(), &new).await.unwrap();
    assert_eq!(view.page.reach, PageReach::Public);
}

#[tokio::test]
async fn spec_pagepub_010_a_username_changed_since_sign_in_stops_no_change() {
    for signed_in_as in [None, Some("before".to_owned())] {
        let fixture = fixture();
        if let Ok(session) = fixture.signed.now.lock().unwrap().as_mut() {
            session.account.username = signed_in_as;
        }
        let made = never_live(&fixture, "request_a", public("trip")).await;
        let change = made.page.revision;
        for _ in 0..3 {
            fixture.cloud.next(Operation::Reach, Fault::NeverSent);
        }
        let close = SetAccess {
            ask: ask("request_b", &made),
            access: Access::Private,
        };
        assert_eq!(
            fixture.pages.set_access(&caller(), &close).await,
            Err(PageProblem::Unavailable)
        );
        let keep = SetAccess {
            ask: ask("request_c", &made),
            access: public("trip"),
        };
        let kept = fixture.pages.set_access(&caller(), &keep).await.unwrap();
        assert_eq!(kept.page.revision, change);
        let again = first("request_d", "plan", public("trip"));
        let view = fixture.pages.publish(&caller(), &again).await.unwrap();
        assert_eq!(view.page.url, made.page.url);
    }
}

#[tokio::test]
async fn spec_pagepub_004_repeated_options_are_not_refused_for_what_happened_since() {
    let fixture = fixture();
    let view = fixture.published("planner", public("trip")).await;
    for _ in 0..3 {
        fixture.cloud.next(Operation::Options, Fault::AnswerLost);
    }
    let options = PageOptions {
        copies: false,
        searchable: true,
    };
    let list = ask("request_options", &view);
    let asked = fixture.pages.set_options(&caller(), &list, &options).await;
    assert_eq!(asked, Err(PageProblem::Unconfirmed));
    fixture
        .cloud
        .set_access_elsewhere(&view.page.page, Access::Private);
    let repeated = fixture.pages.set_options(&caller(), &list, &options).await;
    assert_ne!(repeated, Err(PageProblem::InvalidRequest));
}

#[tokio::test]
async fn spec_pagepub_008_going_back_to_what_is_live_uses_up_its_request() {
    let fixture = fixture();
    let view = fixture.published("planner", public("trip")).await;
    let back = ask("request_back", &view);
    let release = live(&view);
    fixture
        .pages
        .restore(&caller(), &back, &earlier(&release))
        .await
        .unwrap();
    assert_eq!(
        fixture.pages.take_down(&caller(), &back).await,
        Err(PageProblem::RequestConflict)
    );
    let update = again("request_update", "planner", 2, &view);
    let updated = fixture.pages.publish(&caller(), &update).await.unwrap();
    let repeated = fixture
        .pages
        .restore(&caller(), &back, &earlier(&release))
        .await
        .unwrap();
    assert_eq!(repeated.page.standing, updated.page.standing);
    assert_eq!(fixture.cloud.switches().len(), 2);
}

#[tokio::test]
async fn spec_pagepub_007_a_record_says_what_was_there_before_and_after() {
    let fixture = fixture();
    let old = fixture.published("planner", public("trip")).await;
    let update = again("request_update", "planner", 2, &old);
    let new = fixture.pages.publish(&caller(), &update).await.unwrap();
    let back = ask("request_back", &new);
    fixture
        .pages
        .restore(&caller(), &back, &earlier(&live(&old)))
        .await
        .unwrap();
    let kept = fixture.audit.kept.lock().unwrap().clone();
    let [asked, done] = &kept[kept.len() - 2..] else {
        panic!("a change has two records");
    };
    for record in [asked, done] {
        assert_eq!(record.decided_on, Some(new.page.revision));
        let found = record.found.as_ref().unwrap();
        assert_eq!(found.change, new.page.revision);
        assert_eq!(found.standing, new.page.standing);
    }
    assert_eq!(
        done.outcome,
        Outcome::Done(After {
            change: Some(new.page.revision + 1),
            release: Some(live(&old)),
        })
    );
}

#[derive(Default)]
struct Told(std::sync::Mutex<Vec<String>>);

#[async_trait::async_trait]
impl SharedContent for Told {
    fn stays(&self, _page: &Page, _live: &LivePage) -> bool {
        false
    }

    async fn ready(&self, record: &PageRecord) -> Result<(), PageProblem> {
        match record.artifact.as_str() {
            "plan" => Err(PageProblem::ArtifactNotFound),
            _ => Ok(()),
        }
    }

    async fn settle(&self, _session: &Session, record: &PageRecord) -> Result<(), PageProblem> {
        let told = format!("{} is {:?}", record.artifact, record.reach);
        self.0.lock().unwrap().push(told);
        Ok(())
    }

    fn live_changed(&self, page: &str) {
        self.0.lock().unwrap().push(format!("{page} is live"));
    }
}

#[tokio::test]
async fn spec_pagepub_013_shared_content_hears_of_a_move_and_of_live_settings() {
    let mut fixture = fixture();
    let told = std::sync::Arc::new(Told::default());
    fixture.world.shared = told.clone();
    fixture.restart();
    let view = fixture.published("planner", public("trip")).await;
    let mut change = ask("request_live", &view);
    change.change = view.live.as_ref().unwrap().revision;
    let settings = LiveSettings {
        together: true,
        anyone: None,
    };
    let pages = &fixture.pages;
    let live = pages.set_live(&caller(), &change, settings).await.unwrap();
    fixture.cloud.write_content(&view.page.page);
    let set = SetAccess {
        ask: ask("request_access", &live),
        access: Access::Private,
    };
    pages.set_access(&caller(), &set).await.unwrap();
    let live = format!("{} is live", view.page.page);
    assert_eq!(
        *told.0.lock().unwrap(),
        [live, "planner is Private".to_owned()]
    );
}

#[tokio::test]
async fn spec_pagepub_013_content_that_cannot_be_settled_refuses_before_the_page_moves() {
    let mut fixture = fixture();
    fixture.world.shared = std::sync::Arc::new(Told::default());
    fixture.restart();
    let view = fixture.published("plan", public("plan")).await;
    let set = SetAccess {
        ask: ask("request_access", &view),
        access: Access::Private,
    };
    assert_eq!(
        fixture.pages.set_access(&caller(), &set).await,
        Err(PageProblem::ArtifactNotFound)
    );
    assert!(!fixture.cloud.calls().contains(&Operation::Reach));
}

#[tokio::test]
async fn spec_pagepub_013_lost_live_settings_are_still_heard_of() {
    let mut fixture = fixture();
    let told = std::sync::Arc::new(Told::default());
    fixture.world.shared = told.clone();
    fixture.restart();
    let mut publish = first("request_first", "planner", public("trip"));
    let Want::First(wanted) = &mut publish.want else {
        panic!("a first release")
    };
    wanted.together = true;
    for _ in 0..3 {
        fixture
            .cloud
            .next(Operation::LiveSettings, Fault::AnswerLost);
    }
    let lost = fixture.pages.publish(&caller(), &publish).await;
    assert_eq!(lost, Err(PageProblem::Unconfirmed));
    assert_eq!(told.0.lock().unwrap().len(), 1);
    fixture.pages.publish(&caller(), &publish).await.unwrap();
    assert_eq!(told.0.lock().unwrap().len(), 2);
}

#[tokio::test]
async fn spec_pagepub_022_a_page_that_was_not_sent_is_not_sent_after_signing_out() {
    let cloud = std::sync::Arc::new(nessa_publish::infrastructure::stand_in::PagesStandIn::new(
        ACCOUNT,
        Some("saurav"),
    ));
    let (answers, waits) = tokio::sync::oneshot::channel();
    let (service, signed_in) = served_while_signed_in(cloud.clone(), Some(waits)).await;
    let fixture = fixture_with(|_| service);
    let publish = first("request_first", "plan", Access::Private);
    let by = caller();
    let publishing = fixture.pages.publish(&by, &publish);
    let leaving = async {
        while cloud.created() == 0 {
            tokio::task::yield_now().await;
        }
        let ends = signed_in.ends();
        tokio::pin!(ends);
        assert!(std::future::poll_fn(|context| std::task::Poll::Ready(
            ends.as_mut().poll(context)
        ))
        .await
        .is_pending());
        answers.send(()).unwrap();
        ends.await;
        signed_in.changes();
    };
    let (published, ()) = tokio::join!(publishing, leaving);
    assert!(published.is_err());
    assert_eq!(cloud.calls(), [Operation::Create]);
    assert!(cloud.switches().is_empty());
}

#[tokio::test]
async fn spec_acctkey_034_only_locked_pages_are_deleted() {
    let fixture = fixture();
    let published = async |request: &str, artifact: &str, access: Access| {
        let first = first(request, artifact, access);
        fixture.pages.publish(&caller(), &first).await.unwrap()
    };
    let version = fixture.artifacts.0.lock().unwrap()[&("plan".to_owned(), 1)].clone();
    let another = ("another".to_owned(), 1);
    fixture.artifacts.0.lock().unwrap().insert(another, version);
    let private = published("request_1", "plan", Access::Private).await;
    let open = published("request_2", "another", public("another")).await;
    let was_private = published("request_3", "planner", Access::Private).await;
    let set = SetAccess {
        ask: ask("request_4", &was_private),
        access: public("trip"),
    };
    let was_private = fixture.pages.set_access(&caller(), &set).await.unwrap();
    assert!(!was_private.page.locked);

    let (pages, by) = (&fixture.pages, caller());
    let other = pages.locked_pages_of("somebody else").await;
    assert_eq!(other, Err(PageProblem::NotConnected));
    let locked = pages.locked_pages_of(ACCOUNT).await.unwrap();
    let named: Vec<_> = locked.iter().map(|one| one.page.as_str()).collect();
    assert_eq!(named, [&private.page.page]);
    let deletes =
        |account, revision| pages.delete_locked(&by, account, &private.page.page, revision);
    let revision = locked[0].revision;
    let other = deletes("somebody else", revision).await;
    assert_eq!(other, Err(PageProblem::NotConnected));
    let older = deletes(ACCOUNT, revision + 1).await;
    assert!(matches!(older, Err(PageProblem::Stale(_))), "{older:?}");
    deletes(ACCOUNT, revision).await.unwrap();
    deletes(ACCOUNT, revision).await.unwrap();
    let left = fixture.pages.list(&caller(), None).await.unwrap().pages;
    let is_left = |page: &str| left.iter().any(|one| one.page.page == page);
    assert!(is_left(&open.page.page) && is_left(&was_private.page.page));
    assert!(private.page.locked && !is_left(&private.page.page));
}

#[tokio::test]
async fn spec_acctkey_034_a_page_somebody_else_owns_stays() {
    let fixture = fixture();
    let view = fixture.published("plan", Access::Private).await;
    fixture.cloud.invite_as(&view.page.page, PageRole::Build);
    let locked = fixture.pages.locked_pages_of(ACCOUNT).await;
    assert_eq!(locked, Ok(Vec::new()));
    assert!(fixture.pages.page(&caller(), &view.page.page).await.is_ok());
}
