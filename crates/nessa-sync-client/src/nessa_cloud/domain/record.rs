use super::SeenComputer;
use nessa_cloud_client::{contract::DeviceKind, DeviceCard, DeviceToken};
use nessa_cloud_sealing::{
    public_half, random_id, signing_half, Entropy, SealingProblem, SealingSecret, SigningSecret,
    DEVICE_PREFIX,
};

const MOST_LEAVING: usize = 8;
const CODE_WORKS_MS: u64 = 60_000;

/// Who this phone is signed in as.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CloudAccount {
    /// Nobody.
    SignedOut,
    /// The account with this id.
    SignedIn {
        /// The account's id.
        account: String,
    },
    /// Nobody any more: the service ended the sign-in, and the person has
    /// not read that yet.
    EndedElsewhere {
        /// The id of the account it was for.
        account: String,
    },
}

#[derive(Clone, Debug)]
pub(crate) struct PhoneIdentity {
    pub(crate) device: String,
    pub(crate) signing: SigningSecret,
    pub(crate) sealing: SealingSecret,
}

impl PhoneIdentity {
    pub(crate) fn new(entropy: &dyn Entropy) -> Result<Self, SealingProblem> {
        Ok(Self {
            device: random_id(entropy, DEVICE_PREFIX)?,
            signing: SigningSecret::random(entropy)?,
            sealing: SealingSecret::random(entropy)?,
        })
    }

    pub(crate) fn card(&self, name: String) -> Result<DeviceCard, SealingProblem> {
        Ok(DeviceCard {
            device: self.device.clone(),
            kind: DeviceKind::Phone,
            name,
            signing: signing_half(&self.signing),
            sealing: public_half(&self.sealing)?,
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Replaced {
    No,
    Maybe,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Doubt {
    replaced: Replaced,
    unheard_until_ms: Option<u64>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Standing {
    SignedOut,
    SignedIn {
        token: DeviceToken,
        replaced: Replaced,
    },
    EndedElsewhere {
        account: String,
    },
}

#[derive(Clone, Debug)]
pub(crate) struct PhoneRecord {
    pub(crate) identity: PhoneIdentity,
    pub(crate) standing: Standing,
    pub(crate) unheard_until_ms: Option<u64>,
    pub(crate) leaving: Vec<DeviceToken>,
    pub(crate) seen: Vec<SeenComputer>,
}

impl PhoneRecord {
    pub(crate) fn new(identity: PhoneIdentity) -> Self {
        Self {
            identity,
            standing: Standing::SignedOut,
            unheard_until_ms: None,
            leaving: Vec::new(),
            seen: Vec::new(),
        }
    }

    pub(crate) fn account(&self) -> CloudAccount {
        match &self.standing {
            Standing::SignedOut => CloudAccount::SignedOut,
            Standing::SignedIn { token, .. } => CloudAccount::SignedIn {
                account: token.account().to_owned(),
            },
            Standing::EndedElsewhere { account } => CloudAccount::EndedElsewhere {
                account: account.clone(),
            },
        }
    }

    pub(crate) fn token(&self) -> Option<&DeviceToken> {
        match &self.standing {
            Standing::SignedIn { token, .. } => Some(token),
            Standing::SignedOut | Standing::EndedElsewhere { .. } => None,
        }
    }

    pub(crate) fn signed_in(mut self, token: DeviceToken) -> Self {
        if let Some(earlier) = self.token().cloned() {
            self.leaving.push(earlier);
        }
        self.leaving
            .retain(|leaving| leaving.account() != token.account());
        self.seen.retain(|seen| seen.account == token.account());
        self.standing = Standing::SignedIn {
            token,
            replaced: match self.unheard_until_ms {
                Some(_) => Replaced::Maybe,
                None => Replaced::No,
            },
        };
        self.bounded()
    }

    pub(crate) fn signed_out(mut self) -> Self {
        if let Some(token) = self.token().cloned() {
            self.leaving.push(token);
        }
        self.standing = Standing::SignedOut;
        self.bounded()
    }

    pub(crate) fn doubt(&self, now_ms: u64) -> Doubt {
        Doubt {
            replaced: match self.standing {
                Standing::SignedIn { replaced, .. } => replaced,
                Standing::SignedOut | Standing::EndedElsewhere { .. } => Replaced::No,
            },
            unheard_until_ms: self.unheard_until_ms.filter(|until| now_ms < *until),
        }
    }

    pub(crate) fn finishes(mut self, now_ms: u64) -> Self {
        self.unheard_until_ms = Some(now_ms.saturating_add(CODE_WORKS_MS));
        self.replaced(Replaced::Maybe)
    }

    pub(crate) fn heard(mut self, earlier: Doubt) -> Self {
        self.unheard_until_ms = earlier.unheard_until_ms;
        self.replaced(earlier.replaced)
    }

    fn replaced(mut self, now: Replaced) -> Self {
        if let Standing::SignedIn { replaced, .. } = &mut self.standing {
            *replaced = now;
        }
        self
    }

    pub(crate) fn given_up(mut self, token: DeviceToken) -> Self {
        if self.token().map(DeviceToken::account) == Some(token.account()) {
            self = self.replaced(Replaced::Maybe);
        }
        self.leaving.push(token);
        self.bounded()
    }

    pub(crate) fn left(mut self, sign_in: &str) -> Self {
        self.leaving.retain(|leaving| leaving.sign_in() != sign_in);
        self
    }

    pub(crate) fn refused(mut self, sign_in: &str) -> Self {
        match &self.standing {
            Standing::SignedIn { token, replaced } if token.sign_in() == sign_in => {
                self.standing = match replaced {
                    Replaced::Maybe => Standing::SignedOut,
                    Replaced::No => Standing::EndedElsewhere {
                        account: token.account().to_owned(),
                    },
                };
            }
            _ => {}
        }
        self
    }

    pub(crate) fn renewed(mut self, renewed: DeviceToken) -> Option<Self> {
        match &mut self.standing {
            Standing::SignedIn { token, .. } if token.sign_in() == renewed.sign_in() => {
                *token = renewed;
                Some(self)
            }
            _ => None,
        }
    }

    pub(crate) fn has_seen(mut self, seen: Vec<SeenComputer>) -> Self {
        self.seen = seen;
        self
    }

    fn bounded(mut self) -> Self {
        let too_many = self.leaving.len().saturating_sub(MOST_LEAVING);
        self.leaving.drain(..too_many);
        self
    }
}
