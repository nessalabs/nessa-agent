use std::{
    error::Error,
    fmt::{Display, Formatter, Result as FormatResult},
};

/// Why a Nessa Cloud call on the phone did not happen. Holds no token, no
/// key and no text from the service.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CloudFailure {
    /// What came back does not hold together: a malformed or forged sign-in
    /// answer, an answer for another sign-in, or a directory answer this
    /// client cannot read.
    InvalidAnswer,
    /// The person declined the sign-in, or the directory refused this phone.
    Refused,
    /// No account is kept on this phone, or the directory no longer accepts
    /// its token.
    SignedOut,
    /// The kept token has expired; signing in again finds new gateways.
    Expired,
    /// The directory or the browser's service did not answer.
    Unreachable,
    /// The directory asked this phone to slow down.
    RateLimited,
    /// The keychain could not keep or read the account.
    Store,
    /// The person closed the sign-in sheet without finishing.
    NotFinished,
    /// A sign-out or a newer sign-in replaced this sign-in while it waited.
    Superseded,
    /// The directory cannot answer now; trying later may work.
    Unavailable,
}

impl Display for CloudFailure {
    fn fmt(&self, output: &mut Formatter<'_>) -> FormatResult {
        output.write_str(match self {
            Self::InvalidAnswer => {
                "Nessa Cloud answered with something that does not hold together"
            }
            Self::Refused => "Nessa Cloud refused this phone",
            Self::SignedOut => "this phone is not signed in to Nessa Cloud",
            Self::Expired => "this phone's Nessa Cloud sign-in has expired",
            Self::Unreachable => "Nessa Cloud could not be reached",
            Self::RateLimited => "Nessa Cloud asked this phone to try again later",
            Self::Store => "the Nessa Cloud account could not be kept on this phone",
            Self::NotFinished => "the Nessa Cloud sign-in was not finished",
            Self::Superseded => "a sign-out or a newer sign-in replaced this sign-in",
            Self::Unavailable => "Nessa Cloud cannot answer now",
        })
    }
}

impl Error for CloudFailure {}
