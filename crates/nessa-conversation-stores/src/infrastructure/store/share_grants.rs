use super::cached::CachedSql;
use super::{
    cells, failed, next_revision, read, stored_time, time, unreadable, LocalConversationStore,
};
use crate::application::{
    AccessAction, ConversationCaller, ConversationError, ConversationFuture, GrantHeld,
    GrantLogEntry, GrantLogPlace, GrantLogRead, GrantUse, HeldGrant, OwnerAccess, ResourceKind,
    RevisionHold, ShareGrant, ShareGrantChange, ShareGrantList, ShareGrantReceipt,
    ShareGrantTransition, ShareGrants, GRANT_LOG_RETAINED, MAX_DRIVE_GRANTS_PER_CONVERSATION,
    MAX_POLICY_REVISION, MAX_SHARE_GRANTS_PER_CONVERSATION,
};
use crate::domain::{Capabilities, ShareAccess, ToolChoice, ToolPolicy, ToolPreset, ToolRules};
use nessa_auth_ports::application::ports::AccessHold;
use nessa_auth_ports::{domain::CredentialId, domain::PrincipalId, domain::MAX_IDENTIFIER_BYTES};
use nessa_conversation_core::ConversationId;
use nessa_data::local::rusqlite::{params, OptionalExtension, Transaction, TransactionBehavior};
use nessa_local_storage::{create_directory, open, sync_directory, OpenMode, PrivateTempFile};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::future::Future;
use std::io::{ErrorKind, Read, Write};
use std::path::Path;
use std::pin::Pin;
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Context, Poll};
use tokio::sync::watch;
use uuid::Uuid;

fn target_query(columns: &str) -> String {
    format!(
        "SELECT {columns} FROM grants.share_grants
        WHERE resource_kind = '{CONVERSATION}' AND resource_id = ?1
          AND ((NOT ?5 AND credential_id = ?3)
            OR (?5 AND ?4 IS NOT NULL AND receiver_id = ?4)
            OR (?5 AND ?4 IS NULL AND
                ((NOT ?6 AND credential_id = ?3)
                  OR (principal_id = ?2 AND receiver_id IS NULL))))
        ORDER BY (credential_id = ?3) DESC LIMIT 1"
    )
}

fn subject_key(principal: &str, receiver: Option<&str>) -> String {
    match receiver {
        Some(receiver) => format!("receiver:{receiver}"),
        None => format!("principal:{principal}"),
    }
}

type GrantGate = Arc<tokio::sync::Mutex<()>>;

pub(super) const CONVERSATION: &str = ResourceKind::Conversation.as_str();

type GrantKey = (String, String, String);

pub(super) struct GrantGates {
    gates: Mutex<HashMap<GrantKey, GrantGate>>,
}

type OwnedWait = Pin<Box<dyn Future<Output = tokio::sync::OwnedMutexGuard<()>> + Send>>;

struct GrantPermit {
    key: GrantKey,
    gates: Arc<GrantGates>,
    gate: Option<GrantGate>,
    guard: Option<tokio::sync::OwnedMutexGuard<()>>,
}

impl GrantGates {
    pub(super) fn new() -> Arc<Self> {
        Arc::new(Self {
            gates: Mutex::new(HashMap::new()),
        })
    }

    async fn lock(
        self: &Arc<Self>,
        kind: String,
        resource: String,
        subject: String,
    ) -> GrantPermit {
        let key = (kind, resource, subject);
        let gate = {
            let mut gates = self.gates.lock().unwrap_or_else(PoisonError::into_inner);
            if let Some(existing) = gates.get(&key) {
                Arc::clone(existing)
            } else {
                let gate = Arc::new(tokio::sync::Mutex::new(()));
                gates.insert(key.clone(), Arc::clone(&gate));
                gate
            }
        };
        LockWait::acquire(Arc::clone(self), key, gate).await
    }
}

struct LockWait {
    key: GrantKey,
    gates: Arc<GrantGates>,
    gate: Option<GrantGate>,
    waiting: Option<OwnedWait>,
}

impl LockWait {
    fn acquire(gates: Arc<GrantGates>, key: GrantKey, gate: GrantGate) -> Self {
        let waiting: OwnedWait = Box::pin(Arc::clone(&gate).lock_owned());
        Self {
            key,
            gates,
            gate: Some(gate),
            waiting: Some(waiting),
        }
    }
}

impl Future for LockWait {
    type Output = GrantPermit;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let this = self.get_mut();
        let ready = {
            let waiting = this
                .waiting
                .as_mut()
                .expect("a finished lock wait is not polled");
            waiting.as_mut().poll(cx)
        };
        match ready {
            Poll::Pending => Poll::Pending,
            Poll::Ready(guard) => {
                this.waiting.take();
                Poll::Ready(GrantPermit {
                    key: this.key.clone(),
                    gates: Arc::clone(&this.gates),
                    gate: Some(this.gate.take().expect("a lock wait keeps its gate")),
                    guard: Some(guard),
                })
            }
        }
    }
}

impl Drop for LockWait {
    fn drop(&mut self) {
        self.waiting.take();
        let Some(gate) = self.gate.take() else {
            return;
        };
        release_gate(&self.gates, std::mem::take(&mut self.key), gate);
    }
}

impl Drop for GrantPermit {
    fn drop(&mut self) {
        self.guard.take();
        let Some(gate) = self.gate.take() else {
            return;
        };
        release_gate(&self.gates, std::mem::take(&mut self.key), gate);
    }
}

fn release_gate(gates: &GrantGates, key: GrantKey, gate: GrantGate) {
    let mut map = gates.gates.lock().unwrap_or_else(PoisonError::into_inner);
    drop(gate);
    let idle = map
        .get(&key)
        .is_some_and(|current| Arc::strong_count(current) == 1);
    if idle {
        map.remove(&key);
    }
    drop(map);
    #[cfg(any(test, feature = "test-support"))]
    if let Some(barrier) = RELEASE_PAUSE.with(|slot| slot.take()) {
        barrier.wait();
    }
}

#[cfg(any(test, feature = "test-support"))]
thread_local! {
    static RELEASE_PAUSE: std::cell::Cell<Option<Arc<std::sync::Barrier>>> =
        const { std::cell::Cell::new(None) };
}

enum ChangeAttempt {
    Applied(ShareGrantReceipt),
    Retry,
}

fn grant_row(conversation: &str, receiver: &str) -> String {
    format!(
        "grants.share_grants AS g
         WHERE g.resource_kind = '{kind}' AND g.resource_id = {conversation}
           AND g.receiver_id = {receiver}",
        kind = CONVERSATION,
    )
}

pub(super) fn granted(conversation: &str, receiver: &str) -> String {
    format!(
        "EXISTS (SELECT 1 FROM {})",
        grant_row(conversation, receiver)
    )
}

