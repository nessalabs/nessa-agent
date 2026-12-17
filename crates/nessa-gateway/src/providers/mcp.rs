//! Issue providers that are MCP servers (protocol/providers/mcp/README.md).
//!
//! The probe starts the provider process as it starts a v1 one; this module
//! speaks MCP over its pipes, checks every result against the gateway's own
//! copy of the contract, and keeps the project's mirrors in step with what
//! the provider's change feeds say (docs/state/services/gateway/
//! provider-mirror-sync.md and provider-scopes.md).

use super::Unavailable;
use jsonschema::{Registry, Resource, Validator};
use nessa_issues::application::{
    MirrorBinding, MirrorExtras, MirrorLinkRow, MirrorPage, MirrorRefusal, MirrorStore,
    MirrorWrite, PageEffect, ScopeRow, Shared,
};
use nessa_issues::domain::ProviderFields;
use nessa_sdk::infrastructure::clock::RuntimeClock;
use nessa_sdk::infrastructure::mcp::{McpError, McpServers, McpSession};
use serde::Serialize;
use serde_json::{json, Value};
use std::{collections::BTreeMap, sync::Arc, time::Duration};
use tokio::io::{AsyncRead, AsyncWrite};

/// The largest message either side sends, in bytes.
pub const MESSAGE_LIMIT: usize = 1 << 20;
/// The largest `native` a provider's item carries, serialized, in bytes.
pub const NATIVE_LIMIT: usize = 64 * 1024;
/// How long one tool call may take.
const CALL_TIMEOUT: Duration = Duration::from_secs(10);
/// Pages one sync reads of each scope before it lets the next sync go on.
const PAGES_PER_SCOPE: usize = 20;

/// What the provider answered instead of a result.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Failure {
    Revoked,
    Gone,
    RateLimited,
    CursorExpired,
    Conflict,
    Unsupported,
    Uncertain,
    /// Machine-local: no answer, a JSON-RPC error, a tool error without a
    /// failure value, or the provider's `unavailable`.
    Unavailable,
    /// The provider broke the contract (a result its schema refuses, a
    /// `native` past its limit): the session is closed.
    Broken,
}

impl Failure {
    fn parse(code: &str) -> Self {
        match code {
            "revoked" => Self::Revoked,
            "gone" => Self::Gone,
            "rateLimited" => Self::RateLimited,
            "cursorExpired" => Self::CursorExpired,
            "conflict" => Self::Conflict,
            "unsupported" => Self::Unsupported,
            "uncertain" => Self::Uncertain,
            _ => Self::Unavailable,
        }
    }
}

/// The contract's tool results and failure, compiled once from the
/// gateway's own copy of the schema.
fn validator(name: &str) -> Option<&'static Validator> {
    static VALIDATORS: std::sync::LazyLock<Option<Vec<(String, Validator)>>> =
        std::sync::LazyLock::new(|| {
            let schema: Value =
                serde_json::from_str(include_str!("../../../../protocol/providers/mcp/v1.json"))
                    .ok()?;
            let product: Value =
                serde_json::from_str(include_str!("../../../../protocol/product/v1.json")).ok()?;
            let id = product["$id"].as_str()?.to_owned();
            let registry = Registry::new()
                .add(&id, Resource::from_contents(product))
                .ok()?
                .prepare()
                .ok()?;
            let defs = schema["$defs"].as_object()?;
            defs.keys()
                .filter(|name| name.ends_with(".output") || *name == "failure")
                .map(|name| {
                    let selected =
                        json!({"$defs": schema["$defs"], "$ref": format!("#/$defs/{name}")});
                    let built = jsonschema::options()
                        .offline()
                        .with_registry(&registry)
                        .build(&selected)
                        .ok()?;
                    Some((name.clone(), built))
                })
                .collect()
        });
    VALIDATORS
        .as_ref()?
        .iter()
        .find_map(|(key, built)| (key == name).then_some(built))
}

/// One MCP session with a provider.
pub(crate) struct Client {
    session: McpSession,
    _servers: McpServers,
}

impl Client {
    /// The MCP handshake over a started provider's pipes.
    pub(crate) async fn open(
        input: impl AsyncWrite + Unpin + Send + 'static,
        output: impl AsyncRead + Unpin + Send + 'static,
    ) -> Result<Self, Unavailable> {
        let servers =
            McpServers::new(Vec::new(), Arc::new(RuntimeClock::new())).map_err(|_| Unavailable)?;
        let session = servers
            .open_over("issue-provider", output, input, MESSAGE_LIMIT)
            .await
            .map_err(|_| Unavailable)?;
        Ok(Self {
            session,
            _servers: servers,
        })
    }

