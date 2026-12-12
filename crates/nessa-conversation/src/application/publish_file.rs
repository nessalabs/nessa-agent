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

pub trait FolderFiles: Send + Sync {
    fn open<'a>(
        &'a self,
        folder: &'a Path,
        path: &'a str,
    ) -> PublishFuture<'a, FolderFile, FolderFileRefusal>;
    /// The canonical path of the regular file `path` names inside `folder`,
    /// with the refusals [`Self::open`] gives before it reads anything. Two
    /// spellings of one file resolve to the same path.
    fn resolve<'a>(
        &'a self,
        folder: &'a Path,
        path: &'a str,
    ) -> PublishFuture<'a, PathBuf, FolderFileRefusal>;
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
    use super::media_type_for;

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
