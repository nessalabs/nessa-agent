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

/// What a phone signed in to the gateway's Nessa Cloud account said about
/// itself, kept with the enrollment it introduced. The introduction verifier
/// checked every field before the record was made; this value only carries
/// them. Approval still names the claimed device key, never `phone_key`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AccountIntroduction {
    device_name: String,
    platform: String,
    phone_key: [u8; 32],
    digest: [u8; 32],
}
impl AccountIntroduction {
    /// Carry verified introduction facts: the phone's name and platform, its
    /// Nessa Cloud key, and the digest of the attestation or statement it showed.
    pub fn new(
        device_name: String,
        platform: String,
        phone_key: [u8; 32],
        digest: [u8; 32],
    ) -> Self {
        Self {
            device_name,
            platform,
            phone_key,
            digest,
        }
    }
    /// The name the phone gave for itself.
    pub fn device_name(&self) -> &str {
        &self.device_name
    }
    /// The phone's platform.
    pub fn platform(&self) -> &str {
        &self.platform
    }
    /// The phone's Nessa Cloud key: the one its phone token names, or the
    /// signing key the account's device list names for it.
    pub fn phone_key(&self) -> &[u8; 32] {
        &self.phone_key
    }
    /// SHA-256 of the phone token the introduction was signed over, or of the
    /// statement a listed phone signed.
    pub fn digest(&self) -> &[u8; 32] {
        &self.digest
    }
}