    pub(crate) async fn close(&self) {
        self.session.close().await;
    }

    /// Calls `tool` and answers its result once the contract accepts it.
    pub(crate) async fn call(&self, tool: &str, arguments: Value) -> Result<Value, Failure> {
        if serde_json::to_vec(&arguments).map_or(true, |bytes| bytes.len() > MESSAGE_LIMIT - 1024) {
            return Err(Failure::Unavailable);
        }
        let answer = match self
            .session
            .call_tool(tool, Some(arguments), CALL_TIMEOUT)
            .await
        {
            Ok(answer) => answer,
            Err(McpError::TooLarge(_) | McpError::Malformed(_)) => {
                self.close().await;
                return Err(Failure::Broken);
            }
            Err(_) => return Err(Failure::Unavailable),
        };
        let content = &answer["structuredContent"];
        if answer["isError"] == true {
            let failure = validator("failure").ok_or(Failure::Unavailable)?;
            return Err(if failure.is_valid(content) {
                Failure::parse(content["code"].as_str().unwrap_or_default())
            } else {
                Failure::Unavailable
            });
        }
        let schema = validator(&format!("{tool}.output")).ok_or(Failure::Unavailable)?;
        if !schema.is_valid(content) {
            self.close().await;
            return Err(Failure::Broken);
        }
        Ok(content.clone())
    }

    /// `provider_open` for `scope`: the capabilities it grants.
    pub(crate) async fn open_scope(&self, scope: &str) -> Result<Vec<String>, Failure> {
        let opened = self
            .call("provider_open", json!({ "scope": scope }))
            .await?;
        if opened["classification"] != "shareable" {
            return Err(Failure::Unavailable);
        }
        Ok(opened["capabilities"]
            .as_array()
            .map(|caps| {
                caps.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default())
    }
}

/// What one sync did, for the probe's audit record.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub(crate) struct MirrorAudit {
    pub opened: usize,
    pub followed: usize,
    pub withdrawn: usize,
    /// Local-only puts and review puts: skipped, the cursor still advances.
    pub skipped: usize,
    pub pages: usize,
    pub rescans: usize,
    pub expired: usize,
    /// Scopes whose sync stopped early, and why.
    pub stopped: BTreeMap<String, String>,
    pub outcome: MirrorOutcome,
}

#[derive(Serialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum MirrorOutcome {
    #[default]
    Complete,
    /// Some scope has more to read: the next sync goes on from its cursor.
    Paging,
    /// The project no longer takes its issues from this registration.
    SourceMoved,
    /// `provider_open` answered `revoked`: the session is fenced.
    Revoked,
    Unavailable,
}

/// One MCP exchange for the probe: the handshake, then `job`.
pub(super) async fn exchange(
    input: impl AsyncWrite + Unpin + Send + 'static,
    output: impl AsyncRead + Unpin + Send + 'static,
    job: &mut super::board::Job,
    source: &super::McpSource,
    scope: Option<super::board::Scope<'_>>,
) -> Result<(), Unavailable> {
    use super::board::Job;
    let client = Client::open(input, output).await?;
    let done = match job {
        Job::Probe { poll } => {
            let mut opened = Ok(());
            for each in &source.scopes {
                let caps = client.open_scope(each).await.map_err(|_| Unavailable);
                if !caps.is_ok_and(|caps| {
                    caps.iter().any(|cap| cap == "read")
                        && (!*poll || caps.iter().any(|cap| cap == "poll"))
                }) {
                    opened = Err(Unavailable);
                    break;
                }
            }
            opened
        }
        Job::Mirror(mirror) => {
            let audit = MirrorRun {
                store: source.mirrors.as_ref(),
                binding: mirror.binding.clone(),
                scopes: &source.scopes,
                at: mirror.at,
                admitted: scope.map(|scope| scope.admitted),
                check_only: mirror.check_only,
            }
            .run(&client)
            .await;
            mirror.audit = Some(audit);
            Ok(())
        }
        _ => Err(Unavailable),
    };
    client.close().await;
    done
}

/// A sync of every scope the registration names.
pub(crate) struct MirrorRun<'a, 'b> {
    pub store: &'a dyn MirrorStore,
    pub binding: MirrorBinding,
    pub scopes: &'a [String],
    pub at: i64,
    /// Asked before each page commits: the caller may still sync.
    pub admitted: Option<&'b (dyn Fn() -> futures_util::future::BoxFuture<'b, bool> + Sync)>,
    /// Open every scope and stop: the scope check of a board list.
    pub check_only: bool,
}

