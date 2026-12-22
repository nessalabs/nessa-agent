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

#[derive(Clone, Debug)]
pub struct NextSecret {
    pub version: u32,
    pub secret: AccountSecret,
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
    pub answer_request: String,
    pub answer: Answered,
    pub progress: LettingIn<String, ApprovalShown>,
}

#[derive(Clone, Debug)]
pub struct Kept {
    pub sealing: SealingSecret,
    pub held: Option<Held>,
    pub next: Option<NextSecret>,
    pub joining: Option<KeptJoining>,
    pub letting_in: Vec<KeptLettingIn>,
    pub keys_left: bool,
}

impl Kept {
    pub const MOST_LETTING_IN: usize = 8;

    pub fn new(entropy: &dyn Entropy) -> Result<Self, SealingProblem> {
        Ok(Self {
            sealing: SealingSecret::random(entropy)?,
            held: None,
            next: None,
            joining: None,
            letting_in: Vec::new(),
            keys_left: false,
        })
    }

    pub fn holds(&mut self, held: Held) {
        let new_key = self
            .held
            .as_ref()
            .is_some_and(|before| before.seen.version != held.seen.version);
        self.keys_left |= new_key;
        if self
            .next
            .as_ref()
            .is_some_and(|next| next.version <= held.seen.version)
        {
            self.next = None;
        }
        self.held = Some(held);
    }

    pub fn shut_out(&mut self) {
        self.held = None;
        self.next = None;
        self.letting_in.clear();
        self.keys_left = false;
    }
}
