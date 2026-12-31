use async_trait::async_trait;
use nessa_agent_domain::common::value_objects::MediaType;
use nessa_agent_ports::agent_execution::{
    permissions::ActionContext,
    sessions::{ArtifactId, ArtifactName, ArtifactSource},
};
use nessa_artifacts::{
    application::{
        ArtifactBytes, ArtifactOwner, ArtifactStore, ArtifactWrite, BytesError, CommentWrite,
        FacetsBound, LibraryOrder, LibraryWalk, VersionAsk, VersionDraft, WriteTarget,
    },
    domain::{BlobName, CommentAuthorKind, CommentChange, CommentId, CommentText, Place},
    infrastructure::{MemoryRecords, SqlArtifactRecords, SCHEMA as ARTIFACTS_SCHEMA},
};
use nessa_artifacts_s3::S3ArtifactBytes;
use nessa_auth_ports::domain::{AppNamespace, OrganizationId, Owner, PrincipalId};
use nessa_aws::{s3::S3Bucket, AwsKeys, SecretValue, StaticKeys};
use nessa_conversation_core::ConversationId;
use nessa_data::{Epoch, PostgresTarget, SqlStore};
use nessa_docs::{
    application::{AccessAsk, DocAccess, DocPorts, LiveDocs, NewText, Save},
    domain::{Author, AuthorKind, Caller, DocId, PersonId, Request, RequestId},
    infrastructure::{ArtifactVersions, OsDraws, SqlDocLog, YrsMerge, SCHEMA as DOCS_SCHEMA},
};
use nessa_docs_core::edits::TextEdit;
use nessa_postgres::{BlockingDatabase, PoolOptions};
use nessa_timer::WallClock;
use std::{
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};
use tokio::sync::{Mutex, Semaphore};

struct AllowAll;

#[async_trait]
impl DocAccess for AllowAll {
    async fn may(&self, _: &DocId, _: &Caller, _: AccessAsk) -> Option<bool> {
        Some(true)
    }
}

struct MonotonicClock(AtomicU64);

impl WallClock for MonotonicClock {
    fn now_ms(&self) -> u64 {
        self.0.fetch_add(1, Ordering::Relaxed)
    }
}

fn fresh_artifact_id(n: u64) -> ArtifactId {
    let mut bytes = [0u8; 16];
    bytes[..8].copy_from_slice(&n.to_be_bytes());
    bytes[8..].copy_from_slice(&(std::process::id() as u64).to_be_bytes());
    ArtifactId::from_bytes(bytes)
}

fn floci_bucket(endpoint: &str, name: &str) -> Arc<S3Bucket> {
    let creds = Arc::new(StaticKeys(AwsKeys {
        access_key: "test".into(),
        secret_key: SecretValue::new("test"),
        session_token: None,
        expires_at_ms: None,
    }));
    Arc::new(
        S3Bucket::new(
            name,
            "us-east-1",
            Some(endpoint),
            creds,
            Duration::from_secs(15),
        )
        .unwrap(),
    )
}

fn percentile(sorted: &[u128], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let idx = ((sorted.len() as f64 - 1.0) * p).round() as usize;
    sorted[idx.min(sorted.len() - 1)] as f64 / 1000.0
}

fn report(label: &str, ops: usize, elapsed: Duration, mut micros: Vec<u128>) {
    micros.sort_unstable();
    let rps = ops as f64 / elapsed.as_secs_f64();
    eprintln!(
        "[LOAD] {label}: {ops} ops in {:.2}s ({:.1} ops/s) | p50={:.2}ms p95={:.2}ms p99={:.2}ms max={:.2}ms",
        elapsed.as_secs_f64(),
        rps,
        percentile(&micros, 0.50),
        percentile(&micros, 0.95),
        percentile(&micros, 0.99),
        percentile(&micros, 1.0),
    );
}

#[test]
fn key_for_uses_two_level_hex_sharding() {
    let bucket = floci_bucket("http://127.0.0.1:4566", "nessa-unit");
    let store = S3ArtifactBytes::with_prefix(bucket, "/blobs/");
    let blob = BlobName::fresh();
    let text = blob.to_string();
    assert_eq!(
        store.key_for(blob),
        format!("blobs/{}/{}/{}", &text[0..2], &text[2..4], text)
    );
}

