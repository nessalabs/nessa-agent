use nessa_auth::domain::PrincipalId;

use super::read_answer;
use crate::application::app_reviews::{ReviewAnswerer, ReviewEnd};
use crate::application::{McpAppWithdrawal, ReadReviewAnswer};

fn answerer(principal: &str, owner: bool) -> ReviewAnswerer {
    ReviewAnswerer {
        principal_id: PrincipalId::new(principal).unwrap(),
        surface_id: "surface".into(),
        request_id: "answer".into(),
        owner,
    }
}

#[test]
fn spec_bread_005_card_answers_keep_who_answered_and_why_it_ended() {
    match read_answer(ReviewEnd::AllowedForApp(answerer("peer", false))) {
        ReadReviewAnswer::AllowSite { by } => {
            assert_eq!(by.by.principal_id(), "peer");
            assert!(!by.owner, "a peer's always is passed on as a peer's");
        }
        other => panic!("always became {other:?}"),
    }
    assert!(matches!(
        read_answer(ReviewEnd::Allowed(answerer("owner", true))),
        ReadReviewAnswer::Allow { by } if by.owner
    ));
    assert!(matches!(
        read_answer(ReviewEnd::Denied(answerer("owner", true))),
        ReadReviewAnswer::Deny { .. }
    ));
    assert_eq!(
        read_answer(ReviewEnd::Expired),
        ReadReviewAnswer::Ended { cause: "expired" }
    );
    assert_eq!(
        read_answer(ReviewEnd::Withdrawn {
            cause: McpAppWithdrawal::RequestCancelled,
            by: None
        }),
        ReadReviewAnswer::Ended { cause: "withdrawn" }
    );
}
