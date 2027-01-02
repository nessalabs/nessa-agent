use super::*;
use crate::{SecretValue, StaticKeys};

fn bucket(endpoint: Option<&str>, expires_at_ms: Option<u64>) -> S3Bucket {
    S3Bucket::new(
        "blobs",
        "us-east-1",
        endpoint,
        Arc::new(StaticKeys(AwsKeys {
            access_key: "AKIDEXAMPLE".to_owned(),
            secret_key: SecretValue::new("secret"),
            session_token: Some(SecretValue::new("token/+")),
            expires_at_ms,
        })),
        Duration::from_secs(5),
    )
    .unwrap()
}

#[tokio::test]
async fn spec_hcmp_002_a_signed_address_names_the_bucket_the_key_and_the_session() {
    let signed = bucket(None, None)
        .presigned(
            "PUT",
            "d_acme/sandbox-snapshots/a b",
            Duration::from_secs(900),
        )
        .await;
    assert_eq!(
        signed,
        Err(S3Error::Key("d_acme/sandbox-snapshots/a b".to_owned()))
    );
    let signed = bucket(None, None)
        .presigned(
            "PUT",
            "d_acme/sandbox-snapshots/s1",
            Duration::from_secs(900),
        )
        .await
        .unwrap();
    assert!(signed.url.starts_with(
        "https://blobs.s3.us-east-1.amazonaws.com/d_acme/sandbox-snapshots/s1?X-Amz-Algorithm="
    ));
    assert!(signed.url.contains("&X-Amz-Expires=900&"));
    assert!(signed.url.contains("&X-Amz-Security-Token=token%2F%2B&"));
    assert!(!format!("{signed:?}").contains("X-Amz"));

    let fake = bucket(Some("http://127.0.0.1:9000/"), None)
        .presigned("GET", "d_acme/x", Duration::from_secs(60))
        .await
        .unwrap();
    assert!(fake
        .url
        .starts_with("http://127.0.0.1:9000/blobs/d_acme/x?"));
}

#[tokio::test]
async fn spec_hcmp_002_a_signed_address_never_outlives_the_keys_that_signed_it() {
    let soon = wall_ms() + 120_000;
    let signed = bucket(None, Some(soon))
        .presigned("PUT", "d_acme/s1", Duration::from_secs(900))
        .await
        .unwrap();
    assert!(signed.expires_at_ms <= soon);
    assert!(bucket(None, Some(wall_ms()))
        .presigned("PUT", "d_acme/s1", Duration::from_secs(900))
        .await
        .is_err());
}

#[tokio::test]
async fn spec_hcmp_002_a_signed_address_lasts_at_most_seven_days() {
    let signed = bucket(None, None)
        .presigned("GET", "d_acme/s1", Duration::from_secs(30 * 24 * 60 * 60))
        .await
        .unwrap();
    assert!(signed.url.contains("&X-Amz-Expires=604800&"));
}

#[test]
fn spec_hcmp_004_a_listing_reads_as_objects_and_whether_more_follow() {
    let listing = |more: &str, contents: &str| {
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<ListBucketResult xmlns=\"http://s3.amazonaws.com/doc/2006-03-01/\"><Name>blobs</Name><Prefix>d_acme/</Prefix>{more}{contents}</ListBucketResult>"
        )
    };
    let named = |key: &str, modified: &str| {
        format!(
            "<Contents><Key>{key}</Key><LastModified>{modified}</LastModified><Size>42</Size></Contents>"
        )
    };
    let one = named("d_acme/s1", "2026-12-06T13:00:00.000Z");
    assert_eq!(
        listed(&listing("<IsTruncated>false</IsTruncated>", &one)),
        Some(Page {
            objects: vec![Object {
                key: "d_acme/s1".to_owned(),
                size: 42,
                modified_ms: expiration_ms("2026-12-06T13:00:00Z").unwrap(),
            }],
            next: None,
        })
    );
    let more = "<IsTruncated>true</IsTruncated><NextContinuationToken>t1</NextContinuationToken>";
    assert_eq!(
        listed(&listing(more, &one)).unwrap().next.as_deref(),
        Some("t1")
    );
    assert_eq!(listed(&listing("", "")).unwrap().objects, Vec::new());
    assert_eq!(
        listed(&listing("<IsTruncated>true</IsTruncated>", &one)),
        None
    );
    assert_eq!(listed(&listing("", &named("d_acme/s1", "yesterday"))), None);
    assert_eq!(listed("<Error><Code>AccessDenied</Code></Error>"), None);
    assert_eq!(listed("not xml"), None);
}

#[test]
fn spec_hcmp_002_an_object_is_there_only_when_the_listing_names_it() {
    let page = |key: &str| Page {
        objects: vec![Object {
            key: key.to_owned(),
            size: 42,
            modified_ms: 0,
        }],
        next: None,
    };
    assert_eq!(page("d_acme/s1").size_of("d_acme/s1"), Some(42));
    assert_eq!(page("d_acme/s10").size_of("d_acme/s1"), None);
    let empty = Page {
        objects: Vec::new(),
        next: None,
    };
    assert_eq!(empty.size_of("d_acme/s1"), None);
}

