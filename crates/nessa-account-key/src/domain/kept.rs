use nessa_account_key_core::{Joining, LettingIn, Seen};
use nessa_cloud_contract::ApprovalShown;
use nessa_cloud_sealing::{
    AccountSecret, ApprovalNonce, Entropy, Halves, SealingProblem, SealingSecret,
};

#[derive(Clone, Debug)]
pub struct Held {
    pub secret: AccountSecret,
    pub seen: Seen,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settled {
    pub seen: Seen,
    pub server_access: bool,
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
    pub answer_request: String,
    pub answer: Answered,
    pub progress: LettingIn<String, ApprovalShown>,
}

#[derive(Clone, Debug)]
pub struct Kept {
    pub sealing: SealingSecret,
    pub held: Option<Held>,
    pub first: Option<AccountSecret>,
    pub newest: Option<Seen>,
    pub joining: Option<KeptJoining>,
    pub letting_in: Vec<KeptLettingIn>,
    pub settled: Option<Settled>,
}

impl Kept {
    pub const MOST_LETTING_IN: usize = 8;

    pub fn new(entropy: &dyn Entropy) -> Result<Self, SealingProblem> {
        Ok(Self {
            sealing: SealingSecret::random(entropy)?,
            held: None,
            first: None,
            newest: None,
            joining: None,
            letting_in: Vec::new(),
            settled: None,
        })
    }

    pub fn holds(&mut self, held: Held) {
        self.newest = Some(held.seen);
        self.held = Some(held);
        self.first = None;
        self.joining = None;
    }

    pub fn shut_out(&mut self, seen: Seen) {
        self.newest = Some(seen);
        self.held = None;
        self.first = None;
        self.settled = None;
        for one in &mut self.letting_in {
            one.over = true;
        }
    }

    #[must_use]
    pub fn keys_left(&self) -> bool {
        self.held
            .as_ref()
            .is_some_and(|held| self.settled.map(|settled| settled.seen) != Some(held.seen))
    }

    #[must_use]
    pub fn went_past(&self, offered: Seen) -> bool {
        self.newest.is_some_and(|newest| {
            offered.version < newest.version || offered.revision < newest.revision
        })
    }
}
