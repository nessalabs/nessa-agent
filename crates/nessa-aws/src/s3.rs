use std::{sync::Arc, time::Duration};

use sha2::{Digest, Sha256};

use crate::{
    credentials::{expiration_ms, wall_ms},
    hex, install_tls_backend,
    sigv4::{self, Presign, Request, Signing},
    transport::{AwsEndpoint, SendError},
    xml, AwsCredentials, AwsKeys,
};

const SERVICE: &str = "s3";
pub const MAX_PRESIGN: Duration = Duration::from_secs(7 * 24 * 60 * 60);
const OFFLOAD_HASH_THRESHOLD: usize = 256 * 1024;
pub const MAX_MULTIPART_PART: u16 = 10_000;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CompletedPart {
    pub part_number: u16,
    pub etag: String,
}

#[derive(Clone, Eq, PartialEq)]
pub struct Presigned {
    pub url: String,
    pub expires_at_ms: u64,
}

impl std::fmt::Debug for Presigned {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Presigned")
            .field("url", &"<signed>")
            .field("expires_at_ms", &self.expires_at_ms)
            .finish()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum S3Error {
    Send(SendError),
    Refused { status: u16 },
    Key(String),
}

impl std::fmt::Display for S3Error {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Send(error) => write!(formatter, "the bucket was not reached: {error:?}"),
            Self::Refused { status } => write!(formatter, "the bucket answered {status}"),
            Self::Key(key) => write!(formatter, "{key:?} is not an object key"),
        }
    }
}

impl std::error::Error for S3Error {}

pub struct S3Bucket {
    client: reqwest::Client,
    origin: String,
    host: String,
    default_port: u16,
    root: String,
    region: String,
    credentials: Arc<dyn AwsCredentials>,
}

fn object_key(key: &str) -> Result<&str, S3Error> {
    let plain = !key.is_empty()
        && !key.starts_with('/')
        && key
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != "..")
        && key.bytes().all(|byte| byte.is_ascii_graphic());
    plain
        .then_some(key)
        .ok_or_else(|| S3Error::Key(key.to_owned()))
}

