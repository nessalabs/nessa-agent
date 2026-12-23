//! Where channels are kept (`channels.sqlite3`, `channels.sql`) and how a
//! folder is checked before agents may work in it.
use crate::application::{
    ChannelFolders, ChannelStore, ConversationError, ConversationFuture, FolderRefusal,
    OwnerTransfer, PinnedStart, PlaceWrite, ReplyStyleStore,
};
use crate::domain::{
    Channel, ChannelDefaults, ChannelFolder, ChannelId, ChannelName, ChannelNotes, ChannelParts,
    ChannelPath, ChannelPlace, ChannelResources, ChannelTwin, DefaultCoordinator, PlaceBox,
    ReplyStyle, RoleStyles, StyleRole, StyleText, TwinOf,
};
use nessa_auth::application::owner_moves::OwnerMoving;
use nessa_auth::domain::{OrganizationId, Owner, OwnerRef, PrincipalId};
use nessa_conversation_core::ConversationId;
use nessa_local_database::{
    rusqlite::{params, Connection, OptionalExtension, Row},
    OpenError, Schema,
};
use nessa_session_view::domain::{ConversationApprovalMode, ConversationModelId};
use nessa_types::agents::AgentId;
use std::io::Read;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
};

const DEFINITION: &str = include_str!("channels.sql");

/// The channels schema. An older file is not upgraded: the conversations
/// folder starts again (`store_reset`).
pub(crate) fn schema() -> Result<Schema, OpenError> {
    Schema::new(DEFINITION)
}
const WRITTEN_COLUMNS: &str = "channel, organization_id, owner_kind, owner_id, request_id, name, folder, folder_made, agent, model, mode, notes, resources, created_at, coordinator_placement, thread_placement, coordinator_on, twin_of, made_for";
const COLUMNS: &str = "channel, organization_id, owner_kind, owner_id, request_id, name, folder, \
                       folder_made, agent, model, mode, notes, resources, created_at, coordinator_placement, thread_placement, coordinator_on, \
                       (SELECT coordinator FROM channel_coordinator_replacements WHERE channel = channels.channel ORDER BY generation DESC LIMIT 1), twin_of, made_for";

/// Channels and their conversations, in one private SQLite file.
pub struct LocalChannelStore {
    connection: Arc<Mutex<Connection>>,
}

impl LocalChannelStore {
    /// Open the database at `path`, in a private directory owned by this OS
    /// user, creating it when absent.
    pub fn open(path: &Path) -> Result<Self, OpenError> {
        let connection = nessa_local_database::open(path, &schema()?)?;
        Ok(Self {
            connection: Arc::new(Mutex::new(connection)),
        })
    }

    fn run<T: Send + 'static>(
        &self,
        work: impl FnOnce(&mut Connection) -> Result<T, ConversationError> + Send + 'static,
    ) -> ConversationFuture<'_, T> {
        let connection = self.connection.clone();
        Box::pin(async move {
            nessa_telemetry::blocking(move || {
                let mut connection = connection.lock().unwrap_or_else(PoisonError::into_inner);
                work(&mut connection)
            })
            .await
            .map_err(|_| ConversationError::Metadata)?
        })
    }
}

/// A group that owns a channel is not deleted: the channel must move first.
impl nessa_auth::application::group_admin::GroupResources for LocalChannelStore {
    fn keeps(
        &self,
        owner: &Owner,
    ) -> Result<Option<nessa_auth::domain::GroupRefusal>, nessa_auth::application::ports::AccessError>
    {
        let connection = self
            .connection
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        connection
            .query_row(
                &format!("SELECT EXISTS (SELECT 1 FROM channels WHERE {OWNED_BY})"),
                params![
                    owner.organization().as_str(),
                    owner.subject().kind(),
                    owner.subject().id()
                ],
                |row| row.get::<_, bool>(0),
            )
            .map(|owns| owns.then_some(nessa_auth::domain::GroupRefusal::OwnsResources))
            .map_err(|error| {
                failed(error);
                nessa_auth::application::ports::AccessError::Unavailable
            })
    }
}

fn failed(error: nessa_local_database::rusqlite::Error) -> ConversationError {
    tracing::warn!(%error, "the channel store did not answer");
    ConversationError::Metadata
}

fn unreadable(channel: &str) -> ConversationError {
    tracing::warn!(channel_id = channel, "a stored channel does not read back");
    ConversationError::Metadata
}

/// A row as it is stored, before it is read back into a channel.
type Stored = (
    String,
    String,
    String,
    String,
    String,
    String,
    String,
    bool,
    String,
    String,
    String,
    String,
    String,
    i64,
    String,
    String,
    bool,
    Option<String>,
    Option<String>,
    Option<String>,
);

fn stored(row: &Row<'_>) -> nessa_local_database::rusqlite::Result<Stored> {
    Ok((
        row.get(0)?,
        row.get(1)?,
        row.get(2)?,
        row.get(3)?,
        row.get(4)?,
        row.get(5)?,
        row.get(6)?,
        row.get(7)?,
        row.get(8)?,
        row.get(9)?,
        row.get(10)?,
        row.get(11)?,
        row.get(12)?,
        row.get(13)?,
        row.get(14)?,
        row.get(15)?,
        row.get(16)?,
        row.get(17)?,
        row.get(18)?,
        row.get(19)?,
    ))
}

