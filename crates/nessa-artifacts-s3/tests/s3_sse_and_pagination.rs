use nessa_artifacts::{application::ArtifactBytes, domain::BlobName};
use nessa_artifacts_s3::{S3ArtifactBytes, S3DocCheckpoints};
use nessa_aws::{
    s3::{S3Bucket, ServerSideEncryption},
    AwsKeys, SecretValue, StaticKeys,
};
use nessa_docs::domain::DocId;
use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

fn test_keys() -> Arc<StaticKeys> {
    Arc::new(StaticKeys(AwsKeys {
        access_key: "test".into(),
        secret_key: SecretValue::new("test"),
        session_token: None,
        expires_at_ms: None,
    }))
}

#[test]
fn tenant_prefix_scopes_artifact_and_checkpoint_keys() {
    let bucket = Arc::new(
        S3Bucket::new(
            "nessa-unit",
            "us-east-1",
            Some("http://127.0.0.1:4566"),
            test_keys(),
            Duration::from_secs(5),
        )
        .unwrap(),
    );
    let blob = BlobName::fresh();
    let name = blob.to_string();

    let plain = S3ArtifactBytes::with_prefix(bucket.clone(), "blobs");
    assert_eq!(
        plain.key_for(blob),
        format!("blobs/{}/{}/{name}", &name[0..2], &name[2..4])
    );

    let scoped = S3ArtifactBytes::with_prefix(bucket.clone(), "blobs").with_tenant_prefix("cell-a");
    assert_eq!(
        scoped.key_for(blob),
        format!("cell-a/blobs/{}/{}/{name}", &name[0..2], &name[2..4])
    );

    let empty_tenant =
        S3ArtifactBytes::with_prefix(bucket.clone(), "blobs").with_tenant_prefix("  / ");
    assert_eq!(
        empty_tenant.key_for(blob),
        format!("blobs/{}/{}/{name}", &name[0..2], &name[2..4])
    );

    let ckpt = S3DocCheckpoints::new(bucket).with_tenant_prefix("cell-a");
    assert_eq!(
        ckpt.key_for(&DocId::new("doc-1"), 3).unwrap(),
        "cell-a/checkpoints/doc-1/c00000000000000000003.yrs"
    );
}

#[test]
fn deployment_prefix_never_double_prefixes_cdk_iam_namespace() {
    let blob = BlobName::fresh();
    let name = blob.to_string();

    let cdk_bytes = S3ArtifactBytes::from_settings_with_env(
        "nessa-unit",
        "us-east-1",
        Some("http://127.0.0.1:4566"),
        "d_dep1/artifacts",
        test_keys(),
        Duration::from_secs(5),
        |key| match key {
            "NESSA_DEPLOYMENT_ID" => Some("dep1".into()),
            _ => None,
        },
    )
    .unwrap();
    assert_eq!(
        cdk_bytes.key_for(blob),
        format!("d_dep1/artifacts/{}/{}/{name}", &name[0..2], &name[2..4])
    );

    let cdk_ckpt = S3DocCheckpoints::from_env_vars(
        |key| match key {
            "NESSA_ARTIFACT_BUCKET" => Some("nessa-unit".into()),
            "NESSA_ARTIFACT_REGION" => Some("us-east-1".into()),
            "NESSA_ARTIFACT_ENDPOINT" => Some("http://127.0.0.1:4566".into()),
            "NESSA_ARTIFACT_PREFIX" => Some("d_dep1/artifacts".into()),
            "NESSA_DEPLOYMENT_ID" => Some("dep1".into()),
            _ => None,
        },
        || Ok(test_keys()),
    )
    .unwrap()
    .unwrap();
    assert_eq!(
        cdk_ckpt.key_for(&DocId::new("doc-1"), 1).unwrap(),
        "d_dep1/artifacts/checkpoints/doc-1/c00000000000000000001.yrs"
    );

    let explicit_tenant = S3ArtifactBytes::from_settings_with_env(
        "nessa-unit",
        "us-east-1",
        Some("http://127.0.0.1:4566"),
        "blobs",
        test_keys(),
        Duration::from_secs(5),
        |key| match key {
            "NESSA_ARTIFACT_TENANT_PREFIX" => Some("cell-a".into()),
            _ => None,
        },
    )
    .unwrap();
    assert_eq!(
        explicit_tenant.key_for(blob),
        format!("cell-a/blobs/{}/{}/{name}", &name[0..2], &name[2..4])
    );

    let explicit_blobs = S3ArtifactBytes::from_settings_with_env(
        "nessa-unit",
        "us-east-1",
        Some("http://127.0.0.1:4566"),
        "blobs",
        test_keys(),
        Duration::from_secs(5),
        |key| match key {
            "NESSA_DEPLOYMENT_ID" => Some("dep1".into()),
            _ => None,
        },
    )
    .unwrap();
    assert_eq!(
        explicit_blobs.key_for(blob),
        format!("blobs/{}/{}/{name}", &name[0..2], &name[2..4])
    );

    let default_scoped = S3ArtifactBytes::from_settings_with_env(
        "nessa-unit",
        "us-east-1",
        Some("http://127.0.0.1:4566"),
        "",
        test_keys(),
        Duration::from_secs(5),
        |key| match key {
            "NESSA_DEPLOYMENT_ID" => Some("dep1".into()),
            _ => None,
        },
    )
    .unwrap();
    assert_eq!(
        default_scoped.key_for(blob),
        format!("dep1/blobs/{}/{}/{name}", &name[0..2], &name[2..4])
    );
}

