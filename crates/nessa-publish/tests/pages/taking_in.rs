use crate::support::*;
use nessa_cloud_contract::{PageReach, PageRole, PageStanding, ReleaseContent};
use nessa_publish::{
    application::{
        Builder, Builders, Caller, LedgerUnavailable, Outcome, PageAct, PageView, ReleaseAsk,
        Restore, SetAccess, TakeIn,
    },
    domain::{Access, Page, PageProblem},
    infrastructure::stand_in::{Fault, Operation},
};

fn take(request: &str, view: &PageView, artifact: &str, access: PageReach) -> TakeIn {
    TakeIn {
        request: request.to_owned(),
        page: view.page.page.clone(),
        artifact: artifact.to_owned(),
        instead_of: None,
        access,
    }
}

async fn somebody_elses(access: Access, role: PageRole) -> (Fixture, PageView) {
    let fixture = fixture();
    let view = fixture.published("planner", access).await;
    let page = &view.page.page;
    fixture
        .world
        .ledger
        .forget_page(ACCOUNT, page)
        .await
        .unwrap();
    fixture.cloud.invite_as(page, role);
    (fixture, view)
}

async fn mode(fixture: &Fixture, view: &PageView) -> PageReach {
    fixture
        .world
        .ledger
        .page(ACCOUNT, &view.page.page)
        .await
        .unwrap()
        .unwrap()
        .reach
}

#[tokio::test]
async fn spec_pagepub_017_a_builder_publishes_the_page_they_took_in() {
    let (mut fixture, view) = somebody_elses(public("trip"), PageRole::Build).await;
    let update = again("request_update", "theirs", 2, &view);
    {
        let mut versions = fixture.artifacts.0.lock().unwrap();
        let copy = versions[&("planner".to_owned(), 2)].clone();
        versions.insert(("theirs".to_owned(), 2), copy);
    }
    assert_eq!(
        fixture.pages.publish(&caller(), &update).await,
        Err(PageProblem::PageNotFound)
    );
    let taken = take("request_take", &view, "theirs", PageReach::Public);
    assert_eq!(
        fixture.pages.take_in(&caller(), &taken).await.unwrap(),
        "theirs"
    );
    fixture.restart();
    assert_eq!(
        fixture.pages.artifact_of(&view.page.page).await.unwrap(),
        Some("theirs".to_owned())
    );
    let published = fixture.pages.publish(&caller(), &update).await.unwrap();
    assert_eq!(published.artifact_version, Some(2));
    assert_eq!(published.role, PageRole::Build);
    assert_eq!(fixture.cloud.switches().len(), 2);
}

#[tokio::test]
async fn spec_pagepub_017_a_page_is_open_only_when_the_person_saw_it_open() {
    for (now, access, kept) in [
        (public("trip"), PageReach::Public, PageReach::Public),
        (public("trip"), PageReach::Private, PageReach::Private),
        (Access::Private, PageReach::Public, PageReach::Private),
        (Access::Private, PageReach::Private, PageReach::Private),
        (Access::Link, PageReach::Link, PageReach::Link),
        (Access::Link, PageReach::Public, PageReach::Private),
        (Access::Link, PageReach::Private, PageReach::Private),
        (public("trip"), PageReach::Link, PageReach::Private),
        (Access::Private, PageReach::Link, PageReach::Private),
    ] {
        let (fixture, view) = somebody_elses(now.clone(), PageRole::Build).await;
        let taken = take("request_take", &view, "photo", access);
        fixture.pages.take_in(&caller(), &taken).await.unwrap();
        assert_eq!(mode(&fixture, &view).await, kept, "{now:?} seen {access:?}");
    }
}