pub(super) fn held_capabilities(conversation: &str, receiver: &str) -> String {
    format!(
        "(SELECT g.capabilities FROM {})",
        grant_row(conversation, receiver)
    )
}

pub(super) fn stored_capabilities(
    stored: Option<String>,
    id: &str,
) -> Result<Option<Capabilities>, ConversationError> {
    stored
        .map(|name| Capabilities::parse(&name).ok_or_else(|| unreadable("grants.share_grants", id)))
        .transpose()
}

type Held = (String, Option<String>);

const NONE: &str = "none";

fn preset_name(preset: ToolPreset) -> &'static str {
    match preset {
        ToolPreset::ReadOnlyTools => "read_only_tools",
        ToolPreset::NoShell => "no_shell",
        ToolPreset::AskEverything => "ask_everything",
        ToolPreset::All => "all",
    }
}

fn preset_named(name: &str) -> Option<ToolPreset> {
    [
        ToolPreset::ReadOnlyTools,
        ToolPreset::NoShell,
        ToolPreset::AskEverything,
        ToolPreset::All,
    ]
    .into_iter()
    .find(|preset| preset_name(*preset) == name)
}

fn policy_text(policy: &ToolPolicy) -> String {
    match policy.tools() {
        ToolChoice::Preset(preset) => json!({ "preset": preset_name(*preset) }),
        ToolChoice::Rules(rules) => json!({ "allow": rules.allow(), "deny": rules.deny() }),
    }
    .to_string()
}

const RETIRED_COMMAND_HOSTS: &str = "commandHosts";

const RETIRED_COMMAND_HOSTS_BYTES: usize = 16 * (253 + 3) + 16;

fn policy_from(text: &str) -> Option<ToolPolicy> {
    let Value::Object(mut fields) = serde_json::from_str::<Value>(text).ok()? else {
        return None;
    };
    let strings = |value: &Value| -> Option<Vec<String>> {
        value
            .as_array()?
            .iter()
            .map(|item| item.as_str().map(str::to_owned))
            .collect()
    };
    fields.remove(RETIRED_COMMAND_HOSTS);
    match fields.len() {
        1 => preset_named(fields.get("preset")?.as_str()?).map(ToolPolicy::preset),
        2 => ToolRules::new(
            strings(fields.get("allow")?)?,
            strings(fields.get("deny")?)?,
        )
        .ok()
        .map(ToolPolicy::rules),
        _ => None,
    }
}

const MAX_POLICY_TEXT_BYTES: usize = 2 * ToolRules::MAX_RULES * (2 * ToolRules::MAX_RULE_BYTES + 3)
    + RETIRED_COMMAND_HOSTS_BYTES
    + 64;

fn sequence(value: i64) -> Option<u64> {
    u64::try_from(value).ok().filter(|sequence| *sequence > 0)
}

fn wanted(transition: &ShareGrantTransition) -> Held {
    match transition {
        ShareGrantTransition::Grant(access) => (
            access.capabilities().as_str().to_owned(),
            access.policy().map(policy_text),
        ),
        ShareGrantTransition::Revoke => (NONE.to_owned(), None),
    }
}

fn revision_after(
    transaction: &Transaction<'_>,
    id: &str,
    principal: &str,
    receiver: Option<&str>,
    at: i64,
) -> Result<u64, ConversationError> {
    let stamped: Option<i64> = transaction
        .cached_row(
            &format!(
                "SELECT MAX(sequence) FROM grants.share_grant_changes
                 WHERE resource_kind = '{kind}' AND resource_id = ?1
                   AND principal_id = ?2 AND receiver_id IS ?4 AND sequence <= ?3
                   AND NOT (before = after AND policy_before IS policy_after)",
                kind = CONVERSATION,
            ),
            params![id, principal, at, receiver],
            |row| row.get(0),
        )
        .map_err(failed)?;
    stamped
        .and_then(sequence)
        .ok_or_else(|| unreadable("grants.share_grant_changes", id))
}

fn count(transaction: &Transaction<'_>, sql: &str, id: &str) -> Result<i64, ConversationError> {
    transaction
        .cached_row(sql, params![id], |row| row.get(0))
        .map_err(failed)
}

const NO_GRANT_LOG: &str = "none";