fn channel(row: Stored) -> Result<Channel, ConversationError> {
    let (
        id,
        organization,
        owner_kind,
        owner,
        request_id,
        name,
        folder,
        made,
        agent,
        model,
        mode,
        notes,
        resources,
        created_at,
        _coordinator_placement,
        _thread_placement,
        coordinator_on,
        coordinator,
        twin_of,
        made_for,
    ) = row;
    let invalid = || unreadable(&id);
    let path = |text: String| ChannelPath::new(PathBuf::from(text)).map_err(|_| invalid());
    let resources: Vec<String> = serde_json::from_str(&resources).map_err(|_| invalid())?;
    let channel = Channel::new(
        ChannelId::new(&id).map_err(|_| invalid())?,
        Owner::new(
            OrganizationId::new(organization).map_err(|_| invalid())?,
            OwnerRef::parse(&owner_kind, &owner).ok_or_else(invalid)?,
        ),
        ChannelParts {
            name: ChannelName::new(&name).map_err(|_| invalid())?,
            folder: ChannelFolder {
                path: path(folder)?,
                made,
            },
            defaults: ChannelDefaults {
                agent: AgentId::parse(&agent).ok_or_else(invalid)?,
                model: ConversationModelId::new(model).map_err(|_| invalid())?,
                mode: ConversationApprovalMode::parse(&mode).ok_or_else(invalid)?,
            },
            notes: ChannelNotes::new(&notes).map_err(|_| invalid())?,
            resources: ChannelResources::new(
                resources.into_iter().map(path).collect::<Result<_, _>>()?,
            )
            .map_err(|_| invalid())?,
        },
        request_id,
        u64::try_from(created_at).map_err(|_| invalid())?,
    )
    .map_err(|_| invalid())?
    .with_coordinator_on(coordinator_on)
    .with_twin_of(
        twin_of
            .map(|text| twin_of_read(&text))
            .transpose()
            .map_err(|_| invalid())?,
    )
    .made_for(
        made_for
            .map(|text| PrincipalId::new(text).map_err(|_| invalid()))
            .transpose()?,
    );
    match coordinator {
        Some(id) => Ok(channel.with_coordinator(ConversationId::new(&id).map_err(|_| invalid())?)),
        None => Ok(channel),
    }
}

fn twin_of_text(twin_of: &TwinOf) -> String {
    let mut kept =
        serde_json::json!({ "gateway": twin_of.gateway(), "channel": twin_of.channel().as_str() });
    if let Some(coordinator) = twin_of.coordinator() {
        kept["coordinator"] = serde_json::Value::String(coordinator.to_string());
    }
    kept.to_string()
}

fn twin_of_read(text: &str) -> Result<TwinOf, ()> {
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Kept {
        gateway: String,
        channel: String,
        #[serde(default)]
        coordinator: Option<String>,
    }
    let kept: Kept = serde_json::from_str(text).map_err(|_| ())?;
    let coordinator = kept
        .coordinator
        .map(|id| ConversationId::new(&id).map_err(|_| ()))
        .transpose()?;
    Ok(TwinOf::new(
        &kept.gateway,
        ChannelId::new(&kept.channel).map_err(|_| ())?,
    )
    .map_err(|_| ())?
    .sharing(coordinator))
}

fn twins_text(place: &ChannelPlace) -> String {
    serde_json::Value::Array(
        place
            .twins()
            .iter()
            .map(|twin| {
                serde_json::json!({ "box": twin.box_id().as_str(), "channel": twin.channel().as_str() })
            })
            .collect(),
    )
    .to_string()
}

fn place_read(
    channel: &str,
    version: i64,
    home: Option<String>,
    twins: &str,
) -> Result<ChannelPlace, ConversationError> {
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Kept {
        #[serde(rename = "box")]
        box_id: String,
        channel: String,
    }
    let invalid = || unreadable(channel);
    let twins: Vec<Kept> = serde_json::from_str(twins).map_err(|_| invalid())?;
    let twins = twins
        .into_iter()
        .map(|kept| {
            ChannelTwin::new(
                PlaceBox::new(&kept.box_id).map_err(|_| invalid())?,
                ChannelId::new(&kept.channel).map_err(|_| invalid())?,
            )
            .map_err(|_| invalid())
        })
        .collect::<Result<Vec<_>, _>>()?;
    ChannelPlace::new(
        u64::try_from(version).map_err(|_| invalid())?,
        home.map(|home| PlaceBox::new(&home).map_err(|_| invalid()))
            .transpose()?,
        twins,
    )
    .map_err(|_| invalid())
}

/// The rows one owner holds, as `?1`, `?2` and `?3`.
const OWNED_BY: &str = "organization_id = ?1 AND owner_kind = ?2 AND owner_id = ?3";

fn channel_place(
    connection: &Connection,
    owner: &Owner,
    channel: &str,
) -> Result<ChannelPlace, ConversationError> {
    connection
        .query_row(
            &format!(
                "SELECT version, home_box, twins FROM channel_places \
                 WHERE {OWNED_BY} AND channel = ?4"
            ),
            params![
                owner.organization().as_str(),
                owner.subject().kind(),
                owner.subject().id(),
                channel
            ],
            |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, Option<String>>(1)?,
                    row.get::<_, String>(2)?,
                ))
            },
        )
        .optional()
        .map_err(failed)?
        .map_or_else(
            || Ok(ChannelPlace::here()),
            |(version, home, twins)| place_read(channel, version, home, &twins),
        )
}

fn by_request(
    connection: &Connection,
    owner: &Owner,
    request_id: &str,
) -> Result<Option<Channel>, ConversationError> {
    connection
        .query_row(
            &format!("SELECT {COLUMNS} FROM channels WHERE {OWNED_BY} AND request_id = ?4"),
            params![
                owner.organization().as_str(),
                owner.subject().kind(),
                owner.subject().id(),
                request_id
            ],
            stored,
        )
        .optional()
        .map_err(failed)?
        .map(channel)
        .transpose()
}

