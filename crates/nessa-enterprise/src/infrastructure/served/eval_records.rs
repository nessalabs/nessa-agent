use crate::application::{AuthorityAudit, EnterpriseStore};
use crate::domain::{
    AuditCause, AuditEntry, AuditOutcome, AuthorityAuditEntry, AuthorityEvent, Change,
    EnterpriseId, NotMade, Refusal,
};
use crate::infrastructure::sql::SqlEnterpriseStore;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;
use http::{header, Method, Request, Response as HttpResponse, StatusCode};
use http_body_util::Full;
use hyper::body::{Bytes, Incoming};
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper_util::rt::TokioIo;
use serde_json::{json, Value};
use std::collections::{BTreeSet, VecDeque};
use std::sync::Arc;
use tokio::net::TcpListener;
use tokio::sync::oneshot;

const SETTLE_TRIES: usize = 16;

pub async fn serve_eval_on(
    listener: TcpListener,
    store: Arc<SqlEnterpriseStore>,
    boot: String,
    max_age_ms: u64,
    mut shutdown: oneshot::Receiver<()>,
) {
    let boot = Arc::new(boot);
    loop {
        tokio::select! {
            biased;
            _ = &mut shutdown => break,
            accepted = listener.accept() => {
                let Ok((stream, _)) = accepted else {
                    continue;
                };
                let store = Arc::clone(&store);
                let boot = Arc::clone(&boot);
                tokio::spawn(async move {
                    let service = service_fn(move |req: Request<Incoming>| {
                        let store = Arc::clone(&store);
                        let boot = Arc::clone(&boot);
                        async move {
                            Ok::<_, hyper::Error>(handle_eval(store, &boot, max_age_ms, req).await)
                        }
                    });
                    let _ = http1::Builder::new()
                        .serve_connection(TokioIo::new(stream), service)
                        .await;
                });
            }
        }
    }
}

fn json_response(status: StatusCode, value: Value) -> HttpResponse<Full<Bytes>> {
    let body = serde_json::to_vec(&value).unwrap_or_else(|_| b"{}".to_vec());
    HttpResponse::builder()
        .status(status)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Full::new(Bytes::from(body)))
        .expect("eval json response builds")
}

async fn handle_eval(
    store: Arc<SqlEnterpriseStore>,
    boot: &str,
    max_age_ms: u64,
    req: Request<Incoming>,
) -> HttpResponse<Full<Bytes>> {
    if req.method() != Method::GET {
        return json_response(StatusCode::METHOD_NOT_ALLOWED, json!({ "error": "method" }));
    }
    match req.uri().path() {
        "/eval/health" => {
            let refusals: Vec<&str> = Refusal::ALL.iter().map(|r| r.as_str()).collect();
            json_response(
                StatusCode::OK,
                json!({
                    "boot": boot,
                    "maxAgeMs": max_age_ms,
                    "refusals": refusals,
                }),
            )
        }
        "/eval/records" => records(store, boot).await,
        _ => json_response(StatusCode::NOT_FOUND, json!({ "error": "not_found" })),
    }
}

fn invited(entry: &AuditEntry) -> Option<&str> {
    match entry.cause() {
        AuditCause::Request { change, .. } => match change.as_ref() {
            Change::Invite { invite, .. } => Some(invite.as_str()),
            _ => None,
        },
        AuditCause::Founding => None,
    }
}

fn change_kind(entry: &AuditEntry) -> Option<&'static str> {
    match entry.cause() {
        AuditCause::Request { change, .. } => Some(change.action().as_str()),
        AuditCause::Founding => None,
    }
}

fn outcome(entry: &AuditEntry) -> Value {
    let at_ms = entry.at_ms();
    let change = change_kind(entry);
    match entry.outcome() {
        AuditOutcome::Founded { revision } => {
            json!({ "outcome": "founded", "revision": revision.get(), "atMs": at_ms })
        }
        AuditOutcome::Committed {
            revision,
            retired,
            created,
        } => json!({
            "outcome": "committed",
            "revision": revision.get(),
            "atMs": at_ms,
            "change": change,
            "retired": retired.as_ref().map(EnterpriseId::as_str),
            "created": created.as_ref().map(EnterpriseId::as_str),
            "invite": invited(entry),
        }),
        AuditOutcome::SplitFrom {
            enterprise,
            revision,
        } => json!({
            "outcome": "splitFrom",
            "enterprise": enterprise.as_str(),
            "revision": revision.get(),
            "atMs": at_ms,
        }),
        AuditOutcome::RetiredInto {
            enterprise,
            revision,
        } => json!({
            "outcome": "retiredInto",
            "enterprise": enterprise.as_str(),
            "revision": revision.get(),
            "atMs": at_ms,
        }),
        AuditOutcome::Refused(refusal) => {
            json!({
                "outcome": "refused",
                "refusal": refusal.as_str(),
                "atMs": at_ms,
                "change": change,
            })
        }
    }
}

