//! What a turn shows in a chat that shows only what its agent posts.
//!
//! A place is how many events the turn had when something happened in it. A
//! message the person wrote and a post at the same place have no order
//! between them, so such a post does not answer the message.

/// What the chat's history says of one turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PostedTurn {
    /// The turn ended, however it did.
    pub ended: bool,
    /// The person's own message started it, or it goes on with one that did.
    pub by_person: bool,
    /// Where the last message the person wrote into it went in.
    pub wrote_at: Option<usize>,
    /// Where its last post was made.
    pub posted_at: Option<usize>,
}

/// What a turn shows beside its posts, a failure and what the person wrote,
/// which always show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TurnShows {
    /// That the agent is working.
    Working,
    /// What the agent said last: the person wrote, and no post came after.
    Reply,
    /// Nothing more.
    Posts,
}

impl PostedTurn {
    /// What this turn shows.
    pub const fn shows(self) -> TurnShows {
        if !self.ended {
            return TurnShows::Working;
        }
        let answered = match (self.posted_at, self.wrote_at) {
            (Some(posted), Some(wrote)) => posted > wrote,
            (Some(_), None) => true,
            (None, _) => false,
        };
        if (self.by_person || self.wrote_at.is_some()) && !answered {
            TurnShows::Reply
        } else {
            TurnShows::Posts
        }
    }
}
