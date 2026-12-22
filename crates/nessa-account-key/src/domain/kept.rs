use nessa_account_key_core::{read_record, Joining, LettingIn, Offered, Reading, Seen};
use nessa_cloud_contract::ApprovalShown;
use nessa_cloud_sealing::{
    public_half, signing_half, AccountSecret, ApprovalNonce, Entropy, Halves, SealingProblem,
    SealingSecret, SigningSecret,
};

use super::{ComparedDevice, DeviceCard, Introducer};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Accepted {
    pub seen: Seen,
    pub signature: String,
}

#[derive(Clone, Debug)]
pub struct Held {
    pub secret: AccountSecret,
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
    pub first: Option<AccountSecret>,
    pub newest: Option<Accepted>,
    pub sent_yes: Vec<SentYes>,
    pub joining: Option<KeptJoining>,
    pub letting_in: Vec<KeptLettingIn>,
    pub settled: Option<Settled>,
    pub doubts: u64,
}

impl Kept {
    pub const MOST_LETTING_IN: usize = 8;

    pub fn new(entropy: &dyn Entropy) -> Result<Self, SealingProblem> {
        Ok(Self {
            sealing: SealingSecret::random(entropy)?,
            signing: SigningSecret::random(entropy)?,
            compared: Vec::new(),
            held: None,
            first: None,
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

    pub fn holds(&mut self, mut held: Held) {
        let version = held.accepted.seen.version;
        if let Some(before) = self.held.take() {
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
        self.first = None;
        self.joining = None;
    }

    pub fn shut_out(&mut self, accepted: Accepted) {
        self.newest = Some(accepted);
        self.held = None;
        self.first = None;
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
    pub fn oldest_version_that_counts(&self, newest: u32) -> u32 {
        if self.keys_left() {
            self.settled.map_or(1, |settled| settled.version)
        } else {
            newest
        }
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
