use nessa_auth_core::Owner;
use nessa_sync::replication::domain::Id;
use sha2::{Digest, Sha256};

const SCHEMA: &str = "nessa.conversation-catalogue.v1";
const STREAM_PREFIX: &str = "conversation-owner:";

pub fn conversation_catalogue_schema() -> Id {
    Id::new(SCHEMA).expect("fixed schema ID")
}

pub fn conversation_catalogue_stream(owner: &Owner) -> Id {
    let mut hash = Sha256::new();
    for part in [
        owner.organization().as_str(),
        owner.subject().kind(),
        owner.subject().id(),
    ] {
        hash.update((part.len() as u64).to_be_bytes());
        hash.update(part.as_bytes());
    }
    Id::new(format!("{STREAM_PREFIX}{:x}", hash.finalize())).expect("digest fits sync ID")
}

pub fn is_conversation_catalogue_stream(stream: &Id) -> bool {
    stream
        .as_str()
        .strip_prefix(STREAM_PREFIX)
        .is_some_and(|digest| {
            digest.len() == 64
                && digest
                    .bytes()
                    .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        })
}

#[cfg(test)]
#[path = "../../tests/catalogue_identity.rs"]
mod tests;
