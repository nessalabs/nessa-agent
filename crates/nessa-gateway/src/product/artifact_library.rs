use super::{
    read_access::library_reader,
    socket::{failure, success},
    state::ProductRouteState,
};
use crate::conversation::application::{
    error_code, ArtifactKind as Kind, ConversationError, LibraryAsk, LibraryCursor, LibraryPage,
    LibraryReach, LibraryRow, LibrarySort,
};
use crate::conversation::domain::ChannelId;
use crate::conversation::library_wire::place_told;
use nessa_agent_ports::agent_execution::sessions::ArtifactSource;
use nessa_artifacts::{application::LibraryPlace, domain::FolderId};
use nessa_auth::application::session::AuthenticatedSession;
use nessa_contract_work::{
    limits::{DEFAULT_LIBRARY_PAGE, LIBRARY_PAGE_BYTES, MAX_LIBRARY_PAGE, MAX_LIBRARY_QUERY_CHARS},
    shapes::{
        ArtifactLibraryCursor, ArtifactLibraryParams, ArtifactLibraryResult, ArtifactLibraryRow,
        ArtifactLibrarySort, ArtifactReach,
    },
};
use nessa_product_values::shapes::{ArtifactActorKind, ArtifactKind};
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};
use nessa_types::app_identity::ExtensionAppId;

pub(super) async fn dispatch(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    if let Err(code) = library_reader(state, session).await {
        return failure(&frame.id, code);
    }
    let Some(service) = state.conversation.service.as_ref() else {
        return failure(&frame.id, "conversations_not_configured");
    };
    let Ok(params) = serde_json::from_value::<ArtifactLibraryParams>(frame.params) else {
        return failure(&frame.id, "invalid_request");
    };
    let caller = super::conversation::caller(session, frame.id.clone());
    let answer = match ask(params) {
        Ok(ask) => {
            let sort = ask.sort;
            service
                .artifact_library(&caller, ask)
                .await
                .and_then(|page| fitted(sort, page))
        }
        Err(error) => Err(error),
    };
    match answer {
        Ok(result) => success(&frame.id, &result),
        Err(error) => failure(&frame.id, error_code(&error).as_str()),
    }
}

fn ask(params: ArtifactLibraryParams) -> Result<LibraryAsk, ConversationError> {
    let sort = match params.sort {
        ArtifactLibrarySort::Newest => LibrarySort::Newest,
        ArtifactLibrarySort::Recent => LibrarySort::Recent,
    };
    let limit = match params.limit {
        Some(limit) => usize::try_from(limit)
            .ok()
            .filter(|limit| (1..=MAX_LIBRARY_PAGE).contains(limit))
            .ok_or(ConversationError::InvalidInput)?,
        None => DEFAULT_LIBRARY_PAGE,
    };
    if params
        .query
        .as_ref()
        .is_some_and(|query| query.chars().count() > MAX_LIBRARY_QUERY_CHARS)
    {
        return Err(ConversationError::InvalidInput);
    }
    let cursor = match params.cursor {
        Some(cursor) => Some(LibraryCursor {
            incarnation: cursor.incarnation,
            seq: i64::try_from(cursor.seq)
                .map(i64::unsigned_abs)
                .map_err(|_| ConversationError::InvalidInput)?,
            at: cursor
                .at
                .map(|at| {
                    i64::try_from(at)
                        .map(i64::unsigned_abs)
                        .map_err(|_| ConversationError::InvalidInput)
                })
                .transpose()?,
        }),
        None => None,
    };
    Ok(LibraryAsk {
        sort,
        cursor,
        limit,
        channel: params
            .channel_id
            .map(|channel| ChannelId::new(&channel).map_err(|_| ConversationError::InvalidInput))
            .transpose()?,
        folder: params
            .folder_id
            .map(|id| FolderId::parse(&id).ok_or(ConversationError::InvalidInput))
            .transpose()?,
        reach: params.reach.map(|reach| match reach {
            ArtifactReach::Own => LibraryReach::Own,
            ArtifactReach::Group => LibraryReach::Group,
            ArtifactReach::Share => LibraryReach::Share,
        }),
        kind: params.kind.map(domain_kind),
        app: params
            .app
            .map(|app| ExtensionAppId::new(app).map_err(|_| ConversationError::InvalidInput))
            .transpose()?,
        query: params.query,
    })
}

fn fitted(
    sort: LibrarySort,
    page: LibraryPage,
) -> Result<ArtifactLibraryResult, ConversationError> {
    let count = page.rows.len();
    let mut rows: Vec<(LibraryPlace, ArtifactLibraryRow)> = Vec::with_capacity(count);
    let mut used = 0_usize;
    for row in page.rows {
        let place = row.artifact.at;
        let wire = wire_row(sort, row);
        let bytes = serde_json::to_vec(&wire)
            .map_err(|_| ConversationError::Metadata)?
            .len()
            + 1;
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
            .map(|kinds| kinds.into_iter().map(wire_kind).collect()),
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
        kind: wire_kind(row.kind),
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

pub(super) fn wire_kind(kind: Kind) -> ArtifactKind {
    match kind {
        Kind::Document => ArtifactKind::Document,
        Kind::Page => ArtifactKind::Page,
        Kind::Dashboard => ArtifactKind::Dashboard,
        Kind::Text => ArtifactKind::Text,
        Kind::Word => ArtifactKind::Word,
        Kind::Spreadsheet => ArtifactKind::Spreadsheet,
        Kind::Slides => ArtifactKind::Slides,
        Kind::Pdf => ArtifactKind::Pdf,
        Kind::Image => ArtifactKind::Image,
        Kind::Video => ArtifactKind::Video,
        Kind::Audio => ArtifactKind::Audio,
        Kind::Code => ArtifactKind::Code,
        Kind::Data => ArtifactKind::Data,
        Kind::Archive => ArtifactKind::Archive,
        Kind::Other => ArtifactKind::Other,
    }
}

#[cfg(test)]
#[path = "../../tests/product/artifact_library.rs"]
mod tests;
