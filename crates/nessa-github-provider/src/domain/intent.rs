#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IntentRecord {
    Sending,
    Posted { comment: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CommentStep {
    Post,
    Answer { comment: String },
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
