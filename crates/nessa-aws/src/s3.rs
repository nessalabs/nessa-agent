use std::{sync::Arc, time::Duration};

use sha2::{Digest, Sha256};

use crate::{
    credentials::wall_ms,
    hex, install_tls_backend,
    sigv4::{self, Presign, Request, Signing},
    transport::{host_of, SendError},
    xml, AwsCredentials, AwsKeys,
};

const SERVICE: &str = "s3";
pub const MAX_PRESIGN: Duration = Duration::from_secs(7 * 24 * 60 * 60);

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
        let (origin, root) = match endpoint {
            Some(endpoint) => (
                endpoint.trim_end_matches('/').to_owned(),
                format!("/{bucket}"),
            ),
            None => (
                format!("https://{bucket}.s3.{region}.amazonaws.com"),
                String::new(),
            ),
        };
        let host = host_of(&origin)
            .ok_or_else(|| format!("{origin:?} is not a bucket address"))?
            .to_owned();
        let client = reqwest::Client::builder()
            .connect_timeout(call_timeout)
            .timeout(call_timeout)
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|error| format!("http client: {error}"))?;
        Ok(Self {
            client,
            origin,
            host,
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
            .map_err(|error| S3Error::Send(SendError::Credentials(error.0)))?;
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
        let (keys, amz_date) = self.keys().await?;
        let empty = hex(&Sha256::digest(b""));
        let mut headers = vec![
            ("host", self.host.as_str()),
            ("x-amz-content-sha256", empty.as_str()),
            ("x-amz-date", amz_date.as_str()),
        ];
        if let Some(token) = &keys.session_token {
            headers.push(("x-amz-security-token", token.expose()));
        }
        let authorization = sigv4::authorization(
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
                payload: b"",
            },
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
        request.send().await.map_err(|error| {
            S3Error::Send(if error.is_connect() {
                SendError::NotConnected(error.without_url().to_string())
            } else {
                SendError::Lost(error.without_url().to_string())
            })
        })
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

    pub async fn size(&self, key: &str) -> Result<Option<u64>, S3Error> {
        let query = sigv4::form(&[
            ("list-type".to_owned(), "2".to_owned()),
            ("max-keys".to_owned(), "1".to_owned()),
            ("prefix".to_owned(), object_key(key)?.to_owned()),
        ]);
        let path = if self.root.is_empty() {
            "/"
        } else {
            &self.root
        };
        let answer = self.call(reqwest::Method::GET, path, &query).await?;
        let status = answer.status().as_u16();
        if !(200..=299).contains(&status) {
            return Err(S3Error::Refused { status });
        }
        let listing = answer
            .text()
            .await
            .map_err(|error| S3Error::Send(SendError::Lost(error.without_url().to_string())))?;
        listed_size(&listing, key).ok_or(S3Error::Refused { status })
    }

    pub fn host(&self) -> &str {
        &self.host
    }
}

fn listed_size(listing: &str, key: &str) -> Option<Option<u64>> {
    let listing = xml::parse(listing)?;
    if listing.name != "ListBucketResult" {
        return None;
    }
    match listing
        .children
        .iter()
        .find(|child| child.name == "Contents")
    {
        Some(first) if first.text_of("Key") == key => first.text_of("Size").parse().ok().map(Some),
        _ => Some(None),
    }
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
    fn spec_hcmp_002_an_object_is_there_only_when_the_listing_names_it() {
        let listing = |contents: &str| {
            format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<ListBucketResult xmlns=\"http://s3.amazonaws.com/doc/2006-03-01/\"><Name>blobs</Name><Prefix>d_acme/s1</Prefix><KeyCount>1</KeyCount>{contents}</ListBucketResult>"
            )
        };
        let named = |key: &str| format!("<Contents><Key>{key}</Key><Size>42</Size></Contents>");
        assert_eq!(
            listed_size(&listing(&named("d_acme/s1")), "d_acme/s1"),
            Some(Some(42))
        );
        assert_eq!(
            listed_size(&listing(&named("d_acme/s10")), "d_acme/s1"),
            Some(None)
        );
        assert_eq!(listed_size(&listing(""), "d_acme/s1"), Some(None));
        assert_eq!(
            listed_size("<Error><Code>AccessDenied</Code></Error>", "d_acme/s1"),
            None
        );
        assert_eq!(listed_size("not xml", "d_acme/s1"), None);
    }

    #[test]
    fn a_key_with_an_empty_or_dotted_part_is_refused() {
        for key in ["", "/a", "a//b", "a/../b", "a/./b", "a/b/", "a\nb"] {
            assert!(object_key(key).is_err(), "{key:?}");
        }
        assert!(object_key("d_acme/sandbox-snapshots/abc.tar").is_ok());
    }
}
