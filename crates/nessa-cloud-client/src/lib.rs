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
    is_reach_of, request_statement, sign_in_promise, sign_in_statement, AddressProblem, Applied,
    CallError, CallProblem, CloudRequest, DeviceCard, DeviceToken, Method, Patience, ReachClaim,
    RequestId, RequestProblem, ServiceAddress, SignedRequest, Target, TokenProblem,
};
#[cfg(feature = "stand-in")]
pub use infrastructure::stand_in;
#[cfg(feature = "http")]
pub use infrastructure::HttpTransport;
pub use infrastructure::{SeedKey, SystemClock, SystemEntropy};

pub use nessa_cloud_contract as contract;
