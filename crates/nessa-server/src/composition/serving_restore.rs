//! Put an accepted restore where the gateway's conversation service reads.
//!
//! The sealed tree stays the backup. Metadata rows, session streams, and the
//! channel and issue databases are copied into the namespace the service
//! opens, which is not that tree.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use nessa_artifacts::{
    application::{ChatArtifacts, FencedChat},
    infrastructure::SqlArtifactRecords,
};
use nessa_auth::domain::{AppNamespace, OrganizationId, Owner, PrincipalId};
use nessa_local_database::rusqlite::{params, Connection, TransactionBehavior};
use nessa_local_storage::create_directory;
use nessa_sdk::permissions::ActionContext;
use nessa_session_view::domain::ConversationId;

use nessa_backup::domain::{
    decode_deferred, decode_identity, deferred_session_name, Fingerprint, StoreKind, JOURNAL_HEADER,
};

const METADATA_SCHEMA: &str =
    include_str!("../../../nessa-conversation-stores/src/infrastructure/schema.sql");

/// `namespace` is itself a staged or accepted restore tree.
pub(crate) fn namespace_is_restore_root(namespace: &Path) -> bool {
    let Ok(text) = fs::read_to_string(namespace.join("journal.txt")) else {
        return false;
    };
    text.starts_with(JOURNAL_HEADER)
}

#[cfg(test)]
pub(crate) fn install_serving_stores(namespace: &Path, live: &Path) -> Result<(), String> {
    install_serving_stores_audited(namespace, live, &[])
}

/// Copy restored conversations into `namespace/conversations` before the
/// service opens that directory.
///
/// `servable` names deferred sessions whose publication was already checked
/// against the accepted tree. The tree is not read again here.
pub(crate) fn install_serving_stores_audited(
    namespace: &Path,
    live: &Path,
    servable: &[String],
) -> Result<(), String> {
    if restore_install_matches(namespace, live) {
        return Ok(());
    }
    let conversations = namespace.join("conversations");
    create_directory(&conversations).map_err(|error| error.to_string())?;
    create_directory(&conversations.join("sessions")).map_err(|error| error.to_string())?;
    begin_install(namespace, live)?;
    install_metadata(&conversations.join("metadata.sqlite3"), live)?;
    let serving = conversations.join("sessions").join("records.sqlite3");
    let canonical = live
        .join("records")
        .join("canonical-records")
        .join("records.sqlite3");
    if canonical.is_file() && !serving.exists() {
        publish_copy(&canonical, &serving, || Ok(None))?;
    }
    for database in &WHOLE_DATABASES {
        let image = database.image(live);
        if image.is_file() {
            publish_prepared(&image, &database.serving(namespace), database.adopt)?;
        }
    }
    for id in servable {
        let relative = deferred_session_name(id).map_err(|error| error.cause().to_owned())?;
        let published = live.join(relative);
        if published.is_file() {
            merge_stream(namespace, &serving, &published, id)?;
        }
    }
    // The canonical copy is the whole session file. A conversation deleted
    // after that file was sealed is excluded before the install is marked
    // done, in the same pass as a deferred merge.
    exclude_deleted_streams(namespace)?;
    write_install_marker(&conversations, live)
}

pub(crate) fn serving_namespace_is_foreign(namespace: &Path, live: &Path) -> bool {
    if restore_install_matches(namespace, live) {
        return false;
    }
    let digest = journal_digest(live).unwrap_or_default();
    let conversations = namespace.join("conversations");
    let session_files = [
        conversations.join("metadata.sqlite3"),
        conversations.join("sessions").join("records.sqlite3"),
    ];
    let begun = |directory: &str| install_begun(&namespace.join(directory), &digest);
    (!begun("conversations") && session_files.iter().any(|file| file.is_file()))
        || WHOLE_DATABASES.iter().any(|database| {
            !begun(database.directory) && holds_rows(&database.serving(namespace), database.rows)
        })
}

