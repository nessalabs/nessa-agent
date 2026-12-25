use nessa_cloud_contract::{AnyoneMay, PageOptions, PageReach, ReleaseContent};
use nessa_cloud_sealing::{open_content, Field};
use nessa_publish::application::*;
use nessa_publish::domain::{Access, PageProblem};
use nessa_publish::infrastructure::stand_in::{Fault, Operation};

use crate::support::*;

const LOSSES: [Fault; 3] = [Fault::AnswerLost, Fault::LostOnTheWay, Fault::ArrivesLater];

fn link(view: &PageView) -> String {
    view.link.clone().unwrap()
}

async fn now(fixture: &Fixture, view: &PageView) -> PageView {
    let page = fixture.pages.page(&caller(), &view.page.page).await;
    page.unwrap()
}

#[tokio::test]
async fn spec_pagepub_023_a_link_only_page_is_locked_with_the_key_of_its_link() {
    let fixture = fixture();
    let view = fixture.published("plan", Access::Link).await;
    assert_eq!((view.page.reach, view.page.locked), (PageReach::Link, true));
    let page = view.page.page.as_str();
    let release = fixture.cloud.release(page, &live(&view)).unwrap();
    let ReleaseContent::Private { key, index, .. } = &release.content else {
        panic!("not locked");
    };
    assert_eq!(*key, link_key(page, view.page.revision - 2));
    let locked = fixture.cloud.file(page, index).unwrap();
    let fields = [Field::Text("page_index"), Field::Text(page)];
    open_content(&link_secret(), key, &fields, &locked).unwrap();
    let link = link(&view);
    let (address, key) = link.split_once("#key=").unwrap();
    assert!(address.starts_with(&view.url));
    assert_eq!(key.len(), 43);
    assert!(!view.url.contains("Secret"));
}

#[tokio::test]
async fn spec_pagepub_023_only_a_link_only_page_has_a_link() {
    let fixture = fixture();
    for (artifact, access) in [("planner", public("trip")), ("plan", Access::Private)] {
        let request = format!("request_{artifact}");
        let publish = first(&request, artifact, access);
        let view = fixture.pages.publish(&caller(), &publish).await.unwrap();
        assert_eq!(view.link, None);
    }
    assert!(!fixture.cloud.calls().contains(&Operation::Link));
}

#[tokio::test]
async fn spec_pagepub_023_who_may_not_read_the_artifact_gets_no_link() {
    let fixture = fixture();
    let view = fixture.published("plan", Access::Link).await;
    let (other, pages) = (another_admin(), &fixture.pages);
    let read = pages.page(&other, &view.page.page).await.unwrap();
    let list = pages.list(&other, None).await.unwrap();
    let ask = ask("request_new", &view);
    let replaced = pages.replace_link(&other, &ask).await.unwrap();
    for shown in [&read, &list.pages[0], &replaced] {
        assert_eq!((&shown.link, &shown.title), (&None, &None));
        assert!(!format!("{shown:?}").contains("Secret"));
    }
    assert_ne!(link(&now(&fixture, &view).await), link(&view));
}

#[tokio::test]
async fn spec_pagepub_023_a_link_only_page_cannot_be_copied_or_searched() {
    let fixture = fixture();
    let view = fixture.published("plan", Access::Link).await;
    for (request, copies) in [("request_copies", true), ("request_search", false)] {
        let options = PageOptions {
            copies,
            searchable: !copies,
        };
        let mut publish = first(request, "planner", Access::Link);
        let Want::First(first) = &mut publish.want else {
            panic!("not a first publish");
        };
        first.options = options.clone();
        let refused = fixture.pages.publish(&caller(), &publish).await;
        assert_eq!(refused.unwrap_err(), PageProblem::InvalidRequest);
        let ask = ask(&format!("{request}_later"), &view);
        let refused = fixture.pages.set_options(&caller(), &ask, &options).await;
        assert_eq!(refused.unwrap_err(), PageProblem::InvalidRequest);
    }
}

