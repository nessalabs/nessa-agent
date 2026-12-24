use async_trait::async_trait;
use nessa_agent_ports::agent_execution::sessions::ArtifactSource;
use nessa_artifacts::{application::LibraryPlace, domain::FolderId};
use nessa_contract_work::methods::{
    ArtifactChats, ArtifactChatsError, ArtifactLibrary, ArtifactLibraryError,
};
use nessa_contract_work::{
    limits::{DEFAULT_LIBRARY_PAGE, LIBRARY_PAGE_BYTES, MAX_LIBRARY_PAGE, MAX_LIBRARY_QUERY_CHARS},
    shapes::{
        ArtifactChat, ArtifactChatsParams, ArtifactChatsResult, ArtifactLibraryCursor,
        ArtifactLibraryParams, ArtifactLibraryResult, ArtifactLibraryRow, ArtifactLibrarySort,
        ArtifactReach,
    },
};
use nessa_conversation::application::{
    ArtifactChatRow, ArtifactKind as Kind, LibraryAsk, LibraryCursor, LibraryPage, LibraryReach,
    LibraryRow, LibrarySort,
};
use nessa_conversation::domain::ChannelId;
use nessa_conversation::library_wire::{kind_told, place_told};
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::shapes::{ArtifactActorKind, ArtifactKind};
use nessa_product_values::SharedRefusal;
use nessa_types::app_identity::ExtensionAppId;

use super::refusals::unread;
use super::{artifact, chat, malformed, ArtifactsArea};

#[async_trait]
impl Handle<ArtifactLibrary> for ArtifactsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ArtifactLibraryParams,
    ) -> Result<ArtifactLibraryResult, Refused<ArtifactLibraryError>> {
        let (reader, artifacts) = self.acting(caller, caller.frame()).await?;
        let ask = ask(params).ok_or_else(malformed)?;
        let sort = ask.sort;
        let page = artifacts.library(reader, ask).await.map_err(unread)?;
        fitted(sort, page).map_err(|_| Refused::Shared(SharedRefusal::Unavailable))
    }
}

#[async_trait]
impl Handle<ArtifactChats> for ArtifactsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ArtifactChatsParams,
    ) -> Result<ArtifactChatsResult, Refused<ArtifactChatsError>> {
        let (reader, artifacts) = self.acting(caller, caller.frame()).await?;
        let after = params.cursor.as_deref().map(chat).transpose()?;
        let page = artifacts
            .chats(reader, artifact(&params.artifact_id)?, after)
            .await
            .map_err(unread)?;
        Ok(ArtifactChatsResult {
            artifact_id: params.artifact_id,
            chats: page
                .rows
                .into_iter()
                .map(|ArtifactChatRow { link, made, title }| ArtifactChat {
                    conversation_id: link.conversation.to_string(),
                    title,
                    made,
                    linked_at: link.linked_at_ms,
                })
                .collect(),
            next: page.next.map(|chat| chat.to_string()),
        })
    }
}

fn ask(params: ArtifactLibraryParams) -> Option<LibraryAsk> {
    let sort = match params.sort {
        ArtifactLibrarySort::Newest => LibrarySort::Newest,
        ArtifactLibrarySort::Recent => LibrarySort::Recent,
    };
    let limit = match params.limit {
        Some(limit) => usize::try_from(limit)
            .ok()
            .filter(|limit| (1..=MAX_LIBRARY_PAGE).contains(limit))?,
        None => DEFAULT_LIBRARY_PAGE,
    };
    if params
        .query
        .as_ref()
        .is_some_and(|query| query.chars().count() > MAX_LIBRARY_QUERY_CHARS)
    {
        return None;
    }
    let cursor = match params.cursor {
        Some(cursor) => Some(LibraryCursor {
            incarnation: cursor.incarnation,
            seq: listed(cursor.seq)?,
            at: match cursor.at {
                Some(at) => Some(listed(at)?),
                None => None,
            },
        }),
        None => None,
    };
    Some(LibraryAsk {
        sort,
        cursor,
        limit,
        channel: match params.channel_id {
            Some(channel) => Some(ChannelId::new(&channel).ok()?),
            None => None,
        },
        folder: match params.folder_id {
            Some(id) => Some(FolderId::parse(&id)?),
            None => None,
        },
        reach: params.reach.map(|reach| match reach {
            ArtifactReach::Own => LibraryReach::Own,
            ArtifactReach::Group => LibraryReach::Group,
            ArtifactReach::Share => LibraryReach::Share,
        }),
        kind: params.kind.map(domain_kind),
        app: match params.app {
            Some(app) => Some(ExtensionAppId::new(app).ok()?),
            None => None,
        },
        query: params.query,
    })
}