fn holds_rows(database: &Path, tables: &[&str]) -> bool {
    if !database.exists() {
        return false;
    }
    let empty = |connection: Connection| {
        tables.iter().all(|table| {
            connection.query_row(
                &format!("SELECT NOT EXISTS (SELECT 1 FROM {table})"),
                [],
                |row| row.get::<_, bool>(0),
            ) == Ok(true)
        })
    };
    !Connection::open_with_flags(
        database,
        nessa_local_database::rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .is_ok_and(empty)
}

const BEGUN: &str = "restore-installing.txt";
const SETTLED: &str = "restore-settled.txt";

fn install_begun(directory: &Path, digest: &str) -> bool {
    fs::read_to_string(directory.join(BEGUN)).is_ok_and(|text| text == digest)
}

fn mark(directory: &Path, name: &str, digest: &str) -> Result<(), String> {
    let partial = directory.join(format!("{name}.partial"));
    fs::write(&partial, digest).map_err(|error| error.to_string())?;
    fs::rename(&partial, directory.join(name)).map_err(|error| error.to_string())
}

fn begin_install(namespace: &Path, live: &Path) -> Result<(), String> {
    let digest = journal_digest(live).unwrap_or_default();
    for database in &WHOLE_DATABASES {
        let directory = namespace.join(database.directory);
        let serving = database.serving(namespace);
        if !install_begun(&directory, &digest) && holds_rows(&serving, database.rows) {
            return Err(format!(
                "this gateway already has its own {}/{}",
                database.directory, database.name
            ));
        }
    }
    nessa_gateway::env::write_fresh_incarnation(namespace).map_err(|error| error.to_string())?;
    for name in ["conversations", "auth"] {
        let directory = namespace.join(name);
        create_directory(&directory).map_err(|error| error.to_string())?;
        if install_begun(&directory, &digest) {
            continue;
        }
        for database in WHOLE_DATABASES
            .iter()
            .filter(|database| database.directory == name && database.image(live).is_file())
        {
            remove_database(&database.serving(namespace))?;
        }
        mark(&directory, BEGUN, &digest)?;
    }
    Ok(())
}

fn remove_database(path: &Path) -> Result<(), String> {
    for suffix in ["-wal", "-shm", ""] {
        let mut file = path.as_os_str().to_owned();
        file.push(suffix);
        match fs::remove_file(PathBuf::from(file)) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => {
                return Err(error.to_string());
            }
            _ => {}
        }
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Merged {
    Kept,
    Deleted,
}

/// Copy one fetched conversation into the session database the service reads.
pub(crate) fn merge_published_session(
    namespace: &Path,
    live: &Path,
    conversation_id: &str,
) -> Result<Merged, String> {
    let published = live
        .join("sessions")
        .join(format!("{conversation_id}.sqlite3"));
    if !published.is_file() {
        return Err("fetched session was not published".into());
    }
    let serving = namespace
        .join("conversations")
        .join("sessions")
        .join("records.sqlite3");
    if let Some(parent) = serving.parent() {
        create_directory(parent).map_err(|error| error.to_string())?;
    }
    merge_stream(namespace, &serving, &published, conversation_id)
}

/// The local owner accepted this restore, so the catalogue is theirs.
///
/// Automatic provisioning mints a new organization and principal. Rows that
/// still name the backup's owner are invisible to that credential. One update
/// binds every restored conversation to the credential that will list them.
pub(crate) fn bind_restored_owner(
    path: &Path,
    organization: &str,
    owner: &str,
) -> Result<(), String> {
    if !path.is_file() {
        return Ok(());
    }
    let connection = Connection::open(path).map_err(|error| error.to_string())?;
    let transaction = connection
        .unchecked_transaction()
        .map_err(|error| error.to_string())?;
    let count: i64 = transaction
        .query_row("SELECT COUNT(*) FROM conversations", [], |row| row.get(0))
        .map_err(|error| error.to_string())?;
    if count == 0 {
        transaction.commit().map_err(|error| error.to_string())?;
        return Ok(());
    }
    let head: i64 = transaction
        .query_row(
            "SELECT COALESCE(MAX(change_revision), 1) FROM conversations",
            [],
            |row| row.get(0),
        )
        .map_err(|error| error.to_string())?;
    transaction
        .execute(
            "INSERT OR IGNORE INTO catalogue_owners (organization_id, owner_kind, owner_id, head)
             VALUES (?1, 'person', ?2, ?3)",
            params![organization, owner, head],
        )
        .map_err(|error| error.to_string())?;
    transaction
        .execute(
            "UPDATE conversations SET organization_id = ?1, owner_kind = 'person', owner_id = ?2",
            params![organization, owner],
        )
        .map_err(|error| error.to_string())?;
    // The tombstone names the same owner as the row it fences. Leaving the
    // backup's owner on the deletion would make the row unreadable.
    transaction
        .execute(
            "UPDATE deletions SET organization = ?1, initiator = ?2",
            params![organization, owner],
        )
        .map_err(|error| error.to_string())?;
    transaction
        .execute(
            "DELETE FROM catalogue_owners
             WHERE organization_id != ?1 OR owner_kind != 'person' OR owner_id != ?2",
            params![organization, owner],
        )
        .map_err(|error| error.to_string())?;
    transaction
        .execute(
            "UPDATE catalogue_owners SET head = ?3
             WHERE organization_id = ?1 AND owner_kind = 'person' AND owner_id = ?2",
            params![organization, owner, head],
        )
        .map_err(|error| error.to_string())?;
    transaction.commit().map_err(|error| error.to_string())
}

pub(crate) fn settle_restored_artifacts(
    namespace: &Path,
    artifacts: &SqlArtifactRecords,
    owner: Option<&Owner>,
) -> Result<(), String> {
    let auth = namespace.join("auth");
    let digest = fs::read_to_string(auth.join(BEGUN)).ok();
    if digest.is_some() && fs::read_to_string(auth.join(SETTLED)).ok() == digest {
        return Ok(());
    }
    let fenced = fenced_chats(&namespace.join("conversations").join("metadata.sqlite3"))?;
    let by = ActionContext::new(
        owner.map_or("restored", |owner| owner.subject().id()),
        "restore",
        "backup.restore.accept",
    )
    .map_err(|error| format!("{error:?}"))?;
    let at_ms = nessa_timer::clock::wall_now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| {
            u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
        });
    artifacts
        .restored(&fenced, owner, &by, at_ms)
        .map_err(|error| error.to_string())?;
    match (owner, digest) {
        (Some(_), Some(digest)) => mark(&auth, SETTLED, &digest),
        _ => Ok(()),
    }
}

fn fenced_chats(catalogue: &Path) -> Result<Vec<FencedChat>, String> {
    if !catalogue.is_file() {
        return Ok(Vec::new());
    }
    let connection = Connection::open(catalogue).map_err(|error| error.to_string())?;
    let mut statement = connection
        .prepare(
            "SELECT conversation_id, with_artifacts FROM deletions
             WHERE surface = 'restore' ORDER BY requested_at_ms, conversation_id",
        )
        .map_err(|error| error.to_string())?;
    let rows = statement
        .query_map([], |row| Ok((row.get::<_, String>(0)?, row.get(1)?)))
        .map_err(|error| error.to_string())?;
    rows.map(|row| {
        let (id, with_artifacts) = row.map_err(|error| error.to_string())?;
        Ok(FencedChat {
            conversation: ConversationId::new(&id).map_err(|error| format!("{error:?}"))?,
            artifacts: if with_artifacts {
                ChatArtifacts::Delete
            } else {
                ChatArtifacts::Keep
            },
        })
    })
    .collect()
}

const OWNER_HEADER: &str = "nessa-restore-owner/1";

/// Bind restored rows once. A later startup leaves conversations created
/// after that first bind with the owner who created them.
pub(crate) fn bind_installed_owner(
    namespace: &Path,
    organization: &str,
    owner: &str,
    artifacts: Option<&SqlArtifactRecords>,
) -> Result<(), String> {
    let conversations = namespace.join("conversations");
    let marker = conversations.join("restore-owner.txt");
    if fs::read_to_string(&marker)
        .ok()
        .is_some_and(|text| text.lines().next() == Some(OWNER_HEADER))
    {
        return Ok(());
    }
    if let Some(artifacts) = artifacts {
        let owner = Owner::person(
            OrganizationId::new(organization).map_err(|error| error.to_string())?,
            PrincipalId::new(owner).map_err(|error| error.to_string())?,
        );
        settle_restored_artifacts(namespace, artifacts, Some(&owner))?;
    }
    bind_restored_owner(&conversations.join("metadata.sqlite3"), organization, owner)?;
    fs::write(&marker, format!("{OWNER_HEADER}\n")).map_err(|error| error.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&marker, fs::Permissions::from_mode(0o600))
            .map_err(|error| error.to_string())?;
    }
    Ok(())
}

