use crate::domain::ShareSubject;
use nessa_auth_pairing::adapters::pairing::verify_visitor_dial;
use nessa_auth_pairing::domain::pairing::DeviceKey;

pub const DIAL_PROOF_DOMAIN: &[u8] = b"nessa-visitor-dial/v1";
const SUBJECT_TAG_PERSON: u8 = 0x01;
const SUBJECT_TAG_TEAM: u8 = 0x02;

fn push_len_prefixed(out: &mut Vec<u8>, bytes: &[u8]) -> Option<()> {
    let len = u16::try_from(bytes.len()).ok()?;
    out.extend_from_slice(&len.to_be_bytes());
    out.extend_from_slice(bytes);
    Some(())
}

pub fn dial_proof_bytes(
    origin: &str,
    nonce: &[u8; 32],
    subject: &ShareSubject,
    offer_revision: u64,
) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(DIAL_PROOF_DOMAIN.len() + 2 + origin.len() + 32 + 64 + 8);
    out.extend_from_slice(DIAL_PROOF_DOMAIN);
    push_len_prefixed(&mut out, origin.as_bytes())?;
    out.extend_from_slice(nonce);
    match subject {
        ShareSubject::Person(person) => {
            out.push(SUBJECT_TAG_PERSON);
            push_len_prefixed(&mut out, person.as_str().as_bytes())?;
        }
        ShareSubject::Team {
            organization,
            group,
        } => {
            out.push(SUBJECT_TAG_TEAM);
            push_len_prefixed(&mut out, organization.as_str().as_bytes())?;
            push_len_prefixed(&mut out, group.as_str().as_bytes())?;
        }
    }
    out.extend_from_slice(&offer_revision.to_be_bytes());
    Some(out)
}

pub fn verify_dial_proof(
    window_key: &DeviceKey,
    origin: &str,
    nonce: &[u8; 32],
    subject: &ShareSubject,
    offer_revision: u64,
    signature: &[u8; 64],
) -> bool {
    let Some(message) = dial_proof_bytes(origin, nonce, subject, offer_revision) else {
        return false;
    };
    verify_visitor_dial(window_key.bytes(), &message, signature)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::PersonId;
    use nessa_auth::{domain::GroupId, domain::OrganizationId};
    use nessa_auth_pairing::adapters::pairing::NativeIdentity;
    use nessa_auth_pairing::application::pairing::PrivateKeyMaterial;
    use zeroize::Zeroizing;

    #[test]
    fn prop_visit009_dial_proof_bound() {
        let key_a =
            NativeIdentity::restore(PrivateKeyMaterial::new(Zeroizing::new([1u8; 32]))).unwrap();
        let key_b =
            NativeIdentity::restore(PrivateKeyMaterial::new(Zeroizing::new([2u8; 32]))).unwrap();
        let origin = "https://org-b.example.com";
        let nonce = [7u8; 32];
        let person = ShareSubject::Person(PersonId::from_bytes([1; 17]));
        let team = ShareSubject::Team {
            organization: OrganizationId::new("org-a").unwrap(),
            group: GroupId::new("eng").unwrap(),
        };

        let msg = dial_proof_bytes(origin, &nonce, &person, 3).unwrap();
        let sig = key_a.sign_visitor_dial(&msg).unwrap();
        assert!(verify_dial_proof(
            &key_a.device_key(),
            origin,
            &nonce,
            &person,
            3,
            &sig
        ));
        assert!(!verify_dial_proof(
            &key_b.device_key(),
            origin,
            &nonce,
            &person,
            3,
            &sig
        ));
        assert!(!verify_dial_proof(
            &key_a.device_key(),
            "https://other.example.com",
            &nonce,
            &person,
            3,
            &sig
        ));
        assert!(!verify_dial_proof(
            &key_a.device_key(),
            origin,
            &[8u8; 32],
            &person,
            3,
            &sig
        ));
        assert!(!verify_dial_proof(
            &key_a.device_key(),
            origin,
            &nonce,
            &team,
            3,
            &sig
        ));
        assert!(!verify_dial_proof(
            &key_a.device_key(),
            origin,
            &nonce,
            &person,
            4,
            &sig
        ));

        let team_msg = dial_proof_bytes(origin, &nonce, &team, 5).unwrap();
        let team_sig = key_a.sign_visitor_dial(&team_msg).unwrap();
        assert!(verify_dial_proof(
            &key_a.device_key(),
            origin,
            &nonce,
            &team,
            5,
            &team_sig
        ));
        assert_ne!(
            dial_proof_bytes("https://a", &nonce, &person, 1),
            dial_proof_bytes("https://a", &nonce, &team, 1)
        );
    }
}
