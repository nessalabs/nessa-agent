use nessa_account_key_core::{read_record, Joining, LettingIn, Offered, Reading, Seen};
use nessa_cloud_contract::ApprovalShown;
use nessa_cloud_sealing::{
    public_half, signing_half, ApprovalNonce, Entropy, Halves, SealingProblem, SealingSecret,
    SigningSecret,
};

use super::{CodeHalves, ComparedDevice, DeviceCard, Introducer, OwnKey};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Accepted {
    pub seen: Seen,
    pub signature: String,
}

#[derive(Clone, Debug)]
pub struct Held {
    pub key: OwnKey,
    pub approved: Option<OwnKey>,
    pub accepted: Accepted,
    pub server_access: bool,
    pub devices: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settled {
    pub version: u32,
    pub server_access: bool,
    pub doubts: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answered {
    pub by: String,
    pub signing: [u8; 32],
    pub nonce: [u8; 32],
    pub version: u32,
    pub halves: Halves,
}

#[derive(Clone, Debug)]
pub struct KeptJoining {
    pub request: String,
    pub nonce: ApprovalNonce,
    pub approval: Option<String>,
    pub expires_at_ms: u64,
    pub progress: Joining<Answered>,
}

#[derive(Clone, Debug)]
pub struct KeptLettingIn {
    pub approval: String,
    pub device: String,
    pub expires_at_ms: u64,
    pub counts_until_ms: u64,
    pub over: bool,
    pub answer_request: String,
    pub answer: Answered,
    pub progress: LettingIn<String, ApprovalShown>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SentYes {
    pub approval: String,
    pub device: String,
    pub version: u32,
}

#[derive(Clone, Debug)]
pub struct Kept {
    pub sealing: SealingSecret,
    pub signing: SigningSecret,
    pub compared: Vec<ComparedDevice>,
    pub held: Option<Held>,
    pub firsts: Vec<OwnKey>,
    pub making: Vec<OwnKey>,
    pub newest: Option<Accepted>,
    pub sent_yes: Vec<SentYes>,
    pub joining: Option<KeptJoining>,
    pub letting_in: Vec<KeptLettingIn>,
    pub settled: Option<Settled>,
    pub doubts: u64,
}

impl Held {
    #[must_use]
    pub fn last_approved(&self) -> &OwnKey {
        self.approved.as_ref().unwrap_or(&self.key)
    }
}

fn keep_within(keys: &mut Vec<OwnKey>, key: OwnKey) {
    if keys.len() == Kept::MOST_MAKING {
        keys.remove(0);
    }
    keys.push(key);
}

impl Kept {
    pub const MOST_LETTING_IN: usize = 8;
    pub const MOST_MAKING: usize = 8;

    #[must_use]
    pub fn first_with(&self, code: &CodeHalves) -> Option<&OwnKey> {
        self.firsts.iter().find(|one| one.code == *code)
    }

    pub fn starts_with(&mut self, first: OwnKey) {
        keep_within(&mut self.firsts, first);
    }

    pub fn new(entropy: &dyn Entropy) -> Result<Self, SealingProblem> {
        Ok(Self {
            sealing: SealingSecret::random(entropy)?,
            signing: SigningSecret::random(entropy)?,
            compared: Vec::new(),
            held: None,
            firsts: Vec::new(),
            making: Vec::new(),
            newest: None,
            sent_yes: Vec::new(),
            joining: None,
            letting_in: Vec::new(),
            settled: None,
            doubts: 0,
        })
    }

    pub fn card(&self, device: &str) -> Result<DeviceCard, SealingProblem> {
        Ok(DeviceCard {
            device: device.to_owned(),
            sealing: public_half(&self.sealing)?,
            signing: signing_half(&self.signing),
        })
    }

    #[must_use]
    pub fn introducer<'a>(&'a self, account: &'a str, device: &'a str) -> Introducer<'a> {
        Introducer {
            account,
            device,
            signing: &self.signing,
            compared: &self.compared,
        }
    }

    pub fn compares(&mut self, with: ComparedDevice) {
        self.compared.retain(|one| one.device != with.device);
        self.compared.push(with);
    }

    pub fn makes(&mut self, key: OwnKey) {
        keep_within(&mut self.making, key);
    }

    pub fn holds(&mut self, mut held: Held) {
        let version = held.accepted.seen.version;
        if let Some(before) = self.held.take() {
            let skipped = held.accepted.seen.revision > before.accepted.seen.revision + 1;
            let opens = |version: &u32| held.key.secret_of(*version).is_some();
            let put_back = before.key.unread().filter(opens).min();
            if let (Some(oldest), Some(settled)) = (put_back, &mut self.settled) {
                settled.version = settled.version.min(oldest);
            }
            if skipped || put_back.is_some() || held.server_access != before.server_access {
                self.doubts += 1;
            }
            if before.accepted.seen.version == version {
                let gone = |one: &String| !held.devices.contains(one);
                let gone: Vec<_> = before.devices.into_iter().filter(gone).collect();
                held.devices.extend(gone);
            }
        }
        self.sent_yes.retain(|one| one.version == version);
        self.compared.retain(|one| {
            let mut coming = self.sent_yes.iter();
            held.devices.contains(&one.device) || coming.any(|yes| yes.device == one.device)
        });
        self.newest = Some(held.accepted.clone());
        self.held = Some(held);
        self.firsts.clear();
        self.making.clear();
        self.joining = None;
    }

    pub fn lets_go(&mut self) {
        self.held = None;
        self.firsts.clear();
        self.making.clear();
        for one in &mut self.letting_in {
            one.over = true;
        }
    }

    #[must_use]
    pub fn wants(&self, version: u32, server_access: bool) -> bool {
        self.held.as_ref().is_some_and(|held| {
            held.accepted.seen.version == version && held.server_access == server_access
        })
    }

    #[must_use]
    pub fn keys_left(&self) -> bool {
        self.held.is_some()
            && !self.settled.is_some_and(|settled| {
                settled.doubts == self.doubts && self.wants(settled.version, settled.server_access)
            })
    }

    #[must_use]
    pub fn oldest_version_that_counts(&self, newest: u32, earlier: &[u32]) -> u32 {
        if !self.keys_left() {
            return newest;
        }
        let settled = self.settled.map_or(1, |settled| settled.version);
        if settled == newest {
            return newest;
        }
        let before = earlier.iter().copied().filter(|one| *one <= settled);
        before.max().unwrap_or(1)
    }

    #[must_use]
    pub fn takes(&self, offered: &Accepted) -> bool {
        self.newest.as_ref().is_none_or(|newest| {
            let offered = Offered {
                version: offered.seen.version,
                revision: offered.seen.revision,
                same_public_key: true,
                same_record: offered.signature == newest.signature,
            };
            !matches!(
                read_record(newest.seen, offered),
                Reading::Older | Reading::Refused
            )
        })
    }
}
