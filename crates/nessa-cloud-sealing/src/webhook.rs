use zeroize::Zeroizing;

use crate::{
    bound,
    locks::{lock, unlock},
    Entropy, Field, SealingProblem, SealingSecret,
};

const WEBHOOK_LOCK: &[u8] = b"nessa-webhook/v1";
const LENGTH_BYTES: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WebhookLock<'a> {
    pub account: &'a str,
    pub device: &'a str,
    pub hook: &'a str,
    pub webhook: &'a str,
    pub received_at_ms: u64,
}

impl WebhookLock<'_> {
    fn additional(&self) -> Vec<u8> {
        bound(&[
            Field::Text("webhook"),
            Field::Text(self.account),
            Field::Text(self.device),
            Field::Text(self.hook),
            Field::Text(self.webhook),
            Field::Number(self.received_at_ms),
        ])
    }
}

pub fn padded_length(length: usize) -> usize {
    let Some(exponent) = length.checked_ilog2().filter(|&exponent| exponent > 0) else {
        return length;
    };
    let kept = exponent.ilog2() + 1;
    let step = 1usize << exponent.saturating_sub(kept);
    length.checked_next_multiple_of(step).unwrap_or(length)
}

fn padded(content: &[u8]) -> Zeroizing<Vec<u8>> {
    let used = LENGTH_BYTES + content.len();
    let mut all = Zeroizing::new(Vec::with_capacity(padded_length(used)));
    all.extend_from_slice(&(content.len() as u64).to_be_bytes());
    all.extend_from_slice(content);
    all.resize(padded_length(used), 0);
    all
}

fn unpadded(padded: &[u8]) -> Option<&[u8]> {
    let (length, rest) = padded.split_first_chunk::<LENGTH_BYTES>()?;
    let length = usize::try_from(u64::from_be_bytes(*length)).ok()?;
    let (content, zeros) = rest.split_at_checked(length)?;
    let fits = padded_length(LENGTH_BYTES + length) == padded.len();
    (fits && zeros.iter().all(|&byte| byte == 0)).then_some(content)
}

pub fn lock_webhook(
    entropy: &dyn Entropy,
    content: &[u8],
    lock_for: WebhookLock<'_>,
    sealing: &[u8; 32],
) -> Result<String, SealingProblem> {
    lock(
        entropy,
        WEBHOOK_LOCK,
        &padded(content),
        sealing,
        &lock_for.additional(),
    )
}

pub fn open_webhook(
    with: &SealingSecret,
    lock_for: WebhookLock<'_>,
    locked: &str,
) -> Result<Zeroizing<Vec<u8>>, SealingProblem> {
    let plain = unlock(with, WEBHOOK_LOCK, &lock_for.additional(), locked)?;
    unpadded(&plain)
        .map(|content| Zeroizing::new(content.to_vec()))
        .ok_or(SealingProblem::Malformed)
}

#[cfg(test)]
mod tests {
    use super::{padded, padded_length, unpadded};

    #[test]
    fn every_length_comes_back_and_hides_at_most_an_eighth() {
        for length in 0..5_000 {
            let content = vec![7; length];
            let all = padded(&content);
            assert_eq!(unpadded(&all), Some(content.as_slice()));
            assert_eq!(padded_length(all.len()), all.len());
            assert!((all.len() - length - 8) * 8 <= length + 8, "{length}");
        }
    }

    #[test]
    fn padding_that_was_not_made_here_is_refused() {
        let good = padded(&[7; 100]);
        let changed = |change: &dyn Fn(&mut Vec<u8>)| {
            let mut all = good.to_vec();
            change(&mut all);
            unpadded(&all).is_none()
        };
        assert!(changed(&|all| all.push(0)));
        assert!(changed(&|all| all.truncate(108)));
        assert!(changed(&|all| all[111] = 1));
        assert!(changed(&|all| all[0] = 255));
        assert!(changed(&|all| all[7] = 99));
        assert!(changed(&|all| all.truncate(7)));
        assert!(changed(&|all| all[..8].fill(255)));
    }
}
