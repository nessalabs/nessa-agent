use nessa_cloud_contract::{CopyDetails, CopyFile, CopyFileKind};
use nessa_copies_core::files::{parts_of, MOST_PARTS};

pub trait FilesOf {
    fn part_ranges(&self) -> Vec<std::ops::Range<usize>>;

    fn is_whole(&self, parts: usize) -> bool;

    fn newest(&self) -> Option<&CopyFile>;

    fn content(&self, version: u32) -> Option<(usize, &CopyFile)>;
}

impl FilesOf for CopyDetails {
    fn part_ranges(&self) -> Vec<std::ops::Range<usize>> {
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

    fn is_whole(&self, parts: usize) -> bool {
        parts <= MOST_PARTS as usize
            && self
                .files
                .iter()
                .all(|file| parts_of(file.bytes) == Some(file.parts))
            && self.part_ranges().last().map(|range| range.end) == Some(parts)
            && self.newest().is_some()
    }

    fn newest(&self) -> Option<&CopyFile> {
        self.files
            .iter()
            .rfind(|file| file.kind == CopyFileKind::Content)
    }

    fn content(&self, version: u32) -> Option<(usize, &CopyFile)> {
        self.files
            .iter()
            .enumerate()
            .find(|(_, file)| file.kind == CopyFileKind::Content && file.version == version)
    }
}
