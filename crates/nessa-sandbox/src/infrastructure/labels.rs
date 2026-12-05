//! What a provider writes on an instance so a later call can find it again:
//! the instance key and the spec's labels, as string pairs (Fly machine
//! metadata, the local provider's `instance.json`). One codec for both, so
//! `list_deployment` reads back exactly what `create` wrote.
use std::collections::BTreeMap;

use nessa_deployment::{CellId, DeploymentId, StoreIncarnation};

use crate::domain::{Generation, InstanceKey, SandboxId, SandboxSpec, SecretRef};

pub(crate) const KEY: &str = "nessa_key";
const SANDBOX: &str = "nessa_sandbox";
const STORE: &str = "nessa_store";
const GENERATION: &str = "nessa_generation";
const DEPLOYMENT: &str = "nessa_deployment";
const CELL: &str = "nessa_cell";
const SPEC: &str = "nessa_spec";

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct InstanceLabels {
    pub key: InstanceKey,
    pub deployment: DeploymentId,
    pub cell: CellId,
    pub spec_digest: [u8; 32],
}

impl InstanceLabels {
    pub fn of(key: &InstanceKey, spec: &SandboxSpec) -> Self {
        Self {
            key: key.clone(),
            deployment: spec.labels.deployment.clone(),
            cell: spec.labels.cell.clone(),
            spec_digest: spec.digest(),
        }
    }

    pub fn to_pairs(&self) -> BTreeMap<String, String> {
        BTreeMap::from([
            (KEY.to_owned(), self.key.name()),
            (SANDBOX.to_owned(), self.key.sandbox.to_string()),
            (STORE.to_owned(), self.key.store.to_string()),
            (GENERATION.to_owned(), self.key.generation.to_string()),
            (DEPLOYMENT.to_owned(), self.deployment.as_str().to_owned()),
            (CELL.to_owned(), self.cell.as_str().to_owned()),
            (SPEC.to_owned(), hex(&self.spec_digest)),
        ])
    }

    /// `None` for pairs this codec did not write, or that disagree with the
    /// key name they carry.
    pub fn from_pairs(pairs: &BTreeMap<String, String>) -> Option<Self> {
        let key = InstanceKey {
            sandbox: SandboxId::parse(pairs.get(SANDBOX)?).ok()?,
            store: StoreIncarnation::parse(pairs.get(STORE)?).ok()?,
            generation: Generation::new(pairs.get(GENERATION)?.parse().ok()?).ok()?,
        };
        if pairs.get(KEY)? != &key.name() {
            return None;
        }
        Some(Self {
            key,
            deployment: DeploymentId::new(pairs.get(DEPLOYMENT)?.clone()).ok()?,
            cell: CellId::new(pairs.get(CELL)?.clone()).ok()?,
            spec_digest: unhex32(pairs.get(SPEC)?)?,
        })
    }
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// 64 lower-case hex digits, as `hex` writes them; anything else is `None`.
pub fn unhex32(text: &str) -> Option<[u8; 32]> {
    let digits = text.as_bytes();
    if digits.len() != 64 || digits.iter().any(u8::is_ascii_uppercase) {
        return None;
    }
    let mut bytes = [0u8; 32];
    for (index, pair) in digits.chunks(2).enumerate() {
        let high = (pair[0] as char).to_digit(16)?;
        let low = (pair[1] as char).to_digit(16)?;
        bytes[index] = (high << 4 | low) as u8;
    }
    Some(bytes)
}

/// The one environment-variable name a `SecretRef` takes outside the
/// process that holds its value: a Fly app secret, or the local sandbox
/// host's environment. `NESSA_<scope>__<name>`, upper case; every character
/// other than a lower-case letter or a digit is `_` and its two hex digits,
/// so two references never share a name and `__` appears only as the
/// separator.
pub fn secret_variable_name(secret: &SecretRef) -> String {
    let part = |text: &str| -> String {
        text.chars()
            .map(|character| match character {
                'a'..='z' | '0'..='9' => character.to_ascii_uppercase().to_string(),
                other => {
                    let mut bytes = [0u8; 4];
                    other
                        .encode_utf8(&mut bytes)
                        .bytes()
                        .map(|byte| format!("_{byte:02X}"))
                        .collect()
                }
            })
            .collect()
    };
    format!("NESSA_{}__{}", part(&secret.scope), part(&secret.name))
}

/// A fresh snapshot id for `key`: the key name and 16 random hex digits.
pub(crate) fn snapshot_id(key: &InstanceKey) -> Result<String, crate::application::SandboxError> {
    let mut nonce = [0u8; 8];
    getrandom::fill(&mut nonce).map_err(|error| {
        crate::application::SandboxError::Unavailable(format!("no randomness: {error}"))
    })?;
    Ok(format!("{}-s{}", key.name(), hex(&nonce)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels() -> InstanceLabels {
        InstanceLabels {
            key: InstanceKey {
                sandbox: SandboxId::for_conversation("0b7c2f4e-1a2b-4c3d-8e9f-a0b1c2d3e4f5")
                    .unwrap(),
                store: StoreIncarnation::from_bytes([0x5a; 16]),
                generation: Generation::new(7).unwrap(),
            },
            deployment: DeploymentId::new("acme").unwrap(),
            cell: CellId::new("cell-1").unwrap(),
            spec_digest: [0xc3; 32],
        }
    }

    #[test]
    fn the_pairs_read_back_what_was_written() {
        let labels = labels();
        assert_eq!(InstanceLabels::from_pairs(&labels.to_pairs()), Some(labels));
    }

    #[test]
    fn every_missing_or_altered_pair_is_refused() {
        let pairs = labels().to_pairs();
        for name in pairs.keys() {
            let mut without = pairs.clone();
            without.remove(name);
            assert_eq!(InstanceLabels::from_pairs(&without), None, "without {name}");
            let mut altered = pairs.clone();
            altered.insert(name.clone(), "X".to_owned());
            assert_eq!(InstanceLabels::from_pairs(&altered), None, "altered {name}");
        }
    }

    #[test]
    fn secret_variable_names_never_collide() {
        let names = [
            "a", "A", "a-b", "a_b", "a/b", "a.b", "ab", "a_2Db", "é", "_",
        ];
        let mut seen = std::collections::BTreeMap::new();
        for scope in names {
            for name in names {
                let reference = SecretRef {
                    scope: scope.to_owned(),
                    name: name.to_owned(),
                };
                let variable = secret_variable_name(&reference);
                assert!(
                    variable.bytes().all(|byte| byte.is_ascii_uppercase()
                        || byte.is_ascii_digit()
                        || byte == b'_'),
                    "{variable}"
                );
                if let Some(earlier) = seen.insert(variable.clone(), reference.clone()) {
                    panic!("{earlier:?} and {reference:?} are both {variable}");
                }
            }
        }
        assert_eq!(
            secret_variable_name(&SecretRef {
                scope: "deployment".to_owned(),
                name: "sandbox-bootstrap".to_owned()
            }),
            "NESSA_DEPLOYMENT__SANDBOX_2DBOOTSTRAP"
        );
    }

    #[test]
    fn a_key_name_that_disagrees_with_its_parts_is_refused() {
        let mut pairs = labels().to_pairs();
        pairs.insert(GENERATION.to_owned(), "8".to_owned());
        assert_eq!(InstanceLabels::from_pairs(&pairs), None);
    }
}