/// Copy `source` to `destination` only when the copy finishes.
///
/// An interrupted copy leaves `destination.partial`. The next startup does not
/// treat that fragment as the serving database.
fn publish_copy(
    source: &Path,
    destination: &Path,
    exclude: impl FnOnce() -> Result<Option<String>, String>,
) -> Result<(), String> {
    publish_prepared(source, destination, |partial| {
        if let Some(conversation_id) = exclude()? {
            let mut connection = Connection::open(partial).map_err(|error| error.to_string())?;
            let transaction = connection
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(|error| error.to_string())?;
            delete_stream(&transaction, &conversation_id)?;
            transaction.commit().map_err(|error| error.to_string())?;
        }
        Ok(())
    })
}

fn publish_prepared(
    source: &Path,
    destination: &Path,
    prepare: impl FnOnce(&Path) -> Result<(), String>,
) -> Result<(), String> {
    if destination.exists() {
        return Ok(());
    }
    let mut partial_name = destination.as_os_str().to_owned();
    partial_name.push(".partial");
    let partial = PathBuf::from(partial_name);
    let _ = fs::remove_file(&partial);
    let copied = (|| -> Result<(), String> {
        // The file has to be private before SQLite or a reader opens it.
        // A copied file otherwise keeps the process default ACL, which
        // Windows refuses as not owned solely by this user.
        let mut output =
            nessa_local_storage::open(&partial, nessa_local_storage::OpenMode::CreateNew)
                .map_err(|error| error.to_string())?;
        let mut input = fs::File::open(source).map_err(|error| error.to_string())?;
        io::copy(&mut input, &mut output).map_err(|error| error.to_string())?;
        output.sync_all().map_err(|error| error.to_string())?;
        // Asked after the copy. A deletion that finishes while the bytes are
        // moving is excluded before the rename publishes the file.
        prepare(&partial)
    })();
    if let Err(error) = copied {
        let _ = fs::remove_file(&partial);
        return Err(error);
    }
    if let Err(error) = fs::rename(&partial, destination) {
        let _ = fs::remove_file(&partial);
        return Err(error.to_string());
    }
    Ok(())
}

type Adopt = fn(&Path) -> Result<(), String>;

struct WholeDatabase {
    store: StoreKind,
    directory: &'static str,
    name: &'static str,
    rows: &'static [&'static str],
    adopt: Adopt,
}

impl WholeDatabase {
    fn image(&self, live: &Path) -> PathBuf {
        live.join("records")
            .join(self.store.as_str())
            .join(self.name)
    }

    fn serving(&self, namespace: &Path) -> PathBuf {
        namespace.join(self.directory).join(self.name)
    }
}

