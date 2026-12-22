use super::SealedDetails;
use crate::domain::Place;
use nessa_cloud_contract::{CopyPart, KeyRef};
use nessa_cloud_sealing::{
    digest_bytes, from_text, open_content, seal_content, to_text, ArtifactSecret, Entropy, Field,
    SealingProblem,
};
use nessa_copies_core::files::MOST_DETAILS_BYTES;
use ring::digest::{digest, Context, SHA256};
use zeroize::Zeroizing;

fn part_fields(place: &Place) -> [Field<'_>; 4] {
    [
        Field::Text("copy_part"),
        Field::Text(&place.owner),
        Field::Text(&place.gateway),
        Field::Text(&place.artifact),
    ]
}

fn details_fields<'a>(place: &'a Place, revision: u64, contents: &'a [u8]) -> [Field<'a>; 6] {
    [
        Field::Text("copy_details"),
        Field::Text(&place.owner),
        Field::Text(&place.gateway),
        Field::Text(&place.artifact),
        Field::Number(revision),
        Field::Bytes(contents),
    ]
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub fn digest_of(bytes: &[u8]) -> String {
    format!("sha256:{}", hex(digest(&SHA256, bytes).as_ref()))
}

pub fn contents_digest(parts: &[CopyPart]) -> Result<String, SealingProblem> {
    let mut all = Context::new(&SHA256);
    for part in parts {
        all.update(&digest_bytes(&part.digest)?);
    }
    Ok(format!("sha256:{}", hex(all.finish().as_ref())))
}

pub fn new_id(entropy: &dyn Entropy, prefix: &str) -> Result<String, SealingProblem> {
    let mut bytes = [0u8; 16];
    entropy.fill(&mut bytes)?;
    Ok(format!("{prefix}{}", hex(&bytes)))
}

pub fn seal_part(
    entropy: &dyn Entropy,
    place: &Place,
    key: (&KeyRef, &ArtifactSecret),
    plain: &[u8],
) -> Result<(CopyPart, Vec<u8>), SealingProblem> {
    let sealed = seal_content(entropy, key.1, key.0, &part_fields(place), plain)?;
    let part = CopyPart {
        digest: digest_of(&sealed),
        bytes: sealed.len() as u64,
    };
    Ok((part, sealed))
}

pub fn open_part(
    place: &Place,
    key: (&KeyRef, &ArtifactSecret),
    part: &CopyPart,
    sealed: &[u8],
) -> Result<Zeroizing<Vec<u8>>, SealingProblem> {
    if digest_of(sealed) != part.digest {
        return Err(SealingProblem::CannotOpen);
    }
    open_content(key.1, key.0, &part_fields(place), sealed)
}

pub fn seal_details(
    entropy: &dyn Entropy,
    place: &Place,
    key: (&KeyRef, &ArtifactSecret),
    revision: u64,
    contents: &str,
    details: &SealedDetails,
) -> Result<String, SealingProblem> {
    let plain = serde_json::to_vec(details).map_err(|_| SealingProblem::Malformed)?;
    if plain.len() > MOST_DETAILS_BYTES {
        return Err(SealingProblem::Malformed);
    }
    let contents = digest_bytes(contents)?;
    let fields = details_fields(place, revision, &contents);
    seal_content(entropy, key.1, key.0, &fields, &plain).map(|sealed| to_text(&sealed))
}

pub fn open_details(
    place: &Place,
    key: (&KeyRef, &ArtifactSecret),
    revision: u64,
    contents: &str,
    sealed: &str,
) -> Result<SealedDetails, SealingProblem> {
    let contents = digest_bytes(contents)?;
    let fields = details_fields(place, revision, &contents);
    let plain = open_content(key.1, key.0, &fields, &from_text(sealed)?)?;
    serde_json::from_slice(&plain).map_err(|_| SealingProblem::Malformed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use nessa_cloud_contract::VECTORS;

    struct Given(Vec<u8>);

    impl Entropy for Given {
        fn fill(&self, bytes: &mut [u8]) -> Result<(), SealingProblem> {
            bytes.copy_from_slice(&self.0);
            Ok(())
        }
    }

    #[test]
    fn a_part_is_sealed_as_the_contract_says() {
        let vectors: serde_json::Value = serde_json::from_str(VECTORS).unwrap();
        let mut makes = vectors["keys"]["makes"].as_array().unwrap().iter();
        let vector = makes.find(|one| one["name"] == "a part of a copy").unwrap();
        let input = &vector["input"];
        let text = |value: &serde_json::Value| value.as_str().unwrap().to_owned();
        let secret = from_text(&text(&input["secret"])).unwrap();
        let secret = ArtifactSecret::read(&secret).unwrap();
        let key = KeyRef {
            key: text(&input["key"]),
            version: 1,
        };
        let place = Place {
            owner: text(&input["fields"][1]),
            gateway: text(&input["fields"][2]),
            artifact: text(&input["fields"][3]),
        };
        let nonce = Given(from_text(&text(&input["nonce"])).unwrap());
        let plain = text(&input["plain"]);
        let (part, sealed) = seal_part(&nonce, &place, (&key, &secret), plain.as_bytes()).unwrap();
        assert_eq!(to_text(&sealed), text(&vector["output"]));
        let opened = open_part(&place, (&key, &secret), &part, &sealed).unwrap();
        assert_eq!(opened.as_slice(), plain.as_bytes());
    }
}
