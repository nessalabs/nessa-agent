use nessa_cloud_contract::{PageKind, ReleaseFile};

use super::BuildersProblem;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MainFile {
    pub path: &'static str,
    pub media_type: &'static str,
    pub extension: &'static str,
}

#[must_use]
pub fn start_file(kind: PageKind) -> MainFile {
    match kind {
        PageKind::App => MainFile {
            path: "index.html",
            media_type: "text/html",
            extension: "html",
        },
        PageKind::Doc => MainFile {
            path: "index.md",
            media_type: "text/markdown",
            extension: "md",
        },
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct NewFile {
    pub name: String,
    pub media_type: &'static str,
    pub digest: String,
    pub bytes: Vec<u8>,
}

pub fn plain_file(
    kind: PageKind,
    files: &[ReleaseFile],
    most_bytes: u64,
) -> Result<&ReleaseFile, BuildersProblem> {
    let [file] = files else {
        return Err(BuildersProblem::NotOneFile);
    };
    if file.path != start_file(kind).path {
        return Err(BuildersProblem::NotOneFile);
    }
    if file.bytes > most_bytes {
        return Err(BuildersProblem::TooLarge);
    }
    Ok(file)
}
