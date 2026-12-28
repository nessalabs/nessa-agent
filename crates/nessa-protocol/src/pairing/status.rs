use crate::tunnel::TunnelSecret;
use nessa_auth_pairing::{
    domain::pairing::AttemptOutcome, domain::pairing::PairingRecord, domain::pairing::TerminalCause,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DevicePairingStatus {
    Pending,
    Unclaimed {
        outcome: AttemptOutcome,
        terminal: Option<TerminalCause>,
    },
    Claimed(Box<PairingRecord>),
    Active {
        record: Box<PairingRecord>,
        access_epoch: u64,
        tunnel_secret: TunnelSecret,
    },
}