#[test]
fn s3_artifact_bytes_defaults_to_non_zero_sweep_grace() {
    let bucket = floci_bucket("http://127.0.0.1:4566", "nessa-unit");
    let store = S3ArtifactBytes::new(bucket.clone());
    assert_eq!(store.sweep_grace(), nessa_artifacts_s3::DEFAULT_SWEEP_GRACE);
    assert!(store.sweep_grace() >= Duration::from_secs(5 * 60));

    let custom = S3ArtifactBytes::new(bucket).with_sweep_grace(Duration::from_secs(42));
    assert_eq!(custom.sweep_grace(), Duration::from_secs(42));
}

#[tokio::test(flavor = "multi_thread")]
async fn multipart_upload_rejects_excessive_part_count_before_creating_upload() {
    let bucket = floci_bucket("http://127.0.0.1:1", "nessa-mp-limit");
    let s3 = S3ArtifactBytes::new(bucket).with_multipart(1, 1);
    let oversized = vec![0u8; usize::from(nessa_aws::s3::MAX_MULTIPART_PART) + 1];
    let err = s3.put(BlobName::fresh(), oversized).await.unwrap_err();
    assert!(matches!(err, BytesError::Unavailable(msg) if msg.contains("part limit")));
}

async fn read_http_request(stream: &mut tokio::net::TcpStream) -> String {
    use tokio::io::AsyncReadExt;
    let mut buf = Vec::new();
    let mut tmp = [0u8; 4096];
    let mut header_end = None;
    let mut content_len = 0usize;
    loop {
        let n = stream.read(&mut tmp).await.unwrap();
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&tmp[..n]);
        if header_end.is_none() {
            if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                header_end = Some(pos + 4);
                let head = String::from_utf8_lossy(&buf[..pos]);
                for line in head.lines() {
                    if let Some((k, v)) = line.split_once(':') {
                        if k.eq_ignore_ascii_case("content-length") {
                            content_len = v.trim().parse().unwrap_or(0);
                        }
                    }
                }
            }
        }
        if let Some(end) = header_end {
            if buf.len() >= end + content_len {
                break;
            }
        }
    }
    String::from_utf8_lossy(&buf)
        .lines()
        .next()
        .unwrap_or("")
        .to_owned()
}

