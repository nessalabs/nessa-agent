use nessa_account_key_core::{trusted_devices, Card, Compared};
use nessa_cloud_contract::{AccountKeyHolder, AccountKeyLock, DeviceIntroduction};
use nessa_cloud_sealing::{
    device_statement, from_text, from_text_32, sign_as_device, signed_by, signing_half, to_text,
    DeviceStatement, SealingProblem, SigningSecret,
};

pub type ComparedDevice = Compared<String, [u8; 32]>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeviceCard {
    pub device: String,
    pub sealing: [u8; 32],
    pub signing: [u8; 32],
}

impl DeviceCard {
    fn statement(&self, account: &str) -> Vec<u8> {
        device_statement(DeviceStatement {
            account,
            device: &self.device,
            sealing: &self.sealing,
            signing: &self.signing,
        })
    }

    #[must_use]
    pub fn compared(&self) -> ComparedDevice {
        Compared {
            device: self.device.clone(),
            signing: self.signing,
        }
    }
}

pub struct Introducer<'a> {
    pub account: &'a str,
    pub device: &'a str,
    pub signing: &'a SigningSecret,
    pub compared: &'a [ComparedDevice],
}

struct Read {
    card: DeviceCard,
    introduced_by: Vec<[u8; 32]>,
}

fn read(
    account: &str,
    lock: &AccountKeyLock,
    signers: &[[u8; 32]],
) -> Result<Option<Read>, SealingProblem> {
    let AccountKeyHolder::Device {
        device,
        sealing,
        signing,
        introductions,
    } = &lock.holder
    else {
        return Ok(None);
    };
    let card = DeviceCard {
        device: device.clone(),
        sealing: from_text_32(sealing)?,
        signing: from_text_32(signing)?,
    };
    let statement = card.statement(account);
    let mut introduced_by = Vec::new();
    for one in introductions {
        let by = from_text_32(&one.by)?;
        if signers.contains(&by)
            && !introduced_by.contains(&by)
            && signed_by(&by, &statement, &from_text(&one.signature)?)
        {
            introduced_by.push(by);
        }
    }
    Ok(Some(Read {
        card,
        introduced_by,
    }))
}

fn signers_in(locks: &[AccountKeyLock]) -> Result<Vec<[u8; 32]>, SealingProblem> {
    locks
        .iter()
        .filter_map(|lock| match &lock.holder {
            AccountKeyHolder::Device { signing, .. } => Some(from_text_32(signing)),
            _ => None,
        })
        .collect()
}

impl Introducer<'_> {
    pub fn introduces(&self, card: &DeviceCard) -> DeviceIntroduction {
        DeviceIntroduction {
            by: to_text(&signing_half(self.signing)),
            signature: to_text(&sign_as_device(self.signing, &card.statement(self.account))),
        }
    }

    pub fn trusts(&self, locks: &[AccountKeyLock]) -> Result<Vec<DeviceCard>, SealingProblem> {
        let mine = signing_half(self.signing);
        let mut signers = signers_in(locks)?;
        signers.push(mine);
        let mut others = Vec::with_capacity(locks.len());
        for lock in locks {
            let found = read(self.account, lock, &signers)?;
            others.extend(found.filter(|one| one.card.device != self.device));
        }
        let cards: Vec<_> = others
            .iter()
            .map(|one| Card {
                device: &one.card.device,
                signing: one.card.signing,
                introduced_by: &one.introduced_by,
            })
            .collect();
        let compared: Vec<_> = self
            .compared
            .iter()
            .map(|one| Compared {
                device: &one.device,
                signing: one.signing,
            })
            .collect();
        let trusted = trusted_devices(&mine, &compared, &cards);
        Ok(others
            .into_iter()
            .zip(trusted)
            .filter(|(_, trusted)| *trusted)
            .map(|(one, _)| one.card)
            .collect())
    }

    pub fn strangers(
        &self,
        locks: &[AccountKeyLock],
        without: &str,
    ) -> Result<Vec<String>, SealingProblem> {
        let named = |lock: &AccountKeyLock| match &lock.holder {
            AccountKeyHolder::Device { device, .. } => Some(device.clone()),
            _ => None,
        };
        let mut locks = locks.to_vec();
        locks.retain(|lock| named(lock).is_none_or(|device| device != without));
        let trusted = self.trusts(&locks)?;
        let names: Vec<_> = locks.iter().filter_map(named).collect();
        let is_trusted = |name: &String| {
            let locks_of_it = names.iter().filter(|one| *one == name).count();
            trusted.iter().filter(|one| one.device == *name).count() == locks_of_it
        };
        let mut strangers = names.clone();
        strangers.retain(|name| name != self.device && !is_trusted(name));
        strangers.sort();
        strangers.dedup();
        Ok(strangers)
    }

    pub fn introduces_all(&self, locks: &mut [AccountKeyLock]) -> Result<(), SealingProblem> {
        let mine = to_text(&signing_half(self.signing));
        let signers: Vec<_> = signers_in(locks)?.iter().map(|one| to_text(one)).collect();
        let known: Vec<_> = self
            .trusts(locks)?
            .into_iter()
            .filter(|card| self.compared.contains(&card.compared()))
            .collect();
        for lock in locks {
            let AccountKeyHolder::Device {
                device,
                sealing,
                signing,
                introductions,
            } = &mut lock.holder
            else {
                continue;
            };
            let mut seen = vec![mine.clone()];
            introductions.retain(|one| {
                let is_new = signers.contains(&one.by) && !seen.contains(&one.by);
                seen.push(one.by.clone());
                is_new
            });
            if *device == self.device {
                signing.clone_from(&mine);
            }
            let card = DeviceCard {
                device: device.clone(),
                sealing: from_text_32(sealing)?,
                signing: from_text_32(signing)?,
            };
            if *device == self.device || known.contains(&card) {
                introductions.push(self.introduces(&card));
            }
        }
        Ok(())
    }
}
