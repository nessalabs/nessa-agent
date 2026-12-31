use crate::conversation::application::{
    derived_id, AgentToolRequest, AgentToolSource, AppHoldings, ConversationError,
    ConversationFuture, ConversationService, LIST_RECORDS_TOOL, READ_RECORD_TOOL,
    WRITE_RECORD_TOOL,
};
use crate::mcp_servers::application::{BuiltInFuture, BuiltInServer};
use nessa_app_package::{
    read_record_value, AppRecord, RecordKey, RecordPrefix, RecordValue, RecordWriter,
    MAX_RECORD_KEY_BYTES,
};
use nessa_apps_core::record::{Cursor, Expected};
use nessa_auth::domain::{AudienceId, OrganizationId, PrincipalId};
use nessa_auth_adapters::local::AppStore;
use nessa_conversation::domain::ChannelId;
use nessa_installed_apps::application::{reason, AppsError, InstalledApps};
use nessa_installed_apps::records::RecordsError;
use nessa_sdk::sessions::SessionId;
use nessa_session_view::domain::ConversationId;
use nessa_types::app_identity::ExtensionAppId;
use nessa_types::app_rights::PluginRight;
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::{Arc, OnceLock};
use tokio::sync::watch;

const SERVER_NAME: &str = "nessa-records";
const MAX_RESULT_BYTES: usize = nessa_sdk::tools::MAX_STRUCTURED_RESULT_BYTES;
const LIST: &str = "list_records";
const READ: &str = "read_record";
const WRITE: &str = "write_record";

pub(super) struct AppsByPrincipal {
    pub(super) apps: Arc<InstalledApps>,
    pub(super) store: Arc<AppStore>,
    pub(super) organization: OrganizationId,
    pub(super) audience: AudienceId,
}

fn named_by(
    apps: Vec<ExtensionAppId>,
    principal: &PrincipalId,
    principal_of: impl Fn(&ExtensionAppId) -> Result<PrincipalId, AppsError>,
) -> Result<Option<ExtensionAppId>, AppsError> {
    for app in apps {
        if &principal_of(&app)? == principal {
            return Ok(Some(app));
        }
    }
    Ok(None)
}

impl AppsByPrincipal {
    async fn app(&self, principal: &PrincipalId) -> Result<Option<ExtensionAppId>, AppsError> {
        let ids = self
            .apps
            .installed()
            .await?
            .into_iter()
            .map(|installed| {
                ExtensionAppId::new(installed.app_id).map_err(|_| AppsError::StorageUnavailable)
            })
            .collect::<Result<Vec<_>, _>>()?;
        named_by(ids, principal, |app| {
            self.store
                .app_principal_for(&self.organization, &self.audience, app)
                .map_err(|_| AppsError::CredentialsUnavailable)
        })
    }

    async fn holds_now(&self, principal: &PrincipalId) -> Result<Vec<PluginRight>, AppsError> {
        match self.app(principal).await? {
            Some(app) => self.apps.holds(&app).await,
            None => Ok(Vec::new()),
        }
    }

    #[cfg(unix)]
    pub(super) fn lent_names(
        &self,
        policy: Arc<dyn nessa_app_package::LentToolPolicyEvaluator>,
        command: String,
    ) -> Arc<dyn nessa_conversation::application::LentToolNames> {
        Arc::new(nessa_gateway::product::lent_tools::LentNames {
            apps: self.apps.clone(),
            organization: self.organization.clone(),
            audience: self.audience.clone(),
            clock: Arc::new(super::local_auth::SystemClock),
            policy,
            command,
        })
    }

    async fn project_now(&self, principal: &PrincipalId) -> Result<Option<ChannelId>, AppsError> {
        let Some(app) = self.app(principal).await? else {
            return Ok(None);
        };
        let setup = match self.apps.read_setup(&app).await {
            Ok(setup) => setup,
            Err(AppsError::NotInstalled) => return Ok(None),
            Err(error) => return Err(error),
        };
        let project = setup.project_id.map(|id| ChannelId::new(&id));
        project
            .transpose()
            .map_err(|_| AppsError::StorageUnavailable)
    }
}

impl AppHoldings for AppsByPrincipal {
    fn holds<'a>(&'a self, app: &'a PrincipalId) -> ConversationFuture<'a, Vec<PluginRight>> {
        Box::pin(async move {
            self.holds_now(app)
                .await
                .map_err(|_| ConversationError::Unavailable)
        })
    }
    fn project_of<'a>(&'a self, app: &'a PrincipalId) -> ConversationFuture<'a, Option<ChannelId>> {
        Box::pin(async move {
            self.project_now(app)
                .await
                .map_err(|_| ConversationError::Unavailable)
        })
    }
}