type CapturedEntry = (String, HashMap<String, String>);

#[derive(Clone, Default)]
struct CapturedHeaders {
    entries: Arc<Mutex<Vec<CapturedEntry>>>,
}

async fn serve_capture(listener: TcpListener, captured: CapturedHeaders) {
    loop {
        let Ok((mut stream, _)) = listener.accept().await else {
            break;
        };
        let captured = captured.clone();
        tokio::spawn(async move {
            let mut buf = Vec::new();
            let mut tmp = [0u8; 4096];
            let header_end = loop {
                let Ok(n) = stream.read(&mut tmp).await else {
                    return;
                };
                if n == 0 {
                    return;
                }
                buf.extend_from_slice(&tmp[..n]);
                if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                    break pos + 4;
                }
            };
            let head = String::from_utf8_lossy(&buf[..header_end]).into_owned();
            let mut lines = head.lines();
            let request_line = lines.next().unwrap_or("");
            let mut parts = request_line.split_whitespace();
            let method = parts.next().unwrap_or("");
            let path = parts.next().unwrap_or("");
            let mut headers = HashMap::new();
            let mut content_len = 0usize;
            for line in lines {
                if let Some((k, v)) = line.split_once(':') {
                    let key = k.trim().to_ascii_lowercase();
                    let val = v.trim().to_owned();
                    if key == "content-length" {
                        content_len = val.parse().unwrap_or(0);
                    }
                    headers.insert(key, val);
                }
            }
            while buf.len() < header_end + content_len {
                let Ok(n) = stream.read(&mut tmp).await else {
                    break;
                };
                if n == 0 {
                    break;
                }
                buf.extend_from_slice(&tmp[..n]);
            }
            let (kind, body, extra) = if method == "POST" && path.contains("uploads") {
                (
                    "CREATE_MP",
                    "<InitiateMultipartUploadResult><UploadId>up-1</UploadId></InitiateMultipartUploadResult>",
                    "",
                )
            } else if method == "POST" {
                ("COMPLETE_MP", "<CompleteMultipartUploadResult/>", "")
            } else {
                ("PUT", "", "ETag: \"etag-1\"\r\n")
            };
            captured
                .entries
                .lock()
                .unwrap()
                .push((kind.into(), headers));
            let resp = format!(
                "HTTP/1.1 200 OK\r\n{extra}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = stream.write_all(resp.as_bytes()).await;
        });
    }
}

