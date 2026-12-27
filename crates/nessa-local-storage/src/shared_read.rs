use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SharedReadKind {
    File,
    Directory,
}

#[derive(Debug)]
pub struct SharedReadCandidate {
    object: File,
    mode_before: u32,
}

impl SharedReadCandidate {
    pub fn mode_before(&self) -> u32 {
        self.mode_before
    }

    pub fn mode_after(&self) -> u32 {
        self.mode_before & 0o700
    }

    pub fn tighten(self) -> io::Result<()> {
        let mode = self.mode_after();
        platform::tighten(&self.object, mode)
    }
}

pub fn find_shared_read(
    path: &Path,
    kind: SharedReadKind,
) -> io::Result<Option<SharedReadCandidate>> {
    Ok(
        platform::open_shared_read(path, kind)?.map(|(object, mode_before)| SharedReadCandidate {
            object,
            mode_before,
        }),
    )
}