enum PageEnd {
    Done,
    More,
    Stop(&'static str),
    Expired,
    Fenced,
}

impl MirrorRun<'_, '_> {
    pub(crate) async fn run(&self, client: &Client) -> MirrorAudit {
        let mut audit = MirrorAudit::default();
        for scope in self.scopes {
            match client.open_scope(scope).await {
                Ok(caps) if caps.iter().any(|cap| cap == "read") => {}
                Ok(_) => {
                    audit.outcome = MirrorOutcome::Unavailable;
                    return audit;
                }
                Err(Failure::Revoked) => {
                    audit.outcome = MirrorOutcome::Revoked;
                    return audit;
                }
                Err(_) => {
                    audit.outcome = MirrorOutcome::Unavailable;
                    return audit;
                }
            }
        }
        if self.check_only {
            return audit;
        }
        let Some(mut rows) = self.rows(&mut audit).await else {
            return audit;
        };
        let mut paging = false;
        for scope in self.scopes {
            let mut pages = 0;
            loop {
                let Some(row) = rows.iter().find(|row| &row.scope == scope).cloned() else {
                    break;
                };
                if pages == PAGES_PER_SCOPE {
                    paging = true;
                    break;
                }
                pages += 1;
                match self.page(client, &row, &mut audit).await {
                    PageEnd::Done => break,
                    PageEnd::More => {}
                    PageEnd::Stop(why) => {
                        audit.stopped.insert(scope.clone(), why.to_owned());
                        break;
                    }
                    PageEnd::Expired => {
                        audit.expired += 1;
                        if !matches!(
                            self.store
                                .restart_scan(self.binding.clone(), scope.clone(), row.epoch)
                                .await,
                            Ok(Ok(_))
                        ) {
                            audit.stopped.insert(scope.clone(), "store".to_owned());
                            break;
                        }
                    }
                    PageEnd::Fenced => {}
                }
                match self.rows(&mut audit).await {
                    Some(fresh) => rows = fresh,
                    None => return audit,
                }
            }
        }
        if paging || rows.iter().any(|row| row.scanning) {
            audit.outcome = MirrorOutcome::Paging;
        }
        audit
    }

    async fn rows(&self, audit: &mut MirrorAudit) -> Option<Vec<ScopeRow>> {
        match self
            .store
            .mirror_scopes(self.binding.clone(), self.scopes.to_vec(), self.at)
            .await
        {
            Ok(Ok(rows)) => Some(rows),
            Ok(Err(_)) => {
                audit.outcome = MirrorOutcome::SourceMoved;
                None
            }
            Err(_) => {
                audit.outcome = MirrorOutcome::Unavailable;
                None
            }
        }
    }

    async fn page(&self, client: &Client, row: &ScopeRow, audit: &mut MirrorAudit) -> PageEnd {
        let from = row.next_from().map(str::to_owned);
        let page = match client
            .call(
                "provider_changed",
                json!({ "scope": row.scope, "cursor": from }),
            )
            .await
        {
            Ok(answer) => answer["page"].clone(),
            Err(Failure::CursorExpired) => return PageEnd::Expired,
            Err(Failure::RateLimited) => return PageEnd::Stop("rateLimited"),
            Err(Failure::Revoked) => return PageEnd::Stop("revoked"),
            Err(_) => return PageEnd::Stop("unavailable"),
        };
        let more = page["more"] == true;
        let next = page["cursor"].as_str().map(str::to_owned);
        if more && next == from {
            return PageEnd::Stop("cursorDidNotMove");
        }
        let changes = page["changes"].as_array().cloned().unwrap_or_default();
        // Two retries: a write that took a handle's issue first is read
        // again and the page planned again.
        for _ in 0..3 {
            let handles: Vec<String> = changes
                .iter()
                .filter_map(|change| change["handle"].as_str().map(str::to_owned))
                .collect();
            let Ok(links) = self.store.mirror_links(self.binding.clone(), handles).await else {
                return PageEnd::Stop("store");
            };
            let mut skipped = 0;
            let mut writes = Vec::with_capacity(changes.len());
            for change in &changes {
                match self.write(client, &row.scope, change, &links).await {
                    Ok(Some(write)) => writes.push(write),
                    Ok(None) => skipped += 1,
                    Err(why) => return PageEnd::Stop(why),
                }
            }
            if let Some(admitted) = self.admitted {
                if !admitted().await {
                    return PageEnd::Stop("notAdmitted");
                }
            }
            let committed = self
                .store
                .commit_mirror_page(
                    self.binding.clone(),
                    MirrorPage {
                        scope: row.scope.clone(),
                        epoch: row.epoch,
                        scan: row.scanning,
                        from: from.clone(),
                        next: next.clone(),
                        more,
                        writes,
                        at: self.at,
                    },
                )
                .await;
            match committed {
                Ok(Ok(effect)) => {
                    audit.pages += 1;
                    audit.skipped += skipped;
                    count(audit, &effect);
                    return if more {
                        PageEnd::More
                    } else if row.scanning {
                        // The finished scan's cursor now feeds changes.
                        PageEnd::More
                    } else {
                        PageEnd::Done
                    };
                }
                Ok(Err(MirrorRefusal::Fenced)) => return PageEnd::Fenced,
                Ok(Err(MirrorRefusal::Stale)) => continue,
                Err(_) => return PageEnd::Stop("store"),
            }
        }
        PageEnd::Stop("stale")
    }