impl ChannelStore for LocalChannelStore {
    fn create(&self, made: Channel) -> ConversationFuture<'_, Channel> {
        self.run(move |connection| {
            let resources = serde_json::to_string(
                &made
                    .resources()
                    .paths()
                    .iter()
                    .map(ChannelPath::as_str)
                    .collect::<Vec<_>>(),
            )
            .map_err(|_| ConversationError::Metadata)?;
            let written = connection
                .execute(
                    &format!(
                        "INSERT INTO channels ({WRITTEN_COLUMNS}) \
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19) \
                         ON CONFLICT DO NOTHING"
                    ),
                    params![
                        made.id().as_str(),
                        made.organization().as_str(),
                        made.owner().subject().kind(),
                        made.owner().subject().id(),
                        made.request_id(),
                        made.name().as_str(),
                        made.folder().path.as_str(),
                        made.folder().made,
                        made.defaults().agent.name(),
                        made.defaults().model.as_str(),
                        made.defaults().mode.as_str(),
                        made.notes().as_str(),
                        resources,
                        i64::try_from(made.created_at_ms())
                            .map_err(|_| ConversationError::InvalidInput)?,
                        // Every channel runs here (ADR 1417); the columns
                        // stay for the rows earlier builds wrote.
                        "local",
                        "local",
                        made.coordinator_on(),
                        made.twin_of().map(twin_of_text),
                        made.made_for_app().map(PrincipalId::as_str),
                    ],
                )
                .map_err(failed)?;
            if written == 1 {
                return Ok(made);
            }
            by_request(connection, made.owner(), made.request_id())?
            // The id is made from the owner and request id, so a kept row
            // under the same id is under the same request.
            .ok_or(ConversationError::RequestConflict)
        })
    }

    fn by_request(
        &self,
        owner: &Owner,
        request_id: &str,
    ) -> ConversationFuture<'_, Option<Channel>> {
        let (owner, request_id) = (owner.clone(), request_id.to_owned());
        self.run(move |connection| by_request(connection, &owner, &request_id))
    }

    fn list(&self, owner: &Owner) -> ConversationFuture<'_, Vec<Channel>> {
        let owner = owner.clone();
        self.run(move |connection| {
            let mut statement = connection
                .prepare(&format!(
                    "SELECT {COLUMNS} FROM channels WHERE {OWNED_BY} ORDER BY rowid"
                ))
                .map_err(failed)?;
            let rows = statement
                .query_map(
                    params![
                        owner.organization().as_str(),
                        owner.subject().kind(),
                        owner.subject().id()
                    ],
                    stored,
                )
                .map_err(failed)?;
            rows.map(|row| channel(row.map_err(failed)?)).collect()
        })
    }

    fn get(&self, id: &ChannelId) -> ConversationFuture<'_, Option<Channel>> {
        let id = id.as_str().to_owned();
        self.run(move |connection| {
            connection
                .query_row(
                    &format!("SELECT {COLUMNS} FROM channels WHERE channel = ?1"),
                    [id],
                    stored,
                )
                .optional()
                .map_err(failed)?
                .map(channel)
                .transpose()
        })
    }

    fn place(
        &self,
        conversation: &ConversationId,
        channel: &ChannelId,
    ) -> ConversationFuture<'_, ()> {
        let (conversation, channel) = (conversation.to_string(), channel.as_str().to_owned());
        self.run(move |connection| {
            connection
                .execute(
                    "INSERT INTO channel_conversations (conversation, channel) VALUES (?1, ?2) \
                     ON CONFLICT (conversation) DO NOTHING",
                    params![conversation, channel],
                )
                .map_err(failed)?;
            let kept: String = connection
                .query_row(
                    "SELECT channel FROM channel_conversations WHERE conversation = ?1",
                    [&conversation],
                    |row| row.get(0),
                )
                .map_err(failed)?;
            if kept == channel {
                Ok(())
            } else {
                Err(ConversationError::RequestConflict)
            }
        })
    }

    fn channel_of(
        &self,
        conversation: &ConversationId,
    ) -> ConversationFuture<'_, Option<ChannelId>> {
        let conversation = conversation.to_string();
        self.run(move |connection| {
            connection
                .query_row(
                    "SELECT channel FROM channel_conversations WHERE conversation = ?1",
                    [&conversation],
                    |row| row.get::<_, String>(0),
                )
                .optional()
                .map_err(failed)?
                .map(|id| ChannelId::new(&id).map_err(|_| unreadable(&id)))
                .transpose()
        })
    }

    fn channels_of(
        &self,
        conversations: Vec<ConversationId>,
    ) -> ConversationFuture<'_, HashMap<ConversationId, ChannelId>> {
        self.run(move |connection| {
            let mut statement = connection
                .prepare_cached("SELECT channel FROM channel_conversations WHERE conversation = ?1")
                .map_err(failed)?;
            let mut placed = HashMap::new();
            for conversation in conversations {
                let found = statement
                    .query_row([conversation.to_string()], |row| row.get::<_, String>(0))
                    .optional()
                    .map_err(failed)?;
                if let Some(id) = found {
                    placed.insert(
                        conversation,
                        ChannelId::new(&id).map_err(|_| unreadable(&id))?,
                    );
                }
            }
            Ok(placed)
        })
    }

    fn remove(&self, channel: &ChannelId) -> ConversationFuture<'_, bool> {
        let channel = channel.clone();
        self.run(move |connection| {
            let transaction = connection.transaction().map_err(failed)?;
            let held: i64 = transaction
                .query_row(
                    "SELECT COUNT(*) FROM channel_conversations WHERE channel = ?1",
                    [channel.as_str()],
                    |row| row.get(0),
                )
                .map_err(failed)?;
            if held > 0 {
                return Ok(false);
            }
            for statement in [
                "DELETE FROM channel_coordinator_replacements WHERE channel = ?1",
                "DELETE FROM channel_places WHERE channel = ?1",
                "DELETE FROM reply_styles WHERE channel = ?1",
                "DELETE FROM channels WHERE channel = ?1",
            ] {
                transaction
                    .execute(statement, [channel.as_str()])
                    .map_err(failed)?;
            }
            transaction.commit().map_err(failed)?;
            Ok(true)
        })
    }

    fn forget(&self, conversation: &ConversationId) -> ConversationFuture<'_, ()> {
        let conversation = conversation.clone();
        self.run(move |connection| {
            let transaction = connection.transaction().map_err(failed)?;
            let found = transaction.query_row(
                "SELECT channel FROM channel_conversations WHERE conversation = ?1",
                [conversation.to_string()], |row| row.get::<_, String>(0),
            ).optional().map_err(failed)?;
            if let Some(id) = found {
                let current = transaction.query_row(&format!("SELECT {COLUMNS} FROM channels WHERE channel = ?1"), [&id], stored).map_err(failed)?;
                let current = channel(current)?;
                if current.coordinator_id() == conversation {
                    let next = uuid::Uuid::new_v4().to_string();
                    transaction.execute(
                        "INSERT INTO channel_coordinator_replacements (retired, channel, coordinator, generation, cause) SELECT ?1, ?2, ?3, COALESCE(MAX(generation), 0) + 1, 'coordinator_conversation_erased' FROM channel_coordinator_replacements WHERE channel = ?2",
                        params![conversation.to_string(), id, next],
                    ).map_err(failed)?;
                }
                transaction.execute("DELETE FROM channel_conversations WHERE conversation = ?1", [conversation.to_string()]).map_err(failed)?;
            }
            transaction
                .execute(
                    "DELETE FROM change_guides WHERE conversation = ?1",
                    [conversation.to_string()],
                )
                .map_err(failed)?;
            // An erased default-channel coordinator is replaced by a new id,
            // so the owner's next coordinator is a new conversation.
            // The replacement is recorded first, from the row it replaces,
            // so the retired and new ids are kept together.
            let next = uuid::Uuid::new_v4().to_string();
            transaction
                .execute(
                    "INSERT INTO default_coordinator_replacements \
                     (retired, organization_id, owner_id, coordinator, cause) \
                     SELECT coordinator, organization_id, owner_id, ?2, 'coordinator_conversation_erased' \
                     FROM default_coordinators WHERE coordinator = ?1",
                    params![conversation.to_string(), next],
                )
                .map_err(failed)?;
            transaction
                .execute(
                    "UPDATE default_coordinators SET coordinator = ?2 WHERE coordinator = ?1",
                    params![conversation.to_string(), next],
                )
                .map_err(failed)?;
            transaction.execute("DELETE FROM conversation_reply_styles WHERE conversation = ?1", [conversation.to_string()]).map_err(failed)?;
            transaction.commit().map_err(failed)?;
            Ok(())
        })
    }

    fn set_coordinator_on(
        &self,
        id: &ChannelId,
        on: bool,
    ) -> ConversationFuture<'_, Option<Channel>> {
        let id = id.as_str().to_owned();
        self.run(move |connection| {
            let transaction = connection.transaction().map_err(failed)?;
            transaction
                .execute(
                    "UPDATE channels SET coordinator_on = ?2 WHERE channel = ?1",
                    params![id, on],
                )
                .map_err(failed)?;
            let changed = transaction
                .query_row(
                    &format!("SELECT {COLUMNS} FROM channels WHERE channel = ?1"),
                    [&id],
                    stored,
                )
                .optional()
                .map_err(failed)?
                .map(channel)
                .transpose()?;
            transaction.commit().map_err(failed)?;
            Ok(changed)
        })
    }

    fn set_defaults(
        &self,
        id: &ChannelId,
        agent: AgentId,
        model: ConversationModelId,
    ) -> ConversationFuture<'_, Option<Channel>> {
        let id = id.as_str().to_owned();
        let (agent, model) = (agent.name().to_owned(), model.as_str().to_owned());
        self.run(move |connection| {
            let transaction = connection.transaction().map_err(failed)?;
            transaction
                .execute(
                    "UPDATE channels SET agent = ?2, model = ?3 WHERE channel = ?1",
                    params![id, agent, model],
                )
                .map_err(failed)?;
            let changed = transaction
                .query_row(
                    &format!("SELECT {COLUMNS} FROM channels WHERE channel = ?1"),
                    [&id],
                    stored,
                )
                .optional()
                .map_err(failed)?
                .map(channel)
                .transpose()?;
            transaction.commit().map_err(failed)?;
            Ok(changed)
        })
    }

    fn default_coordinator(
        &self,
        organization: &OrganizationId,
        owner: &PrincipalId,
    ) -> ConversationFuture<'_, DefaultCoordinator> {
        let (organization, owner) = (organization.as_str().to_owned(), owner.as_str().to_owned());
        self.run(move |connection| {
            // Read first, so a list only writes the once.
            if let Some(kept) = default_coordinator(connection, &organization, &owner)? {
                return Ok(kept);
            }
            // Two first reads at once both try; the first row stays.
            connection
                .execute(
                    "INSERT INTO default_coordinators (organization_id, owner_id, coordinator) \
                     VALUES (?1, ?2, ?3) ON CONFLICT (organization_id, owner_id) DO NOTHING",
                    params![organization, owner, uuid::Uuid::new_v4().to_string()],
                )
                .map_err(failed)?;
            default_coordinator(connection, &organization, &owner)?
                .ok_or(ConversationError::Metadata)
        })
    }

    fn set_default_coordinator_on(
        &self,
        organization: &OrganizationId,
        owner: &PrincipalId,
        on: bool,
    ) -> ConversationFuture<'_, DefaultCoordinator> {
        let (organization, owner) = (organization.as_str().to_owned(), owner.as_str().to_owned());
        self.run(move |connection| {
            connection
                .execute(
                    "INSERT INTO default_coordinators (organization_id, owner_id, coordinator, coordinator_on) \
                     VALUES (?1, ?2, ?3, ?4) \
                     ON CONFLICT (organization_id, owner_id) DO UPDATE SET coordinator_on = excluded.coordinator_on",
                    params![organization, owner, uuid::Uuid::new_v4().to_string(), on],
                )
                .map_err(failed)?;
            default_coordinator(connection, &organization, &owner)?
                .ok_or(ConversationError::Metadata)
        })
    }

    fn default_coordinator_of(
        &self,
        conversation: &ConversationId,
    ) -> ConversationFuture<'_, Option<(OrganizationId, PrincipalId)>> {
        let conversation = conversation.to_string();
        self.run(move |connection| {
            connection
                .query_row(
                    "SELECT organization_id, owner_id FROM default_coordinators WHERE coordinator = ?1",
                    [conversation],
                    |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
                )
                .optional()
                .map_err(failed)?
                .map(|(organization, owner)| {
                    Ok((
                        OrganizationId::new(organization).map_err(|_| unreadable("default"))?,
                        PrincipalId::new(owner).map_err(|_| unreadable("default"))?,
                    ))
                })
                .transpose()
        })
    }

    fn channel_place(
        &self,
        owner: &Owner,
        channel: &ChannelId,
    ) -> ConversationFuture<'_, ChannelPlace> {
        let (owner, channel) = (owner.clone(), channel.as_str().to_owned());
        self.run(move |connection| channel_place(connection, &owner, &channel))
    }

    fn channel_places(
        &self,
        owner: &Owner,
    ) -> ConversationFuture<'_, HashMap<ChannelId, ChannelPlace>> {
        let owner = owner.clone();
        self.run(move |connection| {
            let mut statement = connection
                .prepare(&format!(
                    "SELECT channel, version, home_box, twins FROM channel_places WHERE {OWNED_BY}"
                ))
                .map_err(failed)?;
            let rows = statement
                .query_map(
                    params![
                        owner.organization().as_str(),
                        owner.subject().kind(),
                        owner.subject().id()
                    ],
                    |row| {
                        Ok((
                            row.get::<_, String>(0)?,
                            row.get::<_, i64>(1)?,
                            row.get::<_, Option<String>>(2)?,
                            row.get::<_, String>(3)?,
                        ))
                    },
                )
                .map_err(failed)?;
            let mut places = HashMap::new();
            for row in rows {
                let (channel, version, home, twins) = row.map_err(failed)?;
                let place = place_read(&channel, version, home, &twins)?;
                places.insert(
                    ChannelId::new(&channel).map_err(|_| unreadable(&channel))?,
                    place,
                );
            }
            Ok(places)
        })
    }

    fn set_channel_place(
        &self,
        owner: &Owner,
        channel: &ChannelId,
        expected_version: u64,
        home: Option<ChannelTwin>,
    ) -> ConversationFuture<'_, PlaceWrite> {
        let (owner, channel) = (owner.clone(), channel.as_str().to_owned());
        self.run(move |connection| {
            let transaction = connection.transaction().map_err(failed)?;
            let current = channel_place(&transaction, &owner, &channel)?;
            if current.version() != expected_version {
                return Ok(PlaceWrite::Changed(current));
            }
            let next = current
                .homed(home.as_ref())
                .map_err(|_| ConversationError::InvalidInput)?;
            transaction
                .execute(
                    "INSERT INTO channel_places \
                     (organization_id, owner_kind, owner_id, channel, version, home_box, twins) \
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7) \
                     ON CONFLICT (organization_id, owner_kind, owner_id, channel) DO UPDATE SET \
                     version = excluded.version, home_box = excluded.home_box, twins = excluded.twins",
                    params![
                        owner.organization().as_str(),
                        owner.subject().kind(),
                        owner.subject().id(),
                        channel,
                        i64::try_from(next.version()).map_err(|_| ConversationError::InvalidInput)?,
                        next.home().map(PlaceBox::as_str),
                        twins_text(&next),
                    ],
                )
                .map_err(failed)?;
            transaction.commit().map_err(failed)?;
            Ok(PlaceWrite::Written(next))
        })
    }

    fn is_home_box(&self, box_id: &PlaceBox) -> ConversationFuture<'_, bool> {
        let box_id = box_id.as_str().to_owned();
        self.run(move |connection| {
            connection
                .query_row(
                    "SELECT EXISTS (SELECT 1 FROM channel_places WHERE home_box = ?1)",
                    [box_id],
                    |row| row.get::<_, bool>(0),
                )
                .map_err(failed)
        })
    }

    fn transfer(
        &self,
        channel: &ChannelId,
        transfer: &OwnerTransfer,
        _moving: &OwnerMoving,
    ) -> ConversationFuture<'_, bool> {
        let channel = channel.as_str().to_owned();
        let transfer = transfer.clone();
        let (from, to) = (transfer.from.clone(), transfer.to.clone());
        self.run(move |connection| {
            let transaction = connection.transaction().map_err(failed)?;
            let (organization, kind, id) = (
                from.organization().as_str(),
                from.subject().kind(),
                from.subject().id(),
            );
            let moved = transaction
                .execute(
                    &format!(
                        "UPDATE channels SET organization_id = ?5, owner_kind = ?6, owner_id = ?7
                         WHERE {OWNED_BY} AND channel = ?4"
                    ),
                    params![
                        organization,
                        kind,
                        id,
                        channel,
                        to.organization().as_str(),
                        to.subject().kind(),
                        to.subject().id()
                    ],
                )
                .map_err(|error| match error {
                    nessa_local_database::rusqlite::Error::SqliteFailure(failure, _)
                        if failure.code == nessa_local_database::rusqlite::ErrorCode::ConstraintViolation =>
                    {
                        ConversationError::RequestConflict
                    }
                    error => failed(error),
                })?;
            if moved == 0 {
                return Ok(false);
            }
            transaction
                .execute(
                    &format!(
                        "UPDATE channel_places SET organization_id = ?5, owner_kind = ?6, owner_id = ?7
                         WHERE {OWNED_BY} AND channel = ?4"
                    ),
                    params![
                        organization,
                        kind,
                        id,
                        channel,
                        to.organization().as_str(),
                        to.subject().kind(),
                        to.subject().id()
                    ],
                )
                .map_err(failed)?;
            transaction
                .execute(
                    "INSERT INTO channel_transfers (channel, organization_id, from_kind, from_id,
                         to_kind, to_id, initiator_id, surface, action, at_ms)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                    params![
                        channel,
                        organization,
                        kind,
                        id,
                        to.subject().kind(),
                        to.subject().id(),
                        transfer.initiator.as_str(),
                        transfer.surface,
                        transfer.action,
                        i64::try_from(transfer.at_ms).map_err(|_| ConversationError::InvalidInput)?,
                    ],
                )
                .map_err(failed)?;
            transaction.commit().map_err(failed)?;
            Ok(true)
        })
    }

    fn conversations_in(&self, channel: &ChannelId) -> ConversationFuture<'_, Vec<ConversationId>> {
        let channel = channel.as_str().to_owned();
        self.run(move |connection| {
            let mut statement = connection
                .prepare("SELECT conversation FROM channel_conversations WHERE channel = ?1")
                .map_err(failed)?;
            let ids = statement
                .query_map([channel], |row| row.get::<_, String>(0))
                .map_err(failed)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(failed)?;
            ids.iter()
                .map(|id| ConversationId::new(id).map_err(|_| ConversationError::Metadata))
                .collect()
        })
    }
}

