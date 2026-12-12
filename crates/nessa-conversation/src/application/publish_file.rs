use nessa_auth::domain::{OrganizationId, PrincipalId};
use nessa_protocol::conversation::domain::ConversationId;
use nessa_sdk::application::agent_execution::sessions::PublishedFile;
use nessa_sdk::domain::agent_execution::leases::LeaseId;
use nessa_sdk::domain::common::value_objects::{MediaType, Sha256Digest};
use std::{future::Future, path::Path, pin::Pin};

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

pub trait FolderFiles: Send + Sync {
    fn open<'a>(
        &'a self,
        folder: &'a Path,
        path: &'a str,
    ) -> PublishFuture<'a, FolderFile, FolderFileRefusal>;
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

const DOCX: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.document";
const XLSX: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet";
const PPTX: &str = "application/vnd.openxmlformats-officedocument.presentationml.presentation";

/// What kind of file an artifact is, as the Library's Type filter shows it.
/// Derived from the media type through [`artifact_kind`], never stored.
/// `Document` and `Page` mean what the chat's artifact chip means by them
/// (`artifactKindOf` in `src/desktop/workspace/model/artifacts.ts`, held to
/// this table by a test): a Markdown document and an HTML page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ArtifactKind {
    Document,
    Page,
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
    /// Every kind, in the order a filter lists them.
    pub const ALL: [Self; 14] = [
        Self::Document,
        Self::Page,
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

    /// Its wire spelling.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Document => "document",
            Self::Page => "page",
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

    /// The media types [`media_type_for`] gives that are this kind; a
    /// media type no entry names is [`Self::Other`], or by its top-level
    /// type an image, video or audio file.
    pub fn media_types(self) -> &'static [&'static str] {
        match self {
            Self::Document => &[crate::domain::ANCHORABLE_MEDIA_TYPE],
            Self::Page => &["text/html", "application/xhtml+xml"],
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

/// The one table from a media type to the kind the Library shows, beside
/// [`media_type_for`], which gives the media types it reads.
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
    let extension = name
        .rsplit_once('.')
        .map(|(_, extension)| extension.to_ascii_lowercase())
        .unwrap_or_default();
    let declared = match extension.as_str() {
        "md" | "markdown" => crate::domain::ANCHORABLE_MEDIA_TYPE,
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

    /// The chat's artifact chip decides "document" and "page" in
    /// `artifactKindOf`; the Library must mean the same by them.
    #[test]
    fn spec_library_004_document_and_page_mean_what_the_chat_chip_means() {
        let source = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../src/desktop/workspace/model/artifacts.ts"),
        )
        .unwrap();
        let body = source
            .split("export function artifactKindOf(")
            .nth(1)
            .and_then(|rest| rest.split("\n}\n").next())
            .expect("artifactKindOf is in the desktop's artifacts model");
        for kind in [ArtifactKind::Document, ArtifactKind::Page] {
            let line = body
                .lines()
                .find(|line| line.contains(&format!("return \"{}\"", kind.as_str())))
                .unwrap_or_else(|| panic!("artifactKindOf has no {} line", kind.as_str()));
            let mut chip: Vec<&str> = line.split('"').skip(1).step_by(2).collect();
            chip.retain(|text| *text != kind.as_str());
            chip.sort_unstable();
            let mut library = kind.media_types().to_vec();
            library.sort_unstable();
            assert_eq!(chip, library, "{}", kind.as_str());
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
}
