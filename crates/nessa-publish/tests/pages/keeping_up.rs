use std::sync::{Arc, Mutex};

use crate::support::*;
use nessa_cloud_contract::LivePage;
use nessa_publish::{
    application::{Follows, KeptUp, PageView, Session, SetAccess, SharedContent},
    domain::{Access, Page, PageProblem, PageRecord},
};

struct Carries(Mutex<Option<Follows>>);

#[async_trait::async_trait]
impl SharedContent for Carries {
    fn stays(&self, _page: &Page, _live: &LivePage) -> bool {
        false
    }

    fn follows(&self, _page: &str) -> Option<Follows> {
        *self.0.lock().unwrap()
    }

    async fn ready(&self, _record: &PageRecord) -> Result<(), PageProblem> {
        Ok(())
    }

    async fn settle(&self, _session: &Session, _record: &PageRecord) -> Result<(), PageProblem> {
        Ok(())
    }

    fn live_changed(&self, _page: &str) {}
}

struct Followed {
    fixture: Fixture,
    carries: Arc<Carries>,
}

impl Followed {
    async fn page(access: Access) -> (Self, PageView) {
        let mut fixture = fixture();
        let carries = Arc::new(Carries(Mutex::new(Some(Follows::Following))));
        fixture.world.shared = carries.clone();
        fixture.restart();
        let view = fixture.published("plan", access).await;
        (Self { fixture, carries }, view)
    }

    async fn record(&self) -> PageRecord {
        let mut pages = self.fixture.world.ledger.pages(ACCOUNT).await.unwrap();
        assert_eq!(pages.len(), 1);
        pages.remove(0)
    }

    async fn keep_up(&self, newest: u32) -> Result<KeptUp, PageProblem> {
        let record = self.record().await;
        self.fixture.pages.keep_up(&caller(), &record, newest).await
    }

    async fn shown(&self, view: &PageView) -> PageView {
        self.fixture
            .pages
            .page(&caller(), &view.page.page)
            .await
            .unwrap()
    }
}

#[tokio::test]
async fn spec_pagepub_025_a_newer_version_goes_live_and_nobody_gains_or_loses_access() {
    for access in [public("plan"), Access::Private, Access::Link] {
        for carried in [Follows::Following, Follows::Waiting] {
            let (followed, first) = Followed::page(access.clone()).await;
            *followed.carries.0.lock().unwrap() = Some(carried);
            assert_eq!(followed.keep_up(2).await, Ok(KeptUp::Published));
            let after = followed.shown(&first).await;
            assert_eq!(after.artifact_version, Some(2));
            assert_eq!(after.page.reach, first.page.reach);
            assert_eq!(after.page.address, first.page.address);
            assert_eq!(after.page.options, first.page.options);
            assert_eq!(after.follows, Some(carried));
            assert_eq!(followed.keep_up(2).await, Ok(KeptUp::Already));
            assert_eq!(followed.fixture.cloud.switches().len(), 2);
        }
    }
}

#[tokio::test]
async fn spec_pagepub_025_nothing_goes_live_while_the_page_does_not_follow() {
    let (followed, first) = Followed::page(Access::Private).await;
    for not in [None, Some(Follows::Stopped)] {
        *followed.carries.0.lock().unwrap() = not;
        assert_eq!(followed.keep_up(2).await, Ok(KeptUp::NotFollowing));
    }
    *followed.carries.0.lock().unwrap() = Some(Follows::Following);
    followed
        .fixture
        .pages
        .take_down(&caller(), &ask("request_down", &first))
        .await
        .unwrap();
    assert_eq!(followed.keep_up(2).await, Ok(KeptUp::NotFollowing));
    assert_eq!(followed.fixture.cloud.switches().len(), 1);
}

#[tokio::test]
async fn spec_pagepub_025_going_back_to_an_earlier_version_is_left_alone() {
    let (followed, first) = Followed::page(Access::Private).await;
    assert_eq!(followed.keep_up(2).await, Ok(KeptUp::Published));
    let second = followed.shown(&first).await;
    let back = followed
        .fixture
        .pages
        .restore(
            &caller(),
            &ask("request_back", &second),
            &earlier(&live(&first)),
        )
        .await
        .unwrap();
    assert_eq!(back.artifact_version, Some(1));
    assert_eq!(followed.keep_up(2).await, Ok(KeptUp::Already));
    assert_eq!(followed.shown(&first).await.artifact_version, Some(1));
    assert_eq!(followed.keep_up(3).await, Ok(KeptUp::Published));
    assert_eq!(followed.shown(&first).await.artifact_version, Some(3));
}

#[tokio::test]
async fn spec_pagepub_025_a_page_made_private_meanwhile_stays_private() {
    let (followed, first) = Followed::page(public("plan")).await;
    let hidden = followed
        .fixture
        .pages
        .set_access(
            &caller(),
            &SetAccess {
                ask: ask("request_hide", &first),
                access: Access::Private,
            },
        )
        .await
        .unwrap();
    assert_eq!(followed.keep_up(2).await, Ok(KeptUp::Published));
    let after = followed.shown(&first).await;
    assert_eq!(after.artifact_version, Some(2));
    assert_eq!(after.page.reach, hidden.page.reach);
}
