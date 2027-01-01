use nessa_agent_domain::common::value_objects::{MediaType, Sha256Digest};
use std::{
    future::Future,
    path::{Path, PathBuf},
    pin::Pin,
};

pub type PublishFuture<'a, T, E> = Pin<Box<dyn Future<Output = Result<T, E>> + Send + 'a>>;

pub trait FileChunks: Send {
    fn next(&mut self) -> PublishFuture<'_, Option<Vec<u8>>, FolderFileRefusal>;
}

pub struct FolderFile {
    pub name: String,
    pub size: u64,
    pub digest: Sha256Digest,
    pub chunks: Box<dyn FileChunks>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FolderFileRefusal {
    NotFound,
    OutsideFolder,
    NotAFile,
    Empty,
    TooLarge,
    Unreadable,
}

impl FolderFileRefusal {
    pub fn code(self) -> &'static str {
        match self {
            Self::NotFound => "not_found",
            Self::OutsideFolder => "outside_folder",
            Self::NotAFile => "not_a_file",
            Self::Empty => "empty",
            Self::TooLarge => "too_large",
            Self::Unreadable => "unreadable",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FolderPath {
    pub real: PathBuf,
    pub inside: String,
}

pub trait FolderFiles: Send + Sync {
    fn open<'a>(
        &'a self,
        folder: &'a Path,
        path: &'a str,
    ) -> PublishFuture<'a, FolderFile, FolderFileRefusal>;
    fn resolve<'a>(
        &'a self,
        folder: &'a Path,
        path: &'a str,
    ) -> PublishFuture<'a, FolderPath, FolderFileRefusal>;
}

pub const MARKDOWN_MEDIA_TYPE: &str = "text/markdown";
const DASHBOARD: &str = "application/vnd.nessa.dashboard+json";
pub const INVESTIGATION_MEDIA_TYPE: &str = "application/vnd.nessa.investigation+json";
pub const INVESTIGATION_SUFFIX: &str = ".investigation.json";
const DASHBOARD_SUFFIX: &str = ".dashboard.json";
const DOCX: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.document";
const XLSX: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet";
const PPTX: &str = "application/vnd.openxmlformats-officedocument.presentationml.presentation";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ArtifactKind {
    Document,
    Page,
    Dashboard,
    Investigation,
    Text,
    Word,
    Spreadsheet,
    Slides,
    Pdf,
    Image,
    Video,
    Audio,
    Code,
    Data,
    Archive,
    Other,
}

impl ArtifactKind {
    pub const ALL: [Self; 16] = [
        Self::Document,
        Self::Page,
        Self::Dashboard,
        Self::Investigation,
        Self::Text,
        Self::Word,
        Self::Spreadsheet,
        Self::Slides,
        Self::Pdf,
        Self::Image,
        Self::Video,
        Self::Audio,
        Self::Code,
        Self::Data,
        Self::Archive,
        Self::Other,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Document => "document",
            Self::Page => "page",
            Self::Dashboard => "dashboard",
            Self::Investigation => "investigation",
            Self::Text => "text",
            Self::Word => "word",
            Self::Spreadsheet => "spreadsheet",
            Self::Slides => "slides",
            Self::Pdf => "pdf",
            Self::Image => "image",
            Self::Video => "video",
            Self::Audio => "audio",
            Self::Code => "code",
            Self::Data => "data",
            Self::Archive => "archive",
            Self::Other => "other",
        }
    }

    pub fn shows_in_chat(self) -> bool {
        matches!(
            self,
            Self::Document | Self::Page | Self::Dashboard | Self::Investigation
        )
    }

    pub fn media_types(self) -> &'static [&'static str] {
        match self {
            Self::Document => &[MARKDOWN_MEDIA_TYPE],
            Self::Page => &["text/html", "application/xhtml+xml"],
            Self::Dashboard => &[DASHBOARD],
            Self::Investigation => &[INVESTIGATION_MEDIA_TYPE],
            Self::Text => &["text/plain"],
            Self::Word => &[DOCX],
            Self::Spreadsheet => &["text/csv", XLSX],
            Self::Slides => &[PPTX],
            Self::Pdf => &["application/pdf"],
            Self::Code => &["text/css", "text/javascript"],
            Self::Data => &["application/json", "application/xml"],
            Self::Archive => &["application/zip"],
            Self::Image | Self::Video | Self::Audio | Self::Other => &[],
        }
    }
}

pub fn artifact_kind(media_type: &str) -> ArtifactKind {
    let essence = media_type
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    if let Some(kind) = ArtifactKind::ALL
        .into_iter()
        .find(|kind| kind.media_types().contains(&essence.as_str()))
    {
        return kind;
    }
    match essence.split_once('/').map(|(top, _)| top) {
        Some("image") => ArtifactKind::Image,
        Some("video") => ArtifactKind::Video,
        Some("audio") => ArtifactKind::Audio,
        _ => ArtifactKind::Other,
    }
}

pub fn media_type_for(name: &str) -> MediaType {
    if name.to_ascii_lowercase().ends_with(DASHBOARD_SUFFIX) {
        return MediaType::parse(DASHBOARD).expect("a well-formed media type");
    }
    let extension = name
        .rsplit_once('.')
        .map(|(_, extension)| extension.to_ascii_lowercase())
        .unwrap_or_default();
    let declared = match extension.as_str() {
        "md" | "markdown" => MARKDOWN_MEDIA_TYPE,
        "txt" | "log" => "text/plain",
        "html" | "htm" => "text/html",
        "css" => "text/css",
        "csv" => "text/csv",
        "js" | "mjs" => "text/javascript",
        "ts" | "tsx" | "rs" | "py" | "go" | "java" | "c" | "h" | "cpp" | "swift" | "sh"
        | "toml" | "yaml" | "yml" | "sql" => "text/plain",
        "json" => "application/json",
        "xml" => "application/xml",
        "pdf" => "application/pdf",
        "zip" => "application/zip",
        "docx" => DOCX,
        "xlsx" => XLSX,
        "pptx" => PPTX,
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "mp4" | "m4v" => "video/mp4",
        "webm" => "video/webm",
        "mov" => "video/quicktime",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        _ => "application/octet-stream",
    };
    MediaType::parse(declared).unwrap_or_else(|_| {
        MediaType::parse("application/octet-stream").expect("a well-formed media type")
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::AppArtifactSave;
    use nessa_auth_core::PrincipalId;
    use nessa_types::app_identity::ExtensionAppId;

    #[test]
    fn spec_investigate_004_an_app_cannot_save_one() {
        let save = |name: &str, media_type: &str| {
            AppArtifactSave {
                app: ExtensionAppId::new("app").unwrap(),
                person: PrincipalId::new("person").unwrap(),
                name: name.to_owned(),
                media_type: media_type.to_owned(),
                content: b"{}".to_vec(),
            }
            .checked()
            .is_ok()
        };
        assert!(save("Why.txt", "text/plain"));
        assert!(!save("Why.txt", INVESTIGATION_MEDIA_TYPE));
        assert!(!save(&format!("Why{INVESTIGATION_SUFFIX}"), "text/plain"));
    }
}
