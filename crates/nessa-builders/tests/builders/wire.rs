use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use nessa_builders::application::Pages;
use nessa_builders::domain::PagesProblem;
use nessa_builders::infrastructure::stand_in::Fault;
use nessa_builders::infrastructure::{PagesWire, WireAnswer, WirePages, WireProblem, WireRequest};
use nessa_cloud_contract::{InviteRequest, InviteRole};

use super::support::{two_builders, BOTH};

struct Scripted(Mutex<Option<Result<WireAnswer, WireProblem>>>);

#[async_trait]
impl PagesWire for Scripted {
    async fn account(&self) -> Option<String> {
        None
    }

    async fn send(&self, _: WireRequest) -> Result<WireAnswer, WireProblem> {
        self.0.lock().unwrap().take().unwrap()
    }
}

fn answering(answer: Result<WireAnswer, WireProblem>) -> WirePages {
    WirePages::new(Arc::new(Scripted(Mutex::new(Some(answer)))))
}

fn said(status: u16, body: &str) -> Result<WireAnswer, WireProblem> {
    Ok(WireAnswer {
        status,
        body: body.as_bytes().to_vec(),
    })
}

fn invite() -> InviteRequest {
    InviteRequest {
        request_id: "request_1".into(),
        email: "ravi@example.com".into(),
        role: InviteRole::View,
    }
}

#[tokio::test]
async fn spec_pagebuild_019_same_answers() {
    for via in BOTH {
        let both = two_builders(via).await;
        let page = both.maya.read(&both.page).await;
        assert_eq!(page, both.maya.pages.page(&both.page).await.unwrap());
        let missing = both.maya.cloud.page("page_x").await.unwrap_err();
        assert_eq!(missing, PagesProblem::NotFound);
        let gone = both
            .maya
            .cloud
            .release(&both.page, "release_x")
            .await
            .unwrap_err();
        assert_eq!(gone, PagesProblem::ReleaseGone);
        let expired = both
            .maya
            .cloud
            .members(&both.page, Some("x"))
            .await
            .unwrap_err();
        assert_eq!(expired, PagesProblem::CursorExpired);
    }
}

#[tokio::test]
async fn spec_pagebuild_019_lost_answers() {
    for via in BOTH {
        let both = two_builders(via).await;
        for (fault, on_read, on_change) in [
            (
                Fault::Offline,
                PagesProblem::Unavailable,
                PagesProblem::Unavailable,
            ),
            (
                Fault::AnswerLost,
                PagesProblem::Unavailable,
                PagesProblem::Unconfirmed,
            ),
            (
                Fault::Malformed,
                PagesProblem::Malformed,
                PagesProblem::Unconfirmed,
            ),
            (
                Fault::SignedOut,
                PagesProblem::NotConnected,
                PagesProblem::NotConnected,
            ),
        ] {
            both.dana.pages.fail_next("page", [fault]);
            both.dana.pages.fail_next("invite", [fault]);
            assert_eq!(both.dana.cloud.page(&both.page).await.unwrap_err(), on_read);
            assert_eq!(
                both.dana
                    .cloud
                    .invite(&both.page, &invite())
                    .await
                    .unwrap_err(),
                on_change
            );
        }
        both.dana.cloud.invite(&both.page, &invite()).await.unwrap();
        assert_eq!(both.service.emails(&both.page).len(), 2);
    }
}

#[tokio::test]
async fn spec_pagebuild_019_malformed_answers() {
    let away = r#"{"error":{"code":"temporarily_unavailable","message":""}}"#;
    let slow = r#"{"error":{"code":"slow_down","message":"","retryAfterSeconds":3}}"#;
    let unheard = r#"{"error":{"code":"something_new","message":""}}"#;
    for (answer, on_read, on_change) in [
        (
            said(502, "<html>"),
            PagesProblem::Unavailable,
            PagesProblem::Unconfirmed,
        ),
        (
            said(404, "<html>"),
            PagesProblem::Malformed,
            PagesProblem::Unconfirmed,
        ),
        (
            said(302, ""),
            PagesProblem::Malformed,
            PagesProblem::Unconfirmed,
        ),
        (
            said(503, away),
            PagesProblem::Unavailable,
            PagesProblem::Unconfirmed,
        ),
        (
            said(429, slow),
            PagesProblem::Unavailable,
            PagesProblem::Unavailable,
        ),
        (
            said(409, unheard),
            PagesProblem::Refused,
            PagesProblem::Refused,
        ),
        (
            said(500, unheard),
            PagesProblem::Unavailable,
            PagesProblem::Unconfirmed,
        ),
        (
            Err(WireProblem::TooLarge),
            PagesProblem::Malformed,
            PagesProblem::Unconfirmed,
        ),
    ] {
        let read = answering(answer.clone()).page("page_1").await;
        assert_eq!(read.unwrap_err(), on_read);
        let change = answering(answer).invite("page_1", &invite()).await;
        assert_eq!(change.unwrap_err(), on_change);
    }
    let unsafe_name = answering(said(200, "")).page("../accounts").await;
    assert_eq!(unsafe_name.unwrap_err(), PagesProblem::Refused);
}