impl ShareGrants for LocalConversationStore {
    fn principal_conversations(
        &self,
        principal: PrincipalId,
        credential: CredentialId,
        limit: usize,
    ) -> ConversationFuture<'_, Vec<(ConversationId, u64)>> {
        Box::pin(async move {
            let take = limit
                .checked_add(1)
                .and_then(|n| i64::try_from(n).ok())
                .ok_or(ConversationError::Metadata)?;
            self.run(move |connection| {
                let mut statement = connection
                    .prepare(
                        "SELECT resource_id,policy_revision FROM grants.share_grants \
                         WHERE principal_id=?1 AND credential_id=?2 AND resource_kind=?3 \
                         AND receiver_id IS NULL ORDER BY resource_id LIMIT ?4",
                    )
                    .map_err(failed)?;
                let mut rows = statement
                    .query(params![
                        principal.as_str(),
                        credential.as_str(),
                        CONVERSATION,
                        take
                    ])
                    .map_err(failed)?;
                let mut result = Vec::new();
                while let Some(row) = rows.next().map_err(failed)? {
                    let text = row
                        .get_ref(0)
                        .map_err(failed)?
                        .as_str()
                        .map_err(|_| ConversationError::Metadata)?;
                    let id = ConversationId::new(text).map_err(|_| ConversationError::Metadata)?;
                    let revision = sequence(row.get::<_, i64>(1).map_err(failed)?)
                        .ok_or(ConversationError::Metadata)?;
                    result.push((id, revision));
                }
                if result.len() > limit {
                    return Err(ConversationError::Capacity);
                }
                Ok(result)
            })
            .await
        })
    }

    fn hold_principal_gate<'a>(
        &'a self,
        id: &'a ConversationId,
        principal: &'a PrincipalId,
    ) -> ConversationFuture<'a, RevisionHold> {
        Box::pin(async move {
            let permit = self
                .grant_gates
                .lock(
                    CONVERSATION.to_owned(),
                    id.to_string(),
                    subject_key(principal.as_str(), None),
                )
                .await;
            Ok(RevisionHold::held(permit))
        })
    }

    fn hold_principal_revision<'a>(
        &'a self,
        id: &'a ConversationId,
        principal: &'a PrincipalId,
        policy_revision: u64,
    ) -> ConversationFuture<'a, RevisionHold> {
        Box::pin(async move {
            let permit = self.hold_principal_gate(id, principal).await?;
            match self.principal_grant(id, principal).await? {
                Some(grant) if grant.policy_revision == policy_revision => Ok(permit),
                _ => Err(ConversationError::Revoked),
            }
        })
    }

    fn held_grant<'a>(
        &'a self,
        id: &'a ConversationId,
        receiver_id: &'a str,
    ) -> ConversationFuture<'a, Option<HeldGrant>> {
        let (id, receiver_id) = (id.to_string(), receiver_id.to_owned());
        self.run(move |connection| {
            let held = connection
                .cached_row(
                    &format!(
                        "SELECT g.capabilities, g.policy_revision, g.principal_id,
                         (SELECT p.person_principal FROM grants.person_links AS p
                          WHERE p.organization_id=c.organization_id AND p.gateway_principal=g.principal_id
                            AND p.credential_id=g.credential_id)
                         FROM conversations AS c, {} AND c.id = ?1",
                        grant_row("c.id", "?2")
                    ),
                    params![id, receiver_id],
                    |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?, row.get::<_, String>(2)?, row.get::<_, Option<String>>(3)?)),
                )
                .optional()
                .map_err(failed)?;
            held.map(|(name, revision, principal, person)| {
                Capabilities::parse(&name)
                    .zip(sequence(revision))
                    .and_then(|(capabilities, policy_revision)| Some(HeldGrant {
                        capabilities,
                        policy_revision,
                        principal_id: PrincipalId::new(principal).ok()?,
                        person: person.map(PrincipalId::new).transpose().ok()?,
                    }))
                    .ok_or_else(|| unreadable("grants.share_grants", &id))
            })
            .transpose()
        })
    }

    fn change(&self, change: ShareGrantChange) -> ConversationFuture<'_, ShareGrantReceipt> {
        self.change_owned(change, None)
    }
    fn grant_principal_with_credential(
        &self,
        conversation: ConversationId,
        access: ShareAccess,
        expected_policy_revision: Option<u64>,
        initiator: ConversationCaller,
        at_ms: u64,
        credential: AccessHold,
    ) -> ConversationFuture<'_, ShareGrantReceipt> {
        let change = ShareGrantChange {
            transition: ShareGrantTransition::Grant(access),
            conversation_id: conversation,
            principal_id: Some(credential.snapshot.credential.principal_id().clone()),
            receiver_id: None,
            credential_id: credential.snapshot.credential.id().clone(),
            expected_policy_revision,
            initiator,
            at_ms,
        };
        self.change_owned(change, Some(credential))
    }
    fn hold_revision<'a>(
        &'a self,
        id: &'a ConversationId,
        receiver_id: &'a str,
        policy_revision: u64,
    ) -> ConversationFuture<'a, RevisionHold> {
        let gates = Arc::clone(&self.grant_gates);
        let conversation = id.to_string();
        let read = self.live_revision(id, receiver_id);
        let principal = self.subject_of(id, receiver_id);
        Box::pin(async move {
            let Some(principal) = principal.await? else {
                return Err(ConversationError::Revoked);
            };
            let permit = gates
                .lock(CONVERSATION.to_owned(), conversation, principal)
                .await;
            match read.await? {
                Some(live) if live == policy_revision => Ok(RevisionHold::held(permit)),
                _ => Err(ConversationError::Revoked),
            }
        })
    }

    fn grants<'a>(&'a self, id: &'a ConversationId) -> ConversationFuture<'a, ShareGrantList> {
        let id = id.clone();
        self.run(move |connection| {
            let transaction = connection.transaction().map_err(failed)?;
            let revision: i64 = transaction
                .cached_row(
                    "SELECT change_revision FROM conversations WHERE id = ?1",
                    [id.to_string()],
                    |row| row.get(0),
                )
                .map_err(failed)?;
            let change_revision = time(revision)
                .filter(|value| *value <= MAX_POLICY_REVISION)
                .ok_or_else(|| unreadable("conversations", &id.to_string()))?;
            let grants = {
                let mut statement = transaction
                    .prepare(&format!(
                        "SELECT principal_id, receiver_id, {}, capabilities, {}, policy_revision, granted_at_ms
                         FROM grants.share_grants
                         WHERE resource_kind = '{kind}' AND resource_id = ?1
                         ORDER BY granted_at_ms, credential_id",
                        super::acquisition::text("credential_id", MAX_IDENTIFIER_BYTES, false),
                        super::acquisition::text("policy", MAX_POLICY_TEXT_BYTES, true),
                        kind = CONVERSATION,
                    ))
                    .map_err(failed)?;
                let mut rows = statement.query([id.to_string()]).map_err(failed)?;
                let mut grants = Vec::new();
                while let Some(row) = rows.next().map_err(failed)? {
                    let stored = cells((|| {
                        Ok((
                            row.get::<_, String>(0)?,
                            row.get::<_, Option<String>>(1)?,
                            row.get::<_, String>(2)?,
                            row.get::<_, String>(3)?,
                            row.get::<_, Option<String>>(4)?,
                            row.get::<_, i64>(5)?,
                            row.get::<_, i64>(6)?,
                        ))
                    })())?;
                    let grant = stored.and_then(
                        |(
                            principal_id,
                            receiver_id,
                            credential,
                            capabilities,
                            policy,
                            policy_revision,
                            granted_at,
                        )| {
                            let policy = match policy {
                                Some(text) => Some(policy_from(&text)?),
                                None => None,
                            };
                            Some(ShareGrant {
                                conversation_id: id.clone(),
                                principal_id: nessa_auth_ports::domain::PrincipalId::new(principal_id).ok()?,
                                receiver_id,
                                credential_id: CredentialId::new(credential).ok()?,
                                access: ShareAccess::new(
                                    Capabilities::parse(&capabilities)?,
                                    policy,
                                )
                                .ok()?,
                                policy_revision: sequence(policy_revision)?,
                                granted_at_ms: time(granted_at)?,
                            })
                        },
                    );
                    grants.push(grant.ok_or_else(|| unreadable("grants.share_grants", &id.to_string()))?);
                }
                grants
            };
            transaction.commit().map_err(failed)?;
            Ok(ShareGrantList {
                grants,
                change_revision,
            })
        })
    }

    fn policy_at<'a>(
        &'a self,
        id: &'a ConversationId,
        receiver_id: &'a str,
        policy_revision: u64,
    ) -> ConversationFuture<'a, Option<ToolPolicy>> {
        let (id, receiver_id) = (id.to_string(), receiver_id.to_owned());
        self.run(move |connection| {
            let Ok(sequence) = i64::try_from(policy_revision) else {
                return Ok(None);
            };
            let entry: Option<(String, Option<String>)> = connection
                .cached_row(
                    &format!(
                        "SELECT j.after, {policy} FROM grants.share_grant_changes AS j
                         WHERE j.sequence = ?1 AND j.resource_kind = '{kind}'
                           AND j.resource_id = ?2
                           AND (j.receiver_id = ?3 OR EXISTS (
                               SELECT 1 FROM grants.share_grants AS g
                               WHERE g.resource_kind = j.resource_kind
                                 AND g.resource_id = j.resource_id
                                 AND g.principal_id = j.principal_id
                                 AND g.receiver_id = ?3
                                 AND g.policy_revision = j.sequence))",
                        policy =
                            super::acquisition::text("j.policy_after", MAX_POLICY_TEXT_BYTES, true),
                        kind = CONVERSATION,
                    ),
                    params![sequence, id, receiver_id],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .optional()
                .map_err(failed)?;
            match entry {
                Some((after, Some(text))) if after == Capabilities::drive().as_str() => {
                    policy_from(&text)
                        .map(Some)
                        .ok_or_else(|| unreadable("grants.share_grant_changes", &id))
                }
                _ => Ok(None),
            }
        })
    }

    fn grant_log_changes(&self) -> watch::Receiver<u64> {
        self.grant_log.subscribe()
    }

    fn grant_log_since<'a>(
        &'a self,
        receiver_id: &'a str,
        after: Option<GrantLogPlace>,
    ) -> ConversationFuture<'a, GrantLogRead> {
        let receiver_id = receiver_id.to_owned();
        self.run(move |connection| {
            let transaction = connection.transaction().map_err(failed)?;
            let (head, oldest) = grant_log_head(&transaction, &receiver_id)?;
            let kept = after.filter(|after| {
                after.incarnation == head.incarnation
                    && after.position <= head.position
                    && (after.position == head.position
                        || oldest.is_some_and(|oldest| oldest <= after.position.saturating_add(1)))
            });
            Ok(GrantLogRead {
                start: kept.is_none(),
                entries: match kept {
                    Some(after) => logged_after(&transaction, &receiver_id, after.position)?,
                    None => held_now(&transaction, &receiver_id)?,
                },
                head,
            })
        })
    }

    fn record_use(&self, admitted: GrantUse) -> ConversationFuture<'_, ()> {
        let directory = self.grant_path.with_file_name("grant-uses");
        Box::pin(async move {
            nessa_telemetry::blocking(move || commit_grant_use(&directory, &admitted))
                .await
                .map_err(|_| ConversationError::Audit)?
        })
    }
}

