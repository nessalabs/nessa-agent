use std::collections::BTreeMap;

use nessa_cloud_contract::{KeyRef, PrivateIndex, PublicFile, ReleaseContent, StoredFile};
use nessa_cloud_sealing::{
    open_content, seal_content, ArtifactSecret, Entropy, Field, SealingProblem,
};
use nessa_publish_core::content::File;

use zeroize::Zeroizing;

use crate::domain::digest;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Version {
    pub content: ReleaseContent,
    pub bytes: BTreeMap<String, Vec<u8>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part<'a> {
    Index,
    File { path: &'a str },
}

impl<'a> Part<'a> {
    fn fields(self, page: &'a str) -> Vec<Field<'a>> {
        match self {
            Self::Index => vec![Field::Text("page_index"), Field::Text(page)],
            Self::File { path } => vec![
                Field::Text("page_file"),
                Field::Text(page),
                Field::Text(path),
            ],
        }
    }
}

pub fn open_part(
    page: &str,
    key: &KeyRef,
    secret: &ArtifactSecret,
    part: Part<'_>,
    locked: &[u8],
) -> Result<Zeroizing<Vec<u8>>, SealingProblem> {
    open_content(secret, key, &part.fields(page), locked)
}

fn named(file: &File, bytes: &[u8]) -> PublicFile {
    PublicFile {
        digest: digest(bytes),
        bytes: bytes.len() as u64,
        path: file.path.clone(),
        media_type: file.media_type.clone(),
    }
}

pub fn public_version(files: Vec<File>) -> Version {
    let mut bytes = BTreeMap::new();
    let files = files
        .into_iter()
        .map(|file| {
            let named = named(&file, &file.bytes);
            bytes.insert(named.digest.clone(), file.bytes);
            named
        })
        .collect();
    Version {
        content: ReleaseContent::Public { files },
        bytes,
    }
}

pub fn private_version(
    entropy: &dyn Entropy,
    page: &str,
    key: &KeyRef,
    secret: &ArtifactSecret,
    files: &[File],
) -> Result<Version, SealingProblem> {
    let mut bytes = BTreeMap::new();
    let mut listed = Vec::with_capacity(files.len());
    for file in files {
        let what = Part::File { path: &file.path };
        let locked = seal_content(entropy, secret, key, &what.fields(page), &file.bytes)?;
        let named = named(file, &locked);
        bytes.insert(named.digest.clone(), locked);
        listed.push(named);
    }
    let index = serde_json::to_vec(&PrivateIndex { files: listed })
        .map_err(|_| SealingProblem::Malformed)?;
    let fields = Part::Index.fields(page);
    let index = seal_content(entropy, secret, key, &fields, &index)?;
    let name = digest(&index);
    bytes.insert(name.clone(), index);
    let files = bytes
        .iter()
        .map(|(digest, held)| StoredFile {
            digest: digest.clone(),
            bytes: held.len() as u64,
        })
        .collect();
    Ok(Version {
        content: ReleaseContent::Private {
            key: key.clone(),
            index: name,
            files,
        },
        bytes,
    })
}