#[tokio::test(flavor = "multi_thread")]
async fn multipart_upload_aborts_cleanly_when_part_or_complete_fails() {
    use std::sync::atomic::{AtomicBool, AtomicUsize};
    use tokio::io::AsyncWriteExt;

    for fail_on_complete in [false, true] {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let aborted = Arc::new(AtomicBool::new(false));
        let parts_seen = Arc::new(AtomicUsize::new(0));
        let aborted_srv = Arc::clone(&aborted);
        let parts_srv = Arc::clone(&parts_seen);
        let server = tokio::spawn(async move {
            loop {
                let Ok((mut stream, _)) = listener.accept().await else {
                    break;
                };
                let req_line = read_http_request(&mut stream).await;
                let response = if req_line.starts_with("POST ") && req_line.contains("uploads=") {
                    let body = "<InitiateMultipartUploadResult><UploadId>up-42</UploadId></InitiateMultipartUploadResult>";
                    format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    )
                } else if req_line.starts_with("PUT ") && req_line.contains("partNumber=1") {
                    parts_srv.fetch_add(1, Ordering::SeqCst);
                    "HTTP/1.1 200 OK\r\nETag: \"etag-1\"\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_owned()
                } else if req_line.starts_with("PUT ") && req_line.contains("partNumber=2") {
                    parts_srv.fetch_add(1, Ordering::SeqCst);
                    if fail_on_complete {
                        "HTTP/1.1 200 OK\r\nETag: \"etag-2\"\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_owned()
                    } else {
                        "HTTP/1.1 500 Internal Server Error\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_owned()
                    }
                } else if req_line.starts_with("POST ") && req_line.contains("uploadId=up-42") {
                    let body = "<Error><Code>InternalError</Code></Error>";
                    format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    )
                } else if req_line.starts_with("DELETE ") && req_line.contains("uploadId=up-42") {
                    aborted_srv.store(true, Ordering::SeqCst);
                    "HTTP/1.1 204 No Content\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                        .to_owned()
                } else {
                    "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                        .to_owned()
                };
                let _ = stream.write_all(response.as_bytes()).await;
            }
        });

        let bucket = floci_bucket(&format!("http://{addr}"), "nessa-mp-unit");
        let s3 = S3ArtifactBytes::new(bucket).with_multipart(16, 16);
        let result = s3.put(BlobName::fresh(), vec![b'a'; 30]).await;
        assert!(matches!(result, Err(BytesError::Unavailable(_))));
        assert_eq!(parts_seen.load(Ordering::SeqCst), 2);
        assert!(aborted.load(Ordering::SeqCst));
        server.abort();
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn floci_s3_multipart_roundtrip_and_abort() {
    let Ok(endpoint) = std::env::var("NESSA_FLOCI_ENDPOINT") else {
        return;
    };
    let bucket_name = format!("nessa-mp-test-{}", std::process::id());
    let bucket = floci_bucket(&endpoint, &bucket_name);
    bucket.create_bucket().await.unwrap();

    let s3 = S3ArtifactBytes::new(bucket.clone());
    let blob = BlobName::fresh();
    let total = nessa_artifacts_s3::MULTIPART_THRESHOLD + 1024 * 1024 + 137;
    let payload: Vec<u8> = (0..total).map(|i| ((i * 31 + 7) & 0xff) as u8).collect();
    s3.put(blob, payload.clone()).await.unwrap();

    let head = s3.read(blob, 0, 4096).await.unwrap();
    assert_eq!(head, payload[..4096]);
    let seam_start = nessa_artifacts_s3::MULTIPART_THRESHOLD - 64;
    let seam = s3.read(blob, seam_start as u64, 128).await.unwrap();
    assert_eq!(seam, payload[seam_start..seam_start + 128]);
    let tail_start = total - 4096;
    let tail = s3.read(blob, tail_start as u64, 4096).await.unwrap();
    assert_eq!(tail, payload[tail_start..]);

    s3.remove(blob).await.unwrap();
    assert_eq!(s3.read(blob, 0, 64).await, Err(BytesError::Missing));

    let aborted_key = "blobs/aborted/multipart-check";
    let upload_id = bucket.create_multipart_upload(aborted_key).await.unwrap();
    let part = bucket
        .upload_part(aborted_key, &upload_id, 1, vec![b'z'; 1024])
        .await
        .unwrap();
    assert_eq!(part.part_number, 1);
    assert!(!part.etag.is_empty());
    bucket
        .abort_multipart_upload(aborted_key, &upload_id)
        .await
        .unwrap();
    assert_eq!(bucket.get_range(aborted_key, 0, 64).await.unwrap(), None);
}