fn grant_log_head(
    transaction: &Transaction<'_>,
    receiver_id: &str,
) -> Result<(GrantLogPlace, Option<u64>), ConversationError> {
    let found: Option<(String, i64, Option<i64>)> = transaction
        .query_row(
            "SELECT incarnation, head,
                    (SELECT MIN(position) FROM grants.grant_log WHERE receiver_id = ?1)
             FROM grants.grant_streams WHERE receiver_id = ?1",
            params![receiver_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()
        .map_err(failed)?;
    let (incarnation, head, oldest) = found.unwrap_or_else(|| (NO_GRANT_LOG.to_owned(), 0, None));
    let head = GrantLogPlace {
        incarnation,
        position: position(head)?,
    };
    Ok((head, oldest.map(position).transpose()?))
}

fn logged_after(
    transaction: &Transaction<'_>,
    receiver_id: &str,
    after: u64,
) -> Result<Vec<GrantLogEntry>, ConversationError> {
    let after = i64::try_from(after).map_err(|_| ConversationError::Metadata)?;
    let mut statement = transaction
        .prepare(
            "SELECT position, conversation_id, capabilities, policy_revision
             FROM grants.grant_log
             WHERE receiver_id = ?1 AND position > ?2
             ORDER BY position",
        )
        .map_err(failed)?;
    let rows = statement
        .query_map(params![receiver_id, after], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
        })
        .map_err(failed)?;
    rows.map(|row| {
        let (at, conversation_id, capabilities, revision): (i64, _, Option<_>, Option<_>) =
            row.map_err(failed)?;
        let held = capabilities.zip(revision);
        Ok(GrantLogEntry {
            position: Some(position(at)?),
            conversation_id,
            held: held
                .map(|(capabilities, revision)| held_grant(capabilities, revision))
                .transpose()?,
        })
    })
    .collect()
}

fn held_now(
    transaction: &Transaction<'_>,
    receiver_id: &str,
) -> Result<Vec<GrantLogEntry>, ConversationError> {
    let mut statement = transaction
        .prepare(
            "SELECT resource_id, capabilities, policy_revision
             FROM grants.share_grants
             WHERE resource_kind = 'conversation' AND receiver_id = ?1
             ORDER BY resource_id",
        )
        .map_err(failed)?;
    let rows = statement
        .query_map(params![receiver_id], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?))
        })
        .map_err(failed)?;
    rows.map(|row| {
        let (conversation_id, capabilities, revision) = row.map_err(failed)?;
        Ok(GrantLogEntry {
            position: None,
            conversation_id,
            held: Some(held_grant(capabilities, revision)?),
        })
    })
    .collect()
}

fn held_grant(capabilities: String, revision: i64) -> Result<GrantHeld, ConversationError> {
    Ok(GrantHeld {
        capabilities,
        policy_revision: position(revision)?,
    })
}

fn position(stored: i64) -> Result<u64, ConversationError> {
    u64::try_from(stored).map_err(|_| ConversationError::Metadata)
}

fn append_grant_log(
    transaction: &Transaction<'_>,
    conversation: &str,
    receiver: Option<&str>,
    previous: Option<&str>,
    after: &Held,
    epoch: i64,
) -> Result<(), ConversationError> {
    if let Some(previous) = previous.filter(|previous| Some(*previous) != receiver) {
        append_receiver_log(
            transaction,
            previous,
            &LogRecord {
                conversation,
                capabilities: None,
                policy: None,
                epoch: None,
            },
        )?;
    }
    if let Some(receiver) = receiver {
        let record = if after.0.as_str() == NONE {
            LogRecord {
                conversation,
                capabilities: None,
                policy: None,
                epoch: None,
            }
        } else {
            LogRecord {
                conversation,
                capabilities: Some(after.0.as_str()),
                policy: after.1.as_deref(),
                epoch: Some(epoch),
            }
        };
        append_receiver_log(transaction, receiver, &record)?;
    }
    Ok(())
}

struct LogRecord<'a> {
    conversation: &'a str,
    capabilities: Option<&'a str>,
    policy: Option<&'a str>,
    epoch: Option<i64>,
}

fn append_receiver_log(
    transaction: &Transaction<'_>,
    receiver: &str,
    record: &LogRecord<'_>,
) -> Result<(), ConversationError> {
    let found: Option<(String, i64)> = transaction
        .query_row(
            "SELECT incarnation, head FROM grants.grant_streams WHERE receiver_id = ?1",
            params![receiver],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(failed)?;
    let (incarnation, head) = found.unwrap_or_else(|| (Uuid::new_v4().to_string(), 0));
    let position = head.checked_add(1).ok_or(ConversationError::Metadata)?;
    transaction
        .execute(
            "INSERT INTO grants.grant_log
             (receiver_id, position, conversation_id, capabilities, policy, policy_revision)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                receiver,
                position,
                record.conversation,
                record.capabilities,
                record.policy,
                record.epoch
            ],
        )
        .map_err(failed)?;
    transaction
        .execute(
            "INSERT INTO grants.grant_streams (receiver_id, incarnation, head)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(receiver_id) DO UPDATE SET head = excluded.head",
            params![receiver, incarnation, position],
        )
        .map_err(failed)?;
    let floor = position.saturating_sub(i64::try_from(GRANT_LOG_RETAINED).unwrap_or(1024));
    if floor > 0 {
        transaction
            .execute(
                "DELETE FROM grants.grant_log WHERE receiver_id = ?1 AND position <= ?2",
                params![receiver, floor],
            )
            .map_err(failed)?;
    }
    Ok(())
}