fn not_made_str(reason: NotMade) -> &'static str {
    match reason {
        NotMade::Moved => "moved",
        NotMade::Deposed => "deposed",
        NotMade::Unavailable => "unavailable",
    }
}

fn authority_audit_row(entry: &AuthorityAuditEntry) -> Value {
    let key =
        |k: &nessa_auth_pairing::domain::pairing::DeviceKey| URL_SAFE_NO_PAD.encode(k.bytes());
    let event = match entry.event() {
        AuthorityEvent::RotationAsked { from } => json!({
            "kind": "rotationAsked",
            "from": key(from),
        }),
        AuthorityEvent::KeyRotated {
            asked,
            epoch,
            rotation,
            before,
            after,
        } => json!({
            "kind": "keyRotated",
            "asked": asked.get(),
            "epoch": epoch.get(),
            "from": key(&rotation.from),
            "to": key(&rotation.to),
            "before": before,
            "after": after,
        }),
        AuthorityEvent::RotationNotMade { asked, reason } => json!({
            "kind": "rotationNotMade",
            "asked": asked.get(),
            "reason": not_made_str(*reason),
        }),
        AuthorityEvent::RotationFound {
            asked,
            epoch,
            rotation,
        } => json!({
            "kind": "rotationFound",
            "asked": asked.map(|n| n.get()),
            "epoch": epoch.map(|e| e.get()),
            "from": key(&rotation.from),
            "to": key(&rotation.to),
        }),
    };
    json!({
        "atMs": entry.at_ms(),
        "initiator": entry.initiator().map(|i| i.as_str()),
        "event": event,
    })
}

struct Pass {
    revisions: Vec<(EnterpriseId, Option<u64>)>,
    rows: Vec<Value>,
    authority_audit_len: usize,
    authority_audit: Vec<Value>,
}

async fn pass(store: &SqlEnterpriseStore) -> Option<Pass> {
    let ids = store.enterprise_ids().await.ok()?;
    let mut seen: BTreeSet<EnterpriseId> = BTreeSet::new();
    let mut waiting: VecDeque<EnterpriseId> = ids.into_iter().collect();
    let mut revisions = Vec::new();
    let mut rows = Vec::new();
    while let Some(enterprise) = waiting.pop_front() {
        if !seen.insert(enterprise.clone()) {
            continue;
        }
        let audit = store.audit(&enterprise).await.ok()?;
        let record = EnterpriseStore::read(store, &enterprise).await.ok()?;
        for entry in &audit {
            if let AuditOutcome::Committed {
                retired, created, ..
            } = entry.outcome()
            {
                waiting.extend(retired.iter().chain(created.iter()).cloned());
            }
        }
        let revision = record.as_ref().map(|kept| kept.revision().get());
        revisions.push((enterprise.clone(), revision));
        rows.push(json!({
            "enterprise": enterprise.as_str(),
            "revision": revision,
            "orgs": record
                .as_ref()
                .map(|kept| {
                    kept.orgs()
                        .map(|row| {
                            json!({
                                "organization": row.organization().as_str(),
                                "state": row.state().as_str(),
                                "leaveDueAtMs": row.leave_due_at_ms().map(|ms| ms.get()),
                            })
                        })
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default(),
            "audit": audit.iter().map(outcome).collect::<Vec<_>>(),
        }));
    }
    let history = AuthorityAudit::read(store).await.ok()?;
    let authority_audit: Vec<Value> = history.entries().iter().map(authority_audit_row).collect();
    Some(Pass {
        revisions,
        rows,
        authority_audit_len: authority_audit.len(),
        authority_audit,
    })
}

async fn records(store: Arc<SqlEnterpriseStore>, boot: &str) -> HttpResponse<Full<Bytes>> {
    let Some(mut last) = pass(&store).await else {
        return json_response(
            StatusCode::SERVICE_UNAVAILABLE,
            json!({ "error": "enterprise store could not be read" }),
        );
    };
    for _ in 0..SETTLE_TRIES {
        let Some(next) = pass(&store).await else {
            return json_response(
                StatusCode::SERVICE_UNAVAILABLE,
                json!({ "error": "enterprise store could not be read" }),
            );
        };
        if next.revisions == last.revisions && next.authority_audit_len == last.authority_audit_len
        {
            return json_response(
                StatusCode::OK,
                json!({
                    "boot": boot,
                    "enterprises": next.rows,
                    "authorityAudit": next.authority_audit,
                }),
            );
        }
        last = next;
    }
    json_response(
        StatusCode::SERVICE_UNAVAILABLE,
        json!({ "error": "the enterprises kept changing while they were read" }),
    )
}