impl S3Bucket {
    pub fn new(
        bucket: &str,
        region: &str,
        endpoint: Option<&str>,
        credentials: Arc<dyn AwsCredentials>,
        call_timeout: Duration,
    ) -> Result<Self, String> {
        install_tls_backend();
        let named = !bucket.is_empty()
            && bucket
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-');
        if !named {
            return Err(format!("{bucket:?} is not a bucket name"));
        }
        let (raw_origin, root) = match endpoint {
            Some(endpoint) => (endpoint.to_owned(), format!("/{bucket}")),
            None => (
                format!("https://{bucket}.s3.{region}.amazonaws.com"),
                String::new(),
            ),
        };
        let parsed = AwsEndpoint::parse(&raw_origin)
            .map_err(|_| format!("{raw_origin:?} is not a bucket address"))?;
        let client = reqwest::Client::builder()
            .connect_timeout(call_timeout)
            .timeout(call_timeout)
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|error| format!("http client: {error}"))?;
        Ok(Self {
            client,
            origin: parsed.origin().to_owned(),
            host: parsed.host().to_owned(),
            default_port: parsed.default_port(),
            root,
            region: region.to_owned(),
            credentials,
        })
    }

    fn path(&self, key: &str) -> Result<String, S3Error> {
        Ok(sigv4::path_encode(&format!(
            "{}/{}",
            self.root,
            object_key(key)?
        )))
    }

    async fn keys(&self) -> Result<(AwsKeys, String), S3Error> {
        let keys = self
            .credentials
            .keys()
            .await
            .map_err(|error| S3Error::Send(error.into()))?;
        let amz_date = sigv4::amz_date(i64::try_from(wall_ms() / 1000).unwrap_or(i64::MAX))
            .ok_or(S3Error::Send(SendError::Clock))?;
        Ok((keys, amz_date))
    }

    pub async fn presigned(
        &self,
        method: &str,
        key: &str,
        ttl: Duration,
    ) -> Result<Presigned, S3Error> {
        let path = self.path(key)?;
        let (keys, amz_date) = self.keys().await?;
        let now = wall_ms();
        let ttl = ttl.min(MAX_PRESIGN);
        let until = now.saturating_add(u64::try_from(ttl.as_millis()).unwrap_or(u64::MAX));
        let expires_at_ms = keys.expires_at_ms.map_or(until, |keys| keys.min(until));
        let seconds = expires_at_ms.saturating_sub(now) / 1000;
        if seconds == 0 {
            return Err(S3Error::Send(SendError::Credentials(
                "the keys run out before a signed address could be used".to_owned(),
            )));
        }
        let query = sigv4::presigned_query(
            &Signing {
                access_key: &keys.access_key,
                secret_key: keys.secret_key.expose(),
                region: &self.region,
                service: SERVICE,
                amz_date: &amz_date,
            },
            &Presign {
                method,
                host: &self.host,
                path: &path,
                expires_seconds: seconds,
                session_token: keys.session_token.as_ref().map(|token| token.expose()),
            },
        );
        Ok(Presigned {
            url: format!("{}{path}?{query}", self.origin),
            expires_at_ms: now.saturating_add(seconds * 1000),
        })
    }

    async fn call(
        &self,
        method: reqwest::Method,
        path: &str,
        query: &str,
    ) -> Result<reqwest::Response, S3Error> {
        self.call_body(method, path, query, &[], Vec::new()).await
    }

    async fn call_body(
        &self,
        method: reqwest::Method,
        path: &str,
        query: &str,
        extra_headers: &[(&str, &str)],
        payload: Vec<u8>,
    ) -> Result<reqwest::Response, S3Error> {
        let (keys, amz_date) = self.keys().await?;
        let (payload, digest) = if payload.len() >= OFFLOAD_HASH_THRESHOLD {
            tokio::task::spawn_blocking(move || {
                let digest = hex(&Sha256::digest(&payload));
                (payload, digest)
            })
            .await
            .map_err(|error| S3Error::Send(SendError::Lost(error.to_string())))?
        } else {
            let digest = hex(&Sha256::digest(&payload));
            (payload, digest)
        };
        let mut headers = Vec::with_capacity(4 + extra_headers.len());
        headers.push(("host", self.host.as_str()));
        headers.push(("x-amz-content-sha256", digest.as_str()));
        headers.push(("x-amz-date", amz_date.as_str()));
        if let Some(token) = &keys.session_token {
            headers.push(("x-amz-security-token", token.expose()));
        }
        headers.extend_from_slice(extra_headers);
        let authorization = sigv4::authorization_with_digest(
            &Signing {
                access_key: &keys.access_key,
                secret_key: keys.secret_key.expose(),
                region: &self.region,
                service: SERVICE,
                amz_date: &amz_date,
            },
            &Request {
                method: method.as_str(),
                path,
                query,
                headers: &headers,
                payload: &payload,
            },
            &digest,
        );
        let asked = if query.is_empty() {
            format!("{}{path}", self.origin)
        } else {
            format!("{}{path}?{query}", self.origin)
        };
        let mut request = self
            .client
            .request(method, asked)
            .header("authorization", authorization);
        for (name, value) in headers.iter().filter(|(name, _)| *name != "host") {
            request = request.header(*name, *value);
        }
        if !payload.is_empty() {
            request = request.body(payload);
        }
        request.send().await.map_err(|error| {
            S3Error::Send(if error.is_connect() {
                SendError::NotConnected(error.without_url().to_string())
            } else {
                SendError::Lost(error.without_url().to_string())
            })
        })
    }

    pub async fn create_bucket(&self) -> Result<(), S3Error> {
        let path = if self.root.is_empty() {
            "/"
        } else {
            &self.root
        };
        let answer = self.call(reqwest::Method::PUT, path, "").await?;
        match answer.status().as_u16() {
            200..=299 | 409 => Ok(()),
            status => Err(S3Error::Refused { status }),
        }
    }

    pub async fn put(&self, key: &str, bytes: Vec<u8>) -> Result<(), S3Error> {
        let path = self.path(key)?;
        let answer = self
            .call_body(reqwest::Method::PUT, &path, "", &[], bytes)
            .await?;
        match answer.status().as_u16() {
            200..=299 => Ok(()),
            status => Err(S3Error::Refused { status }),
        }
    }

    pub async fn create_multipart_upload(&self, key: &str) -> Result<String, S3Error> {
        let path = self.path(key)?;
        let answer = self
            .call_body(reqwest::Method::POST, &path, "uploads=", &[], Vec::new())
            .await?;
        let status = answer.status().as_u16();
        if !(200..=299).contains(&status) {
            return Err(S3Error::Refused { status });
        }
        let body = answer
            .text()
            .await
            .map_err(|error| S3Error::Send(SendError::Lost(error.without_url().to_string())))?;
        initiated_upload_id(&body).ok_or(S3Error::Refused { status: 502 })
    }

    pub async fn upload_part(
        &self,
        key: &str,
        upload_id: &str,
        part_number: u16,
        bytes: Vec<u8>,
    ) -> Result<CompletedPart, S3Error> {
        if upload_id.is_empty() || part_number == 0 || part_number > MAX_MULTIPART_PART {
            return Err(S3Error::Refused { status: 400 });
        }
        let path = self.path(key)?;
        let query = sigv4::form(&[
            ("partNumber".to_owned(), part_number.to_string()),
            ("uploadId".to_owned(), upload_id.to_owned()),
        ]);
        let answer = self
            .call_body(reqwest::Method::PUT, &path, &query, &[], bytes)
            .await?;
        let status = answer.status().as_u16();
        if !(200..=299).contains(&status) {
            return Err(S3Error::Refused { status });
        }
        let etag = answer
            .headers()
            .get("etag")
            .and_then(|value| value.to_str().ok())
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .ok_or(S3Error::Refused { status: 502 })?
            .to_owned();
        Ok(CompletedPart { part_number, etag })
    }

    pub async fn complete_multipart_upload(
        &self,
        key: &str,
        upload_id: &str,
        parts: &[CompletedPart],
    ) -> Result<(), S3Error> {
        if upload_id.is_empty() || parts.is_empty() {
            return Err(S3Error::Refused { status: 400 });
        }
        let path = self.path(key)?;
        let query = sigv4::form(&[("uploadId".to_owned(), upload_id.to_owned())]);
        let payload = complete_multipart_xml(parts).into_bytes();
        let answer = self
            .call_body(
                reqwest::Method::POST,
                &path,
                &query,
                &[("content-type", "application/xml")],
                payload,
            )
            .await?;
        let status = answer.status().as_u16();
        if !(200..=299).contains(&status) {
            return Err(S3Error::Refused { status });
        }
        let body = answer
            .text()
            .await
            .map_err(|error| S3Error::Send(SendError::Lost(error.without_url().to_string())))?;
        if completed_multipart_ok(&body) {
            Ok(())
        } else {
            Err(S3Error::Refused { status: 502 })
        }
    }

    pub async fn abort_multipart_upload(&self, key: &str, upload_id: &str) -> Result<(), S3Error> {
        if upload_id.is_empty() {
            return Err(S3Error::Refused { status: 400 });
        }
        let path = self.path(key)?;
        let query = sigv4::form(&[("uploadId".to_owned(), upload_id.to_owned())]);
        let answer = self.call(reqwest::Method::DELETE, &path, &query).await?;
        match answer.status().as_u16() {
            200..=299 | 404 => Ok(()),
            status => Err(S3Error::Refused { status }),
        }
    }

    pub async fn get_range(
        &self,
        key: &str,
        offset: u64,
        max_bytes: usize,
    ) -> Result<Option<Vec<u8>>, S3Error> {
        let path = self.path(key)?;
        if max_bytes == 0 {
            let answer = self.call(reqwest::Method::HEAD, &path, "").await?;
            return match answer.status().as_u16() {
                200..=299 => Ok(Some(Vec::new())),
                404 => Ok(None),
                status => Err(S3Error::Refused { status }),
            };
        }
        let end = offset.saturating_add((max_bytes as u64).saturating_sub(1));
        let range = format!("bytes={offset}-{end}");
        let answer = self
            .call_body(
                reqwest::Method::GET,
                &path,
                "",
                &[("range", range.as_str())],
                Vec::new(),
            )
            .await?;
        let status = answer.status().as_u16();
        match status {
            206 => {
                let mut bytes = answer
                    .bytes()
                    .await
                    .map_err(|error| {
                        S3Error::Send(SendError::Lost(error.without_url().to_string()))
                    })?
                    .to_vec();
                bytes.truncate(max_bytes);
                Ok(Some(bytes))
            }
            200..=299 => {
                let full = answer.bytes().await.map_err(|error| {
                    S3Error::Send(SendError::Lost(error.without_url().to_string()))
                })?;
                let start = usize::try_from(offset).unwrap_or(full.len());
                if start >= full.len() {
                    return Ok(Some(Vec::new()));
                }
                let stop = start.saturating_add(max_bytes).min(full.len());
                Ok(Some(full[start..stop].to_vec()))
            }
            404 => Ok(None),
            416 => Ok(Some(Vec::new())),
            _ => Err(S3Error::Refused { status }),
        }
    }

    pub async fn delete(&self, key: &str) -> Result<(), S3Error> {
        let answer = self
            .call(reqwest::Method::DELETE, &self.path(key)?, "")
            .await?;
        match answer.status().as_u16() {
            200..=299 | 404 => Ok(()),
            status => Err(S3Error::Refused { status }),
        }
    }

    async fn page(
        &self,
        prefix: &str,
        max_keys: Option<u32>,
        after: Option<&str>,
    ) -> Result<Page, S3Error> {
        object_key(prefix.strip_suffix('/').unwrap_or(prefix))?;
        let mut asked = vec![
            ("list-type".to_owned(), "2".to_owned()),
            ("prefix".to_owned(), prefix.to_owned()),
        ];
        if let Some(max_keys) = max_keys {
            asked.push(("max-keys".to_owned(), max_keys.to_string()));
        }
        if let Some(after) = after {
            asked.push(("continuation-token".to_owned(), after.to_owned()));
        }
        let path = if self.root.is_empty() {
            "/"
        } else {
            &self.root
        };
        let answer = self
            .call(reqwest::Method::GET, path, &sigv4::form(&asked))
            .await?;
        let status = answer.status().as_u16();
        if !(200..=299).contains(&status) {
            return Err(S3Error::Refused { status });
        }
        let listing = answer
            .text()
            .await
            .map_err(|error| S3Error::Send(SendError::Lost(error.without_url().to_string())))?;
        listed(&listing).ok_or(S3Error::Refused { status })
    }

    pub async fn size(&self, key: &str) -> Result<Option<u64>, S3Error> {
        Ok(self.page(key, Some(1), None).await?.size_of(key))
    }

    pub async fn list(&self, prefix: &str) -> Result<Vec<Object>, S3Error> {
        let mut objects = Vec::new();
        let mut after = None;
        loop {
            let page = self.page(prefix, None, after.as_deref()).await?;
            objects.extend(page.objects);
            match page.next {
                Some(next) => after = Some(next),
                None => return Ok(objects),
            }
        }
    }

    pub fn host(&self) -> &str {
        &self.host
    }

    pub fn default_port(&self) -> u16 {
        self.default_port
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Object {
    pub key: String,
    pub size: u64,
    pub modified_ms: u64,
}

#[derive(Debug, Eq, PartialEq)]
struct Page {
    objects: Vec<Object>,
    next: Option<String>,
}

impl Page {
    fn size_of(&self, key: &str) -> Option<u64> {
        self.objects
            .first()
            .filter(|first| first.key == key)
            .map(|first| first.size)
    }
}

fn listed(listing: &str) -> Option<Page> {
    let listing = xml::parse(listing)?;
    if listing.name != "ListBucketResult" {
        return None;
    }
    let objects = listing
        .children
        .iter()
        .filter(|child| child.name == "Contents")
        .map(|object| {
            Some(Object {
                key: object.text_of("Key").to_owned(),
                size: object.text_of("Size").parse().ok()?,
                modified_ms: expiration_ms(object.text_of("LastModified"))?,
            })
        })
        .collect::<Option<Vec<_>>>()?;
    let next = match listing.text_of("IsTruncated") {
        "true" => Some(listing.text_of("NextContinuationToken").to_owned())
            .filter(|token| !token.is_empty())
            .map(Some)?,
        _ => None,
    };
    Some(Page { objects, next })
}

fn initiated_upload_id(body: &str) -> Option<String> {
    let root = xml::parse(body)?;
    if root.name != "InitiateMultipartUploadResult" {
        return None;
    }
    let id = root.text_of("UploadId");
    (!id.is_empty()).then(|| id.to_owned())
}

fn complete_multipart_xml(parts: &[CompletedPart]) -> String {
    let mut out = String::from("<CompleteMultipartUpload>");
    for part in parts {
        out.push_str("<Part><PartNumber>");
        out.push_str(&part.part_number.to_string());
        out.push_str("</PartNumber><ETag>");
        out.push_str(&xml::escape(&part.etag));
        out.push_str("</ETag></Part>");
    }
    out.push_str("</CompleteMultipartUpload>");
    out
}

fn completed_multipart_ok(body: &str) -> bool {
    xml::parse(body).is_some_and(|root| root.name == "CompleteMultipartUploadResult")
}

#[cfg(test)]
mod tests {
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
        let more =
            "<IsTruncated>true</IsTruncated><NextContinuationToken>t1</NextContinuationToken>";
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
}