#[test]
fn a_key_with_an_empty_or_dotted_part_is_refused() {
    for key in ["", "/a", "a//b", "a/../b", "a/./b", "a/b/", "a\nb"] {
        assert!(object_key(key).is_err(), "{key:?}");
    }
    assert!(object_key("d_acme/sandbox-snapshots/abc.tar").is_ok());
}

#[test]
fn a_non_loopback_http_bucket_endpoint_is_refused() {
    let try_bucket = |endpoint| {
        S3Bucket::new(
            "blobs",
            "us-east-1",
            Some(endpoint),
            Arc::new(StaticKeys(AwsKeys {
                access_key: "AKIDEXAMPLE".to_owned(),
                secret_key: SecretValue::new("secret"),
                session_token: None,
                expires_at_ms: None,
            })),
            Duration::from_secs(5),
        )
    };
    assert!(try_bucket("http://blobs.example").is_err());
    assert!(try_bucket("http://127.0.0.1:4566").is_ok());
    assert!(try_bucket("https://acct.r2.cloudflarestorage.com").is_ok());
}

async fn capture_create_bucket_body(region: &str) -> String {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let handle = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let mut raw = Vec::new();
        let mut buf = [0u8; 4096];
        let header_end = loop {
            let n = stream.read(&mut buf).unwrap();
            assert!(n > 0);
            raw.extend_from_slice(&buf[..n]);
            if let Some(pos) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
                break pos + 4;
            }
        };
        let head = String::from_utf8_lossy(&raw[..header_end]).into_owned();
        let content_length = head
            .lines()
            .find_map(|line| {
                let (name, value) = line.split_once(':')?;
                name.eq_ignore_ascii_case("content-length")
                    .then(|| value.trim().parse::<usize>().ok())
                    .flatten()
            })
            .unwrap_or(0);
        while raw.len() < header_end + content_length {
            let n = stream.read(&mut buf).unwrap();
            assert!(n > 0);
            raw.extend_from_slice(&buf[..n]);
        }
        stream
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
            .unwrap();
        String::from_utf8(raw[header_end..header_end + content_length].to_vec()).unwrap()
    });
    let endpoint = format!("http://{addr}");
    let s3 = S3Bucket::new(
        "blobs",
        region,
        Some(&endpoint),
        Arc::new(StaticKeys(AwsKeys {
            access_key: "AKIDEXAMPLE".to_owned(),
            secret_key: SecretValue::new("secret"),
            session_token: None,
            expires_at_ms: None,
        })),
        Duration::from_secs(5),
    )
    .unwrap();
    s3.create_bucket().await.unwrap();
    handle.join().unwrap()
}

#[tokio::test]
async fn create_bucket_omits_location_constraint_in_us_east_1_and_sends_it_elsewhere() {
    assert_eq!(capture_create_bucket_body("us-east-1").await, "");
    assert_eq!(
        capture_create_bucket_body("eu-west-1").await,
        "<CreateBucketConfiguration><LocationConstraint>eu-west-1</LocationConstraint></CreateBucketConfiguration>"
    );
}

#[tokio::test]
async fn multipart_xml_helpers_and_parameter_guards_work() {
    assert_eq!(
        initiated_upload_id(
            "<InitiateMultipartUploadResult><UploadId>u-123</UploadId></InitiateMultipartUploadResult>"
        ),
        Some("u-123".to_owned())
    );
    assert_eq!(
        initiated_upload_id("<Error><Code>Denied</Code></Error>"),
        None
    );
    assert_eq!(
        complete_multipart_xml(&[CompletedPart {
            part_number: 1,
            etag: "\"abc\"".to_owned(),
        }]),
        "<CompleteMultipartUpload><Part><PartNumber>1</PartNumber><ETag>&quot;abc&quot;</ETag></Part></CompleteMultipartUpload>"
    );
    assert!(completed_multipart_ok(
        "<CompleteMultipartUploadResult><Key>k</Key></CompleteMultipartUploadResult>"
    ));
    assert!(!completed_multipart_ok(
        "<Error><Code>InternalError</Code></Error>"
    ));

    let b = bucket(Some("http://127.0.0.1:4566"), None);
    assert_eq!(
        b.upload_part("k", "u1", 0, vec![1]).await,
        Err(S3Error::Refused { status: 400 })
    );
    assert_eq!(
        b.upload_part("k", "", 1, vec![1]).await,
        Err(S3Error::Refused { status: 400 })
    );
    assert_eq!(
        b.complete_multipart_upload("k", "u1", &[]).await,
        Err(S3Error::Refused { status: 400 })
    );
    assert_eq!(
        b.abort_multipart_upload("k", "").await,
        Err(S3Error::Refused { status: 400 })
    );
}
