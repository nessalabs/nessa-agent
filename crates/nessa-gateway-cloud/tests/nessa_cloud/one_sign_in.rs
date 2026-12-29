use std::sync::Arc;

use axum::{routing::get, Router};
use nessa_builders::domain::PagesProblem;
use nessa_publish::{application::AccountProblem, domain::ServiceProblem};

use crate::nessa_cloud::{
    builders::BuildersGate,
    publish::{Opened, PublishingAccounts},
    seat::{knows_accounts, Seat},
};

struct Pages {
    seat: Seat,
    accounts: PublishingAccounts,
}

impl Pages {
    async fn of(person: &str) -> Self {
        let page = Router::new().route("/_api/v1/pages/page_1", get(|| async { "{}" }));
        let seat = Seat::at(knows_accounts().merge(page));
        seat.signs_in(person).await;
        Self {
            accounts: PublishingAccounts::new(seat.accounts(), Arc::new(BuildersGate::default())),
            seat,
        }
    }

    fn asked_by(&self) -> Vec<String> {
        let sent = self.seat.service.sent().into_iter();
        sent.filter(|asked| asked.target.contains("/pages/"))
            .map(|asked| asked.account)
            .collect()
    }
}

async fn asks(request: &Opened) -> (Option<PagesProblem>, Option<ServiceProblem>) {
    let service = request.session.as_ref().ok().unwrap();
    (
        request.pages.page("page_1").await.err(),
        service.pages.read_page("page_1").await.err(),
    )
}

#[tokio::test]
async fn spec_pagebuild_024_one_request_never_works_for_two_sign_ins() {
    let pages = Pages::of("user_maya").await;
    let request = pages.accounts.open().await;
    let who = |request: &Opened| request.session.as_ref().ok().unwrap().account.id.clone();
    assert_eq!(request.pages.account().await.as_deref(), Some("user_maya"));
    assert_eq!(who(&request), "user_maya");
    asks(&request).await;
    assert_eq!(pages.asked_by(), ["user_maya"; 2]);

    pages.seat.signed_in.ends().await;
    let not_sent = (
        Some(PagesProblem::NotConnected),
        Some(ServiceProblem::NotSent),
    );
    assert_eq!(asks(&request).await, not_sent, "while signing out");
    pages.seat.signs_in("user_ravi").await;
    assert_eq!(
        asks(&request).await,
        not_sent,
        "after somebody else signed in"
    );
    assert_eq!(pages.asked_by().len(), 2);

    let next = pages.accounts.open().await;
    assert_eq!(next.pages.account().await.as_deref(), Some("user_ravi"));
    assert_eq!(who(&next), "user_ravi");
    asks(&next).await;
    assert_eq!(pages.asked_by()[2..], ["user_ravi"; 2]);
}

#[tokio::test]
async fn spec_pagebuild_024_nobody_signed_in_opens_nothing() {
    let pages = Pages::of("user_maya").await;
    pages.seat.signed_in.ends().await;
    let request = pages.accounts.open().await;
    assert_eq!(request.session.err(), Some(AccountProblem::NotConnected));
    assert_eq!(request.pages.account().await, None);
    assert_eq!(
        request.pages.page("page_1").await.err(),
        Some(PagesProblem::NotConnected)
    );
    assert!(pages.asked_by().is_empty());
}