const WHOLE_DATABASES: [WholeDatabase; 3] = [
    WholeDatabase {
        store: StoreKind::Channels,
        directory: "conversations",
        name: "channels.sqlite3",
        rows: &["channels"],
        adopt: |_| Ok(()),
    },
    WholeDatabase {
        store: StoreKind::Artifacts,
        directory: "auth",
        name: "artifacts.sqlite3",
        rows: &["artifacts", "audit"],
        adopt: |_| Ok(()),
    },
    WholeDatabase {
        store: StoreKind::Issues,
        directory: "conversations",
        name: "issues.sqlite3",
        rows: &["issues"],
        adopt: |path| {
            nessa_issues::infrastructure::LocalIssueStore::renew_incarnation(path)
                .map_err(|error| error.to_string())
        },
    },
];

const INSTALL_HEADER: &str = "nessa-restore-install/1";

/// Whether `namespace` already holds the serving stores installed from `live`.
pub(crate) fn restore_install_matches(namespace: &Path, live: &Path) -> bool {
    let Ok(digest) = journal_digest(live) else {
        return false;
    };
    marker_digest(&namespace.join("conversations")).as_deref() == Some(digest.as_str())
}

/// The serving catalogue already holds a deletion for this conversation.
///
/// A catalogue that cannot be read is an error. Treating it as "not deleted"
/// would publish history a finished deletion will not erase again.
pub(crate) fn deletion_fenced(namespace: &Path, conversation_id: &str) -> Result<bool, String> {
    let path = namespace.join("conversations").join("metadata.sqlite3");
    if !path.is_file() {
        return Ok(false);
    }
    let connection = Connection::open_with_flags(
        &path,
        nessa_local_database::rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .map_err(|error| error.to_string())?;
    let count: i64 = connection
        .query_row(
            "SELECT COUNT(*) FROM deletions WHERE conversation_id = ?1",
            [conversation_id],
            |row| row.get(0),
        )
        .map_err(|error| error.to_string())?;
    Ok(count > 0)
}

/// Drop history the serving database still holds for a deleted conversation.
///
/// One transaction. A stop rolls it back, so the next open or the next
/// startup tries the same exclusion again instead of finding a committed
/// stream and treating it as the fetched history.
pub(crate) fn remove_imported_stream(
    namespace: &Path,
    conversation_id: &str,
) -> Result<(), String> {
    let _gate = serving_database()
        .lock()
        .map_err(|_| "the serving database lock was poisoned".to_owned())?;
    let path = namespace
        .join("conversations")
        .join("sessions")
        .join("records.sqlite3");
    delete_serving_stream(&path, conversation_id)
}

/// Every fenced conversation loses its serving stream before the gateway
/// listens. A fetch that committed and then stopped is not left for a later
/// read: deletion has already been marked finished, so it will not erase
/// this history itself.
pub(crate) fn exclude_deleted_streams(namespace: &Path) -> Result<(), String> {
    let metadata = namespace.join("conversations").join("metadata.sqlite3");
    let serving = namespace
        .join("conversations")
        .join("sessions")
        .join("records.sqlite3");
    if !metadata.is_file() || !serving.is_file() {
        return Ok(());
    }
    let connection = Connection::open_with_flags(
        &metadata,
        nessa_local_database::rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .map_err(|error| error.to_string())?;
    let mut statement = connection
        .prepare("SELECT conversation_id FROM deletions")
        .map_err(|error| error.to_string())?;
    let ids = statement
        .query_map([], |row| row.get::<_, String>(0))
        .map_err(|error| error.to_string())?;
    let mut fenced = Vec::new();
    for id in ids {
        fenced.push(id.map_err(|error| error.to_string())?);
    }
    drop(statement);
    drop(connection);
    for id in fenced {
        remove_imported_stream(namespace, &id)?;
    }
    Ok(())
}

fn delete_serving_stream(path: &Path, conversation_id: &str) -> Result<(), String> {
    if !path.is_file() {
        return Ok(());
    }
    let mut connection = Connection::open(path).map_err(|error| error.to_string())?;
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| error.to_string())?;
    delete_stream(&transaction, conversation_id)?;
    transaction.commit().map_err(|error| error.to_string())
}

fn delete_stream(connection: &Connection, conversation_id: &str) -> Result<(), String> {
    let key: Option<i64> = match connection.query_row(
        "SELECT stream_key FROM event_streams WHERE public_id = ?1",
        [conversation_id],
        |row| row.get(0),
    ) {
        Ok(key) => Some(key),
        Err(nessa_local_database::rusqlite::Error::QueryReturnedNoRows) => None,
        Err(error) => return Err(error.to_string()),
    };
    let Some(key) = key else {
        return Ok(());
    };
    connection
        .execute("DELETE FROM event_records WHERE stream_key = ?1", [key])
        .map_err(|error| error.to_string())?;
    connection
        .execute(
            "DELETE FROM event_stream_names WHERE public_id = ?1",
            [conversation_id],
        )
        .map_err(|error| error.to_string())?;
    connection
        .execute(
            "DELETE FROM event_streams WHERE public_id = ?1",
            [conversation_id],
        )
        .map_err(|error| error.to_string())?;
    Ok(())
}

/// The serving database already holds this conversation's stream.
pub(crate) fn serving_has_stream(namespace: &Path, conversation_id: &str) -> bool {
    let path = namespace
        .join("conversations")
        .join("sessions")
        .join("records.sqlite3");
    if !path.is_file() {
        return false;
    }
    let Ok(connection) = Connection::open_with_flags(
        &path,
        nessa_local_database::rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    ) else {
        return false;
    };
    connection
        .query_row(
            "SELECT COUNT(*) FROM event_streams WHERE public_id = ?1",
            [conversation_id],
            |row| row.get::<_, i64>(0),
        )
        .unwrap_or(0)
        > 0
}

fn journal_digest(live: &Path) -> Result<String, String> {
    let bytes = fs::read(live.join("journal.txt")).map_err(|error| error.to_string())?;
    Ok(Fingerprint::of(&bytes).hex())
}

fn marker_digest(conversations: &Path) -> Option<String> {
    let text = fs::read_to_string(conversations.join("restore-install.txt")).ok()?;
    let mut lines = text.lines();
    if lines.next() != Some(INSTALL_HEADER) {
        return None;
    }
    lines.next().map(str::to_owned)
}

fn write_install_marker(conversations: &Path, live: &Path) -> Result<(), String> {
    let Ok(digest) = journal_digest(live) else {
        return Ok(());
    };
    let path = conversations.join("restore-install.txt");
    fs::write(&path, format!("{INSTALL_HEADER}\n{digest}\n")).map_err(|error| error.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600))
            .map_err(|error| error.to_string())?;
    }
    Ok(())
}