#[tokio::test]
async fn spec_pagepub_017_what_the_builder_saw_last_counts() {
    let (fixture, view) = somebody_elses(public("trip"), PageRole::Build).await;
    let open = take("request_open", &view, "theirs", PageReach::Public);
    let closed = take("request_closed", &view, "theirs", PageReach::Private);
    fixture.pages.take_in(&caller(), &open).await.unwrap();
    fixture.pages.take_in(&caller(), &closed).await.unwrap();
    assert_eq!(mode(&fixture, &view).await, PageReach::Private);
    fixture.pages.take_in(&caller(), &open).await.unwrap();
    assert_eq!(mode(&fixture, &view).await, PageReach::Private);
    let reused = TakeIn {
        access: PageReach::Private,
        ..open
    };
    assert_eq!(
        fixture.pages.take_in(&caller(), &reused).await,
        Err(PageProblem::RequestConflict)
    );
}

#[tokio::test]
async fn spec_pagepub_017_the_owners_own_choice_stays() {
    let fixture = fixture();
    let view = fixture.published("plan", Access::Private).await;
    fixture
        .cloud
        .set_access_elsewhere(&view.page.page, public("trip"));
    let taken = take("request_take", &view, "other", PageReach::Public);
    assert_eq!(
        fixture.pages.take_in(&caller(), &taken).await.unwrap(),
        "plan"
    );
    assert_eq!(mode(&fixture, &view).await, PageReach::Private);
}

#[tokio::test]
async fn spec_pagepub_017_a_page_has_one_artifact() {
    let (fixture, view) = somebody_elses(public("trip"), PageRole::Build).await;
    let one = take("request_one", &view, "one", PageReach::Public);
    let two = take("request_two", &view, "two", PageReach::Public);
    let caller = caller();
    let (first, second) = tokio::join!(
        fixture.pages.take_in(&caller, &one),
        fixture.pages.take_in(&caller, &two)
    );
    assert_eq!(first.unwrap(), second.unwrap());
    let held = fixture
        .pages
        .artifact_of(&view.page.page)
        .await
        .unwrap()
        .unwrap();
    let moved = TakeIn {
        instead_of: Some(held),
        ..take("request_three", &view, "three", PageReach::Public)
    };
    assert_eq!(
        fixture.pages.take_in(&caller, &moved).await.unwrap(),
        "three"
    );
    let other = TakeIn {
        page: "page_other".to_owned(),
        ..take("request_four", &view, "three", PageReach::Public)
    };
    assert!(fixture.pages.take_in(&caller, &other).await.is_err());
}

#[tokio::test]
async fn spec_pagepub_017_taking_in_is_recorded_before_and_after() {
    let (fixture, view) = somebody_elses(public("trip"), PageRole::Build).await;
    fixture.audit.kept.lock().unwrap().clear();
    for _ in 0..3 {
        fixture.cloud.next(Operation::Live, Fault::NeverSent);
    }
    let taken = take("request_take", &view, "theirs", PageReach::Public);
    assert_eq!(
        fixture.pages.take_in(&caller(), &taken).await,
        Err(PageProblem::Unavailable)
    );
    assert_eq!(
        fixture.pages.artifact_of(&view.page.page).await.unwrap(),
        None
    );
    fixture.pages.take_in(&caller(), &taken).await.unwrap();
    let kept = fixture.audit.kept.lock().unwrap().clone();
    let ended: Vec<_> = kept.iter().map(|record| record.outcome.clone()).collect();
    assert!(matches!(
        ended[..],
        [
            Outcome::Requested,
            Outcome::Failed { .. },
            Outcome::Requested,
            Outcome::Done { .. }
        ]
    ));
    assert!(kept.iter().all(|record| record.act
        == PageAct::TakeIn {
            artifact: "theirs".to_owned(),
            access: PageReach::Public
        }));
}

struct Others {
    has_live: bool,
    holds: Option<u32>,
}

#[async_trait::async_trait]
impl Builders for Others {
    async fn everyone(&self, _page: &str) -> Vec<Builder> {
        [
            ("person_mia", ACCOUNT, "Mia", PageRole::Build),
            ("person_ana", "user_ana", "Ana", PageRole::Owner),
        ]
        .map(|(person, account, name, role)| Builder {
            person: person.to_owned(),
            role,
            account: account.to_owned(),
            name: Some(name.to_owned()),
        })
        .to_vec()
    }

