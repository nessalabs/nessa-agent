use std::collections::BTreeMap;

use nessa_cloud_contract::{ReleaseContent, ReleaseFile};
use nessa_publish_core::content::File;

use crate::domain::digest;

pub(super) struct Version {
    pub(super) content: ReleaseContent,
    pub(super) bytes: BTreeMap<String, Vec<u8>>,
}

pub(super) fn version(files: &[File]) -> Version {
    let mut bytes = BTreeMap::new();
    let files = files
        .iter()
        .map(|file| {
            let digest = digest(&file.bytes);
            bytes.insert(digest.clone(), file.bytes.clone());
            ReleaseFile {
                digest,
                bytes: file.bytes.len() as u64,
                path: file.path.clone(),
                media_type: file.media_type.clone(),
            }
        })
        .collect();
    Version {
        content: ReleaseContent { files },
        bytes,
    }
}