fn deferred_ids(live: &Path) -> Result<Vec<String>, String> {
    let path = live.join("deferred.txt");
    if !path.is_file() {
        return Ok(Vec::new());
    }
    let text = fs::read_to_string(path).map_err(|error| error.to_string())?;
    decode_deferred(&text)
        .map(|lines| lines.into_iter().map(|line| line.conversation_id).collect())
        .map_err(|error| error.cause().to_owned())
}

fn install_metadata(path: &Path, live: &Path) -> Result<(), String> {
    if path.exists() {
        return Ok(());
    }
    // The catalogue is published by rename. A stop while the rows are being
    // written leaves only the partial file, so the next startup installs again
    // instead of treating an empty database as finished.
    let mut partial_name = path.as_os_str().to_owned();
    partial_name.push(".partial");
    let partial = PathBuf::from(partial_name);
    let _ = fs::remove_file(&partial);
    let installed = write_metadata(&partial, live);
    if let Err(error) = installed {
        let _ = fs::remove_file(&partial);
        return Err(error);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&partial, fs::Permissions::from_mode(0o600))
            .map_err(|error| error.to_string())?;
    }
    fs::rename(&partial, path).map_err(|error| error.to_string())
}

fn write_metadata(path: &Path, live: &Path) -> Result<(), String> {
    nessa_local_storage::open(path, nessa_local_storage::OpenMode::CreateNew)
        .map_err(|error| error.to_string())?;
    let connection = Connection::open(path).map_err(|error| error.to_string())?;
    connection
        .execute_batch(METADATA_SCHEMA)
        .map_err(|error| error.to_string())?;
    let restored = metadata_rows(live)?;
    let mut rows = restored.rows;
    for fence in &restored.fences {
        if ConversationId::new(&fence.id).is_err() {
            continue;
        }
        if rows.iter().any(|row| row.id == fence.id) {
            continue;
        }
        // The staged tree keeps the tombstone and omits the conversation it
        // fences. The serving catalogue needs the row the deletion references.
        rows.push(MetadataRow {
            id: fence.id.clone(),
            organization: "restored".into(),
            owner_kind: "person".into(),
            owner_id: "restored".into(),
            agent: "restored".into(),
            model: "restored".into(),
            approval_mode: "ask".into(),
            app_namespace: AppNamespace::DEFAULT.as_str().into(),
            creation_revision: 1,
            change_revision: 1,
            title: None,
            preview: None,
            updated_at_ms: 0,
            archived: 0,
            record_summary: false,
        });
    }
    for id in deferred_ids(live)? {
        // A deferred stream is not a conversation unless its id is one.
        // Command-control streams (`nessa:commands:…`) share an oversized
        // session file and must not become catalogue rows: pagination rejects
        // an id that is not a conversation UUID.
        if ConversationId::new(&id).is_err() {
            continue;
        }
        if !rows.iter().any(|row| row.id == id) {
            rows.push(MetadataRow {
                id,
                organization: "restored".into(),
                owner_kind: "person".into(),
                owner_id: "restored".into(),
                agent: "restored".into(),
                model: "restored".into(),
                approval_mode: "ask".into(),
                app_namespace: AppNamespace::DEFAULT.as_str().into(),
                creation_revision: 1,
                change_revision: 1,
                title: None,
                preview: None,
                updated_at_ms: 0,
                archived: 0,
                record_summary: true,
            });
        }
    }
    let transaction = connection
        .unchecked_transaction()
        .map_err(|error| error.to_string())?;
    let mut owner_heads = BTreeMap::<(String, String, String), i64>::new();
    for row in &rows {
        let head = owner_heads
            .entry((
                row.organization.clone(),
                row.owner_kind.clone(),
                row.owner_id.clone(),
            ))
            .or_insert(0);
        *head = (*head).max(row.change_revision);
    }
    for ((organization, owner_kind, owner_id), head) in &owner_heads {
        transaction
            .execute(
                "INSERT OR IGNORE INTO catalogue_owners (organization_id, owner_kind, owner_id, head)
                 VALUES (?1, ?2, ?3, ?4)",
                params![organization, owner_kind, owner_id, head],
            )
            .map_err(|error| error.to_string())?;
    }
    let fences: BTreeMap<&str, &DeletionFenceRow> = restored
        .fences
        .iter()
        .filter(|fence| ConversationId::new(&fence.id).is_ok())
        .map(|fence| (fence.id.as_str(), fence))
        .collect();
    for row in &rows {
        transaction
            .execute(
                "INSERT OR IGNORE INTO conversations (
                    id, organization_id, owner_kind, owner_id, creator_surface, creator_id, creation_action,
                    creation_requested_at_ms, agent, model, approval_mode,
                    creation_revision, change_revision, app_namespace,
                    creation_owner_kind, creation_owner_id
                 ) VALUES (?1, ?2, ?3, ?4, 'restore', ?4, 'backup.restore.accept', 0, ?5, ?6, ?7, ?8, ?9, ?10, ?3, ?4)",
                params![
                    row.id,
                    row.organization,
                    row.owner_kind,
                    row.owner_id,
                    row.agent,
                    row.model,
                    row.approval_mode,
                    row.creation_revision,
                    row.change_revision,
                    row.app_namespace
                ],
            )
            .map_err(|error| error.to_string())?;
        if row.record_summary {
            transaction
                .execute(
                    "INSERT OR IGNORE INTO summaries (
                        conversation_id, title, preview, updated_at_ms, archived
                     ) VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![
                        row.id,
                        row.title,
                        row.preview,
                        row.updated_at_ms,
                        row.archived
                    ],
                )
                .map_err(|error| error.to_string())?;
        }
        if let Some(fence) = fences.get(row.id.as_str()) {
            let (provider_session, provider_erasure, erased) = if fence.erased {
                ("absent", Some("no_provider_session"), 1)
            } else {
                ("unread", None, 0)
            };
            transaction
                .execute(
                    "INSERT INTO deletions (
                        conversation_id, organization, initiator, surface, request,
                        requested_at_ms, provider_session, provider_session_id,
                        provider_erasure, erased, with_artifacts
                     ) VALUES (?1, ?2, ?3, 'restore', 'backup.restore.accept', ?8, ?4, NULL, ?5, ?6, ?7)",
                    params![
                        row.id,
                        row.organization,
                        row.owner_id,
                        provider_session,
                        provider_erasure,
                        erased,
                        fence.with_artifacts,
                        fence.deleted_at_ms
                    ],
                )
                .map_err(|error| error.to_string())?;
        }
    }
    transaction.commit().map_err(|error| error.to_string())?;
    Ok(())
}