/// `owner`'s default-channel coordinator row, read back.
fn default_coordinator(
    connection: &Connection,
    organization: &str,
    owner: &str,
) -> Result<Option<DefaultCoordinator>, ConversationError> {
    connection
        .query_row(
            "SELECT coordinator, coordinator_on FROM default_coordinators \
             WHERE organization_id = ?1 AND owner_id = ?2",
            params![organization, owner],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, bool>(1)?)),
        )
        .optional()
        .map_err(failed)?
        .map(|(coordinator, on)| {
            ConversationId::new(&coordinator)
                .map(|coordinator| DefaultCoordinator::new(coordinator, on))
                .map_err(|_| unreadable("default"))
        })
        .transpose()
}

/// A style as one row's `style` and `text` columns.
fn style_columns(style: &ReplyStyle) -> (&'static str, Option<&str>) {
    match style {
        ReplyStyle::Plain => ("plain", None),
        ReplyStyle::Off => ("off", None),
        ReplyStyle::Custom(text) => ("custom", Some(text.as_str())),
    }
}

/// A row's `style` and `text`, read back; anything else is not one we wrote.
fn style_of(style: &str, text: Option<String>) -> Result<ReplyStyle, ConversationError> {
    match (style, text) {
        ("plain", None) => Ok(ReplyStyle::Plain),
        ("off", None) => Ok(ReplyStyle::Off),
        ("custom", Some(text)) => StyleText::new(&text)
            .filter(|read| read.as_str() == text)
            .map(ReplyStyle::Custom)
            .ok_or_else(|| unreadable("reply style")),
        _ => Err(unreadable("reply style")),
    }
}