    async fn has_what_is_live(
        &self,
        _caller: &Caller,
        _page: &Page,
        _artifact: &str,
        _version: u32,
    ) -> Result<bool, PageProblem> {
        Ok(self.has_live)
    }

    async fn release_has_what_is_live(
        &self,
        _page: &Page,
        _release: &str,
    ) -> Result<bool, PageProblem> {
        Ok(self.has_live)
    }

    async fn version_with(
        &self,
        _caller: &Caller,
        _page: &str,
        _artifact: &str,
        _release: &str,
    ) -> Result<Option<u32>, PageProblem> {
        Ok(self.holds)
    }

    async fn made(
        &self,
        _page: &str,
        _release: &str,
        _digest: &str,
    ) -> Result<(), LedgerUnavailable> {
        Ok(())
    }

    async fn page_is_gone(&self, _page: &str) -> Result<(), LedgerUnavailable> {
        Ok(())
    }
}

fn draft_of(view: &PageView, version: u32) -> ReleaseAsk {
    ReleaseAsk {
        request: "request_draft".to_owned(),
        page: view.page.page.clone(),
        artifact: "planner".to_owned(),
        version,
        note: Some("try this".to_owned()),
    }
}

#[tokio::test]
async fn spec_pagepub_018_a_draft_is_made_without_going_live_and_then_goes_live_once() {
    let fixture = fixture();
    let view = fixture.published("planner", public("trip")).await;
    let ask_draft = draft_of(&view, 2);
    let mut made = Vec::new();
    for fault in [Fault::AnswerLost, Fault::LostOnTheWay] {
        fixture.cloud.next(Operation::Start, fault);
        let answer = fixture.pages.make_release(&caller(), &ask_draft).await;
        made.push(answer.unwrap());
    }
    assert_eq!(made[0], made[1]);
    assert_eq!(fixture.cloud.switches().len(), 1);
    let restore = ask("request_restore", &view);
    let restored = fixture
        .pages
        .restore(&caller(), &restore, &earlier(&made[0]))
        .await;
    assert_eq!(restored, Err(PageProblem::ReleaseNotFound));
    fixture.cloud.set_draft(&view.page.page, &made[0]);
    let looked = fixture
        .pages
        .page(&caller(), &view.page.page)
        .await
        .unwrap();
    let draft = looked.draft.unwrap();
    assert_eq!(draft.made_here, Some(("planner".to_owned(), 2)));
    assert_eq!(draft.by.as_deref(), Some("Saurav"));
    assert!(draft.has_live);
    let live = fixture
        .pages
        .restore(&caller(), &restore, &earlier(&made[0]))
        .await
        .unwrap();
    assert_eq!(live.artifact_version, Some(2));
    assert_eq!(fixture.cloud.switches().len(), 2);
}

#[tokio::test]
async fn spec_pagepub_021_a_draft_that_is_over_does_not_go_live() {
    for in_the_last_instant in [true, false] {
        for fault in [None, Some(Fault::AnswerLost), Some(Fault::LostOnTheWay)] {
            for from_draft in [true, false] {
                let fixture = fixture();
                let view = fixture.published("planner", public("trip")).await;
                let page = &view.page.page;
                let release = fixture
                    .pages
                    .make_release(&caller(), &draft_of(&view, 2))
                    .await
                    .unwrap();
                fixture.cloud.set_draft(page, &release);
                match in_the_last_instant {
                    true => fixture.cloud.close_draft_before_next_switch(),
                    false => fixture.cloud.close_draft(page),
                }
                if let Some(fault) = &fault {
                    fixture.cloud.next(Operation::Switch, fault.clone());
                }
                let restore = ask("request_restore", &view);
                let back = Restore {
                    release,
                    from_draft,
                };
                for _ in 0..2 {
                    let told = fixture.pages.restore(&caller(), &restore, &back).await;
                    match from_draft || in_the_last_instant {
                        true => assert!(matches!(told, Err(PageProblem::Stale(_))), "{told:?}"),
                        false => assert_eq!(told, Err(PageProblem::ReleaseNotFound)),
                    }
                }
                let now = fixture.pages.page(&caller(), page).await.unwrap();
                assert_eq!(live(&now), live(&view));
                assert_eq!(fixture.cloud.switches().len(), 1);
            }
        }
    }
}

