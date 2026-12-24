//! A linked device's live read of one conversation.
//!
//! `RetainedCache::read` still copies records into the private cache. This
//! feed does not. It opens `conversation.followView` on a new pinned session
//! to the same gateway and yields the newest view the gateway sent. Dropping
//! the feed drops the socket, which ends the follow. `close` also sends
//! `follows.stop` when the socket is still up.
//!
//! The budget and [`crate::retained::ReadStop`] bound every wait. When either
//! cuts the feed short, the caller follows again. Every follow begins with the
//! whole view, so there is no place to resume from.
use super::{failure, ReadFailure, ReadStop, ReaderAccess, RetainedCache, Stopping};
use crate::read_only_sync::application::device::asks_status;
use crate::read_only_sync::application::{FollowRefusal, GatewayError};
use crate::read_only_sync::infrastructure::gateway::{Session, ViewDelivery};
use nessa_contract_sessions::shapes::ConversationView;
use nessa_product_values::shapes::{ConversationErrorCode, ConversationViewCursor};
use nessa_session_view::domain::ConversationId;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// Why a feed did not deliver. `failure` is how the caller acts on it.
/// `asks_status` is set only when the gateway refused this credential's
/// authority, which is when pinned status is asked again.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FeedError {
    failure: ReadFailure,
    authority: bool,
}
impl FeedError {
    /// How the caller acts on this refusal.
    pub fn failure(self) -> ReadFailure {
        self.failure
    }
    /// The gateway refused this credential, so the caller asks pinned status
    /// again. A conversation this device was not granted does not.
    pub fn asks_status(self) -> bool {
        self.authority
    }
}

/// The view that replaces what the device shows for this conversation.
pub struct FeedView {
    /// How far this view goes. Give it as `shown` when following again.
    pub cursor: ConversationViewCursor,
    /// What `conversation.read` would return for a follower that opens no
    /// agent.
    pub view: Box<ConversationView>,
    /// The gateway is still reading this conversation's history, and sends a
    /// further view without waiting for a change.
    pub more: bool,
}

/// The live `conversation.followView` feed for one conversation. It is not
/// `Send`: the pinned session stays on the thread that opened it. Dropping
/// it drops the socket, which ends the follow at the gateway too.
pub struct ConversationFeed {
    session: Session,
    stop: Arc<ReadStop>,
    ending: Arc<Stopping>,
    over: bool,
}
impl ConversationFeed {
    /// The newest view. One that waited is given before the end that came
    /// after it. Named apart from [`Iterator::next`](std::iter::Iterator::next):
    /// a feed is not an iterator, because a wait can fail.
    ///
    /// # Errors
    ///
    /// `Stopped` when the stop was asked. `Unreachable` when the budget, the
    /// socket or the gateway ended the feed for now, so the caller follows
    /// again. `Refused` when the gateway ended it for good;
    /// [`FeedError::asks_status`] is set only for this credential's authority.
    /// `Protocol` when a frame is outside the session, and for every call
    /// after the feed has ended or been closed.
    pub fn next_view(&mut self) -> Result<FeedView, FeedError> {
        if self.over {
            return Err(FeedError {
                failure: ReadFailure::Protocol,
                authority: false,
            });
        }
        if let Err(error) = self.session.begin() {
            return Err(self.mapped(error));
        }
        let delivery = self.session.wait_view();
        let _ = self.session.finish();
        match delivery {
            Ok(ViewDelivery::View(told)) => Ok(FeedView {
                cursor: told.followed.cursor,
                view: Box::new(told.followed.view),
                more: told.more,
            }),
            Ok(ViewDelivery::Again) => {
                self.over = true;
                Err(FeedError {
                    failure: ReadFailure::Unreachable,
                    authority: false,
                })
            }
            Ok(ViewDelivery::Refused(cause)) => {
                self.over = true;
                Err(self.mapped(cause))
            }
            Err(error) => Err(self.mapped(error)),
        }
    }
    /// Stop this follow. A view that still waits is dropped with it. A socket
    /// that is already gone is success: the gateway ends the follow when the
    /// connection closes. Any refusal is returned and the socket is dropped,
    /// because this feed will not ask again.
    ///
    /// # Errors
    ///
    /// A typed refusal, mapped the same way as [`Self::next_view`].
    /// `forbidden` and `unauthorized` set [`FeedError::asks_status`].
    pub fn close(&mut self) -> Result<(), FeedError> {
        if std::mem::replace(&mut self.over, true) {
            return Ok(());
        }
        let outcome = (|| {
            self.session.begin()?;
            let stopped = self.session.stop_view();
            let _ = self.session.finish();
            stopped
        })();
        self.ending.release();
        match outcome {
            Ok(())
            | Err(
                GatewayError::Busy
                | GatewayError::Transport
                | GatewayError::TimedOut
                | GatewayError::Cancelled
                | GatewayError::Closed(_),
            ) => Ok(()),
            Err(error) => {
                self.session.disconnect();
                Err(self.mapped(error))
            }
        }
    }
    fn mapped(&self, error: GatewayError) -> FeedError {
        classify(&self.ending, &self.stop, error)
    }
}