impl ReplyStyleStore for LocalChannelStore {
    fn styles(
        &self,
        organization: &OrganizationId,
        owner: &PrincipalId,
        channel: Option<&ChannelId>,
    ) -> ConversationFuture<'_, RoleStyles> {
        let key = (
            organization.as_str().to_owned(),
            owner.as_str().to_owned(),
            channel.map_or_else(String::new, |channel| channel.as_str().to_owned()),
        );
        self.run(move |connection| {
            let mut statement = connection
                .prepare_cached(
                    "SELECT role, style, text FROM reply_styles \
                     WHERE organization_id = ?1 AND owner_id = ?2 AND channel = ?3",
                )
                .map_err(failed)?;
            let rows = statement
                .query_map(params![key.0, key.1, key.2], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, Option<String>>(2)?,
                    ))
                })
                .map_err(failed)?;
            let mut styles = RoleStyles::default();
            for row in rows {
                let (role, style, text) = row.map_err(failed)?;
                let role = StyleRole::parse(&role).ok_or_else(|| unreadable("reply style"))?;
                styles = styles.with(role, Some(style_of(&style, text)?));
            }
            Ok(styles)
        })
    }

    fn set_style(
        &self,
        organization: &OrganizationId,
        owner: &PrincipalId,
        channel: Option<&ChannelId>,
        role: StyleRole,
        choice: Option<ReplyStyle>,
    ) -> ConversationFuture<'_, ()> {
        let key = (
            organization.as_str().to_owned(),
            owner.as_str().to_owned(),
            channel.map_or_else(String::new, |channel| channel.as_str().to_owned()),
        );
        self.run(move |connection| {
            match &choice {
                None => connection.execute(
                    "DELETE FROM reply_styles \
                     WHERE organization_id = ?1 AND owner_id = ?2 AND channel = ?3 AND role = ?4",
                    params![key.0, key.1, key.2, role.as_str()],
                ),
                Some(style) => {
                    let (style, text) = style_columns(style);
                    connection.execute(
                        "INSERT INTO reply_styles (organization_id, owner_id, channel, role, style, text) \
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6) \
                         ON CONFLICT (organization_id, owner_id, channel, role) \
                         DO UPDATE SET style = excluded.style, text = excluded.text",
                        params![key.0, key.1, key.2, role.as_str(), style, text],
                    )
                }
            }
            .map_err(failed)?;
            Ok(())
        })
    }

    fn pin(&self, conversation: &ConversationId, start: PinnedStart) -> ConversationFuture<'_, ()> {
        let conversation = conversation.to_string();
        self.run(move |connection| {
            let (style, text) = style_columns(&start.style);
            connection
                .execute(
                    "INSERT INTO conversation_reply_styles (conversation, role, style, text, job) \
                     VALUES (?1, ?2, ?3, ?4, ?5) ON CONFLICT DO NOTHING",
                    params![conversation, start.role.as_str(), style, text, start.job],
                )
                .map_err(failed)?;
            Ok(())
        })
    }

    fn pinned(&self, conversation: &ConversationId) -> ConversationFuture<'_, Option<PinnedStart>> {
        let conversation = conversation.to_string();
        self.run(move |connection| {
            let found = connection
                .query_row(
                    "SELECT role, style, text, job FROM conversation_reply_styles WHERE conversation = ?1",
                    [conversation],
                    |row| {
                        Ok((
                            row.get::<_, String>(0)?,
                            row.get::<_, String>(1)?,
                            row.get::<_, Option<String>>(2)?,
                            row.get::<_, Option<String>>(3)?,
                        ))
                    },
                )
                .optional()
                .map_err(failed)?;
            found
                .map(|(role, style, text, job)| {
                    let role = StyleRole::parse(&role).ok_or_else(|| unreadable("reply style"))?;
                    Ok(PinnedStart {
                        role,
                        style: style_of(&style, text)?,
                        job,
                    })
                })
                .transpose()
        })
    }
}