struct MetadataRow {
    id: String,
    organization: String,
    owner_kind: String,
    owner_id: String,
    agent: String,
    model: String,
    approval_mode: String,
    app_namespace: String,
    creation_revision: i64,
    change_revision: i64,
    title: Option<String>,
    preview: Option<String>,
    updated_at_ms: i64,
    archived: i64,
    record_summary: bool,
}

struct RestoredMetadata {
    rows: Vec<MetadataRow>,
    fences: Vec<DeletionFenceRow>,
}

struct DeletionFenceRow {
    id: String,
    erased: bool,
    with_artifacts: bool,
    deleted_at_ms: i64,
}

struct ConversationFields {
    organization: String,
    owner_kind: String,
    owner_id: String,
    agent: String,
    model: String,
    approval_mode: String,
    app_namespace: String,
    creation_revision: i64,
    change_revision: i64,
}

struct SummaryFields {
    title: Option<String>,
    preview: Option<String>,
    updated_at_ms: i64,
    archived: i64,
}

enum Classified {
    Conversation(String),
    Summary(String),
    Tombstone(String),
    Ignore,
}

/// Conversation rows and summary rows are separate export records. A summary
/// names the same conversation and nothing else: its missing owner must not
/// become the conversation, and the conversation's empty title must not hide
/// the saved one. Directory order does not choose.
fn metadata_rows(live: &Path) -> Result<RestoredMetadata, String> {
    let directory = live.join("records").join("conversation-metadata");
    let Ok(entries) = fs::read_dir(directory) else {
        return Ok(RestoredMetadata {
            rows: Vec::new(),
            fences: Vec::new(),
        });
    };
    let mut paths = Vec::new();
    for entry in entries.flatten() {
        if entry.path().is_file() {
            paths.push(entry.path());
        }
    }
    paths.sort();
    let mut conversations = BTreeMap::new();
    let mut summaries = BTreeMap::new();
    let mut fences = BTreeMap::new();
    for path in paths {
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        let Ok(bytes) = fs::read(&path) else {
            continue;
        };
        let Ok(value) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
            continue;
        };
        match classify(name, &value) {
            Classified::Conversation(id) => {
                let Some(fields) = conversation_fields(&value) else {
                    continue;
                };
                conversations.entry(id).or_insert(fields);
            }
            Classified::Summary(id) => {
                summaries.entry(id).or_insert(summary_fields(&value));
            }
            Classified::Tombstone(id) => {
                let said = |field| value.get(field).and_then(|item| item.as_bool()) == Some(true);
                let deleted_at_ms = value.get("deletedAtMs").and_then(|item| item.as_i64());
                fences.entry(id.clone()).or_insert(DeletionFenceRow {
                    id,
                    erased: said("erased"),
                    with_artifacts: said("withArtifacts"),
                    deleted_at_ms: deleted_at_ms.unwrap_or(0),
                });
            }
            Classified::Ignore => {}
        }
    }
    let rows = conversations
        .into_iter()
        .map(|(id, conversation)| {
            let summary = summaries.remove(&id);
            MetadataRow {
                id,
                organization: conversation.organization,
                owner_kind: conversation.owner_kind,
                owner_id: conversation.owner_id,
                agent: conversation.agent,
                model: conversation.model,
                approval_mode: conversation.approval_mode,
                app_namespace: conversation.app_namespace,
                creation_revision: conversation.creation_revision,
                change_revision: conversation.change_revision,
                title: summary.as_ref().and_then(|summary| summary.title.clone()),
                preview: summary.as_ref().and_then(|summary| summary.preview.clone()),
                updated_at_ms: summary
                    .as_ref()
                    .map(|summary| summary.updated_at_ms)
                    .unwrap_or(0),
                archived: summary
                    .as_ref()
                    .map(|summary| summary.archived)
                    .unwrap_or(0),
                record_summary: true,
            }
        })
        .collect();
    Ok(RestoredMetadata {
        rows,
        fences: fences.into_values().collect(),
    })
}