fn listed(place: u64) -> Option<u64> {
    i64::try_from(place).ok().map(i64::unsigned_abs)
}

fn fitted(sort: LibrarySort, page: LibraryPage) -> serde_json::Result<ArtifactLibraryResult> {
    let count = page.rows.len();
    let mut rows: Vec<(LibraryPlace, ArtifactLibraryRow)> = Vec::with_capacity(count);
    let mut used = 0_usize;
    for row in page.rows {
        let place = row.artifact.at;
        let wire = wire_row(sort, row);
        let bytes = serde_json::to_vec(&wire)?.len() + 1;
        if !rows.is_empty() && used + bytes > LIBRARY_PAGE_BYTES {
            break;
        }
        used += bytes;
        rows.push((place, wire));
    }
    let next = if rows.len() < count {
        rows.last().map(|(place, _)| *place)
    } else {
        page.next
    };
    let next = next.map(|place| ArtifactLibraryCursor {
        incarnation: page.incarnation.clone(),
        seq: place.seq,
        at: match sort {
            LibrarySort::Newest => None,
            LibrarySort::Recent => Some(place.at),
        },
    });
    Ok(ArtifactLibraryResult {
        rows: rows.into_iter().map(|(_, row)| row).collect(),
        next,
        whole: page.whole,
        kinds: page
            .kinds
            .map(|kinds| kinds.into_iter().map(kind_told).collect()),
        apps: page
            .apps
            .map(|apps| apps.iter().map(|app| app.as_str().to_owned()).collect()),
    })
}

fn wire_row(sort: LibrarySort, row: LibraryRow) -> ArtifactLibraryRow {
    ArtifactLibraryRow {
        recent_at: match sort {
            LibrarySort::Newest => None,
            LibrarySort::Recent => Some(row.artifact.at.at),
        },
        conversation_id: row.conversation.map(|chat| chat.to_string()),
        artifact_id: row.artifact.id.to_string(),
        name: row.artifact.name.as_str().to_owned(),
        title: row.artifact.title.map(|title| title.as_str().to_owned()),
        mime_type: row.artifact.file.media_type().as_str().to_owned(),
        kind: kind_told(row.kind),
        size: row.artifact.file.size(),
        version: u64::from(row.artifact.version),
        digest: row.artifact.file.digest().to_string(),
        recorded_at: row.artifact.recorded_at_ms,
        publisher: match row.artifact.source {
            ArtifactSource::Lease { .. } => ArtifactActorKind::Agent,
            ArtifactSource::Person | ArtifactSource::App { .. } => ArtifactActorKind::Person,
        },
        app: row.artifact.source.app().map(|app| app.as_str().to_owned()),
        reach: match row.reach {
            LibraryReach::Own => ArtifactReach::Own,
            LibraryReach::Group => ArtifactReach::Group,
            LibraryReach::Share => ArtifactReach::Share,
        },
        channel_id: row.channel,
        place: row.place.as_ref().map(place_told),
        change: row.artifact.change,
        chat_title: row.title,
        opened_at: row.artifact.opened_at_ms,
    }
}

fn domain_kind(kind: ArtifactKind) -> Kind {
    match kind {
        ArtifactKind::Document => Kind::Document,
        ArtifactKind::Page => Kind::Page,
        ArtifactKind::Dashboard => Kind::Dashboard,
        ArtifactKind::Text => Kind::Text,
        ArtifactKind::Word => Kind::Word,
        ArtifactKind::Spreadsheet => Kind::Spreadsheet,
        ArtifactKind::Slides => Kind::Slides,
        ArtifactKind::Pdf => Kind::Pdf,
        ArtifactKind::Image => Kind::Image,
        ArtifactKind::Video => Kind::Video,
        ArtifactKind::Audio => Kind::Audio,
        ArtifactKind::Code => Kind::Code,
        ArtifactKind::Data => Kind::Data,
        ArtifactKind::Archive => Kind::Archive,
        ArtifactKind::Other => Kind::Other,
    }
}

#[cfg(test)]
#[path = "../../tests/artifacts/library.rs"]
mod tests;
