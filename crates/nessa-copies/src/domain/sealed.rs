use super::{SealedDetails, OPENED_DETAILS_BYTES};
use nessa_cloud_contract::{CopyPart, KeyRef};
use nessa_cloud_sealing::{
    from_text, open_content, seal_content, to_text, ArtifactSecret, Entropy, Field, SealingProblem,
};
use ring::digest::{digest, Context, SHA256};
use zeroize::Zeroizing;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Place {
    pub owner: String,
    pub gateway: String,
    pub artifact: String,
}

impl Place {
    fn part_fields(&self) -> [Field<'_>; 4] {
        [
            Field::Text("copy_part"),
            Field::Text(&self.owner),
            Field::Text(&self.gateway),
            Field::Text(&self.artifact),
        ]
    }

    fn details_fields<'a>(&'a self, revision: u64, contents: &'a [u8]) -> [Field<'a>; 6] {
        [
            Field::Text("copy_details"),
            Field::Text(&self.owner),
            Field::Text(&self.gateway),
            Field::Text(&self.artifact),
            Field::Number(revision),
            Field::Bytes(contents),
        ]
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn digest_bytes(text: &str) -> Result<[u8; 32], SealingProblem> {
    let digits = text
        .strip_prefix("sha256:")
        .map(str::as_bytes)
        .filter(|digits| digits.len() == 64)
        .ok_or(SealingProblem::Malformed)?;
    let value = |digit: u8| match digit {
        b'0'..=b'9' => Ok(digit - b'0'),
        b'a'..=b'f' => Ok(digit - b'a' + 10),
        _ => Err(SealingProblem::Malformed),
    };
    let mut out = [0u8; 32];
    for (byte, pair) in out.iter_mut().zip(digits.chunks_exact(2)) {
        *byte = value(pair[0])? << 4 | value(pair[1])?;
    }
    Ok(out)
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
    let sealed = seal_content(entropy, key.1, key.0, &place.part_fields(), plain)?;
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
    open_content(key.1, key.0, &place.part_fields(), sealed)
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
    if plain.len() > OPENED_DETAILS_BYTES {
        return Err(SealingProblem::Malformed);
    }
    let contents = digest_bytes(contents)?;
    let fields = place.details_fields(revision, &contents);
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
    let fields = place.details_fields(revision, &contents);
    let plain = open_content(key.1, key.0, &fields, &from_text(sealed)?)?;
    serde_json::from_slice(&plain).map_err(|_| SealingProblem::Malformed)
}
