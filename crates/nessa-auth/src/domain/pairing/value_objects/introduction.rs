/// Why a gateway refused an account introduction. The phone may show each
/// cause; none of them says whether the gateway is signed in, or to whom.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum IntroductionRefusal {
    /// The phone's account is not this gateway's account, or this gateway is
    /// not signed in to one.
    NotThisAccount,
    /// The gateway cannot decide now; the phone may try again later.
    Unavailable,
    /// Too many introductions are open, or this phone already has another one.
    Busy,
    /// The owner declined this phone a short while ago.
    RecentlyDeclined,
    /// The introduction itself does not hold together.
    Invalid,
}
