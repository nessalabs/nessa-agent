mod close;
use super::{
    capabilities, classify_reply, exchange, request_line, validator, Probe, Readable, Unavailable,
    FRAME_LIMIT,
};
use nessa_issues::application::provider::{Address, Checkpoint, ContentKind, ShareablePage};
use nessa_protocol::{
    product::generated::{
        ProviderBoardCard, ProviderIssueComment, ProviderIssueDiscussion, ProviderReviewDiscussion,
        ProviderReviewFile, ProviderReviewRevision, ProviderReviewSummary,
    },
    protocol::unique_value,
};
use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader};
use uuid::Uuid;

pub(crate) enum Job {
    Probe {
        poll: bool,
    },
    Poll {
        cursor: Option<String>,
        credential: String,
    },
    Read(Checkpoint, Option<Open>),
    Close(close::Intent),
    Revoked,
    Closed(nessa_protocol::product::generated::ProviderCloseOutcome),
    Page(ShareablePage),
    Cards(Vec<ProviderBoardCard>),
    Mirror(Box<MirrorJob>),
    Write(Box<super::writes::WriteJob>),
    Slot(Box<super::slot_reads::SlotJob>),
}

pub(crate) struct MirrorJob {
    pub binding: nessa_issues::application::MirrorBinding,
    pub at: i64,
    pub check_only: bool,
    pub audit: Option<super::mcp::MirrorAudit>,
    pub discuss: Option<DiscussKey>,
    pub discussion: Option<Result<ProviderIssueDiscussion, Withheld>>,
}

pub(crate) struct DiscussKey {
    pub scope: String,
    pub handle: String,
    pub version: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Withheld {
    Forbidden,
    Unavailable,
}

pub(crate) enum Open {
    Reviews(String),
    Discussion(String),
}

#[derive(Clone, Copy)]
pub(crate) struct Scope<'a> {
    pub operation: Uuid,
    pub fence: &'a (dyn Fn(bool) -> futures_util::future::BoxFuture<'a, Option<WriteHold>> + Sync),
    pub admitted: &'a (dyn Fn() -> futures_util::future::BoxFuture<'a, bool> + Sync),
}

type WriteHold = (
    nessa_auth::application::ports::AccessHold,
    nessa_auth::application::owner_moves::OwnersSteady,
    nessa_issues::application::Making,
);

enum CallError {
    Conflict,
    Revoked,
    Unavailable,
}

impl From<Unavailable> for CallError {
    fn from(_: Unavailable) -> Self {
        Self::Unavailable
    }
}

impl From<CallError> for Unavailable {
    fn from(_: CallError) -> Self {
        Self
    }
}

struct Session<'a, 'p, W, R> {
    scope: Scope<'a>,
    input: W,
    output: BufReader<R>,
    probe: &'p Probe,
}

impl<W: AsyncWrite + Unpin, R: AsyncRead + Unpin> Session<'_, '_, W, R> {
    async fn call(&mut self, op: &str, body: Value) -> Result<Value, CallError> {
        if !(self.scope.admitted)().await {
            return Err(CallError::Unavailable);
        }
        let _hold = match op {
            "mutate" | "receipt" => Some(
                (self.scope.fence)(op == "mutate")
                    .await
                    .ok_or(Unavailable)?,
            ),
            _ => None,
        };
        let id = Uuid::new_v4().to_string();
        let mut bytes = request_line(op, &id, body)?;
        tokio::select! {
            biased;
            _ = self.output.fill_buf()=>return Err(CallError::Unavailable),
            written = self.input.write_all(&bytes)=>written.map_err(|_|Unavailable)?,
        }
        bytes.clear();
        (&mut self.output)
            .take(FRAME_LIMIT + 1)
            .read_until(b'\n', &mut bytes)
            .await
            .map_err(|_| Unavailable)?;
        if bytes.len() as u64 > FRAME_LIMIT || bytes.pop() != Some(b'\n') {
            return Err(CallError::Unavailable);
        }
        let mut reply = parse(&bytes)?;
        let typed = match reply["code"].as_str() {
            Some("conflict") => Some(CallError::Conflict),
            Some("revoked") => Some(CallError::Revoked),
            _ => None,
        };
        if let Some(typed) = typed.filter(|_| {
            matches!(op, "visible" | "read" | "mutate")
                && reply["classification"] == "shareable"
                && reply["id"] == id
        }) {
            if validator("#/$defs/failure")
                .ok_or(Unavailable)?
                .is_valid(&reply)
            {
                return Err(typed);
            }
        }
        if !matches!(
            classify_reply(&reply, &id, op, self.probe.replies)?,
            Readable::Shareable
        ) {
            return Err(CallError::Unavailable);
        }
        Ok(reply["body"].take())
    }