#[tokio::test]
async fn spec_pagepub_023_a_link_that_cannot_be_read_hides_no_page() {
    let fixture = fixture();
    let view = fixture.published("plan", Access::Link).await;
    fixture.keys.fail(Some(KeyProblem::Locked));
    let shown = now(&fixture, &view).await;
    assert_eq!((shown.link, shown.page), (None, view.page));
}

#[tokio::test]
async fn spec_pagepub_023_the_service_cannot_name_another_key_as_the_links() {
    let fixture = fixture();
    let view = fixture.published("plan", Access::Private).await;
    fixture
        .cloud
        .set_access_elsewhere(&view.page.page, Access::Link);
    let shown = now(&fixture, &view).await;
    assert_eq!((shown.page.reach, shown.link), (PageReach::Link, None));
}

#[tokio::test]
async fn spec_pagepub_023_the_link_is_in_no_record() {
    let fixture = fixture();
    let view = fixture.published("plan", Access::Link).await;
    let ask = ask("request_new", &view);
    let after = fixture.pages.replace_link(&caller(), &ask).await.unwrap();
    let kept = format!("{:?}", fixture.audit.kept.lock().unwrap());
    for link in [link(&view), link(&after)] {
        let (path, key) = link.split_once("#key=").unwrap();
        let secret = path.rsplit('/').next().unwrap();
        assert!(!kept.contains(secret) && !kept.contains(key));
    }
    assert!(kept.contains("ReplaceLink"));
}

#[tokio::test]
async fn spec_pagepub_005_the_service_cannot_talk_a_page_into_opening_by_link() {
    for access in [Access::Private, public("plan")] {
        let fixture = fixture();
        let view = fixture.published("plan", access).await;
        fixture
            .cloud
            .set_access_elsewhere(&view.page.page, Access::Link);
        let update = again("request_u", "plan", 2, &now(&fixture, &view).await);
        assert_eq!(
            fixture.pages.publish(&caller(), &update).await,
            Err(PageProblem::AccessChanged)
        );
        assert_eq!(fixture.cloud.switches().len(), 1);
    }
}

#[tokio::test]
async fn spec_pagepub_005_an_old_answer_does_not_open_a_page_by_link_again() {
    let fixture = fixture();
    let view = fixture.published("plan", Access::Private).await;
    for _ in 0..3 {
        fixture.cloud.next(Operation::Reach, Fault::AnswerLost);
    }
    let open = SetAccess {
        ask: ask("request_open", &view),
        access: Access::Link,
    };
    let unconfirmed = Err(PageProblem::Unconfirmed);
    assert_eq!(
        fixture.pages.set_access(&caller(), &open).await,
        unconfirmed
    );
    let close = SetAccess {
        ask: ask("request_close", &now(&fixture, &view).await),
        access: Access::Private,
    };
    let closed = fixture.pages.set_access(&caller(), &close).await.unwrap();
    assert_eq!(
        fixture.pages.set_access(&caller(), &open).await,
        unconfirmed
    );
    assert_eq!(now(&fixture, &closed).await.page, closed.page);
}

#[tokio::test]
async fn spec_pagepub_005_a_public_page_counts_as_private_until_its_link_is_seen() {
    let fixture = fixture();
    let view = fixture.published("plan", public("plan")).await;
    for _ in 0..3 {
        fixture.cloud.next(Operation::Reach, Fault::NeverSent);
    }
    let close = SetAccess {
        ask: ask("request_link", &view),
        access: Access::Link,
    };
    assert_eq!(
        fixture.pages.set_access(&caller(), &close).await,
        Err(PageProblem::Unavailable)
    );
    let update = again("request_u", "plan", 2, &view);
    assert_eq!(
        fixture.pages.publish(&caller(), &update).await,
        Err(PageProblem::AccessChanged)
    );
    let after = fixture.pages.set_access(&caller(), &close).await.unwrap();
    assert_eq!(after.page.reach, PageReach::Link);
    assert_eq!(after.artifact_version, Some(1));
}