fn classify(file_name: &str, value: &serde_json::Value) -> Classified {
    if let Ok(decoded) = decode_identity(file_name, 512) {
        if let Some(classified) = classified_name(&decoded, value) {
            return classified;
        }
    }
    classified_body(value)
}

fn classified_name(name: &str, value: &serde_json::Value) -> Option<Classified> {
    if let Some(rest) = name.strip_prefix("conversation-") {
        return Some(match text(value, "id") {
            Some(id) if id == rest => Classified::Conversation(id),
            _ => Classified::Ignore,
        });
    }
    if let Some(rest) = name.strip_prefix("summary-") {
        return Some(match text(value, "conversationId") {
            Some(id) if id == rest => Classified::Summary(id),
            _ => Classified::Ignore,
        });
    }
    if let Some(rest) = name.strip_prefix("tombstone-") {
        return Some(match text(value, "conversationId") {
            Some(id) if id == rest => Classified::Tombstone(id),
            _ => Classified::Ignore,
        });
    }
    None
}

fn classified_body(value: &serde_json::Value) -> Classified {
    if value.get("erased").is_some() && value.get("agent").is_none() {
        if let Some(id) = text(value, "conversationId") {
            return Classified::Tombstone(id);
        }
        return Classified::Ignore;
    }
    if value.get("agent").is_some() {
        if let Some(id) = text(value, "id") {
            return Classified::Conversation(id);
        }
    }
    if value.get("id").is_none() {
        if let Some(id) = text(value, "conversationId") {
            return Classified::Summary(id);
        }
    }
    Classified::Ignore
}

fn conversation_fields(value: &serde_json::Value) -> Option<ConversationFields> {
    let creation_revision = positive(value, "creationRevision").unwrap_or(1);
    let change_revision = positive(value, "changeRevision")
        .unwrap_or(creation_revision)
        .max(creation_revision);
    let app_namespace = match value.get("appNamespace") {
        // Legacy pre-v13 backups predate namespaces and belong to default nessa.
        None => AppNamespace::DEFAULT,
        Some(raw) => AppNamespace::parse(raw.as_str()?).ok()?,
    };
    Some(ConversationFields {
        organization: text(value, "organizationId")?,
        owner_kind: match value.get("owner")?.get("kind")?.as_str()? {
            kind @ ("person" | "group") => kind.to_owned(),
            _ => return None,
        },
        owner_id: text(value.get("owner")?, "id")?,
        agent: text(value, "agent")?,
        model: text(value, "model").unwrap_or_else(|| "restored".into()),
        approval_mode: match text(value, "approvalMode").as_deref() {
            Some(mode @ ("ask" | "auto" | "full")) => mode.to_owned(),
            _ => "ask".into(),
        },
        app_namespace: app_namespace.as_str().to_owned(),
        creation_revision,
        change_revision,
    })
}

fn summary_fields(value: &serde_json::Value) -> SummaryFields {
    SummaryFields {
        title: text(value, "title"),
        preview: text(value, "preview"),
        updated_at_ms: value
            .get("updatedAtMs")
            .and_then(|item| item.as_i64())
            .unwrap_or(0),
        archived: i64::from(value.get("archived").and_then(|item| item.as_bool()) == Some(true)),
    }
}

fn positive(value: &serde_json::Value, name: &str) -> Option<i64> {
    value
        .get(name)
        .and_then(|item| item.as_i64())
        .filter(|number| *number > 0)
}

fn text(value: &serde_json::Value, name: &str) -> Option<String> {
    value
        .get(name)
        .and_then(|item| item.as_str())
        .map(str::to_owned)
}

/// One gate for the shared serving file. Two first fetches otherwise both
/// see it missing, and the second treats the first's copy as its own
/// conversation instead of merging.
fn serving_database() -> &'static Mutex<()> {
    static GATE: Mutex<()> = Mutex::new(());
    &GATE
}