    async fn content(
        &mut self,
        key: Value,
        size: &mut u64,
        visible: &mut Vec<Value>,
    ) -> Result<Value, CallError> {
        self.call("visible", key.clone()).await?;
        visible.push(key.clone());
        let mut request = key;
        request["continuation"] = Value::Null;
        let frame = self.call("read", request).await?;
        if !frame["next"].is_null() {
            return Err(CallError::Unavailable);
        }
        let data = hex::decode(string(&frame["data"])?).map_err(|_| Unavailable)?;
        *size += data.len() as u64;
        if *size > FRAME_LIMIT {
            return Err(CallError::Unavailable);
        }
        Ok(parse(&data)?)
    }

    async fn cards(
        &mut self,
        checkpoint: &Checkpoint,
        open: Option<&Open>,
        writable: bool,
    ) -> Result<Job, CallError> {
        let requested = open.map(|open| match open {
            Open::Reviews(issue) | Open::Discussion(issue) => issue.as_str(),
        });
        let discussing = matches!(open, Some(Open::Discussion(_)));
        let mut opened = None;
        let schema = validator("#/$defs/issue").ok_or(Unavailable)?;
        let mut result = Vec::new();
        let mut visible = Vec::new();
        let mut size = 0;
        let mut resolved = false;
        for (handle, descriptor) in &checkpoint.descriptors {
            let Some(active) = &descriptor.active else {
                continue;
            };
            if descriptor.kind != ContentKind::Issue {
                continue;
            }
            let key = json!({"handle":handle,"version":active.version});
            let selected = requested == Some(&descriptor.id);
            if selected {
                opened = Some(key.clone());
            }
            let issue = match self.content(key, &mut size, &mut visible).await {
                Err(CallError::Revoked) if selected && discussing => return Ok(Job::Revoked),
                Err(CallError::Revoked) => return Err(CallError::Unavailable),
                read => read?,
            };
            if !schema.is_valid(&issue) {
                return Err(CallError::Unavailable);
            }
            let mut reviews = None;
            let mut discussion = None;
            if selected && discussing {
                discussion = Some(thread(&issue)?);
                resolved = true;
            } else if selected {
                let schema = validator("#/$defs/review").ok_or(Unavailable)?;
                let mut summaries = Vec::new();
                let mut seen = std::collections::HashSet::new();
                for link in members(&issue, "reviewHandles")? {
                    let handle = link.as_str().ok_or(Unavailable)?;
                    let target = checkpoint.descriptors.get(handle).ok_or(Unavailable)?;
                    if target.kind != ContentKind::Review || !seen.insert(handle) {
                        return Err(CallError::Unavailable);
                    }
                    let version = &target.active.as_ref().ok_or(Unavailable)?.version;
                    let key = json!({"handle":handle,"version":version});
                    let review = self.content(key, &mut size, &mut visible).await?;
                    if !schema.is_valid(&review) {
                        return Err(CallError::Unavailable);
                    }
                    summaries.push(summary(
                        &review,
                        format!("{}.{}", target.id, checkpoint.revision),
                    )?);
                }
                if summaries.is_empty()
                    || serde_json::to_vec(&summaries)
                        .map_err(|_| Unavailable)?
                        .len()
                        > 128 * 1024
                {
                    return Err(CallError::Unavailable);
                }
                reviews = Some(summaries);
                resolved = true;
            }
            let workflow = &issue["workflow"];
            result.push(ProviderBoardCard {
                reviews,
                discussion,
                close_token: if writable {
                    Some(close::token(self.probe, handle, &active.version)?)
                } else {
                    None
                },
                issue_id: descriptor.id.clone(),
                title: string(&issue["title"])?,
                native: string(&workflow["native"])?,
                labels: serde_json::from_value(workflow["labels"].clone())
                    .map_err(|_| Unavailable)?,
                status: serde_json::from_value(workflow["state"].clone())
                    .map_err(|_| Unavailable)?,
            });
        }
        if requested.is_some() && !resolved {
            return Err(CallError::Unavailable);
        }
        for key in visible {
            let last = discussing && opened.as_ref() == Some(&key);
            match self.call("visible", key).await {
                Err(CallError::Revoked) if last => return Ok(Job::Revoked),
                Err(CallError::Revoked) => return Err(CallError::Unavailable),
                checked => checked?,
            };
        }
        Ok(Job::Cards(result))
    }
}

