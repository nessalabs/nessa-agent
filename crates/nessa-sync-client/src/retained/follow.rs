//! The follower's choice of which granted conversations to replicate.
//!
//! The rule is local. It does not grant a conversation, and it is not sent
//! to the gateway that owns the chats. A missing rule follows nothing.
use nessa_session_view::domain::ConversationId;

/// Smallest replica a follow rule may keep, in bytes.
pub const FOLLOW_KEEP_MIN: u64 = 1024 * 1024;
/// Largest replica a follow rule may keep, in bytes. The retained cache's
/// own ceiling.
pub const FOLLOW_KEEP_MAX: u64 = 256 * 1024 * 1024;
/// The most conversations one follow rule names. It may name
/// chats that no connection follows live.
pub const FOLLOW_CONVERSATIONS: usize = 256;

/// Why a follow rule was refused before it was stored.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FollowRuleError {
    /// A conversation id was not a canonical UUID, or the same id was named twice.
    Conversation,
    /// More conversations than [`FOLLOW_CONVERSATIONS`].
    TooMany,
    /// `keep_bytes` is outside [`FOLLOW_KEEP_MIN`]..=[`FOLLOW_KEEP_MAX`].
    Keep,
}

/// Which granted conversations one peer's replica holds, and how many bytes
/// that replica may use. Empty conversations follow nothing.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FollowRule {
    conversations: Vec<String>,
    keep_bytes: u64,
}

impl FollowRule {
    /// Follow nothing, keeping the largest replica the cache allows. A stored
    /// rule replaces this; the poller uses this only when the person has not
    /// chosen.
    pub fn none() -> Self {
        Self {
            conversations: Vec::new(),
            keep_bytes: FOLLOW_KEEP_MAX,
        }
    }

    /// `conversations` are the chats to replicate. Duplicates and ids the
    /// conversation owner would refuse are [`FollowRuleError::Conversation`].
    /// The list is stored in id order.
    pub fn new(conversations: Vec<String>, keep_bytes: u64) -> Result<Self, FollowRuleError> {
        if !(FOLLOW_KEEP_MIN..=FOLLOW_KEEP_MAX).contains(&keep_bytes) {
            return Err(FollowRuleError::Keep);
        }
        if conversations.len() > FOLLOW_CONVERSATIONS {
            return Err(FollowRuleError::TooMany);
        }
        let mut conversations = conversations;
        for id in &conversations {
            let parsed = ConversationId::new(id).map_err(|_| FollowRuleError::Conversation)?;
            if parsed.to_string() != *id {
                return Err(FollowRuleError::Conversation);
            }
        }
        conversations.sort();
        if conversations.windows(2).any(|pair| pair[0] == pair[1]) {
            return Err(FollowRuleError::Conversation);
        }
        Ok(Self {
            conversations,
            keep_bytes,
        })
    }

    /// The conversations this rule replicates, in id order.
    pub fn conversations(&self) -> &[String] {
        &self.conversations
    }

    /// How many bytes of the local replica to keep.
    pub fn keep_bytes(&self) -> u64 {
        self.keep_bytes
    }

    /// Whether `id` is one of the conversations this rule replicates.
    pub fn contains(&self, id: &str) -> bool {
        self.conversations
            .binary_search_by(|kept| kept.as_str().cmp(id))
            .is_ok()
    }

    /// Every cached id is one this rule replicates. An id the rule names and
    /// the cache does not hold is still covered: the grant, not the rule,
    /// decides whether it is there.
    pub fn covers<'a>(&self, ids: impl IntoIterator<Item = &'a str>) -> bool {
        ids.into_iter().all(|id| self.contains(id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(byte: u8) -> String {
        format!("00000000-0000-4000-8000-{:012x}", byte)
    }

    #[test]
    fn a_follow_answer_can_include_the_entire_admitted_rule() {
        let ids: Vec<_> = (0..=FOLLOW_CONVERSATIONS)
            .map(|n| format!("00000000-0000-4000-8000-{n:012x}"))
            .collect();
        assert_eq!(
            FollowRule::new(ids[..FOLLOW_CONVERSATIONS].to_vec(), FOLLOW_KEEP_MIN)
                .unwrap()
                .conversations()
                .len(),
            FOLLOW_CONVERSATIONS
        );
        assert_eq!(
            FollowRule::new(ids, FOLLOW_KEEP_MIN).unwrap_err(),
            FollowRuleError::TooMany
        );
    }

    #[test]
    fn a_rule_stores_a_sorted_set_and_refuses_a_wider_keep() {
        let rule = FollowRule::new(vec![id(2), id(1)], FOLLOW_KEEP_MIN).unwrap();
        assert_eq!(rule.conversations(), &[id(1), id(2)]);
        assert!(rule.contains(&id(1)));
        assert!(!rule.contains(&id(3)));
        assert!(rule.covers([id(1).as_str()]));
        assert!(!rule.covers([id(1).as_str(), id(3).as_str()]));
        assert_eq!(
            FollowRule::new(vec![id(1), id(1)], FOLLOW_KEEP_MAX).unwrap_err(),
            FollowRuleError::Conversation
        );
        assert_eq!(
            FollowRule::new(vec!["not-a-uuid".into()], FOLLOW_KEEP_MAX).unwrap_err(),
            FollowRuleError::Conversation
        );
        assert_eq!(
            FollowRule::new(vec![], FOLLOW_KEEP_MIN - 1).unwrap_err(),
            FollowRuleError::Keep
        );
        assert_eq!(
            FollowRule::new(vec![], FOLLOW_KEEP_MAX + 1).unwrap_err(),
            FollowRuleError::Keep
        );
        assert!(FollowRule::none().conversations().is_empty());
        assert!(FollowRule::none().covers(std::iter::empty()));
    }
}