impl RetainedCache {
    /// Follow `conversation` on a new pinned session until `budget` or
    /// `stop`. `shown` is the cursor of the whole view the caller already
    /// shows. Then unfinished views, which the gateway sends while it reads
    /// the history, and views behind that cursor are held back, so what the
    /// caller shows never goes backwards.
    /// This is the live read beside [`RetainedCache::read`], and it does not
    /// advance a physical checkpoint.
    ///
    /// # Errors
    ///
    /// The same connection failures as a read, and `FollowLimit` when this
    /// connection follows as many things as it may. Why the gateway does not
    /// tell this conversation comes from [`ConversationFeed::next_view`].
    pub fn follow(
        &self,
        access: ReaderAccess<'_>,
        conversation: &ConversationId,
        shown: Option<ConversationViewCursor>,
        stop: &Arc<ReadStop>,
        budget: Duration,
    ) -> Result<ConversationFeed, FeedError> {
        let ending = Arc::new(Stopping::new(
            stop.clone(),
            self.clock.clone(),
            self.clock
                .elapsed_ms()
                .saturating_add(u64::try_from(budget.as_millis()).unwrap_or(u64::MAX)),
        ));
        let offline = Arc::new(AtomicBool::new(false));
        let mut session = match self.open_session(&access, &ending, &offline) {
            Ok(session) => session,
            Err(ReadFailure::Unreachable) if offline.load(Ordering::SeqCst) => {
                return Err(FeedError {
                    failure: ReadFailure::Away,
                    authority: false,
                });
            }
            Err(failure) => {
                return Err(FeedError {
                    failure,
                    authority: failure == ReadFailure::Refused,
                });
            }
        };
        if let Err(error) = session.begin() {
            return Err(classify(&ending, stop, error));
        }
        let opened = session.follow_view(conversation.to_string(), shown);
        let _ = session.finish();
        if let Err(error) = opened {
            return Err(classify(&ending, stop, error));
        }
        Ok(ConversationFeed {
            session,
            stop: stop.clone(),
            ending,
            over: false,
        })
    }
}

fn classify(ending: &Stopping, stop: &ReadStop, error: GatewayError) -> FeedError {
    let mapped = follow_failure(error);
    let failure = if stop.is_stopped() {
        ReadFailure::Stopped
    } else if ending.spent() && mapped == ReadFailure::Stopped {
        ReadFailure::Unreachable
    } else {
        mapped
    };
    FeedError {
        failure,
        authority: asks_status(error) && failure == ReadFailure::Refused,
    }
}

fn follow_failure(error: GatewayError) -> ReadFailure {
    let GatewayError::Follow(refusal) = error else {
        return failure(error);
    };
    match refusal {
        FollowRefusal::Forbidden
        | FollowRefusal::Unauthorized
        | FollowRefusal::Conversation(
            ConversationErrorCode::ConversationNotFound
            | ConversationErrorCode::ConversationDeleted,
        ) => ReadFailure::Refused,
        FollowRefusal::LimitReached => ReadFailure::FollowLimit,
        FollowRefusal::Conversation(ConversationErrorCode::TemporarilyUnavailable) => {
            ReadFailure::Unreachable
        }
        FollowRefusal::TooLarge | FollowRefusal::Conversation(_) => ReadFailure::Protocol,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn conversation(code: ConversationErrorCode) -> GatewayError {
        GatewayError::Follow(FollowRefusal::Conversation(code))
    }

    #[test]
    fn a_refused_follow_says_what_the_caller_does_about_it() {
        let cases = [
            (
                GatewayError::Follow(FollowRefusal::Forbidden),
                ReadFailure::Refused,
                true,
            ),
            (
                GatewayError::Follow(FollowRefusal::Unauthorized),
                ReadFailure::Refused,
                true,
            ),
            (
                conversation(ConversationErrorCode::ConversationNotFound),
                ReadFailure::Refused,
                false,
            ),
            (
                conversation(ConversationErrorCode::ConversationDeleted),
                ReadFailure::Refused,
                false,
            ),
            (
                GatewayError::Follow(FollowRefusal::LimitReached),
                ReadFailure::FollowLimit,
                false,
            ),
            (
                conversation(ConversationErrorCode::TemporarilyUnavailable),
                ReadFailure::Unreachable,
                false,
            ),
            (
                conversation(ConversationErrorCode::InvalidRequest),
                ReadFailure::Protocol,
                false,
            ),
        ];
        for (error, expected, asks) in cases {
            assert_eq!(follow_failure(error), expected, "{error:?}");
            assert_eq!(asks_status(error), asks, "{error:?}");
        }
    }
}