impl LocalConversationStore {
    fn subject_of<'a>(
        &'a self,
        id: &'a ConversationId,
        receiver_id: &'a str,
    ) -> ConversationFuture<'a, Option<String>> {
        let (id, receiver_id) = (id.to_string(), receiver_id.to_owned());
        self.run(move |connection| {
            connection
                .cached_row(
                    &format!(
                        "SELECT subject_kind || ':' || subject_id FROM grants.share_grants
                         WHERE resource_kind = '{kind}' AND resource_id = ?1
                           AND receiver_id = ?2",
                        kind = CONVERSATION,
                    ),
                    params![id, receiver_id],
                    |row| row.get(0),
                )
                .optional()
                .map_err(failed)
        })
    }

    fn subject_to_lock<'a>(
        &'a self,
        change: &'a ShareGrantChange,
        principal_only: bool,
    ) -> ConversationFuture<'a, Option<String>> {
        let id = change.conversation_id.to_string();
        let named = change
            .principal_id
            .as_ref()
            .map(|principal| principal.as_str().to_owned());
        let receiver = change.receiver_id.clone();
        let credential = change.credential_id.as_str().to_owned();
        let granting = matches!(change.transition, ShareGrantTransition::Grant(_));
        self.run(move |connection| {
            let found: Option<String> = connection
                .cached_row(
                    &target_query("subject_kind || ':' || subject_id"),
                    params![
                        id,
                        named.clone(),
                        credential,
                        &receiver,
                        granting,
                        principal_only
                    ],
                    |row| row.get(0),
                )
                .optional()
                .map_err(failed)?;
            Ok(found
                .or_else(|| named.map(|principal| subject_key(&principal, receiver.as_deref()))))
        })
    }

    fn change_owned(
        &self,
        change: ShareGrantChange,
        credential: Option<AccessHold>,
    ) -> ConversationFuture<'_, ShareGrantReceipt> {
        Box::pin(async move {
            let credential = credential.map(|held| Arc::new(Mutex::new(held)));
            for _ in 0..4 {
                let key = self.subject_to_lock(&change, credential.is_some()).await?;
                let permit = match &key {
                    Some(principal) => Some(
                        self.grant_gates
                            .lock(
                                CONVERSATION.to_owned(),
                                change.conversation_id.to_string(),
                                principal.clone(),
                            )
                            .await,
                    ),
                    None => None,
                };
                match self
                    .apply_change(change.clone(), key, permit, credential.clone())
                    .await?
                {
                    ChangeAttempt::Applied(receipt) => return Ok(receipt),
                    ChangeAttempt::Retry => continue,
                }
            }
            tracing::error!("a share grant change could not lock the subject it writes");
            Err(ConversationError::Metadata)
        })
    }
    fn apply_change(
        &self,
        change: ShareGrantChange,
        expected: Option<String>,
        permit: Option<GrantPermit>,
        credential: Option<Arc<Mutex<AccessHold>>>,
    ) -> ConversationFuture<'_, ChangeAttempt> {
        let changes = self.changes.clone();
        let access = self.access.clone();
        let connection = self.connection.clone();
        let grant_log = self.grant_log.clone();
        let links = self
            .person_links
            .read()
            .map(|slot| slot.clone())
            .map_err(|_| ConversationError::Metadata);
        #[cfg(any(test, feature = "test-support"))]
        let pause = self
            .grant_write_pause
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        Box::pin(async move {
            let links = links?;
            nessa_telemetry::blocking(move || {
                let write = move || {
                let _permit = permit;
                let credential_owner = credential;
                #[cfg(any(test, feature = "test-support"))]
                if let Some(pause) = pause {
                    pause.block_until_released();
                }
                let mut connection = connection
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                let transaction = connection
                    .transaction_with_behavior(TransactionBehavior::Immediate)
                    .map_err(failed)?;
                let id = change.conversation_id.to_string();
                let conversation = read(&transaction, &change.conversation_id)?
                    .ok_or(ConversationError::NotFound)?;
                let (organization, principal) = (
                    &change.initiator.organization_id,
                    &change.initiator.principal_id,
                );
                let action = match change.transition {
                    ShareGrantTransition::Grant(_) => AccessAction::Act,
                    ShareGrantTransition::Revoke => AccessAction::Unshare,
                };
                let Some(access) = access.as_deref() else {
                    tracing::error!(
                    "the conversation store holds no access policy; the share change is refused"
                );
                    return Err(ConversationError::Metadata);
                };
                OwnerAccess::new(access).admit_to(
                    action,
                    &conversation,
                    organization,
                    principal,
                )?;
                let after = wanted(&change.transition);
                if credential_owner.is_some() {
                    let receiver_present: bool = transaction.query_row(
                        "SELECT EXISTS(SELECT 1 FROM grants.share_grants WHERE resource_kind=?1 AND resource_id=?2 AND principal_id=?3 AND receiver_id IS NOT NULL)",
                        params![CONVERSATION, id, change.principal_id.as_ref().map(PrincipalId::as_str)],
                        |row| row.get(0),
                    ).map_err(failed)?;
                    if receiver_present { return Err(ConversationError::ShareTargetNotPaired); }
                }
                let replayed: Option<(String, Option<String>, Held, Held, String, i64)> =
                    transaction
                        .cached_row(
                            &format!(
                                "SELECT credential_id, receiver_id, before, policy_before, after,
                                policy_after, principal_id, sequence
                             FROM grants.share_grant_changes
                             WHERE resource_kind = '{CONVERSATION}' AND resource_id = ?1
                               AND initiator = ?2 AND surface = ?3 AND request = ?4"
                            ),
                            params![
                                id,
                                principal.as_str(),
                                change.initiator.surface_id,
                                change.initiator.action_id
                            ],
                            |row| {
                                Ok((
                                    row.get(0)?,
                                    row.get(1)?,
                                    (row.get(2)?, row.get(3)?),
                                    (row.get(4)?, row.get(5)?),
                                    row.get(6)?,
                                    row.get(7)?,
                                ))
                            },
                        )
                        .optional()
                        .map_err(failed)?;
                if let Some((
                    credential,
                    journaled_receiver,
                    journaled_before,
                    journaled_after,
                    granted,
                    at,
                )) = replayed
                {
                    let other_principal = change
                        .principal_id
                        .as_ref()
                        .is_some_and(|named| named.as_str() != granted);
                    let other_receiver = if credential_owner.is_some() {
                        journaled_receiver.is_some()
                    } else {
                        change.receiver_id.is_some()
                            && change.receiver_id.as_deref() != journaled_receiver.as_deref()
                    };
                    if credential != change.credential_id.as_str()
                        || journaled_after != after
                        || other_principal
                        || other_receiver
                    {
                        return Err(ConversationError::InvalidInput);
                    }
                    let replaced: Option<(Option<String>, String)> = transaction
                        .cached_row(
                            &format!(
                                "SELECT receiver_id, credential_id FROM grants.share_grant_changes
                                 WHERE resource_kind = '{CONVERSATION}' AND resource_id = ?1
                                   AND principal_id = ?2 AND receiver_id IS ?4 AND sequence < ?3
                                 ORDER BY sequence DESC LIMIT 1"
                            ),
                            params![id, granted, at, &journaled_receiver],
                            |row| Ok((row.get(0)?, row.get(1)?)),
                        )
                        .optional()
                        .map_err(failed)?;
                    let party_changed = replaced.is_some_and(|(receiver, previous)| {
                        receiver != journaled_receiver || previous != credential
                    });
                    let policy_revision = if journaled_after.0 == NONE {
                        None
                    } else {
                        Some(revision_after(&transaction, &id, &granted, journaled_receiver.as_deref(), at)?)
                    };
                    return Ok(ChangeAttempt::Applied(ShareGrantReceipt {
                        applied: journaled_before != journaled_after || party_changed,
                        policy_revision,
                    }));
                }
                let named_principal = change
                    .principal_id
                    .as_ref()
                    .map(|principal| principal.as_str().to_owned());
                let existing: Option<(String, Option<String>, String, Held, i64)> = transaction
                    .cached_row(
                        &target_query("principal_id, receiver_id, credential_id, capabilities, policy, policy_revision"),
                        params![
                            id,
                            named_principal,
                            change.credential_id.as_str(),
                            change.receiver_id,
                            matches!(change.transition, ShareGrantTransition::Grant(_)),
                            credential_owner.is_some(),
                        ],
                        |row| {
                            Ok((
                                row.get(0)?,
                                row.get(1)?,
                                row.get(2)?,
                                (row.get(3)?, row.get(4)?),
                                row.get(5)?,
                            ))
                        },
                    )
                    .optional()
                    .map_err(failed)?;
                if let Some((principal, _, _, _, _)) = existing.as_ref() {
                    if change.principal_id.as_ref().is_some_and(|named| named.as_str() != principal) {
                        return Err(ConversationError::InvalidInput);
                    }
                }
                if matches!(change.transition, ShareGrantTransition::Revoke) {
                    if let Some((_, receiver, _, _, _)) = existing.as_ref() {
                        if change.receiver_id.as_ref().is_some_and(|named| Some(named) != receiver.as_ref())
                        { return Err(ConversationError::InvalidInput); }
                    } else if let Some(receiver) = change.receiver_id.as_ref() {
                        let occupied: bool=transaction.query_row("SELECT EXISTS(SELECT 1 FROM grants.share_grants WHERE resource_kind=?1 AND resource_id=?2 AND receiver_id=?3)", params![CONVERSATION,id,receiver], |row|row.get(0)).map_err(failed)?;
                        if occupied { return Err(ConversationError::InvalidInput); }
                    }
                }
                let row_present = existing.is_some();
                let held_revision = existing
                    .as_ref()
                    .map(|(_, _, _, _, stored)| {
                        sequence(*stored).ok_or_else(|| unreadable("grants.share_grants", &id))
                    })
                    .transpose()?;
                let (principal, stored_receiver, stored_credential, before, stored_epoch) =
                    match existing {
                        Some((principal, receiver, credential, held, epoch)) => {
                            (principal, receiver, Some(credential), held, Some(epoch))
                        }
                        None => match &change.transition {
                            ShareGrantTransition::Grant(_) => (
                                named_principal.ok_or(ConversationError::InvalidInput)?,
                                None,
                                None,
                                (NONE.to_owned(), None),
                                None,
                            ),
                            ShareGrantTransition::Revoke => (
                                named_principal.unwrap_or_default(),
                                None,
                                None,
                                (NONE.to_owned(), None),
                                None,
                            ),
                        },
                    };
                let receiver = match &change.transition {
                    ShareGrantTransition::Grant(_) => {
                        change.receiver_id.clone().or(stored_receiver.clone())
                    }
                    ShareGrantTransition::Revoke => {
                        stored_receiver.clone().or(change.receiver_id.clone())
                    }
                };
                let covered = match &expected {
                    Some(locked) => locked == &subject_key(&principal, receiver.as_deref()),
                    None => !row_present,
                };
                if !covered {
                    return Ok(ChangeAttempt::Retry);
                }
                if let Some(expected_revision) = change.expected_policy_revision {
                    if held_revision.unwrap_or(0) != expected_revision {
                        return Err(ConversationError::ShareGrantChanged);
                    }
                }
                let access_changed = before != after;
                let party_changed = stored_credential.is_some()
                    && matches!(change.transition, ShareGrantTransition::Grant(_))
                    && (stored_receiver.as_deref() != receiver.as_deref()
                        || stored_credential.as_deref() != Some(change.credential_id.as_str()));
                let applied = access_changed || party_changed;
                if applied && before.0 == NONE && after.0 != NONE {
                    let held = count(
                        &transaction,
                        &format!(
                            "SELECT COUNT(*) FROM grants.share_grants
                             WHERE resource_kind = '{CONVERSATION}' AND resource_id = ?1"
                        ),
                        &id,
                    )?;
                    if held >= MAX_SHARE_GRANTS_PER_CONVERSATION {
                        return Err(ConversationError::InvalidInput);
                    }
                }
                let drive = Capabilities::drive().as_str();
                if applied && before.0 != drive && after.0 == drive {
                    let driving = count(
                        &transaction,
                        &format!(
                            "SELECT COUNT(*) FROM grants.share_grants
                             WHERE resource_kind = '{CONVERSATION}' AND resource_id = ?1
                               AND capabilities = '{drive}'"
                        ),
                        &id,
                    )?;
                    if driving >= MAX_DRIVE_GRANTS_PER_CONVERSATION {
                        return Err(ConversationError::InvalidInput);
                    }
                }
                let reads_change = (before.0 == NONE) != (after.0 == NONE) || party_changed;
                let revision = if reads_change {
                    let revision = next_revision(&transaction, conversation.owner(), false)?;
                    transaction
                        .cached_execute(
                            "UPDATE conversations SET change_revision = ?1 WHERE id = ?2",
                            params![revision, id],
                        )
                        .map_err(failed)?;
                    revision
                } else {
                    transaction
                        .cached_row(
                            "SELECT change_revision FROM conversations WHERE id = ?1",
                            params![id],
                            |row| row.get(0),
                        )
                        .map_err(failed)?
                };
                let at = stored_time(change.at_ms)?;
                transaction
                    .cached_execute(
                        "INSERT INTO grants.share_grant_changes
                         (resource_kind, resource_id, principal_id, receiver_id, credential_id,
                          before, after, policy_before, policy_after, initiator, surface, request,
                          changed_at_ms, revision)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
                        params![
                            CONVERSATION,
                            id,
                            principal,
                            receiver,
                            change.credential_id.as_str(),
                            before.0,
                            after.0,
                            before.1,
                            after.1,
                            change.initiator.principal_id.as_str(),
                            change.initiator.surface_id,
                            change.initiator.action_id,
                            at,
                            revision,
                        ],
                    )
                    .map_err(failed)?;
                let sequence = transaction.last_insert_rowid();
                let policy_revision = if after.0 == NONE {
                    None
                } else if access_changed {
                    Some(
                        self::sequence(sequence)
                            .ok_or_else(|| unreadable("grants.share_grant_changes", &id))?,
                    )
                } else {
                    held_revision
                };
                let stamped_epoch = if access_changed {
                    sequence
                } else {
                    stored_epoch.unwrap_or(sequence)
                };
                if applied {
                    match (before.0.as_str(), after.0.as_str()) {
                        (_, NONE) => transaction.cached_execute(
                            "DELETE FROM grants.share_grants
                         WHERE resource_kind = ?1 AND resource_id = ?2 AND principal_id = ?3 AND receiver_id IS ?4",
                            params![CONVERSATION, id, principal, &receiver],
                        ),
                        (NONE, _) => transaction.cached_execute(
                            "INSERT INTO grants.share_grants
                             (principal_id, resource_kind, resource_id, receiver_id, credential_id,
                              capabilities, policy, policy_revision, granted_at_ms)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                            params![
                                principal,
                                CONVERSATION,
                                id,
                                receiver,
                                change.credential_id.as_str(),
                                after.0,
                                after.1,
                                stamped_epoch,
                                at
                            ],
                        ),
                        _ => transaction.cached_execute(
                            "UPDATE grants.share_grants
                         SET receiver_id = ?4, credential_id = ?5, capabilities = ?6, policy = ?7,
                             policy_revision = ?8
                         WHERE resource_kind = ?1 AND resource_id = ?2 AND principal_id = ?3 AND receiver_id IS ?4",
                            params![
                                CONVERSATION,
                                id,
                                principal,
                                receiver,
                                change.credential_id.as_str(),
                                after.0,
                                after.1,
                                stamped_epoch
                            ],
                        ),
                    }
                    .map_err(failed)?;
                }
                if applied {
                    append_grant_log(
                        &transaction,
                        &id,
                        receiver.as_deref(),
                        stored_receiver.as_deref(),
                        &after,
                        stamped_epoch,
                    )?;
                }
                transaction.commit().map_err(failed)?;
                let receipt = ShareGrantReceipt {
                    applied,
                    policy_revision,
                };
                if !applied {
                    return Ok(ChangeAttempt::Applied(receipt));
                }
                tracing::info!(
                    conversation_id = %change.conversation_id,
                    credential_id = change.credential_id.as_str(),
                    change = change.transition.as_str(),
                    capabilities_before = before.0.as_str(),
                    capabilities_after = after.0.as_str(),
                    receiver_before = stored_receiver.as_deref().unwrap_or(""),
                    receiver_after = receiver.as_deref().unwrap_or(""),
                    initiator = change.initiator.principal_id.as_str(),
                    revision,
                    ?policy_revision,
                    "conversation share grant changed"
                );
                if reads_change {
                    changes.publish(conversation.owner());
                }
                Ok(ChangeAttempt::Applied(receipt))
                };
                let wrote = match links {
                    Some(links) => links.with_current(write),
                    None => write(),
                };
                if matches!(wrote, Ok(ChangeAttempt::Applied(receipt)) if receipt.applied) {
                    grant_log.send_modify(|changes| *changes = changes.wrapping_add(1));
                }
                wrote
            })
            .await
            .map_err(|_| ConversationError::Metadata)?
        })
    }
}

