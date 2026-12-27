use nessa_cloud_contract::{ContentsDigest, KeyRef, NewParcel, ParcelWay};
use ring::digest::{Context, SHA256};
use zeroize::Zeroizing;

use crate::{
    bound, from_text, lock_artifact_key, open_artifact_key, open_content, seal_content,
    text::{digest_bytes, digest_text, hash_text},
    to_text, ArtifactKeyLock, ArtifactSecret, Entropy, Field, SealingProblem, SealingSecret,
};

const FIRST: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParcelPlace<'a> {
    pub invitation: &'a str,
    pub way: ParcelWay,
    pub from: &'a str,
    pub to: &'a str,
}

impl<'a> ParcelPlace<'a> {
    pub fn sender(&self) -> &'a str {
        match self.way {
            ParcelWay::Out => self.from,
            ParcelWay::Back => self.to,
        }
    }

    pub fn receiver(&self) -> &'a str {
        match self.way {
            ParcelWay::Out => self.to,
            ParcelWay::Back => self.from,
        }
    }

    fn way(&self) -> &'static str {
        match self.way {
            ParcelWay::Out => "out",
            ParcelWay::Back => "back",
        }
    }

    fn fields(&self, what: &'static str) -> [Field<'a>; 3] {
        [
            Field::Text(what),
            Field::Text(self.invitation),
            Field::Text(self.way()),
        ]
    }

    fn lock<'b>(&'b self, key: &'b KeyRef, locked_for: u32) -> ArtifactKeyLock<'b> {
        ArtifactKeyLock {
            key,
            owner: self.sender(),
            account: self.receiver(),
            account_key_version: locked_for,
        }
    }
}

fn key_ref(key: &str) -> KeyRef {
    KeyRef {
        key: key.to_owned(),
        version: FIRST,
    }
}

pub fn lock_parcel_key(
    entropy: &dyn Entropy,
    secret: &ArtifactSecret,
    place: ParcelPlace<'_>,
    key: &str,
    locked_for: u32,
    sealing: &[u8; 32],
) -> Result<String, SealingProblem> {
    let key = key_ref(key);
    lock_artifact_key(entropy, secret, place.lock(&key, locked_for), sealing)
}

pub fn open_parcel_key(
    with: &SealingSecret,
    place: ParcelPlace<'_>,
    key: &str,
    locked_for: u32,
    locked: &str,
) -> Result<ArtifactSecret, SealingProblem> {
    open_artifact_key(with, place.lock(&key_ref(key), locked_for), locked)
}

pub fn seal_parcel_label(
    entropy: &dyn Entropy,
    secret: &ArtifactSecret,
    place: ParcelPlace<'_>,
    key: &str,
    label: &[u8],
) -> Result<String, SealingProblem> {
    let fields = place.fields("parcel_label");
    seal_content(entropy, secret, &key_ref(key), &fields, label).map(|sealed| to_text(&sealed))
}

pub fn open_parcel_label(
    secret: &ArtifactSecret,
    place: ParcelPlace<'_>,
    key: &str,
    label: &str,
) -> Result<Zeroizing<Vec<u8>>, SealingProblem> {
    let fields = place.fields("parcel_label");
    open_content(secret, &key_ref(key), &fields, &from_text(label)?)
}

pub fn seal_parcel_part(
    entropy: &dyn Entropy,
    secret: &ArtifactSecret,
    place: ParcelPlace<'_>,
    key: &str,
    plain: &[u8],
) -> Result<Vec<u8>, SealingProblem> {
    let fields = place.fields("parcel_part");
    seal_content(entropy, secret, &key_ref(key), &fields, plain)
}

pub fn open_parcel_part(
    secret: &ArtifactSecret,
    place: ParcelPlace<'_>,
    key: &str,
    digest: &str,
    sealed: &[u8],
) -> Result<Zeroizing<Vec<u8>>, SealingProblem> {
    if digest_text(sealed) != digest {
        return Err(SealingProblem::CannotOpen);
    }
    let fields = place.fields("parcel_part");
    open_content(secret, &key_ref(key), &fields, sealed)
}

pub fn parcel_part_digest(sealed: &[u8]) -> String {
    digest_text(sealed)
}

pub fn parcel_contents<'a>(
    parts: impl IntoIterator<Item = &'a str>,
) -> Result<ContentsDigest, SealingProblem> {
    let mut all = Context::new(&SHA256);
    for part in parts {
        all.update(&digest_bytes(part)?);
    }
    Ok(hash_text(all.finish().as_ref()))
}

pub fn parcel_statement(
    place: ParcelPlace<'_>,
    parcel: &NewParcel,
) -> Result<Vec<u8>, SealingProblem> {
    let contents = parcel_contents(parcel.parts.iter().map(|part| part.digest.as_str()))?;
    Ok(bound(&[
        Field::Text("nessa-parcel/v1"),
        Field::Text(place.invitation),
        Field::Text(place.way()),
        Field::Text(place.sender()),
        Field::Text(place.receiver()),
        Field::Text(&parcel.key),
        Field::Number(parcel.locked_for.into()),
        Field::Bytes(&from_text(&parcel.locked)?),
        Field::Bytes(&from_text(&parcel.label)?),
        Field::Number(parcel.signed_with.into()),
        Field::Bytes(&digest_bytes(&contents)?),
    ]))
}
