pub(crate) use nessa_desktop_notices::{Notice as ReviewNotice, NoticeAccess, NoticeId};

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