impl LocalConversationStore {
    fn live_revision<'a>(
        &'a self,
        id: &'a ConversationId,
        receiver_id: &'a str,
    ) -> ConversationFuture<'a, Option<u64>> {
        let (id, receiver_id) = (id.to_string(), receiver_id.to_owned());
        self.run(move |connection| {
            match connection
                .cached_row(
                    &format!(
                        "SELECT policy_revision FROM grants.share_grants
                         WHERE resource_kind = '{CONVERSATION}' AND resource_id = ?1
                           AND receiver_id = ?2"
                    ),
                    params![id, receiver_id],
                    |row| row.get::<_, i64>(0),
                )
                .optional()
            {
                Ok(Some(value)) => Ok(sequence(value)),
                Ok(None) => Ok(None),
                Err(error) if super::damaged(&error) => Ok(None),
                Err(error) => Err(failed(error)),
            }
        })
    }
}

fn commit_grant_use(directory: &Path, admitted: &GrantUse) -> Result<(), ConversationError> {
    create_directory(directory).map_err(|_| ConversationError::Audit)?;
    let correlation = format!(
        "{}:{}:{}:{}",
        admitted.conversation_id, admitted.receiver_id, admitted.command, admitted.request_id
    );
    let digest = Sha256::digest(correlation.as_bytes());
    let id = format!("grant-use-{digest:x}");
    let destination = directory.join(format!("{id}.json"));
    if grant_use_stands(&destination, &id)? {
        return Ok(());
    }
    let value = json!({
        "recordId": id,
        "kind": "grant_use",
        "target": {
            "conversationId": admitted.conversation_id.to_string(),
            "action": admitted.action,
            "command": admitted.command,
        },
        "grant": {
            "principalId": admitted.principal_id.as_str(),
            "receiverId": admitted.receiver_id,
            "policyRevision": admitted.policy_revision,
            "personId": admitted.person.as_ref().map(PrincipalId::as_str),
        },
        "requestId": admitted.request_id,
        "observedAtMs": admitted.observed_at_ms,
    });
    let mut file = PrivateTempFile::new_in(directory).map_err(|_| ConversationError::Audit)?;
    serde_json::to_writer(file.as_file_mut(), &value).map_err(|_| ConversationError::Audit)?;
    file.as_file_mut()
        .write_all(b"\n")
        .and_then(|_| file.as_file().sync_all())
        .map_err(|_| ConversationError::Audit)?;
    if let Err(error) = file.publish(&destination) {
        if error.kind() != ErrorKind::AlreadyExists || !grant_use_stands(&destination, &id)? {
            return Err(ConversationError::Audit);
        }
    }
    sync_directory(directory).map_err(|_| ConversationError::Audit)
}