#[tokio::test]
async fn spec_pagepub_010_nothing_moves_without_a_key_for_the_link() {
    let fixture = fixture();
    let view = fixture.published("planner", public("trip")).await;
    *fixture.keys.not_had.lock().unwrap() = Some(KeyProblem::Unavailable);
    let set = SetAccess {
        ask: ask("request_access", &view),
        access: Access::Link,
    };
    assert_eq!(
        fixture.pages.set_access(&caller(), &set).await,
        Err(PageProblem::Unavailable)
    );
    assert!(!fixture.cloud.calls().contains(&Operation::Reach));
    let same = now(&fixture, &view).await;
    assert_eq!((&same.page, &same.record), (&view.page, &view.record));
    fixture.keys.fail(None);
    let after = fixture.pages.set_access(&caller(), &set).await.unwrap();
    assert_eq!(after.page.reach, PageReach::Link);
}

#[tokio::test]
async fn spec_pagepub_024_a_new_link_replaces_the_one_before_and_nothing_else() {
    for fault in LOSSES {
        let mut fixture = fixture();
        let view = fixture.published("planner", Access::Link).await;
        for _ in 0..3 {
            fixture.cloud.next(Operation::ReplaceLink, fault.clone());
        }
        let ask = ask("request_new", &view);
        assert_eq!(
            fixture.pages.replace_link(&caller(), &ask).await,
            Err(PageProblem::Unconfirmed)
        );
        fixture.restart();
        let after = fixture.pages.replace_link(&caller(), &ask).await.unwrap();
        let again = fixture.pages.replace_link(&caller(), &ask).await.unwrap();
        assert_eq!(link(&again), link(&after));
        assert_ne!(link(&after), link(&view));
        assert_eq!(after.page.revision, view.page.revision + 1);
        assert_eq!(after.page.standing, view.page.standing);
        assert_eq!(after.record, view.record);
        let key = |view: &PageView| link(view).split_once('#').unwrap().1.to_owned();
        assert_eq!(key(&after), key(&view));
    }
}

#[tokio::test]
async fn spec_pagepub_024_a_link_seen_before_a_change_is_not_replaced() {
    let fixture = fixture();
    let view = fixture.published("planner", Access::Link).await;
    fixture.cloud.touch(&view.page.page);
    let told = fixture
        .pages
        .replace_link(&caller(), &ask("request_new", &view))
        .await;
    assert!(matches!(told, Err(PageProblem::Stale(_))));
    assert_eq!(link(&now(&fixture, &view).await), link(&view));
}

#[tokio::test]
async fn spec_pagepub_024_a_page_without_a_link_gets_none() {
    let fixture = fixture();
    let view = fixture.published("planner", public("trip")).await;
    assert_eq!(
        fixture
            .pages
            .replace_link(&caller(), &ask("request_new", &view))
            .await,
        Err(PageProblem::InvalidRequest)
    );
    assert!(!fixture.cloud.calls().contains(&Operation::ReplaceLink));
}

#[tokio::test]
async fn spec_pagepub_023_what_people_with_the_link_may_do_is_chosen_as_for_everyone() {
    let fixture = fixture();
    for (artifact, anyone, searchable, is_allowed) in [
        ("plan", Some(AnyoneMay::Edit), false, false),
        ("plan", None, true, false),
        ("plan", Some(AnyoneMay::View), false, true),
        ("planner", Some(AnyoneMay::Edit), false, true),
    ] {
        let request = format!("request_{artifact}_{anyone:?}_{searchable}");
        let mut publish = first(&request, artifact, Access::Link);
        if let Want::First(first) = &mut publish.want {
            first.anyone = anyone;
            first.options.searchable = searchable;
        }
        let told = fixture.pages.publish(&caller(), &publish).await;
        if is_allowed {
            assert_eq!(told.unwrap().live.unwrap().anyone, anyone);
        } else {
            assert_eq!(told, Err(PageProblem::InvalidRequest));
        }
    }
    let view = fixture
        .pages
        .find(&caller(), "plan")
        .await
        .unwrap()
        .unwrap();
    let options = PageOptions {
        copies: false,
        searchable: true,
    };
    let ask = ask("request_options", &view);
    let told = fixture.pages.set_options(&caller(), &ask, &options).await;
    assert_eq!(told, Err(PageProblem::InvalidRequest));
}
