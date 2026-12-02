//! A review notice: one waiting permission review, named the way the gateway
//! names it. What a notice is lives in `nessa-desktop-notices`.

pub(crate) use nessa_desktop_notices::{Notice as ReviewNotice, NoticeAccess, NoticeId};

/// The notice for one review. Its click opens the review's conversation.
pub(crate) fn review_notice_id(
    conversation: &str,
    execution: &str,
    permission: &str,
) -> Result<NoticeId, nessa_desktop_notices::NoticeRefusal> {
    NoticeId::new(
        "nessa.review",
        &[conversation, execution, permission],
        conversation,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_review_notice_opens_its_conversation() {
        let id = review_notice_id("c1", "e1", "p1").unwrap();
        assert_eq!(id.target(), "c1");
        assert!(id.identifier().starts_with("nessa.review."));
        assert!(review_notice_id("c", "", "p").is_err());
    }
}