pub(crate) fn thread(issue: &Value) -> Result<ProviderIssueDiscussion, Unavailable> {
    let mut ids = std::collections::HashSet::new();
    let mut comments = Vec::new();
    for comment in members(issue, "comments")? {
        if !ids.insert(string(&comment["comment"])?) {
            return Err(Unavailable);
        }
        comments.push(ProviderIssueComment {
            author: string(&comment["author"])?,
            body: string(&comment["body"])?,
        });
    }
    Ok(ProviderIssueDiscussion {
        body: string(&issue["body"])?,
        comments,
    })
}

fn members<'a>(value: &'a Value, name: &str) -> Result<&'a [Value], Unavailable> {
    value[name].as_array().map(Vec::as_slice).ok_or(Unavailable)
}

fn summary(review: &Value, snapshot_id: String) -> Result<ProviderReviewSummary, Unavailable> {
    use std::collections::{HashMap, HashSet};
    let mut revisions = Vec::new();
    let mut positions = HashMap::new();
    let mut file_count = 0;
    let mut origins = HashMap::new();
    for revision in members(review, "revisions")? {
        if revisions.len() >= 32 {
            return Err(Unavailable);
        }
        let mut files = Vec::new();
        let mut indices = HashMap::new();
        for file in members(revision, "files")? {
            file_count += 1;
            if file_count > 128
                || indices
                    .insert(string(&file["file"])?, files.len())
                    .is_some()
            {
                return Err(Unavailable);
            }
            let source = &file["source"];
            let (kind, handle, patch) = match source["kind"].as_str() {
                Some("diff") => (
                    source["origin"]["kind"].as_str().ok_or(Unavailable)?,
                    string(&source["origin"]["handle"])?,
                    Some(string(&source["patch"])?),
                ),
                Some("checkout") => ("checkout", string(&source["repository"])?, None),
                _ => return Err(Unavailable),
            };
            let next = origins.len() as u64 + 1;
            files.push(ProviderReviewFile {
                origin_number: *origins.entry((kind, handle)).or_insert(next),
                uploaded: kind == "snapshot",
                path: string(&file["path"])?,
                patch,
                discussions: Vec::new(),
            });
        }
        if positions
            .insert(string(&revision["revision"])?, (revisions.len(), indices))
            .is_some()
        {
            return Err(Unavailable);
        }
        revisions.push(ProviderReviewRevision { files });
    }
    let mut threads = HashSet::new();
    for thread in members(review, "threads")? {
        let anchor = &thread["anchor"];
        let (revision, files) = positions
            .get(&string(&anchor["revision"])?)
            .ok_or(Unavailable)?;
        let file = files.get(&string(&anchor["file"])?).ok_or(Unavailable)?;
        if !threads.insert(string(&thread["thread"])?) {
            return Err(Unavailable);
        }
        let mut comments = Vec::new();
        let mut ids = HashSet::new();
        for comment in members(thread, "comments")? {
            if !ids.insert(string(&comment["comment"])?) {
                return Err(Unavailable);
            }
            comments.push(string(&comment["body"])?);
        }
        revisions[*revision].files[*file]
            .discussions
            .push(ProviderReviewDiscussion {
                side: serde_json::from_value(anchor["side"].clone()).map_err(|_| Unavailable)?,
                line: anchor["line"].as_u64().ok_or(Unavailable)?,
                resolved: thread["resolved"].as_bool().ok_or(Unavailable)?,
                comments,
            });
    }
    let mut verdicts = HashSet::new();
    for verdict in members(review, "verdicts")? {
        let revision = string(&verdict["revision"])?;
        if !positions.contains_key(&revision)
            || !verdicts.insert((revision, string(&verdict["reviewer"])?))
        {
            return Err(Unavailable);
        }
    }
    Ok(ProviderReviewSummary {
        title: string(&review["title"])?,
        lifecycle: serde_json::from_value(review["status"]["lifecycle"].clone())
            .map_err(|_| Unavailable)?,
        revision_count: revisions.len() as u64,
        snapshot_id: Some(snapshot_id),
        revisions: Some(revisions),
    })
}