async fn unanswered_draft(fault: Fault) -> (Fixture, PageView, Restore) {
    let mut fixture = fixture();
    let view = fixture.published("planner", public("trip")).await;
    let draft = draft_of(&view, 2);
    let made = fixture.pages.make_release(&caller(), &draft).await;
    let back = Restore {
        release: made.unwrap(),
        from_draft: true,
    };
    fixture.cloud.set_draft(&view.page.page, &back.release);
    for _ in 0..3 {
        fixture.cloud.next(Operation::Switch, fault.clone());
    }
    let restore = ask("request_restore", &view);
    let told = fixture.pages.restore(&caller(), &restore, &back).await;
    assert_eq!(told, Err(PageProblem::Unconfirmed));
    fixture.restart();
    (fixture, view, back)
}

#[tokio::test]
async fn spec_pagepub_021_a_draft_goes_live_once_when_the_answer_is_lost() {
    for fault in [Fault::AnswerLost, Fault::LostOnTheWay] {
        for forgets in [true, false] {
            let (fixture, view, back) = unanswered_draft(fault.clone()).await;
            if forgets {
                fixture.cloud.forget_answers();
            }
            let restore = ask("request_restore", &view);
            let told = fixture.pages.restore(&caller(), &restore, &back).await;
            assert_eq!(live(&told.unwrap()), back.release);
            assert_eq!(fixture.cloud.switches().len(), 2);
        }
    }
}

#[tokio::test]
async fn spec_pagepub_021_a_draft_closed_while_its_request_waits_does_not_go_live() {
    let (fixture, view, back) = unanswered_draft(Fault::LostOnTheWay).await;
    fixture.cloud.close_draft(&view.page.page);
    let restore = ask("request_restore", &view);
    for _ in 0..2 {
        let told = fixture.pages.restore(&caller(), &restore, &back).await;
        assert!(matches!(told, Err(PageProblem::Stale(_))), "{told:?}");
    }
    assert_eq!(fixture.cloud.switches().len(), 1);
}

#[tokio::test]
async fn spec_pagepub_021_an_earlier_version_goes_live_unless_it_was_asked_for_as_the_draft() {
    for from_draft in [true, false] {
        for in_the_last_instant in [true, false] {
            let fixture = fixture();
            let one = fixture.published("planner", public("trip")).await;
            let update = again("request_two", "planner", 2, &one);
            let two = fixture.pages.publish(&caller(), &update).await.unwrap();
            let back = Restore {
                release: live(&one).to_owned(),
                from_draft,
            };
            fixture.cloud.set_draft(&two.page.page, &back.release);
            match in_the_last_instant {
                true => fixture.cloud.close_draft_before_next_switch(),
                false => fixture.cloud.close_draft(&two.page.page),
            }
            let restore = ask("request_back", &two);
            let told = fixture.pages.restore(&caller(), &restore, &back).await;
            match from_draft {
                true => assert!(matches!(told, Err(PageProblem::Stale(_))), "{told:?}"),
                false => assert_eq!(live(&told.unwrap()), back.release),
            }
        }
    }
}

#[tokio::test]
async fn spec_pagepub_018_only_the_pages_own_artifact_makes_its_draft() {
    let fixture = fixture();
    let view = fixture.published("planner", public("trip")).await;
    let other = ReleaseAsk {
        artifact: "plan".to_owned(),
        ..draft_of(&view, 1)
    };
    let answer = fixture.pages.make_release(&caller(), &other).await;
    assert_eq!(answer, Err(PageProblem::PageNotFound));
}