#[tokio::test]
async fn sse_headers_are_sent_and_sigv4_signed_on_put_and_multipart() {
    let captured = CapturedHeaders::default();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tokio::spawn(serve_capture(listener, captured.clone()));

    let kms_key = "arn:aws:kms:us-east-1:123456789012:key/test-key";
    let bucket = Arc::new(
        S3Bucket::new(
            "nessa-sse",
            "us-east-1",
            Some(&format!("http://{addr}")),
            test_keys(),
            Duration::from_secs(5),
        )
        .unwrap()
        .with_sse(Some(ServerSideEncryption::AwsKms {
            key_id: kms_key.into(),
        })),
    );
    let bytes = S3ArtifactBytes::new(bucket).with_multipart(10, 8);
    let small_blob = BlobName::fresh();
    let big_blob = BlobName::fresh();

    bytes.put(small_blob, vec![b'a'; 6]).await.unwrap();
    bytes.put(big_blob, vec![b'b'; 16]).await.unwrap();

    let recorded = captured.entries.lock().unwrap().clone();
    let single_put = recorded
        .iter()
        .find(|(kind, h)| kind == "PUT" && h.contains_key("x-amz-server-side-encryption"))
        .expect("single PUT must include SSE headers");
    assert_eq!(
        single_put
            .1
            .get("x-amz-server-side-encryption")
            .map(String::as_str),
        Some("aws:kms")
    );
    assert_eq!(
        single_put
            .1
            .get("x-amz-server-side-encryption-aws-kms-key-id")
            .map(String::as_str),
        Some(kms_key)
    );
    let put_auth = single_put.1.get("authorization").unwrap();
    assert!(put_auth.contains("x-amz-server-side-encryption"));
    assert!(put_auth.contains("x-amz-server-side-encryption-aws-kms-key-id"));

    let create_mp = recorded
        .iter()
        .find(|(kind, _)| kind == "CREATE_MP")
        .expect("CreateMultipartUpload must be called");
    assert_eq!(
        create_mp
            .1
            .get("x-amz-server-side-encryption")
            .map(String::as_str),
        Some("aws:kms")
    );
    assert_eq!(
        create_mp
            .1
            .get("x-amz-server-side-encryption-aws-kms-key-id")
            .map(String::as_str),
        Some(kms_key)
    );
    let mp_auth = create_mp.1.get("authorization").unwrap();
    assert!(mp_auth.contains("x-amz-server-side-encryption"));
    assert!(mp_auth.contains("x-amz-server-side-encryption-aws-kms-key-id"));

    server.abort();
}

#[tokio::test]
async fn floci_s3_list_page_paginates_all_blobs_under_tenant_prefix() {
    let Ok(endpoint) = std::env::var("NESSA_FLOCI_ENDPOINT") else {
        return;
    };
    let bucket_name = format!("nessa-page-{}", std::process::id());
    let bucket = Arc::new(
        S3Bucket::new(
            &bucket_name,
            "us-east-1",
            Some(&endpoint),
            test_keys(),
            Duration::from_secs(10),
        )
        .unwrap(),
    );
    bucket.create_bucket().await.unwrap();

    let adapter = S3ArtifactBytes::with_prefix(bucket, "blobs").with_tenant_prefix("tenant-a");
    let mut expected = HashSet::new();
    for ch in ['a', 'b', 'c', 'd', 'e'] {
        let blob = BlobName::fresh();
        adapter.put(blob, vec![ch as u8; 16]).await.unwrap();
        expected.insert(blob);
    }

    let mut seen = HashSet::new();
    let mut pages = 0usize;
    let mut after: Option<String> = None;
    loop {
        let page = adapter.list_page(after.as_deref(), 2).await.unwrap();
        pages += 1;
        for entry in page.blobs {
            seen.insert(entry.blob);
        }
        match page.next {
            Some(token) => after = Some(token),
            None => break,
        }
    }
    assert!(
        pages >= 3,
        "expected paginated listing across >= 3 pages, got {pages}"
    );
    assert_eq!(seen, expected);
}
