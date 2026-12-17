//! The provider's record of a comment intent, and what a call with that
//! intent does (docs/state/services/gateway/provider-writes.md, "On the
//! provider's side"). GitHub has no idempotency key for a new comment, so
//! this record is what makes a repeated intent the same action.

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IntentRecord {
    /// Written and flushed before the post. The post may or may not have
    /// reached GitHub.
    Sending,
    /// GitHub answered with this comment's node id.
    Posted { comment: String },
}

/// What a call for one intent does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CommentStep {
    /// No record: write `Sending`, then post.
    Post,
    /// Posted before: answer with the same comment.
    Answer { comment: String },
    /// A post was started and its outcome is not known: never post again.
    Uncertain,
}

impl CommentStep {
    pub fn for_record(record: Option<&IntentRecord>) -> Self {
        match record {
            None => Self::Post,
            Some(IntentRecord::Sending) => Self::Uncertain,
            Some(IntentRecord::Posted { comment }) => Self::Answer {
                comment: comment.clone(),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_intent_never_seen_posts() {
        assert_eq!(CommentStep::for_record(None), CommentStep::Post);
        assert_eq!(
            CommentStep::for_record(Some(&IntentRecord::Sending)),
            CommentStep::Uncertain
        );
        assert_eq!(
            CommentStep::for_record(Some(&IntentRecord::Posted {
                comment: "IC_1".into()
            })),
            CommentStep::Answer {
                comment: "IC_1".into()
            }
        );
    }
}
