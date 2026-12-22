use nessa_cloud_contract::{CopyFile, CopyFileKind};
use nessa_copies_core::files::{parts_of, MOST_PARTS};
use serde::{Deserialize, Serialize};

pub const OPENED_DETAILS_BYTES: usize = 32_768;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SealedDetails {
    pub change: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chat_title: Option<String>,
    pub files: Vec<CopyFile>,
}

impl SealedDetails {
    pub fn part_ranges(&self) -> Vec<std::ops::Range<usize>> {
        let mut next = 0usize;
        self.files
            .iter()
            .map(|file| {
                let first = next;
                next = next.saturating_add(file.parts as usize);
                first..next
            })
            .collect()
    }

    pub fn is_whole(&self, parts: usize) -> bool {
        parts <= MOST_PARTS as usize
            && self
                .files
                .iter()
                .all(|file| parts_of(file.bytes) == Some(file.parts))
            && self.part_ranges().last().map(|range| range.end) == Some(parts)
            && self.newest().is_some()
    }

    pub fn newest(&self) -> Option<&CopyFile> {
        self.files
            .iter()
            .rfind(|file| file.kind == CopyFileKind::Content)
    }

    pub fn content(&self, version: u32) -> Option<(usize, &CopyFile)> {
        self.files
            .iter()
            .enumerate()
            .find(|(_, file)| file.kind == CopyFileKind::Content && file.version == version)
    }
}
