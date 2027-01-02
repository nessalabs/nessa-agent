use super::board::Withheld;
use super::Unavailable;
use jsonschema::{Registry, Resource, Validator};
use nessa_agent_domain::mcp_apps::UiResourceUri;
use nessa_agent_ports::agent_execution::mcp_servers::{McpError, McpOverStreams, OpenMcpSession};
use nessa_contract_work::shapes::ProviderIssueDiscussion;
use nessa_issues::application::{
    MirrorBinding, MirrorExtras, MirrorLinkRow, MirrorPage, MirrorRefusal, MirrorStore,
    MirrorWrite, PageEffect, ScopeRow, Shared,
};
use nessa_issues::domain::ProviderFields;
use serde::Serialize;
use serde_json::{json, Value};
use std::{collections::BTreeMap, time::Duration};
use tokio::io::{AsyncRead, AsyncWrite};

pub const MESSAGE_LIMIT: usize = super::FRAME_LIMIT as usize;
pub const NATIVE_LIMIT: usize = nessa_issues::infrastructure::NATIVE_MAX_BYTES;
const CALL_TIMEOUT: Duration = Duration::from_secs(10);
const PAGES_PER_SCOPE: usize = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Failure {
    Revoked,
    Gone,
    RateLimited,
    CursorExpired,
    Conflict,
    Unsupported,
    Uncertain,
    Unavailable,
    Broken,
    Lost,
    Malformed,
}

impl Failure {
    pub(crate) fn parse(code: &str) -> Self {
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

    pub(crate) fn code(self) -> &'static str {
        match self {
            Self::Revoked => "revoked",
            Self::Gone => "gone",
            Self::RateLimited => "rateLimited",
            Self::CursorExpired => "cursorExpired",
            Self::Conflict => "conflict",
            Self::Unsupported => "unsupported",
            Self::Uncertain => "uncertain",
            Self::Unavailable => "unavailable",
            Self::Broken => "broken",
            Self::Lost => "lost",
            Self::Malformed => "malformed",
        }
    }
}

pub(crate) fn validator(name: &str) -> Option<&'static Validator> {
    static VALIDATORS: std::sync::LazyLock<Option<Vec<(String, Validator)>>> =
        std::sync::LazyLock::new(|| {
            let schema: Value =
                serde_json::from_str(include_str!("../../../../protocol/providers/mcp/v1.json"))
                    .ok()?;
            let product = nessa_product_values::schema::area_schema(
                "work",
                nessa_contract_work::schema::SCHEMA_JSON,
            );
            let id = product["$id"].as_str()?.to_owned();
            let registry = Registry::new()
                .add(&id, Resource::from_contents(product))
                .ok()?
                .prepare()
                .ok()?;
            let defs = schema["$defs"].as_object()?;
            defs.keys()
                .filter(|name| {
                    name.ends_with(".output") || name.ends_with(".input") || *name == "failure"
                })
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

pub(crate) struct Client {
    session: Box<dyn OpenMcpSession>,
}

impl Client {
    pub(crate) async fn open(
        input: impl AsyncWrite + Unpin + Send + 'static,
        output: impl AsyncRead + Unpin + Send + 'static,
        connect: &dyn McpOverStreams,
    ) -> Result<Self, Unavailable> {
        let session = connect
            .open_over(
                "issue-provider",
                Box::new(output),
                Box::new(input),
                MESSAGE_LIMIT,
            )
            .await
            .map_err(|_| Unavailable)?;
        Ok(Self { session })
    }

    pub(crate) async fn close(&self) {
        self.session.close().await;
    }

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
            Err(_) => return Err(Failure::Lost),
        };
        let content = &answer["structuredContent"];
        if answer["isError"] == true {
            let failure = validator("failure").ok_or(Failure::Unavailable)?;
            return Err(if failure.is_valid(content) {
                Failure::parse(content["code"].as_str().unwrap_or_default())
            } else {
                Failure::Malformed
            });
        }
        let schema = validator(&format!("{tool}.output")).ok_or(Failure::Unavailable)?;
        if !schema.is_valid(content) {
            self.close().await;
            return Err(Failure::Broken);
        }
        Ok(content.clone())
    }

    pub(crate) async fn read_page(&self, uri: &str) -> Option<super::slots::SlotPage> {
        let uri = UiResourceUri::new(uri).ok()?;
        let resource = self.session.read_ui_resource(&uri).await.ok()?;
        Some(super::slots::SlotPage {
            uri: resource.uri().as_str().to_owned(),
            html: resource.html().to_owned(),
            prefers_border: resource.prefers_border(),
            content: Value::Null,
            native: Value::Null,
        })
    }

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

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub(crate) struct MirrorAudit {
    pub opened: usize,
    pub followed: usize,
    pub withdrawn: usize,
    pub skipped: usize,
    pub pages: usize,
    pub rescans: usize,
    pub expired: usize,
    pub stopped: BTreeMap<String, String>,
    pub outcome: MirrorOutcome,
}

impl MirrorAudit {
    pub(crate) fn cut_off(&mut self) {
        self.outcome = if self.pages > 0 && self.stopped.is_empty() {
            MirrorOutcome::Paging
        } else {
            MirrorOutcome::Unavailable
        };
    }
}

#[derive(Serialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum MirrorOutcome {
    #[default]
    Complete,
    Paging,
    SourceMoved,
    Revoked,
    Unavailable,
}