fn string(value: &Value) -> Result<String, Unavailable> {
    value.as_str().map(str::to_owned).ok_or(Unavailable)
}

fn parse(data: &[u8]) -> Result<Value, Unavailable> {
    unique_value(std::str::from_utf8(data).map_err(|_| Unavailable)?).map_err(|_| Unavailable)
}

fn page(
    body: Value,
    scope: &str,
    operation: Uuid,
    credential_id: String,
) -> Result<Job, Unavailable> {
    let mut changes = Vec::new();
    for change in body["changes"].as_array().ok_or(Unavailable)? {
        let active = match change["kind"].as_str() {
            Some("put") if change["address"]["scope"] == scope => Some((
                serde_json::from_value(change["contentKind"].clone()).map_err(|_| Unavailable)?,
                Address {
                    item: string(&change["address"]["item"])?,
                    version: string(&change["version"])?,
                },
            )),
            Some("remove") => None,
            _ => return Err(Unavailable),
        };
        changes.push((string(&change["handle"])?, active));
    }
    Ok(Job::Page(ShareablePage {
        changes,
        cursor: string(&body["cursor"])?,
        more: body["more"].as_bool().ok_or(Unavailable)?,
        operation,
        credential_id,
    }))
}

impl Job {
    pub(super) async fn exchange(
        &mut self,
        input: impl AsyncWrite + Unpin,
        output: impl AsyncRead + Unpin,
        probe: &Probe,
        scope: Option<Scope<'_>>,
    ) -> Result<(), Unavailable> {
        if let Self::Probe { poll } = self {
            return exchange(input, output, &probe.scope, probe.replies, *poll).await;
        }
        let scope = scope.ok_or(Unavailable)?;
        let mut session = Session {
            scope,
            input,
            output: BufReader::new(output),
            probe,
        };
        let open = session.call("open", json!({"scope":probe.scope})).await?;
        let caps = capabilities(&open)?;
        let writable = caps.write_back;
        let result = match self {
            Self::Poll { cursor, credential } if caps.poll => {
                let body = session.call("changed", json!({"cursor":cursor})).await?;
                page(body, &probe.scope, scope.operation, credential.clone())?
            }
            Self::Read(saved, open) => session.cards(saved, open.as_ref(), writable).await?,
            Self::Close(intent) if writable => match session.close(intent).await {
                Ok(outcome) => Self::Closed(outcome),
                Err(CallError::Conflict) => {
                    Self::Closed(nessa_protocol::product::generated::ProviderCloseOutcome::Conflict)
                }
                Err(CallError::Unavailable | CallError::Revoked) => return Err(Unavailable),
            },
            _ => return Err(Unavailable),
        };
        drop(session.input);
        if session
            .output
            .read(&mut [0])
            .await
            .map_err(|_| Unavailable)?
            != 0
        {
            return Err(Unavailable);
        }
        *self = result;
        Ok(())
    }
}