fn grant_use_stands(destination: &Path, id: &str) -> Result<bool, ConversationError> {
    let mut file = match open(destination, OpenMode::Read) {
        Ok(file) => file,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(false),
        Err(_) => return Err(ConversationError::Audit),
    };
    let mut bytes = Vec::new();
    Read::by_ref(&mut file)
        .take(16_385)
        .read_to_end(&mut bytes)
        .map_err(|_| ConversationError::Audit)?;
    if bytes.len() > 16_384 {
        return Err(ConversationError::Audit);
    }
    let stored: Value = serde_json::from_slice(&bytes).map_err(|_| ConversationError::Audit)?;
    let stands = stored.get("kind").and_then(Value::as_str) == Some("grant_use")
        && stored.get("recordId").and_then(Value::as_str) == Some(id);
    if stands {
        Ok(true)
    } else {
        Err(ConversationError::Audit)
    }
}

#[cfg(feature = "own-tests")]
#[cfg(test)]
#[path = "../../../tests/conversation/share_grant_policy_text.rs"]
mod tests;

#[cfg(feature = "own-tests")]
#[cfg(test)]
mod grant_use_audit {
    use super::commit_grant_use;
    use crate::application::GrantUse;
    use nessa_auth_ports::domain::PrincipalId;
    use nessa_conversation_core::ConversationId;