fn merge_stream(
    namespace: &Path,
    serving: &Path,
    published: &Path,
    conversation_id: &str,
) -> Result<Merged, String> {
    let _gate = serving_database()
        .lock()
        .map_err(|_| "the serving database lock was poisoned".to_owned())?;
    // The fence is decided before this transaction commits. A conversation
    // already deleted is not inserted, and a stream an earlier attempt
    // committed is removed here, not after the commit.
    let deleted = deletion_fenced(namespace, conversation_id)?;
    if !serving.exists() {
        let mut merged = Merged::Kept;
        publish_copy(published, serving, || {
            if !deletion_fenced(namespace, conversation_id)? {
                return Ok(None);
            }
            merged = Merged::Deleted;
            Ok(Some(conversation_id.to_owned()))
        })?;
        return Ok(merged);
    }
    if deleted {
        delete_serving_stream(serving, conversation_id)?;
        return Ok(Merged::Deleted);
    }
    let published = published
        .to_str()
        .ok_or_else(|| "session path is not Unicode".to_owned())?;
    let mut connection = Connection::open(serving).map_err(|error| error.to_string())?;
    connection
        .execute("ATTACH DATABASE ?1 AS fetched", params![published])
        .map_err(|error| error.to_string())?;
    // The stream, its name, and its records are one conversation. A stop
    // between those inserts used to leave the stream in place, and the next
    // open treated that fragment as the whole history.
    let merged = (|| -> Result<Merged, String> {
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|error| error.to_string())?;
        let present: i64 = transaction
            .query_row(
                "SELECT COUNT(*) FROM event_streams WHERE public_id = ?1",
                params![conversation_id],
                |row| row.get(0),
            )
            .map_err(|error| error.to_string())?;
        if present == 0 {
            transaction
                .execute(
                    "INSERT INTO event_streams (public_id, incarnation, floor, tail, retired)
                     SELECT public_id, incarnation, floor, tail, COALESCE(retired, 0)
                     FROM fetched.event_streams WHERE public_id = ?1",
                    params![conversation_id],
                )
                .map_err(|error| error.to_string())?;
            let key: i64 = transaction
                .query_row(
                    "SELECT stream_key FROM event_streams WHERE public_id = ?1",
                    params![conversation_id],
                    |row| row.get(0),
                )
                .map_err(|error| error.to_string())?;
            transaction
                .execute(
                    "INSERT OR IGNORE INTO event_stream_names (
                        public_id, latest_incarnation, active_stream_key
                     )
                     SELECT public_id, latest_incarnation, ?2
                     FROM fetched.event_stream_names WHERE public_id = ?1",
                    params![conversation_id, key],
                )
                .map_err(|error| error.to_string())?;
            transaction
                .execute(
                    "INSERT INTO event_records (
                        stream_key, offset, event_id, schema_id, schema_version, payload
                     )
                     SELECT ?2, offset, event_id, schema_id, schema_version, payload
                     FROM fetched.event_records
                     WHERE stream_key = (
                        SELECT stream_key FROM fetched.event_streams WHERE public_id = ?1
                     )",
                    params![conversation_id, key],
                )
                .map_err(|error| error.to_string())?;
        }
        // The inserts above are not durable until this commit. A fence that
        // landed while they were copied is excluded in the same transaction.
        let deleted = deletion_fenced(namespace, conversation_id)?;
        if deleted {
            delete_stream(&transaction, conversation_id)?;
        }
        transaction.commit().map_err(|error| error.to_string())?;
        Ok(if deleted {
            Merged::Deleted
        } else {
            Merged::Kept
        })
    })();
    let detached = connection
        .execute("DETACH DATABASE fetched", [])
        .map_err(|error| error.to_string());
    match (merged, detached) {
        (Ok(merged), Ok(_)) => Ok(merged),
        (Err(error), _) => Err(error),
        (Ok(_), Err(error)) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use super::conversation_fields;
    use serde_json::json;

    fn exported(app_namespace: Option<&str>) -> serde_json::Value {
        let mut value = json!({
            "organizationId": "org",
            "owner": {"kind": "person", "id": "alice"},
            "agent": "claude",
            "model": "test-model",
            "approvalMode": "ask",
            "creationRevision": 1,
            "changeRevision": 2,
        });
        if let Some(app_namespace) = app_namespace {
            value["appNamespace"] = json!(app_namespace);
        }
        value
    }

    #[test]
    fn conversation_fields_keep_an_extension_app_namespace() {
        let fields = conversation_fields(&exported(Some("acme"))).expect("restorable");
        assert_eq!(fields.app_namespace, "acme");
    }

    #[test]
    fn conversation_fields_default_a_legacy_row_to_nessa() {
        let fields = conversation_fields(&exported(None)).expect("restorable");
        assert_eq!(fields.app_namespace, "nessa");
    }

    #[test]
    fn conversation_fields_skip_an_invalid_app_namespace() {
        assert!(conversation_fields(&exported(Some("Invalid Uppercase"))).is_none());
        assert!(conversation_fields(&json!({
            "organizationId": "org",
            "owner": {"kind": "person", "id": "alice"},
            "agent": "claude",
            "appNamespace": 7,
        }))
        .is_none());
    }
}
