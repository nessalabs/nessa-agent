use nessa_artifacts::{
    application::{
        ArtifactBytes, ArtifactOwner, ArtifactRecords, ArtifactStore, ArtifactStoreError,
        RecordsError,
    },
    application::{
        ArtifactWrite, VersionAsk, VersionDraft, WriteRequest, WriteTarget, WritingChat, Written,
    },
    domain::{Refusal, WholeWriter},
    infrastructure::{
        ArtifactFiles, BytesFault, Faults, FaultyBytes, FaultyRecords, MemoryBytes, MemoryRecords,
        RecordsFault, SqlArtifactRecords, SCHEMA,
    },
};
use nessa_auth::domain::{AppNamespace, GroupId, OrganizationId, Owner, OwnerRef, PrincipalId};
use nessa_protocol::conversation::domain::ConversationId;
use nessa_sdk::application::agent_execution::{
    permissions::ActionContext,
    sessions::{ArtifactId, ArtifactName, ArtifactReplacement, ArtifactSource},
};
use nessa_sdk::domain::{agent_execution::leases::LeaseId, common::value_objects::MediaType};
use nessa_sql::{BlockingDatabase, Epoch, PoolOptions, PostgresTarget, SqlStore};
use std::sync::{
    atomic::{AtomicU32, Ordering},
    Arc,
};

pub struct World {
    pub kind: &'static str,
    pub store: ArtifactStore,
    pub records: Arc<dyn ArtifactRecords>,
    pub bytes: Arc<dyn ArtifactBytes>,
    pub records_faults: Faults<RecordsFault>,
    pub bytes_faults: Faults<BytesFault>,
    pub sql: Option<SqlStore>,
    schema: Option<PostgresTarget>,
    _directory: Option<tempfile::TempDir>,
}

impl Drop for World {
    fn drop(&mut self) {
        let Some(target) = self.schema.take() else {
            return;
        };
        let (database, schema) = (target.database.clone(), target.schema);
        let dropped = target.database.run(async move {
            let client = database.pool().get().await.unwrap();
            client
                .batch_execute(&format!("DROP SCHEMA \"{schema}\" CASCADE"))
                .await
                .unwrap();
        });
        if !std::thread::panicking() {
            dropped.unwrap();
        }
    }
}

impl World {
    fn over(
        kind: &'static str,
        records: Arc<dyn ArtifactRecords>,
        bytes: Arc<dyn ArtifactBytes>,
        sql: Option<SqlStore>,
        directory: Option<tempfile::TempDir>,
    ) -> Self {
        let (records_faults, bytes_faults) = (Faults::default(), Faults::default());
        let mut world = Self {
            kind,
            store: ArtifactStore::new(records.clone(), bytes.clone()),
            records,
            bytes,
            records_faults,
            bytes_faults,
            sql,
            schema: None,
            _directory: directory,
        };
        world.store = world.restarted();
        world
    }

    pub fn restarted(&self) -> ArtifactStore {
        ArtifactStore::new(
            Arc::new(FaultyRecords::new(
                self.records.clone(),
                self.records_faults.clone(),
            )),
            Arc::new(FaultyBytes::new(
                self.bytes.clone(),
                self.bytes_faults.clone(),
            )),
        )
    }

    pub async fn files(&self) -> usize {
        self.bytes.list().await.unwrap().len()
    }

    pub async fn publish(&self, chat: u8, name: &str, text: &str) -> Written {
        self.store
            .write(text.into(), publish(chat, name))
            .await
            .unwrap()
    }

    pub async fn text(&self, id: ArtifactId, version: u32) -> String {
        let (_, bytes) = self.store.read(id, version, 0, 1 << 20).await.unwrap();
        String::from_utf8(bytes).unwrap()
    }
}

fn private(name: &str) -> (tempfile::TempDir, std::path::PathBuf) {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join(name);
    nessa_local_storage::create_directory(&path).unwrap();
    (directory, path)
}

pub fn memory() -> World {
    World::over(
        "memory",
        Arc::<MemoryRecords>::default(),
        Arc::<MemoryBytes>::default(),
        None,
        None,
    )
}

pub fn sqlite() -> World {
    let (directory, root) = private("artifacts");
    let sql = SqlStore::sqlite(
        &root.join("artifacts.sqlite3"),
        SCHEMA,
        Epoch::new(1).unwrap(),
    )
    .unwrap();
    World::over(
        "sqlite",
        Arc::new(SqlArtifactRecords::new(sql.clone())),
        Arc::new(ArtifactFiles::open(root.join("files")).unwrap()),
        Some(sql),
        Some(directory),
    )
}

