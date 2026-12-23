#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod application;
mod domain;
mod infrastructure;

pub use application::{
    Arrival, Clock, CloudClient, CloudClientBuilder, DeviceKey, Entropy, FinishSignInError,
    KeyUnavailable, NewSignIn, NotKept, Outgoing, PendingSignIn, SetupError, SignIn, SignInCode,
    SignInPageProblem, SignedInClient, Transport, Undelivered,
};
pub use domain::{
    is_reach_of, AddressProblem, Applied, CallError, CallProblem, CloudRequest, DeviceCard,
    DeviceToken, Method, NotARequestId, Patience, ReachClaim, RequestId, RequestProblem,
    ServiceAddress, Target, TokenProblem,
};
#[cfg(feature = "stand-in")]
pub use infrastructure::stand_in;
#[cfg(feature = "http")]
pub use infrastructure::{HttpLimits, HttpTransport};
pub use infrastructure::{SeedKey, SystemClock, SystemEntropy};

pub use nessa_cloud_contract as contract;