impl MirrorOutcome {
    pub(crate) fn recorded(self) -> Option<nessa_issues::application::SyncOutcome> {
        use nessa_issues::application::SyncOutcome;
        match self {
            Self::Complete => Some(SyncOutcome::Complete),
            Self::Paging => Some(SyncOutcome::Paging),
            Self::Revoked => Some(SyncOutcome::Unauthorized),
            Self::Unavailable => Some(SyncOutcome::Unreachable),
            Self::SourceMoved => None,
        }
    }
}

pub(super) async fn exchange(
    input: impl AsyncWrite + Unpin + Send + 'static,
    output: impl AsyncRead + Unpin + Send + 'static,
    job: &mut super::board::Job,
    source: &super::McpSource,
    scope: Option<super::board::Scope<'_>>,
) -> Result<(), Unavailable> {
    use super::board::Job;
    let client = Client::open(input, output, source.connections.over.as_ref()).await?;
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
        Job::Write(write) => {
            super::writes::exchange(&client, write, source, scope).await;
            Ok(())
        }
        Job::Slot(slot) => {
            super::slot_reads::exchange(&client, slot).await;
            Ok(())
        }
        Job::Mirror(mirror) => {
            let run = MirrorRun {
                store: source.mirrors.as_ref(),
                binding: mirror.binding.clone(),
                scopes: &source.scopes,
                at: mirror.at,
                admitted: scope.map(|scope| scope.admitted),
                confirm_revoked: None,
                check_only: mirror.check_only,
            };
            let audit = mirror.audit.insert(MirrorAudit::default());
            run.run_into(&client, audit).await;
            if let (Some(key), MirrorOutcome::Complete) = (&mirror.discuss, audit.outcome) {
                mirror.discussion = Some(discuss(&client, key).await);
            }
            Ok(())
        }
        _ => Err(Unavailable),
    };
    client.close().await;
    done
}

async fn discuss(
    client: &Client,
    key: &super::board::DiscussKey,
) -> Result<ProviderIssueDiscussion, Withheld> {
    let arguments = json!({ "scope": key.scope, "handle": key.handle, "version": key.version });
    let withheld = |failure: Failure| match failure {
        Failure::Revoked | Failure::Gone => Withheld::Forbidden,
        _ => Withheld::Unavailable,
    };
    let read = client
        .call("provider_read", arguments.clone())
        .await
        .map_err(withheld)?;
    if read["classification"] != "shareable" || read["content"]["kind"] != "issue" {
        return Err(Withheld::Forbidden);
    }
    let discussion = super::board::thread(&read["content"]).map_err(|_| Withheld::Unavailable)?;
    match client.call("provider_visible", arguments).await {
        Ok(visible) if visible["classification"] == "shareable" => Ok(discussion),
        Ok(_) => Err(Withheld::Forbidden),
        Err(failure) => Err(withheld(failure)),
    }
}