    /// The write one change makes, after reading its item; `None` for a
    /// change the board skips (a local-only put of an unknown handle, a
    /// review put).
    async fn write(
        &self,
        client: &Client,
        scope: &str,
        change: &Value,
        links: &[MirrorLinkRow],
    ) -> Result<Option<MirrorWrite>, &'static str> {
        let handle = change["handle"].as_str().ok_or("malformed")?.to_owned();
        let known = links.iter().find(|link| link.handle == handle);
        if change["kind"] == "remove" {
            return Ok(Some(MirrorWrite::Remove { handle }));
        }
        let withdraw = || {
            Ok(known
                .is_some_and(|link| link.shared)
                .then(|| MirrorWrite::Withdraw {
                    handle: handle.clone(),
                }))
        };
        if change["contentKind"] != "issue" {
            return Ok(None);
        }
        if change["classification"] != "shareable" {
            return withdraw();
        }
        let item = change["address"]["item"]
            .as_str()
            .ok_or("malformed")?
            .to_owned();
        let version = change["version"].as_str().ok_or("malformed")?.to_owned();
        let key = json!({ "scope": scope, "handle": handle, "version": version });
        let place = || {
            Ok(Some(MirrorWrite::Place {
                handle: handle.clone(),
                item: item.clone(),
                version: version.clone(),
            }))
        };
        match client.call("provider_visible", key.clone()).await {
            Ok(visible) if visible["classification"] == "shareable" => {}
            Ok(_) | Err(Failure::Gone) => return withdraw(),
            Err(Failure::Conflict) => return place(),
            Err(Failure::Revoked) => return Err("revoked"),
            Err(_) => return Err("unavailable"),
        }
        let read = match client.call("provider_read", key).await {
            Ok(read) if read["classification"] == "shareable" => read,
            Ok(_) | Err(Failure::Gone) => return withdraw(),
            Err(Failure::Conflict) => return place(),
            Err(Failure::Revoked) => return Err("revoked"),
            Err(_) => return Err("unavailable"),
        };
        let content = &read["content"];
        if content["kind"] != "issue" {
            return Ok(None);
        }
        let native = serde_json::to_string(&read["native"]).map_err(|_| "malformed")?;
        if native.len() > NATIVE_LIMIT {
            client.close().await;
            return Err("nativeTooLarge");
        }
        let url = content["url"].as_str().map(str::to_owned);
        let labels: Vec<String> = content["workflow"]["labels"]
            .as_array()
            .map(|labels| {
                labels
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        let fields = ProviderFields::from_item(
            content["title"].as_str().unwrap_or_default(),
            content["body"].as_str().unwrap_or_default(),
            url.as_deref(),
            content["workflow"]["state"].as_str().unwrap_or_default(),
            &labels,
        )
        .ok_or("malformed")?;
        let issue = Shared::for_read(known, &self.binding.project, &item, fields, self.at)
            .map_err(|_| "malformed")?;
        Ok(Some(MirrorWrite::Share {
            handle,
            item,
            version,
            extras: MirrorExtras {
                native: Some(native),
                url,
                state: content["workflow"]["native"].as_str().map(str::to_owned),
            },
            issue,
        }))
    }
}

fn count(audit: &mut MirrorAudit, effect: &PageEffect) {
    audit.opened += effect.opened.len();
    audit.followed += effect.followed;
    audit.withdrawn += effect.withdrawn.len();
    audit.skipped += effect.skipped;
    audit.rescans += effect.rescans.len();
}

#[cfg(all(test, unix))]
#[path = "../../tests/providers/mcp.rs"]
mod tests;