/// The file system a channel's folder and resources live on. A chosen
/// folder is refused when agents must not work there: the root of a drive,
/// a system folder, Nessa's own data other than a folder under its channels
/// folder, or a folder that holds the home folder or Nessa's data (`/Users`
/// would give an agent `~/.nessa` and every other person's home).
pub struct LocalChannelFolders {
    /// Nessa's data folder (`~/.nessa`), resolved.
    data: PathBuf,
    copies: super::folder_copies::Copies,
    /// Where folders are made for channels no folder was chosen for.
    channels: PathBuf,
    home: Option<PathBuf>,
    /// Folders, and everything under them, no agent works in.
    system: Vec<PathBuf>,
}

/// This system's folders no agent works in, nor in anything under them.
fn system_folders() -> Vec<PathBuf> {
    if cfg!(windows) {
        [
            "SystemRoot",
            "ProgramFiles",
            "ProgramFiles(x86)",
            "ProgramData",
        ]
        .into_iter()
        .filter_map(std::env::var_os)
        .map(PathBuf::from)
        .filter_map(|folder| dunce::canonicalize(folder).ok())
        .collect()
    } else {
        [
            "/bin",
            "/boot",
            "/dev",
            "/etc",
            "/lib",
            "/lib64",
            "/proc",
            "/sbin",
            "/sys",
            "/usr",
            "/System",
            "/Library",
            "/private/etc",
            "/private/var",
            "/var",
        ]
        .into_iter()
        .map(PathBuf::from)
        .collect()
    }
}