pub(crate) struct MirrorRun<'a, 'b> {
    pub store: &'a dyn MirrorStore,
    pub binding: MirrorBinding,
    pub scopes: &'a [String],
    pub at: i64,
    pub admitted: Option<&'b (dyn Fn() -> futures_util::future::BoxFuture<'b, bool> + Sync)>,
    pub confirm_revoked: Option<&'b (dyn Fn() -> futures_util::future::BoxFuture<'b, bool> + Sync)>,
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
    pub(crate) async fn run_into(&self, client: &Client, audit: &mut MirrorAudit) {
        audit.outcome = MirrorOutcome::Unavailable;
        let mut readable = true;
        let mut revoked = Vec::new();
        for scope in self.scopes {
            match client.open_scope(scope).await {
                Ok(caps) if caps.iter().any(|cap| cap == "read") => {}
                Err(Failure::Revoked) => revoked.push(scope.clone()),
                Ok(_) | Err(_) => readable = false,
            }
        }
        if !revoked.is_empty() {
            self.release(&revoked, audit).await;
            return;
        }
        if !readable {
            return;
        }
        let Some(mut rows) = self.rows(audit).await else {
            return;
        };
        if self.check_only {
            audit.outcome = MirrorOutcome::Complete;
            return;
        }
        let mut paging = false;
        for scope in self.scopes {
            let mut pages = 0;
            while let Some(row) = rows.iter().find(|row| &row.scope == scope).cloned() {
                if pages == PAGES_PER_SCOPE {
                    paging = true;
                    break;
                }
                pages += 1;
                match self.page(client, &row, audit).await {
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
                match self.rows(audit).await {
                    Some(fresh) => rows = fresh,
                    None => return,
                }
            }
        }
        let revoked: Vec<String> = audit
            .stopped
            .iter()
            .filter(|(_, why)| *why == "revoked")
            .map(|(scope, _)| scope.clone())
            .collect();
        if !revoked.is_empty() {
            self.release(&revoked, audit).await;
            return;
        }
        audit.outcome = if !audit.stopped.is_empty() {
            MirrorOutcome::Unavailable
        } else if paging || rows.iter().any(|row| row.scanning) {
            MirrorOutcome::Paging
        } else {
            MirrorOutcome::Complete
        };
    }

    async fn release(&self, revoked: &[String], audit: &mut MirrorAudit) {
        if let Some(confirm) = self.confirm_revoked {
            if !confirm().await {
                audit.outcome = MirrorOutcome::Unavailable;
                return;
            }
        }
        let kept = self
            .scopes
            .iter()
            .filter(|scope| !revoked.contains(scope))
            .cloned()
            .collect();
        audit.outcome = match self
            .store
            .mirror_scopes(self.binding.clone(), kept, self.at)
            .await
        {
            Ok(Ok(set)) => {
                audit.withdrawn += set.withdrawn;
                MirrorOutcome::Revoked
            }
            Ok(Err(_)) => MirrorOutcome::SourceMoved,
            Err(_) => MirrorOutcome::Unavailable,
        };
    }

    async fn rows(&self, audit: &mut MirrorAudit) -> Option<Vec<ScopeRow>> {
        match self
            .store
            .mirror_scopes(self.binding.clone(), self.scopes.to_vec(), self.at)
            .await
        {
            Ok(Ok(set)) => {
                audit.withdrawn += set.withdrawn;
                Some(set.rows)
            }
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
        let mut changes = page["changes"].as_array().cloned().unwrap_or_default();
        let mut seen = std::collections::BTreeSet::new();
        changes.reverse();
        changes.retain(|change| seen.insert(change["handle"].as_str().map(str::to_owned)));
        changes.reverse();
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
                    return if more || row.scanning {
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
        if change["contentKind"] != "issue" {
            return Ok(None);
        }
        let item = change["address"]["item"]
            .as_str()
            .ok_or("malformed")?
            .to_owned();
        let version = change["version"].as_str().ok_or("malformed")?.to_owned();
        let withdraw = || {
            Ok(Some(MirrorWrite::Withdraw {
                handle: handle.clone(),
                item: item.clone(),
                version: version.clone(),
            }))
        };
        if change["classification"] != "shareable" {
            return withdraw();
        }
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
        let status = Some(fields.status);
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
                status,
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
pub(super) mod tests;
