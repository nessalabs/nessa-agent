#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod caller;
mod connection;
mod end;
mod enter;
mod feeds;
mod fit;
pub mod follows;
mod handle;
mod lanes;
mod ports;
mod routes;
mod standing;
#[cfg(any(test, feature = "test-support"))]
pub mod testing;

pub use caller::{AdmittedAs, Caller, Connected};
pub use connection::{
    ChangeWatchers, ConnectionGone, ConnectionId, ConnectionIds, Event, OnConnection,
    OnConnections, Opened, PerConnection, Tell, UntilItEnds,
};
pub use end::{End, How};
pub use enter::{Admitted, Request, WayIn};
pub use feeds::{
    Feed, FeedPlace, Feeds, LiveReader, LiveSource, TooManyFeeds, FEEDS_AT_ONCE,
    OPENED_WITHIN as FEED_OPENED_WITHIN, PACKETS_WAITING, TAKEN_WITHIN as PACKET_TAKEN_WITHIN,
};
pub use fit::{fit, page};
pub use follows::{
    none_is_null, not_admitted, FollowAsk, FollowCaller, FollowCheck, FollowGuard, FollowOpeners,
    FollowSource, OpensFollows, ReadyFollow, MOST_EVENT_READERS,
};
pub use handle::{Handle, Refused};
pub use lanes::{LaneFull, LaneSizes, Lanes, Place};
pub use nessa_gateway_frame_core::{happened, Does, Failed, Happened, Said};
pub use nessa_product_values::{Reason, SharedRefusal};
pub use ports::{Allowed, Ends, Gate, NotAdmitted, Refusal, Wire};
pub use routes::Routes;
pub use standing::{AskAgain, Standing};