    fn admitted(person: Option<&str>, revision: u64) -> GrantUse {
        GrantUse {
            conversation_id: ConversationId::new("00000000-0000-4000-8000-000000000891").unwrap(),
            action: "conversation.comment",
            command: "sessions.addNote".into(),
            principal_id: PrincipalId::new("gateway:peer").unwrap(),
            receiver_id: "receiver".into(),
            policy_revision: revision,
            person: person.map(|id| PrincipalId::new(id).unwrap()),
            request_id: "note-1".into(),
            observed_at_ms: 10,
        }
    }

    #[test]
    fn the_first_admission_stands_when_a_retry_names_someone_else() {
        let root = tempfile::tempdir().unwrap();
        let directory = root.path().join("grant-uses");
        commit_grant_use(&directory, &admitted(None, 3)).unwrap();
        commit_grant_use(&directory, &admitted(Some("owner"), 9)).unwrap();
        let files: Vec<_> = std::fs::read_dir(&directory)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect();
        assert_eq!(files.len(), 1);
        let stored: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&files[0]).unwrap()).unwrap();
        assert_eq!(stored["kind"], "grant_use");
        assert_eq!(stored["grant"]["principalId"], "gateway:peer");
        assert_eq!(stored["grant"]["policyRevision"], 3);
        assert!(stored["grant"]["personId"].is_null());
        assert_eq!(stored["requestId"], "note-1");
        assert_eq!(stored["target"]["command"], "sessions.addNote");
    }

    #[test]
    fn another_receiver_or_command_is_its_own_admission() {
        let root = tempfile::tempdir().unwrap();
        let directory = root.path().join("grant-uses");
        let mut other_receiver = admitted(None, 3);
        other_receiver.receiver_id = "other-receiver".into();
        other_receiver.principal_id = PrincipalId::new("gateway:other").unwrap();
        let mut other_command = admitted(None, 3);
        other_command.command = "sessions.steer".into();
        other_command.action = "conversation.drive";
        commit_grant_use(&directory, &admitted(None, 3)).unwrap();
        commit_grant_use(&directory, &other_receiver).unwrap();
        commit_grant_use(&directory, &other_command).unwrap();
        let files: Vec<_> = std::fs::read_dir(&directory)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect();
        assert_eq!(files.len(), 3);
    }

    #[test]
    fn a_use_is_refused_when_its_directory_cannot_be_created() {
        let root = tempfile::tempdir().unwrap();
        let blocked = root.path().join("grant-uses");
        std::fs::write(&blocked, b"not a directory").unwrap();
        assert!(commit_grant_use(&blocked, &admitted(None, 1)).is_err());
    }
}

#[cfg(feature = "own-tests")]
#[cfg(test)]
mod cancelled_wait {
    use super::*;
    use std::time::Duration;

    #[tokio::test]
    async fn a_cancelled_contended_wait_leaves_the_map_empty_once_the_holder_drops() {
        let gates = GrantGates::new();
        let key = (
            "conversation".to_owned(),
            "chat".to_owned(),
            "phone".to_owned(),
        );
        let holder = gates
            .lock(key.0.clone(), key.1.clone(), key.2.clone())
            .await;
        let gates_for_wait = Arc::clone(&gates);
        let kind = key.0.clone();
        let resource = key.1.clone();
        let principal = key.2.clone();
        let waiter = tokio::spawn(async move {
            let _permit = gates_for_wait.lock(kind, resource, principal).await;
        });
        let entered = tokio::time::timeout(Duration::from_secs(2), async {
            loop {
                let count = {
                    let map = gates.gates.lock().unwrap_or_else(PoisonError::into_inner);
                    map.get(&key).map(Arc::strong_count).unwrap_or(0)
                };
                if count >= 5 {
                    break;
                }
                tokio::task::yield_now().await;
            }
        })
        .await;
        assert!(
            entered.is_ok(),
            "the contended wait did not reach lock_owned"
        );
        waiter.abort();
        assert!(waiter.await.unwrap_err().is_cancelled());
        drop(holder);
        let map = gates.gates.lock().unwrap_or_else(PoisonError::into_inner);
        assert!(
            map.is_empty(),
            "a cancelled contended wait left a gate in the map"
        );
    }

    #[test]
    fn a_permit_and_a_cancelled_wait_that_release_together_leave_the_map_empty() {
        let gates = GrantGates::new();
        let key = (
            "conversation".to_owned(),
            "chat".to_owned(),
            "phone".to_owned(),
        );
        let gate = Arc::new(tokio::sync::Mutex::new(()));
        {
            let mut map = gates.gates.lock().unwrap_or_else(PoisonError::into_inner);
            map.insert(key.clone(), Arc::clone(&gate));
        }
        let first = Arc::clone(&gate);
        let second = gate;
        let barrier = Arc::new(std::sync::Barrier::new(2));
        let gates_a = Arc::clone(&gates);
        let gates_b = Arc::clone(&gates);
        let key_a = key.clone();
        let pause_a = Arc::clone(&barrier);
        let pause_b = barrier;
        let left = std::thread::spawn(move || {
            RELEASE_PAUSE.with(|slot| slot.set(Some(pause_a)));
            release_gate(&gates_a, key_a, first);
        });
        let right = std::thread::spawn(move || {
            RELEASE_PAUSE.with(|slot| slot.set(Some(pause_b)));
            release_gate(&gates_b, key, second);
        });
        left.join().expect("one releaser");
        right.join().expect("the other releaser");
        let map = gates.gates.lock().unwrap_or_else(PoisonError::into_inner);
        assert!(
            map.is_empty(),
            "a permit and a cancelled wait left a gate in the map"
        );
    }
}
