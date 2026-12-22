use nessa_cloud_sealing::Halves;
use ring::digest::{digest, SHA512};

const ROUNDS: usize = 5200;
const GROUPS: usize = 6;

#[must_use]
pub fn check_code(account: &str, halves: &Halves) -> String {
    let key = [halves.sealing, halves.signing].concat();
    let mut hash = [&[0, 0], key.as_slice(), account.as_bytes()].concat();
    for _ in 0..ROUNDS {
        hash.extend_from_slice(&key);
        hash = digest(&SHA512, &hash).as_ref().to_vec();
    }
    hash.chunks_exact(5)
        .take(GROUPS)
        .map(|five| {
            let number = five
                .iter()
                .fold(0_u64, |number, byte| number << 8 | u64::from(*byte));
            format!("{:05}", number % 100_000)
        })
        .collect::<Vec<_>>()
        .join(" ")
}
