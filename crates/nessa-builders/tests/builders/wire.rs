use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use nessa_builders::application::Pages;
use nessa_builders::domain::PagesProblem;
use nessa_builders::infrastructure::stand_in::Fault;
use nessa_builders::infrastructure::{OneSignIn, WirePages};
use nessa_cloud_client::{Applied, CallError, CallProblem, CloudRequest, SignedCalls};
use nessa_cloud_contract::{InviteRequest, InviteRole, Refusal};

use super::support::{two_builders, BOTH};

struct Scripted(Mutex<Option<Result<Vec<u8>, CallError>>>);

#[async_trait]
impl SignedCalls for Scripted {
    async fn send(&self, _: &CloudRequest) -> Result<Vec<u8>, CallError> {
        self.0.lock().unwrap().take().unwrap()
    }
}

fn answering(answer: Result<Vec<u8>, CallError>) -> WirePages {
    WirePages::of(Ok(OneSignIn {
        account: "account_maya".into(),
        calls: Arc::new(Scripted(Mutex::new(Some(answer)))),
    }))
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
    let forbidden = || {
        CallProblem::Refused(Box::new(Refusal::Forbidden {
            message: String::new(),
        }))
    };
    let new_code = || CallProblem::RefusedWithUnknownCode("something_new".into());
    let soon = CallProblem::SlowDown {
        retry_after: Duration::from_secs(3),
    };
    for (problem, applied, on_read, on_change) in [
        (
            CallProblem::Unavailable,
            Applied::Unknown,
            PagesProblem::Unavailable,
            PagesProblem::Unconfirmed,
        ),
        (
            CallProblem::AnswerNotUnderstood,
            Applied::Unknown,
            PagesProblem::Malformed,
            PagesProblem::Unconfirmed,
        ),
        (
            soon,
            Applied::No,
            PagesProblem::Unavailable,
            PagesProblem::Unavailable,
        ),
        (
            new_code(),
            Applied::No,
            PagesProblem::Refused,
            PagesProblem::Refused,
        ),
        (
            forbidden(),
            Applied::No,
            PagesProblem::Forbidden,
            PagesProblem::Forbidden,
        ),
        (
            forbidden(),
            Applied::Unknown,
            PagesProblem::Forbidden,
            PagesProblem::Unconfirmed,
        ),
        (
            CallProblem::SignInEnded,
            Applied::No,
            PagesProblem::NotConnected,
            PagesProblem::NotConnected,
        ),
        (
            CallProblem::SignInRequired,
            Applied::Unknown,
            PagesProblem::NotConnected,
            PagesProblem::Unconfirmed,
        ),
    ] {
        let answer = Err(CallError::new(problem, applied));
        let read = answering(answer.clone()).page("page_1").await;
        assert_eq!(read.unwrap_err(), on_read);
        let change = answering(answer).invite("page_1", &invite()).await;
        assert_eq!(change.unwrap_err(), on_change);
    }
    let locked = WirePages::of(Err(PagesProblem::Locked))
        .page("page_1")
        .await;
    assert_eq!(locked.unwrap_err(), PagesProblem::Locked);
    let unsafe_name = answering(Ok(Vec::new())).page("..").await;
    assert_eq!(unsafe_name.unwrap_err(), PagesProblem::Refused);
}