impl LocalChannelFolders {
    /// Check folders against `data`, and make channel folders in
    /// `data/channels`. `home` is the person's home folder.
    pub fn new(data: &Path, home: Option<PathBuf>) -> std::io::Result<Self> {
        Self::with_system(data, home, system_folders())
    }

    /// As [`Self::new`], with the system folders named.
    pub fn with_system(
        data: &Path,
        home: Option<PathBuf>,
        system: Vec<PathBuf>,
    ) -> std::io::Result<Self> {
        let data = dunce::canonicalize(data)?;
        Ok(Self {
            channels: data.join("channels"),
            copies: super::folder_copies::Copies::new(&data),
            data,
            home: home.and_then(|home| dunce::canonicalize(home).ok()),
            system,
        })
    }

    fn resolve(path: &ChannelPath) -> Result<(PathBuf, std::fs::Metadata), FolderRefusal> {
        let resolved = dunce::canonicalize(path.as_path()).map_err(|error| match error.kind() {
            std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory => {
                FolderRefusal::NotFound
            }
            std::io::ErrorKind::PermissionDenied => FolderRefusal::Refused,
            _ => FolderRefusal::Unavailable,
        })?;
        let metadata = std::fs::metadata(&resolved).map_err(|_| FolderRefusal::Unavailable)?;
        Ok((resolved, metadata))
    }

    fn refused(&self, folder: &Path) -> bool {
        // The temporary folders are inside /var and are places a person may
        // well work in: being in one does not count as being in the system
        // folder that holds it. It still counts for any other system folder.
        let in_temporary_within = |system: &Path| {
            ["/private/var/folders", "/var/tmp"]
                .iter()
                .any(|temporary| {
                    folder.starts_with(temporary) && Path::new(temporary).starts_with(system)
                })
        };
        // A folder holding `inner`, or `inner` itself.
        let holds = |inner: &Path| inner.starts_with(folder);
        // In a system folder, or holding one (`/private` holds `/etc`).
        let system = self.system.iter().any(|system| {
            (folder.starts_with(system) && !in_temporary_within(system)) || holds(system)
        });
        let made_for_a_channel = folder.starts_with(&self.channels) && folder != self.channels;
        folder.parent().is_none()
            || system
            || self.home.as_deref().is_some_and(holds)
            || holds(&self.data)
            || (folder.starts_with(&self.data) && !made_for_a_channel)
    }
}

/// A resolved path as it is kept, shown and handed to an agent. Every path
/// here is resolved with `dunce`, which on Windows leaves off the `\\?\`
/// prefix where the plain form names the same place, so the checks, the
/// storage calls and what is kept all see one form.
fn kept(path: PathBuf) -> Result<ChannelPath, FolderRefusal> {
    ChannelPath::new(path).map_err(|_| FolderRefusal::Refused)
}

impl ChannelFolders for LocalChannelFolders {
    fn accept_folder(&self, chosen: &ChannelPath) -> Result<ChannelPath, FolderRefusal> {
        let (folder, metadata) = Self::resolve(chosen)?;
        if !metadata.is_dir() {
            return Err(FolderRefusal::NotADirectory);
        }
        if self.refused(&folder) {
            return Err(FolderRefusal::Refused);
        }
        kept(folder)
    }

    fn accept_resource(&self, path: &ChannelPath) -> Result<ChannelPath, FolderRefusal> {
        let (resolved, _) = Self::resolve(path)?;
        kept(resolved)
    }

    fn make(&self, id: &ChannelId) -> Result<ChannelPath, FolderRefusal> {
        let unavailable = |error: std::io::Error| {
            tracing::warn!(%error, channel_id = %id, "a channel's folder could not be made");
            FolderRefusal::Unavailable
        };
        nessa_local_storage::create_directory_beneath(
            &self.data,
            &Path::new("channels").join(id.as_str()),
        )
        .map_err(unavailable)?;
        kept(self.channels.join(id.as_str()))
    }

    fn let_go(&self, id: &ChannelId) -> Result<(), FolderRefusal> {
        match nessa_local_storage::remove_directory_beneath(
            &self.data,
            &Path::new("channels").join(id.as_str()),
        ) {
            Ok(()) => Ok(()),
            Err(error)
                if matches!(
                    error.kind(),
                    std::io::ErrorKind::NotFound | std::io::ErrorKind::DirectoryNotEmpty
                ) =>
            {
                Ok(())
            }
            Err(error) => {
                tracing::warn!(%error, channel_id = %id, "a channel's folder could not be let go");
                Err(FolderRefusal::Unavailable)
            }
        }
    }

    fn pack(
        &self,
        key: &str,
        folder: &ChannelPath,
    ) -> Result<crate::application::FolderPack, crate::application::CopyRefusal> {
        self.copies.pack(key, folder.as_path())
    }

