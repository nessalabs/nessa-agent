use nessa_account_key_core::{follows_from, Following, Known};
use nessa_cloud_contract::AccountPublicKey;

use super::{line::Line, AccountKeys, KnownPerson, Person};
use crate::domain::{
    still_approved, AccountKeyProblem, Held, KeyServiceProblem, KnownKey, OwnKey, LONGEST_CHAIN_MS,
    MOST_VERSIONS_BEHIND,
};

pub(super) struct TrustedKey {
    pub(super) key: KnownKey,
    pub(super) own: Option<OwnKey>,
}

pub(super) struct Trusted {
    pub(super) newest: TrustedKey,
    pub(super) approved: TrustedKey,
}

pub(super) struct Walk {
    pub(super) following: Following,
    pub(super) passed: Vec<u32>,
    pub(super) ran_out: bool,
}

impl TrustedKey {
    fn of(own: &OwnKey) -> Result<Self, AccountKeyProblem> {
        Ok(Self {
            key: own.known()?,
            own: Some(own.clone()),
        })
    }
}

impl Trusted {
    pub(super) fn alone(own: &OwnKey) -> Result<Self, AccountKeyProblem> {
        Ok(Self {
            newest: TrustedKey::of(own)?,
            approved: TrustedKey::of(own)?,
        })
    }

    pub(super) fn held(held: &Held) -> Result<Self, AccountKeyProblem> {
        Ok(Self {
            newest: TrustedKey::of(&held.key)?,
            approved: TrustedKey::of(held.last_approved())?,
        })
    }

    pub(super) fn known(key: &KnownKey) -> Self {
        let one = || TrustedKey {
            key: key.clone(),
            own: None,
        };
        Self {
            newest: one(),
            approved: one(),
        }
    }

    pub(super) fn earlier_after(&self, passed: &[u32]) -> Option<Vec<u32>> {
        let (from, later) = passed.split_first()?;
        let from = [&self.newest, &self.approved]
            .into_iter()
            .find(|one| one.key.version == *from)?;
        let mut earlier = from.own.as_ref()?.behind().earlier;
        earlier.push(from.key.version);
        earlier.extend(later);
        Some(earlier)
    }
}

impl KnownKey {
    pub(super) fn person(&self) -> Person {
        Person {
            version: self.version,
            halves: self.halves,
        }
    }
}

impl KnownPerson {
    pub(super) fn met(newest: KnownKey) -> Self {
        Self {
            newest,
            approved: None,
        }
    }

    pub(super) fn last_approved(&self) -> &KnownKey {
        self.approved.as_ref().unwrap_or(&self.newest)
    }

    pub(super) fn goes_on_to(&self, next: KnownKey, is_approved: bool) -> Self {
        Self {
            approved: still_approved(self.last_approved(), is_approved),
            newest: next,
        }
    }
}

impl AccountKeys {
    pub(super) async fn walks(
        &self,
        line: &Line,
        newest: &KnownKey,
        approved: &KnownKey,
        to: &AccountPublicKey,
    ) -> Result<Walk, AccountKeyProblem> {
        let started = self.world.clock.now_ms();
        let (mut steps, mut passed, mut at) = (Vec::new(), Vec::new(), to.clone());
        let mut ran_out = false;
        for _ in 0..MOST_VERSIONS_BEHIND {
            if self.world.clock.now_ms().saturating_sub(started) > LONGEST_CHAIN_MS {
                ran_out = true;
                break;
            }
            let Some(version) = at.follows.as_ref().map(|one| one.version) else {
                break;
            };
            let known = [newest, approved]
                .into_iter()
                .find(|one| one.version == version);
            let is_between = version > approved.version && version < at.version;
            let (before, next) = match known {
                Some(known) => (known.clone(), None),
                None if is_between => {
                    let next = line
                        .account_public_key(&to.account, Some(version))
                        .await?
                        .ok_or(KeyServiceProblem::Malformed)?;
                    if next.version != version || next.account != to.account {
                        return Err(KeyServiceProblem::Malformed.into());
                    }
                    (KnownKey::read(&next)?, Some(next))
                }
                None => break,
            };
            steps.push(before.step_to(&at)?);
            passed.insert(0, version);
            match next {
                Some(next) => at = next,
                None => break,
            }
        }
        let known = Known {
            newest: newest.version,
            approved: approved.version,
        };
        Ok(Walk {
            following: follows_from(known, &steps),
            passed,
            ran_out,
        })
    }

    pub(super) async fn walks_in_time(
        &self,
        line: &Line,
        newest: &KnownKey,
        approved: &KnownKey,
        to: &AccountPublicKey,
    ) -> Result<Walk, AccountKeyProblem> {
        let walk = self.walks(line, newest, approved, to).await?;
        if walk.ran_out {
            Err(KeyServiceProblem::Unavailable.into())
        } else {
            Ok(walk)
        }
    }

    pub(super) async fn key_with(
        &self,
        line: &Line,
        newest: &AccountPublicKey,
        named: &Person,
    ) -> Result<Option<(AccountPublicKey, KnownKey)>, AccountKeyProblem> {
        let key = if newest.version == named.version {
            newest.clone()
        } else {
            line.account_public_key(&newest.account, Some(named.version))
                .await?
                .ok_or(KeyServiceProblem::Unavailable)?
        };
        let known = KnownKey::read(&key)?;
        let is_one = key.account == newest.account && known.person() == *named;
        Ok(is_one.then_some((key, known)))
    }
}
