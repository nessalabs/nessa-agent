use nessa_account_key_core::{read_record, Joining, LettingIn, Offered, Reading, Seen};
use nessa_cloud_contract::ApprovalShown;
use nessa_cloud_sealing::{
    AccountSecret, ApprovalNonce, Entropy, Halves, SealingProblem, SealingSecret,
};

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
    pub sent: bool,
    pub answer_request: String,
    pub answer: Answered,
    pub progress: LettingIn<String, ApprovalShown>,
}

#[derive(Clone, Debug)]
pub struct Kept {
    pub sealing: SealingSecret,
    pub held: Option<Held>,
    pub first: Option<AccountSecret>,
    pub newest: Option<Accepted>,
    pub sent_after: Option<u64>,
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
            held: None,
            first: None,
            newest: None,
            sent_after: None,
            joining: None,
            letting_in: Vec::new(),
            settled: None,
            doubts: 0,
        })
    }

    pub fn holds(&mut self, held: Held) {
        self.newest = Some(held.accepted.clone());
        self.held = Some(held);
        self.first = None;
        self.joining = None;
    }

    pub fn shut_out(&mut self, accepted: Accepted) {
        self.newest = Some(accepted);
        self.held = None;
        self.first = None;
        self.settled = None;
        for one in &mut self.letting_in {
            one.over = true;
        }
    }

    #[must_use]
    pub fn keys_left(&self) -> bool {
        self.held.as_ref().is_some_and(|held| {
            self.settled
                != Some(Settled {
                    version: held.accepted.seen.version,
                    server_access: held.server_access,
                    doubts: self.doubts,
                })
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