    fn read_pack(
        &self,
        key: &str,
        digest: &str,
        offset: u64,
    ) -> Result<Vec<u8>, crate::application::CopyRefusal> {
        self.copies.read(key, digest, offset)
    }

    fn receive(
        &self,
        key: &str,
        folder: &ChannelPath,
        chunk: &crate::application::SeedChunk,
    ) -> Result<crate::application::SeedState, crate::application::CopyRefusal> {
        self.copies.receive(key, folder.as_path(), chunk)
    }

    fn icon_candidates(
        &self,
        index: usize,
        root: &ChannelPath,
    ) -> Vec<crate::domain::IconCandidate> {
        match Self::resolve(root) {
            Ok((folder, metadata)) if metadata.is_dir() && !self.refused(&folder) => {
                super::project_icons::candidates(index, &folder)
            }
            Ok((file, metadata)) if metadata.is_file() && !self.refused(&file) => {
                super::project_icons::file_candidate(index, &file, metadata.len())
                    .into_iter()
                    .collect()
            }
            _ => Vec::new(),
        }
    }

    fn read_icon(&self, root: &ChannelPath, relative: &str) -> Option<Vec<u8>> {
        let (path, metadata) = Self::resolve(root).ok()?;
        if self.refused(&path) {
            return None;
        }
        if metadata.is_file() {
            return super::project_icons::read_file(&path, relative);
        }
        if !metadata.is_dir() {
            return None;
        }
        super::project_icons::read(&path, relative)
    }

    fn read_beneath(
        &self,
        folder: &ChannelPath,
        relative: &str,
        most_bytes: usize,
    ) -> Result<Vec<u8>, FolderRefusal> {
        let (folder, _) = Self::resolve(folder)?;
        let (path, metadata) = Self::resolve(&kept(folder.join(relative))?)?;
        if !path.starts_with(&folder) || !metadata.is_file() {
            return Err(FolderRefusal::Refused);
        }
        let mut bytes = Vec::with_capacity(most_bytes);
        std::fs::File::open(&path)
            .and_then(|file| file.take(most_bytes as u64).read_to_end(&mut bytes))
            .map_err(|error| match error.kind() {
                std::io::ErrorKind::NotFound => FolderRefusal::NotFound,
                std::io::ErrorKind::PermissionDenied => FolderRefusal::Refused,
                _ => FolderRefusal::Unavailable,
            })?;
        Ok(bytes)
    }
}

#[cfg(feature = "own-tests")]
#[cfg(test)]
#[path = "../../tests/conversation/channel_store.rs"]
mod tests;

impl nessa_changes::application::GuideStore for LocalChannelStore {
    fn guide<'a>(
        &'a self,
        root: &'a Path,
    ) -> nessa_changes::application::StoreFuture<'a, Option<nessa_changes::application::StoredGuide>>
    {
        let root = root.to_str().map(str::to_owned);
        let connection = self.connection.clone();
        Box::pin(async move {
            let root = root.ok_or(nessa_changes::application::StoreError::Unavailable)?;
            nessa_telemetry::blocking(move || {
                let connection = connection.lock().unwrap_or_else(PoisonError::into_inner);
                let row = connection
                    .query_row(
                        "SELECT version, guide, conversation FROM change_guides WHERE root = ?1",
                        [&root],
                        |row| {
                            Ok((
                                row.get::<_, String>(0)?,
                                row.get::<_, String>(1)?,
                                row.get::<_, String>(2)?,
                            ))
                        },
                    )
                    .optional()
                    .map_err(|error| {
                        tracing::warn!(%error, "the change guide store did not answer");
                        nessa_changes::application::StoreError::Unavailable
                    })?;
                row.map(|(version, guide, conversation)| {
                    let version = nessa_changes::domain::ChangeVersion::parse(&version);
                    let guide = serde_json::from_str(&guide).ok();
                    match (version, guide) {
                        (Some(version), Some(guide)) => {
                            Ok(nessa_changes::application::StoredGuide {
                                version,
                                guide,
                                conversation,
                            })
                        }
                        _ => Err(nessa_changes::application::StoreError::Unavailable),
                    }
                })
                .transpose()
            })
            .await
            .map_err(|_| nessa_changes::application::StoreError::Unavailable)?
        })
    }

    fn put<'a>(
        &'a self,
        root: &'a Path,
        guide: nessa_changes::application::StoredGuide,
    ) -> nessa_changes::application::StoreFuture<'a, ()> {
        let root = root.to_str().map(str::to_owned);
        let connection = self.connection.clone();
        Box::pin(async move {
            let root = root.ok_or(nessa_changes::application::StoreError::Unavailable)?;
            nessa_telemetry::blocking(move || {
                let connection = connection.lock().unwrap_or_else(PoisonError::into_inner);
                connection
                    .execute(
                        "INSERT INTO change_guides (root, version, guide, conversation) VALUES (?1, ?2, ?3, ?4) \
                         ON CONFLICT (root) DO UPDATE SET version = excluded.version, guide = excluded.guide, conversation = excluded.conversation",
                        params![root, guide.version.as_str(), guide.guide.to_string(), guide.conversation],
                    )
                    .map(|_| ())
                    .map_err(|error| {
                        tracing::warn!(%error, "the change guide store did not keep a guide");
                        nessa_changes::application::StoreError::Unavailable
                    })
            })
            .await
            .map_err(|_| nessa_changes::application::StoreError::Unavailable)?
        })
    }

    fn forget_written_by<'a>(
        &'a self,
        conversation: &'a str,
    ) -> nessa_changes::application::StoreFuture<'a, ()> {
        let conversation = conversation.to_owned();
        let connection = self.connection.clone();
        Box::pin(async move {
            nessa_telemetry::blocking(move || {
                let connection = connection.lock().unwrap_or_else(PoisonError::into_inner);
                connection
                    .execute(
                        "DELETE FROM change_guides WHERE conversation = ?1",
                        [conversation],
                    )
                    .map(|_| ())
                    .map_err(|_| nessa_changes::application::StoreError::Unavailable)
            })
            .await
            .map_err(|_| nessa_changes::application::StoreError::Unavailable)?
        })
    }
}
