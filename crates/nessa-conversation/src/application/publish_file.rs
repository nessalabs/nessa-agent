use nessa_auth::domain::{OrganizationId, PrincipalId};
use nessa_protocol::conversation::domain::ConversationId;
use nessa_sdk::application::agent_execution::sessions::PublishedFile;
use nessa_sdk::domain::agent_execution::leases::LeaseId;
use nessa_sdk::domain::common::value_objects::{MediaType, Sha256Digest};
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

pub type PublishRecorded = Box<dyn FnOnce() -> Pin<Box<dyn Future<Output = bool> + Send>> + Send>;

pub struct PublishAsk {
    pub organization_id: OrganizationId,
    pub conversation_id: ConversationId,
    pub file: PublishedFile,
    pub principal_id: PrincipalId,
    pub surface_id: String,
    pub action_id: String,
    pub lease: LeaseId,
    pub chunks: Box<dyn FileChunks>,
    pub recorded: PublishRecorded,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PublishKept {
    Held,
    AlreadyHeld,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PublishRefusal {
    Changed,
    Unreadable,
    NotRecorded,
    Busy,
    TimedOut,
    Unavailable,
}

const DASHBOARD: &str = "application/vnd.nessa.dashboard+json";
const DASHBOARD_SUFFIX: &str = ".dashboard.json";
const DOCX: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.document";
const XLSX: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet";
const PPTX: &str = "application/vnd.openxmlformats-officedocument.presentationml.presentation";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ArtifactKind {
    Document,
    Page,
    Dashboard,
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
    pub const ALL: [Self; 15] = [
        Self::Document,
        Self::Page,
        Self::Dashboard,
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
        matches!(self, Self::Document | Self::Page | Self::Dashboard)
    }

    pub fn media_types(self) -> &'static [&'static str] {
        match self {
            Self::Document => &[nessa_artifacts::domain::ANCHORABLE_MEDIA_TYPE],
            Self::Page => &["text/html", "application/xhtml+xml"],
            Self::Dashboard => &[DASHBOARD],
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
        "md" | "markdown" => nessa_artifacts::domain::ANCHORABLE_MEDIA_TYPE,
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
        "mp4" => "video/mp4",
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
    use super::{artifact_kind, media_type_for, ArtifactKind};

    #[test]
    fn spec_library_004_every_published_media_type_has_one_kind() {
        let names = [
            ("plan.md", ArtifactKind::Document),
            ("issues.dashboard.json", ArtifactKind::Dashboard),
            ("Issues.Dashboard.JSON", ArtifactKind::Dashboard),
            ("issues.json", ArtifactKind::Data),
            ("notes.txt", ArtifactKind::Text),
            ("main.rs", ArtifactKind::Text),
            ("letter.docx", ArtifactKind::Word),
            ("site.html", ArtifactKind::Page),
            ("table.csv", ArtifactKind::Spreadsheet),
            ("budget.xlsx", ArtifactKind::Spreadsheet),
            ("deck.pptx", ArtifactKind::Slides),
            ("paper.pdf", ArtifactKind::Pdf),
            ("shot.png", ArtifactKind::Image),
            ("logo.svg", ArtifactKind::Image),
            ("clip.mp4", ArtifactKind::Video),
            ("voice.mp3", ArtifactKind::Audio),
            ("app.js", ArtifactKind::Code),
            ("style.css", ArtifactKind::Code),
            ("data.json", ArtifactKind::Data),
            ("feed.xml", ArtifactKind::Data),
            ("bundle.zip", ArtifactKind::Archive),
            ("blob.bin", ArtifactKind::Other),
        ];
        for (name, kind) in names {
            assert_eq!(artifact_kind(media_type_for(name).as_str()), kind, "{name}");
        }
        assert_eq!(
            artifact_kind("TEXT/HTML; charset=utf-8"),
            ArtifactKind::Page
        );
        assert_eq!(artifact_kind("image/avif"), ArtifactKind::Image);
        let mut listed: Vec<&str> = ArtifactKind::ALL
            .into_iter()
            .flat_map(ArtifactKind::media_types)
            .copied()
            .collect();
        let before = listed.len();
        listed.sort_unstable();
        listed.dedup();
        assert_eq!(listed.len(), before, "a media type is in one kind only");
    }

    #[test]
    fn spec_library_004_chat_kinds_mean_what_the_chat_chip_means() {
        let shared: serde_json::Value =
            serde_json::from_str(include_str!("../../tests/fixtures/artifact-kinds.json")).unwrap();
        let cases = shared["cases"].as_array().unwrap();
        for case in cases {
            let media_type = case["mediaType"].as_str().unwrap();
            let library = case["library"].as_str().unwrap();
            let chip = case["chip"].as_str().unwrap();
            assert_eq!(artifact_kind(media_type).as_str(), library, "{media_type}");
            assert!(chip == "file" || chip == library, "{media_type}");
            assert_eq!(
                chip != "file",
                artifact_kind(media_type).shows_in_chat(),
                "{media_type}"
            );
        }
        for kind in ArtifactKind::ALL
            .into_iter()
            .filter(|kind| kind.shows_in_chat())
        {
            for media_type in kind.media_types() {
                assert!(
                    cases
                        .iter()
                        .any(|case| case["mediaType"] == *media_type
                            && case["chip"] == kind.as_str()),
                    "{media_type}"
                );
            }
        }
    }

    #[test]
    fn a_name_is_published_as_its_kind_and_anything_else_as_bytes() {
        assert_eq!(media_type_for("plan.md").as_str(), "text/markdown");
        assert_eq!(media_type_for("Report.HTML").as_str(), "text/html");
        assert_eq!(media_type_for("shot.png").as_str(), "image/png");
        assert_eq!(media_type_for("main.rs").as_str(), "text/plain");
        assert_eq!(
            media_type_for("data.bin").as_str(),
            "application/octet-stream"
        );
        assert_eq!(
            media_type_for("Makefile").as_str(),
            "application/octet-stream"
        );
    }

    #[test]
    fn spec_publish_003_only_the_published_file_names_its_type() {
        let cases = [
            ("lupin.md", "text/markdown"),
            ("sherlock_holmes_research.md", "text/markdown"),
            ("Brief.MARKDOWN", "text/markdown"),
            ("site.htm", "text/html"),
            ("report", "application/octet-stream"),
            ("Makefile", "application/octet-stream"),
            ("shot.png", "image/png"),
        ];
        for (file, expected) in cases {
            assert_eq!(media_type_for(file).as_str(), expected, "{file}");
        }
    }
}