#[tokio::test]
async fn spec_pagepub_019_nothing_goes_live_without_what_is_live() {
    let mut fixture = fixture();
    let one = fixture.published("planner", public("trip")).await;
    let two = fixture
        .pages
        .publish(&caller(), &again("request_two", "planner", 2, &one))
        .await
        .unwrap();
    fixture.builds_with(Others {
        has_live: false,
        holds: None,
    });
    fixture.restart();
    let PageStanding::Live { release, .. } = one.page.standing else {
        panic!("not live");
    };
    fixture.cloud.set_draft(&two.page.page, &release);
    let looked = fixture.pages.page(&caller(), &two.page.page).await.unwrap();
    assert!(!looked.draft.unwrap().has_live);
    let update = again("request_three", "planner", 3, &two);
    let answers = [
        fixture.pages.publish(&caller(), &update).await,
        fixture
            .pages
            .restore(&caller(), &ask("request_back", &two), &earlier(&release))
            .await,
    ];
    for answer in answers {
        let Err(PageProblem::Stale(now)) = answer else {
            panic!("{answer:?}");
        };
        assert_eq!(now.by.as_deref(), Some("Mia"));
        assert_eq!(now.person.as_deref(), Some("person_mia"));
        assert_eq!(now.change, two.page.revision);
    }
    assert_eq!(fixture.cloud.switches().len(), 2);
}

#[tokio::test]
async fn spec_pagepub_017_a_builder_locks_with_the_owners_key() {
    let (mut fixture, view) = somebody_elses(Access::Private, PageRole::Build).await;
    let page = &view.page.page;
    let taken = take("request_take", &view, "planner", PageReach::Private);
    fixture.pages.take_in(&caller(), &taken).await.unwrap();
    fixture.builds_with(Others {
        has_live: true,
        holds: None,
    });
    fixture.restart();
    let release = fixture
        .pages
        .make_release(&caller(), &draft_of(&view, 2))
        .await
        .unwrap();
    let made = fixture.cloud.release(page, &release).unwrap();
    let ReleaseContent::Private { key: used, .. } = made.content else {
        panic!("sent open");
    };
    assert_eq!(used, key(&format!("{}_of_user_ana", view.page.room)));
}

#[tokio::test]
async fn spec_pagepub_017_a_builder_locks_with_the_key_in_the_link() {
    let (mut fixture, view) = somebody_elses(Access::Link, PageRole::Build).await;
    let page = &view.page.page;
    let taken = take("request_take", &view, "planner", PageReach::Link);
    fixture.pages.take_in(&caller(), &taken).await.unwrap();
    fixture.builds_with(Others {
        has_live: true,
        holds: None,
    });
    fixture.restart();
    let release = fixture
        .pages
        .make_release(&caller(), &draft_of(&view, 2))
        .await
        .unwrap();
    let made = fixture.cloud.release(page, &release).unwrap();
    let ReleaseContent::Private { key: used, .. } = made.content else {
        panic!("sent open");
    };
    assert_eq!(used, link_key(page, view.page.revision - 2));
}

#[tokio::test]
async fn spec_pagepub_010_a_live_version_somebody_else_made_moves_once_it_is_here() {
    let mut fixture = fixture();
    let view = fixture.published("planner", public("trip")).await;
    fixture
        .world
        .ledger
        .forget_page(ACCOUNT, &view.page.page)
        .await
        .unwrap();
    let record = view.record.clone().unwrap();
    fixture
        .world
        .ledger
        .save_page(ACCOUNT, &record)
        .await
        .unwrap();
    let private = SetAccess {
        ask: ask("request_access", &view),
        access: Access::Private,
    };
    for (holds, answer) in [
        (None, Err(PageProblem::ArtifactNotFound)),
        (Some(2), Ok(Some(2))),
    ] {
        fixture.builds_with(Others {
            has_live: true,
            holds,
        });
        fixture.restart();
        let moved = fixture.pages.set_access(&caller(), &private).await;
        assert_eq!(moved.map(|view| view.artifact_version), answer);
    }
}