pub fn postgres() -> Option<World> {
    static MADE: AtomicU32 = AtomicU32::new(0);
    let url = std::env::var("NESSA_POSTGRES_URL").ok()?;
    let target = PostgresTarget {
        database: BlockingDatabase::open(&url, PoolOptions::default()).unwrap(),
        schema: format!(
            "artifacts_{}_{}",
            std::process::id(),
            MADE.fetch_add(1, Ordering::Relaxed)
        ),
    };
    let (directory, root) = private("artifacts");
    let sql = SqlStore::postgres(&target, SCHEMA, Epoch::new(1).unwrap()).unwrap();
    let mut world = World::over(
        "postgres",
        Arc::new(SqlArtifactRecords::new(sql.clone())),
        Arc::new(ArtifactFiles::open(root.join("files")).unwrap()),
        Some(sql),
        Some(directory),
    );
    world.schema = Some(target);
    Some(world)
}

pub fn worlds() -> Vec<World> {
    [Some(memory()), Some(sqlite()), postgres()]
        .into_iter()
        .flatten()
        .collect()
}

pub fn chat(n: u8) -> ConversationId {
    ConversationId::new(&format!("00000000-0000-4000-8000-0000000000{n:02x}")).unwrap()
}

pub fn organization() -> OrganizationId {
    OrganizationId::new("org").unwrap()
}

fn ours(owner: Owner) -> ArtifactOwner {
    ArtifactOwner {
        owner,
        app: AppNamespace::Nessa,
    }
}

pub fn ann() -> ArtifactOwner {
    ours(Owner::person(
        organization(),
        PrincipalId::new("ann").unwrap(),
    ))
}

pub fn team() -> ArtifactOwner {
    ours(Owner::new(
        organization(),
        OwnerRef::Group(GroupId::new("team").unwrap()),
    ))
}

pub fn by(request: &str) -> ActionContext {
    ActionContext::new("ann", "desktop", request).unwrap()
}

pub fn name(text: &str) -> ArtifactName {
    ArtifactName::new(text).unwrap()
}

pub fn fresh() -> ArtifactId {
    static NEXT: AtomicU32 = AtomicU32::new(1);
    let mut bytes = [0; 16];
    bytes[..4].copy_from_slice(&NEXT.fetch_add(1, Ordering::Relaxed).to_be_bytes());
    ArtifactId::from_bytes(bytes)
}

pub fn draft(media_type: &str) -> VersionDraft {
    VersionDraft {
        media_type: MediaType::parse(media_type).unwrap(),
        source: ArtifactSource::Lease {
            lease: LeaseId::new("lease").unwrap(),
            turn: None,
        },
        author: by("write"),
        contributors: Vec::new(),
        recorded_at_ms: 1_000,
    }
}

pub fn publish(chat_number: u8, called: &str) -> ArtifactWrite {
    publish_as(chat_number, called, ann())
}

pub fn publish_as(chat_number: u8, called: &str, owner: ArtifactOwner) -> ArtifactWrite {
    ArtifactWrite {
        target: WriteTarget::Named {
            conversation: chat(chat_number),
            owner,
            name: name(called),
            fresh: fresh(),
            project: None,
        },
        ask: VersionAsk::Publish,
        request: None,
        version: draft("text/plain"),
    }
}

pub fn replacement() -> ArtifactReplacement {
    ArtifactReplacement::between(b"one\n\ntwo", b"one\n\nthree")
}

pub fn revise(id: ArtifactId, base: u32) -> ArtifactWrite {
    ArtifactWrite {
        target: WriteTarget::Artifact { id, chat: None },
        ask: VersionAsk::Whole {
            base,
            by: WholeWriter::Agent,
            replaced: Some(replacement()),
        },
        request: None,
        version: draft("text/plain"),
    }
}

pub fn asked(write: ArtifactWrite, request: &str) -> ArtifactWrite {
    asked_for(write, request, request)
}

pub fn asked_for(write: ArtifactWrite, request: &str, ask: &str) -> ArtifactWrite {
    ArtifactWrite {
        request: Some(WriteRequest::new(request, ask.as_bytes()).unwrap()),
        ..write
    }
}

pub fn from_chat(write: ArtifactWrite, chat_number: u8) -> ArtifactWrite {
    from_chat_of(write, chat_number, ann().owner)
}

pub fn from_chat_of(write: ArtifactWrite, chat_number: u8, owner: Owner) -> ArtifactWrite {
    let WriteTarget::Artifact { id, .. } = write.target else {
        panic!("only a write to one artifact is moved to a chat")
    };
    ArtifactWrite {
        target: WriteTarget::Artifact {
            id,
            chat: Some(WritingChat {
                conversation: chat(chat_number),
                owner,
            }),
        },
        ..write
    }
}

pub fn refused(refusal: Refusal) -> ArtifactStoreError {
    ArtifactStoreError::Records(RecordsError::Refused(refusal))
}