#[tokio::test(flavor = "multi_thread")]
async fn floci_s3_roundtrip_and_artifact_store() {
    let Ok(endpoint) = std::env::var("NESSA_FLOCI_ENDPOINT") else {
        return;
    };
    let bucket_name = format!("nessa-art-test-{}", std::process::id());
    let bucket = floci_bucket(&endpoint, &bucket_name);
    bucket.create_bucket().await.unwrap();

    let s3 = Arc::new(S3ArtifactBytes::new(bucket));
    let blob = BlobName::fresh();
    let payload = b"hello from nessa cloud s3 artifact bytes adapter".to_vec();
    s3.put(blob, payload.clone()).await.unwrap();

    assert_eq!(s3.read(blob, 0, 1024).await.unwrap(), payload);
    assert_eq!(s3.read(blob, 6, 4).await.unwrap(), b"from");
    assert_eq!(s3.read(blob, 0, 0).await.unwrap(), b"");
    assert_eq!(s3.read(blob, 10_000, 64).await.unwrap(), b"");

    let listed = s3.list().await.unwrap();
    assert!(listed
        .iter()
        .any(|entry| entry.blob == blob && entry.modified_ms.is_some()));

    s3.remove(blob).await.unwrap();
    assert_eq!(s3.read(blob, 0, 64).await, Err(BytesError::Missing));

    let records = Arc::new(MemoryRecords::default());
    let store = ArtifactStore::new(records, s3.clone());
    let org = OrganizationId::new("org_floci").unwrap();
    let owner = ArtifactOwner {
        owner: Owner::person(org, PrincipalId::new("ana").unwrap()),
        app: AppNamespace::DEFAULT,
    };
    let written = store
        .write(
            b"# Floci Doc\nBacked by S3.".to_vec(),
            ArtifactWrite {
                target: WriteTarget::Unlinked {
                    owner,
                    name: ArtifactName::new("floci.md").unwrap(),
                    fresh: fresh_artifact_id(999_999),
                    place: Place::Top,
                },
                ask: VersionAsk::Publish,
                request: None,
                version: VersionDraft {
                    media_type: MediaType::parse("text/markdown").unwrap(),
                    source: ArtifactSource::Person,
                    author: ActionContext::new("ana", "desktop", "req-1").unwrap(),
                    contributors: Vec::new(),
                    recorded_at_ms: 1000,
                },
            },
        )
        .await
        .unwrap();
    let (_, bytes) = store.read(written.id, 1, 0, 1024).await.unwrap();
    assert_eq!(bytes, b"# Floci Doc\nBacked by S3.");
    store
        .delete(
            written.id,
            ActionContext::new("ana", "desktop", "req-del").unwrap(),
            2000,
        )
        .await
        .unwrap();
    store.sweep().await.unwrap();
    assert!(s3.list().await.unwrap().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn load_simulation_postgres_and_floci_s3() {
    if std::env::var("NESSA_LOAD_SIM").as_deref() != Ok("1") {
        return;
    }
    let pg_url = std::env::var("NESSA_POSTGRES_URL").expect("NESSA_POSTGRES_URL required");
    let floci_url = std::env::var("NESSA_FLOCI_ENDPOINT").expect("NESSA_FLOCI_ENDPOINT required");

    let run_id = std::process::id();
    let bucket_name = format!("nessa-load-{run_id}");
    let bucket = floci_bucket(&floci_url, &bucket_name);
    bucket.create_bucket().await.unwrap();
    let s3 = Arc::new(S3ArtifactBytes::new(bucket).with_concurrency(32));

    let db = BlockingDatabase::open(&pg_url, PoolOptions::default()).unwrap();
    let art_target = PostgresTarget {
        database: db.clone(),
        schema: format!("load_art_{run_id}"),
    };
    let art_sql =
        SqlStore::postgres(&art_target, ARTIFACTS_SCHEMA, Epoch::new(1).unwrap()).unwrap();
    let store = Arc::new(ArtifactStore::new(
        Arc::new(SqlArtifactRecords::new(art_sql)),
        s3,
    ));

    // --- Workload 1: 1,000 multi-tenant artifact writes across 50 orgs x 20 users ---
    let num_orgs = 50usize;
    let total_writes = 1_000usize;
    let concurrency = Arc::new(Semaphore::new(32));
    let payload = Arc::new(
        format!(
            "# Quarterly Plan\n[slot-0]\n[slot-1]\n[slot-2]\n[slot-3]\n[slot-4]\n{}",
            "Lorem ipsum dolor sit amet. ".repeat(120)
        )
        .into_bytes(),
    );
    let created_ids = Arc::new(Mutex::new(Vec::<ArtifactId>::with_capacity(total_writes)));

    let start = Instant::now();
    let mut handles = Vec::with_capacity(total_writes);
    for i in 0..total_writes {
        let store = Arc::clone(&store);
        let sem = Arc::clone(&concurrency);
        let payload = Arc::clone(&payload);
        let created_ids = Arc::clone(&created_ids);
        handles.push(tokio::spawn(async move {
            let _permit = sem.acquire_owned().await.unwrap();
            let t0 = Instant::now();
            let org = OrganizationId::new(format!("org_{:03}", i % num_orgs)).unwrap();
            let user = format!("user_{:02}", (i / num_orgs) % 20);
            let owner = ArtifactOwner {
                owner: Owner::person(org, PrincipalId::new(&user).unwrap()),
                app: AppNamespace::DEFAULT,
            };
            let chat =
                ConversationId::new(&format!("00000000-0000-0000-0000-{:012x}", (i % 200) + 1))
                    .unwrap();
            let written = store
                .write(
                    payload.as_ref().clone(),
                    ArtifactWrite {
                        target: WriteTarget::Named {
                            conversation: chat,
                            owner,
                            name: ArtifactName::new(format!("doc-{i}.md")).unwrap(),
                            fresh: fresh_artifact_id(i as u64 + 1),
                            project: None,
                        },
                        ask: VersionAsk::Publish,
                        request: None,
                        version: VersionDraft {
                            media_type: MediaType::parse("text/markdown").unwrap(),
                            source: ArtifactSource::Person,
                            author: ActionContext::new(&user, "desktop", format!("w-{i}")).unwrap(),
                            contributors: Vec::new(),
                            recorded_at_ms: 10_000 + i as u64,
                        },
                    },
                )
                .await
                .unwrap();
            created_ids.lock().await.push(written.id);
            t0.elapsed().as_micros()
        }));
    }
    let mut write_lat = Vec::with_capacity(total_writes);
    for h in handles {
        write_lat.push(h.await.unwrap());
    }
    report(
        "Artifact writes (PG16 + Floci S3, 50 orgs, 32 workers)",
        total_writes,
        start.elapsed(),
        write_lat,
    );

    // --- Workload 2: 500 concurrent org-scoped library walk() + facets() ---
    let total_walks = 500usize;
    let start = Instant::now();
    let mut handles = Vec::with_capacity(total_walks);
    for i in 0..total_walks {
        let store = Arc::clone(&store);
        let sem = Arc::clone(&concurrency);
        handles.push(tokio::spawn(async move {
            let _permit = sem.acquire_owned().await.unwrap();
            let t0 = Instant::now();
            let org = OrganizationId::new(format!("org_{:03}", i % num_orgs)).unwrap();
            let page = store
                .walk(LibraryWalk {
                    organization: Some(org.clone()),
                    person: format!("user_{:02}", i % 20),
                    order: LibraryOrder::Recent { below: None },
                    limit: 50,
                })
                .await
                .unwrap();
            assert!(!page.rows.is_empty());
            let _facets = store
                .facets(
                    Some(org),
                    None,
                    FacetsBound {
                        artifacts: 1_000,
                        facets: 100,
                    },
                )
                .await
                .unwrap();
            t0.elapsed().as_micros()
        }));
    }
    let mut walk_lat = Vec::with_capacity(total_walks);
    for h in handles {
        walk_lat.push(h.await.unwrap());
    }
    report(
        "Org-scoped library walk + facets (PG16, 1000 rows / 50 orgs)",
        total_walks,
        start.elapsed(),
        walk_lat,
    );

    // --- Workload 3: Batched comment reads (30 threads x 10 replies = 300 replies) ---
    let ids = created_ids.lock().await.clone();
    let target_art = ids[0];
    for t in 0..30usize {
        let tid = CommentId::from_bytes([(t + 1) as u8; 16]);
        let threader = format!("threader_{t:02}");
        store
            .comment(CommentWrite {
                artifact: target_art,
                by: ActionContext::new(&threader, "desktop", format!("ct-{t}")).unwrap(),
                written_by: CommentAuthorKind::Person,
                execution: None,
                at_ms: 20_000 + t as u64,
                change: CommentChange::Thread {
                    id: tid,
                    version: 1,
                    anchor: None,
                    text: CommentText::new(format!("Thread {t} review note")).unwrap(),
                },
            })
            .await
            .unwrap();
        for r in 0..10usize {
            let rid = CommentId::from_bytes([
                (t + 1) as u8,
                (r + 1) as u8,
                9,
                9,
                9,
                9,
                9,
                9,
                9,
                9,
                9,
                9,
                9,
                9,
                9,
                9,
            ]);
            let commenter = format!("commenter_{:02}", (t * 10 + r) % 40);
            store
                .comment(CommentWrite {
                    artifact: target_art,
                    by: ActionContext::new(&commenter, "desktop", format!("cr-{t}-{r}")).unwrap(),
                    written_by: CommentAuthorKind::Person,
                    execution: None,
                    at_ms: 30_000 + (t * 10 + r) as u64,
                    change: CommentChange::Reply {
                        thread: tid,
                        id: rid,
                        text: CommentText::new(format!("Reply {r} on thread {t}")).unwrap(),
                    },
                })
                .await
                .unwrap();
        }
    }
    let total_comment_reads = 500usize;
    let start = Instant::now();
    let mut handles = Vec::with_capacity(total_comment_reads);
    for _ in 0..total_comment_reads {
        let store = Arc::clone(&store);
        let sem = Arc::clone(&concurrency);
        handles.push(tokio::spawn(async move {
            let _permit = sem.acquire_owned().await.unwrap();
            let t0 = Instant::now();
            let read = store.comments(target_art, 0).await.unwrap();
            assert_eq!(read.threads.len(), 30);
            t0.elapsed().as_micros()
        }));
    }
    let mut comment_lat = Vec::with_capacity(total_comment_reads);
    for h in handles {
        comment_lat.push(h.await.unwrap());
    }
    report(
        "Batched comment reads (PG16, 30 threads x 10 replies)",
        total_comment_reads,
        start.elapsed(),
        comment_lat,
    );

    // --- Workload 4: Multiplayer LiveDocs Yrs CRDT (50 docs x 5 editors = 250 writers, 750 edits) ---
    let docs_target = PostgresTarget {
        database: db,
        schema: format!("load_docs_{run_id}"),
    };
    let docs_sql = SqlStore::postgres(&docs_target, DOCS_SCHEMA, Epoch::new(1).unwrap()).unwrap();
    let live = Arc::new(LiveDocs::new(DocPorts {
        merge: Arc::new(YrsMerge),
        log: Arc::new(SqlDocLog::new(docs_sql, Arc::new(OsDraws))),
        versions: Arc::new(ArtifactVersions::new((*store).clone())),
        access: Arc::new(AllowAll),
        clock: Arc::new(MonotonicClock(AtomicU64::new(50_000))),
        document_bytes: 4 * 1024 * 1024,
    }));
    let num_docs = 50usize;
    let editors_per_doc = 5usize;
    let edits_per_editor = 3usize;
    let req_seq = Arc::new(AtomicU64::new(1));
    let total_edits = num_docs * editors_per_doc * edits_per_editor;
    let start = Instant::now();
    let mut handles = Vec::with_capacity(num_docs * editors_per_doc);
    for id in ids.iter().take(num_docs) {
        let doc = DocId::new(id.to_string());
        for e in 0..editors_per_doc {
            let live = Arc::clone(&live);
            let doc = doc.clone();
            let sem = Arc::clone(&concurrency);
            let req_seq = Arc::clone(&req_seq);
            handles.push(tokio::spawn(async move {
                let person = PersonId::new(format!("ed_{e}"));
                let caller = Caller {
                    author: Author {
                        kind: AuthorKind::Person,
                        person,
                        surface: "desktop".into(),
                    },
                    organization: OrganizationId::new("org_000").unwrap(),
                    app: AppNamespace::DEFAULT,
                };
                let joined = live.join(&doc, caller.clone(), None).await.unwrap();
                let mut lats = Vec::with_capacity(edits_per_editor);
                let mut prev_marker = format!("[slot-{e}]");
                for step in 0..edits_per_editor {
                    let _permit = sem.clone().acquire_owned().await.unwrap();
                    let t0 = Instant::now();
                    let n = req_seq.fetch_add(1, Ordering::Relaxed);
                    let next_marker = format!("[slot-{e}-s{step}]");
                    let edit = TextEdit {
                        old: prev_marker.clone(),
                        new: next_marker.clone(),
                    };
                    live.save(
                        &doc,
                        &Save {
                            author: caller.author.clone(),
                            request: Request {
                                id: RequestId::new(format!("r-{n}")),
                                ask: "edit".into(),
                            },
                            new: NewText::Edits(vec![edit]),
                            thread: None,
                        },
                    )
                    .await
                    .unwrap();
                    prev_marker = next_marker;
                    lats.push(t0.elapsed().as_micros());
                }
                live.leave(&joined.live).await;
                lats
            }));
        }
    }
    let mut edit_lat = Vec::with_capacity(total_edits);
    for h in handles {
        edit_lat.extend(h.await.unwrap());
    }
    report(
        "LiveDocs CRDT edits + PG16 WAL + Floci S3 (50 docs x 5 editors = 250 concurrent)",
        total_edits,
        start.elapsed(),
        edit_lat,
    );
}