pub(super) struct RecordTools {
    conversations: OnceLock<ConversationService>,
    apps: OnceLock<Arc<AppsByPrincipal>>,
}

impl RecordTools {
    pub(super) fn new() -> Arc<Self> {
        Arc::new(Self {
            conversations: OnceLock::new(),
            apps: OnceLock::new(),
        })
    }

    pub(super) fn attach(&self, service: ConversationService, apps: Arc<AppsByPrincipal>) {
        assert!(
            self.conversations.set(service).is_ok(),
            "conversations wired once"
        );
        assert!(self.apps.set(apps).is_ok(), "apps wired once");
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ListInput {
    #[serde(default)]
    prefix: String,
    #[serde(default)]
    after: Option<CursorInput>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CursorInput {
    revision: u64,
    deletions: u64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReadInput {
    key: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct WriteInput {
    key: String,
    value: Value,
    #[serde(default)]
    if_revision: Option<u64>,
}

enum Request {
    List {
        prefix: RecordPrefix,
        after: Option<Cursor>,
    },
    Read {
        key: RecordKey,
    },
    Write {
        key: RecordKey,
        value: RecordValue,
        expected: Expected,
    },
}

struct Refused {
    code: &'static str,
    revision: Option<u64>,
}

fn refused(code: &'static str) -> Refused {
    Refused {
        code,
        revision: None,
    }
}

impl From<RecordsError> for Refused {
    fn from(error: RecordsError) -> Self {
        match error {
            RecordsError::Conflict { held } => Self {
                code: "record_conflict",
                revision: Some(held.unwrap_or(0)),
            },
            RecordsError::TooLarge => refused("value_too_large"),
            RecordsError::Full => refused("records_full"),
            RecordsError::Apps(error) => refused(reason(error)),
        }
    }
}

fn parsed(tool: &str, arguments: Value) -> Result<Request, Refused> {
    let invalid = || refused("invalid_request");
    match tool {
        LIST => {
            let input: ListInput = serde_json::from_value(arguments).map_err(|_| invalid())?;
            Ok(Request::List {
                prefix: RecordPrefix::new(input.prefix).map_err(|_| refused("invalid_prefix"))?,
                after: input.after.map(|cursor| Cursor {
                    revision: cursor.revision,
                    deletions: cursor.deletions,
                }),
            })
        }
        READ => {
            let input: ReadInput = serde_json::from_value(arguments).map_err(|_| invalid())?;
            Ok(Request::Read {
                key: RecordKey::new(input.key).map_err(|_| refused("invalid_key"))?,
            })
        }
        WRITE => {
            let input: WriteInput = serde_json::from_value(arguments).map_err(|_| invalid())?;
            Ok(Request::Write {
                key: RecordKey::new(input.key).map_err(|_| refused("invalid_key"))?,
                value: read_record_value(input.value.to_string())
                    .map_err(|_| refused("value_too_large"))?,
                expected: Expected::if_revision(input.if_revision),
            })
        }
        _ => Err(invalid()),
    }
}

fn admitted_as(request: &Request) -> &'static str {
    match request {
        Request::List { .. } => LIST_RECORDS_TOOL,
        Request::Read { .. } => READ_RECORD_TOOL,
        Request::Write { .. } => WRITE_RECORD_TOOL,
    }
}

fn shown(record: &AppRecord) -> Result<Value, Refused> {
    let value: Value = serde_json::from_str(&record.json)
        .map_err(|_| refused(reason(AppsError::StorageUnavailable)))?;
    let mut shown = json!({"key": record.key, "revision": record.revision, "value": value});
    if let RecordWriter::Agent { chat } = &record.writer {
        shown["writtenBy"] = json!(chat);
    }
    Ok(shown)
}

fn page(found: nessa_app_package::RecordPage) -> Result<Value, Refused> {
    let mut records = Vec::new();
    let mut bytes = 0;
    let mut cut = None;
    let total = found.records.len();
    for record in &found.records {
        let entry = shown(record)?;
        bytes += entry.to_string().len();
        if bytes > MAX_RESULT_BYTES / 2 - 512 && !records.is_empty() {
            break;
        }
        cut = Some(record.revision);
        records.push(entry);
    }
    let more = found.more || records.len() < total;
    let revision = match cut {
        Some(revision) if more => revision,
        _ => found.cursor.revision,
    };
    Ok(json!({
        "records": records,
        "after": {"revision": revision, "deletions": found.cursor.deletions},
        "more": more,
        "restarted": found.restarted,
    }))
}

async fn run(
    service: ConversationService,
    apps: Arc<AppsByPrincipal>,
    source: ConversationId,
    call: String,
    tool: String,
    arguments: Value,
    stop: watch::Receiver<bool>,
) -> Result<Value, Refused> {
    let request = parsed(&tool, arguments)?;
    let command = derived_id(&(source.to_string(), &call, &tool));
    let admitted: AgentToolSource = service
        .admit_agent_tool(
            source,
            call.clone(),
            admitted_as(&request).to_owned(),
            None,
            AgentToolRequest {
                logical: call,
                command,
            },
            stop,
        )
        .await
        .map_err(|error| match error {
            ConversationError::NotFound => refused("records_not_allowed"),
            _ => refused("unavailable"),
        })?;
    let principal = admitted
        .made_for()
        .ok_or_else(|| refused("records_not_allowed"))?;
    let app = apps
        .app(principal)
        .await
        .map_err(|error| refused(reason(error)))?
        .ok_or_else(|| refused("records_not_allowed"))?;
    match request {
        Request::List { prefix, after } => page(apps.apps.records(app, prefix, after).await?),
        Request::Read { key } => {
            let record = apps.apps.record_at(app, key).await?;
            Ok(json!({"record": record.as_ref().map(shown).transpose()?}))
        }
        Request::Write {
            key,
            value,
            expected,
        } => {
            let writer = RecordWriter::Agent {
                chat: admitted.conversation().to_string(),
            };
            let revision = apps
                .apps
                .write_record(app, key, value, expected, writer)
                .await?;
            Ok(json!({"revision": revision}))
        }
    }
}

impl BuiltInServer for RecordTools {
    fn name(&self) -> &str {
        SERVER_NAME
    }

    fn configuration(&self) -> Vec<String> {
        vec!["records/1".into()]
    }

    fn tools(&self) -> Vec<Value> {
        let key = json!({"type": "string", "minLength": 1, "maxLength": MAX_RECORD_KEY_BYTES, "description": "Segments of letters, digits, . _ - joined by /, such as experiments/lr-sweep."});
        let tool = |name: &str,
                    description: &str,
                    properties: Value,
                    required: &[&str],
                    reads: bool| {
            json!({
                "name": name,
                "description": description,
                "inputSchema": {
                    "type": "object",
                    "properties": properties,
                    "required": required,
                    "additionalProperties": false,
                },
                "annotations": {"readOnlyHint": reads, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false},
            })
        };
        vec![
            tool(
                LIST,
                "List the records of the Nessa plugin this chat was made for, oldest change first. In any other chat every records tool is refused (records_not_allowed). When more is true, or later to see only what changed since, call again with after set to the answer's after. restarted means a record was deleted: the list began again.",
                json!({
                    "prefix": {"type": "string", "description": "Only keys that begin with this; it ends in /."},
                    "after": {"type": "object", "properties": {"revision": {"type": "integer", "minimum": 0}, "deletions": {"type": "integer", "minimum": 0}}, "required": ["revision", "deletions"], "additionalProperties": false},
                }),
                &[],
                true,
            ),
            tool(
                READ,
                "Read one record of the plugin this chat was made for. record is null when the key holds none.",
                json!({"key": key}),
                &["key"],
                true,
            ),
            tool(
                WRITE,
                "Keep a JSON value at a key in the records of the plugin this chat was made for, in place of what is there; the plugin's screen shows it. At most 24 KiB of JSON (value_too_large). ifRevision refuses the write (record_conflict, with the revision held now) unless the key holds that revision, 0 for no record: read the record again, then write.",
                json!({
                    "key": key,
                    "value": {"description": "Any JSON value."},
                    "ifRevision": {"type": "integer", "minimum": 0},
                }),
                &["key", "value"],
                false,
            ),
        ]
    }

    fn call(
        &self,
        session: &SessionId,
        call: String,
        tool: String,
        arguments: Value,
        stop: watch::Receiver<bool>,
    ) -> BuiltInFuture {
        let service = self.conversations.get().cloned();
        let apps = self.apps.get().cloned();
        let source = ConversationId::new(session.as_str());
        Box::pin(async move {
            let (Some(service), Some(apps), Ok(source)) = (service, apps, source) else {
                return answer(Err(refused("unavailable"))).into();
            };
            answer(run(service, apps, source, call, tool, arguments, stop).await).into()
        })
    }
}

fn answer(result: Result<Value, Refused>) -> Value {
    match result {
        Ok(value) => {
            json!({"isError": false, "content": [{"type": "text", "text": value.to_string()}], "structuredContent": value})
        }
        Err(Refused { code, revision }) => {
            let text = match revision {
                Some(revision) => format!("{code}: the key holds revision {revision} now"),
                None => code.to_owned(),
            };
            json!({"isError": true, "content": [{"type": "text", "text": text}]})
        }
    }
}

#[cfg(all(test, unix))]
#[path = "../../tests/composition/record_tools.rs"]
mod tests;
