use std::{fmt, time::Duration};

use async_trait::async_trait;
use serde::Deserialize;
use tokio::sync::Mutex;

use crate::{CredentialsError, SecretValue};

pub const METADATA_SERVICE: &str = "http://169.254.169.254";
const TOKEN_TTL_SECONDS: &str = "21600";
const RENEW_BEFORE_MS: u64 = 5 * 60 * 1000;

#[derive(Clone)]
pub struct AwsKeys {
    pub access_key: String,
    pub secret_key: SecretValue,
    pub session_token: Option<SecretValue>,
    pub expires_at_ms: Option<u64>,
}

impl fmt::Debug for AwsKeys {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("AwsKeys")
            .field("access_key", &self.access_key)
            .field("expires_at_ms", &self.expires_at_ms)
            .finish_non_exhaustive()
    }
}

#[async_trait]
pub trait AwsCredentials: Send + Sync + 'static {
    async fn keys(&self) -> Result<AwsKeys, CredentialsError>;
}

pub struct StaticKeys(pub AwsKeys);

#[async_trait]
impl AwsCredentials for StaticKeys {
    async fn keys(&self) -> Result<AwsKeys, CredentialsError> {
        Ok(self.0.clone())
    }
}

pub struct InstanceRoleKeys {
    client: reqwest::Client,
    base: String,
    held: Mutex<Option<AwsKeys>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct RoleAnswer {
    access_key_id: String,
    secret_access_key: String,
    token: String,
    expiration: String,
}

pub fn expiration_ms(text: &str) -> Option<u64> {
    let digits = |from: usize, to: usize| text.get(from..to)?.parse::<u32>().ok();
    let separators = [(4, "-"), (7, "-"), (10, "T"), (13, ":"), (16, ":")];
    if separators
        .iter()
        .any(|(at, mark)| text.get(*at..at + 1) != Some(*mark))
        || !text.ends_with('Z')
    {
        return None;
    }
    let month = time::Month::try_from(u8::try_from(digits(5, 7)?).ok()?).ok()?;
    let date = time::Date::from_calendar_date(
        i32::try_from(digits(0, 4)?).ok()?,
        month,
        u8::try_from(digits(8, 10)?).ok()?,
    )
    .ok()?;
    let at = date
        .with_hms(
            u8::try_from(digits(11, 13)?).ok()?,
            u8::try_from(digits(14, 16)?).ok()?,
            u8::try_from(digits(17, 19)?).ok()?,
        )
        .ok()?
        .assume_utc();
    let rest = text.get(19..text.len() - 1)?;
    let fraction = match rest.strip_prefix('.') {
        Some(digits) if digits.bytes().all(|digit| digit.is_ascii_digit()) => digits,
        None if rest.is_empty() => "",
        _ => return None,
    };
    let millis = format!("{fraction:0<3}").get(..3)?.parse::<u64>().ok()?;
    u64::try_from(at.unix_timestamp())
        .ok()?
        .checked_mul(1000)?
        .checked_add(millis)
}

pub fn expiration_text(at_ms: u64) -> Option<String> {
    let seconds = i64::try_from(at_ms / 1000).ok()?;
    let at = time::OffsetDateTime::from_unix_timestamp(seconds).ok()?;
    Some(format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
        at.year(),
        u8::from(at.month()),
        at.day(),
        at.hour(),
        at.minute(),
        at.second()
    ))
}

pub fn wall_ms() -> u64 {
    nessa_timer::clock::wall_now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| {
            u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
        })
}

fn role_name(text: &str) -> Option<&str> {
    let name = text.lines().next()?.trim();
    let plain = !name.is_empty()
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"+=,.@_-".contains(&byte));
    plain.then_some(name)
}

impl InstanceRoleKeys {
    pub fn new(base: &str, call_timeout: Duration) -> Result<Self, CredentialsError> {
        crate::install_tls_backend();
        let client = reqwest::Client::builder()
            .connect_timeout(call_timeout.min(Duration::from_secs(2)))
            .timeout(call_timeout)
            .redirect(reqwest::redirect::Policy::none())
            .no_proxy()
            .build()
            .map_err(|error| CredentialsError::Unavailable(format!("http client: {error}")))?;
        Ok(Self {
            client,
            base: base.trim_end_matches('/').to_owned(),
            held: Mutex::new(None),
        })
    }

    async fn text(&self, request: reqwest::RequestBuilder) -> Result<String, CredentialsError> {
        let unreachable = |_| {
            CredentialsError::Unavailable("the instance metadata service did not answer".to_owned())
        };
        let answer = request.send().await.map_err(unreachable)?;
        let status = answer.status();
        let text = answer.text().await.map_err(unreachable)?;
        if status.is_success() {
            Ok(text)
        } else {
            Err(CredentialsError::Unavailable(format!(
                "the instance metadata service answered {}",
                status.as_u16()
            )))
        }
    }

    async fn fetch(&self) -> Result<AwsKeys, CredentialsError> {
        let session = self
            .text(
                self.client
                    .put(format!("{}/latest/api/token", self.base))
                    .header("x-aws-ec2-metadata-token-ttl-seconds", TOKEN_TTL_SECONDS),
            )
            .await?;
        let roles = format!("{}/latest/meta-data/iam/security-credentials/", self.base);
        let listed = self
            .text(
                self.client
                    .get(&roles)
                    .header("x-aws-ec2-metadata-token", session.trim()),
            )
            .await?;
        let role = role_name(&listed).ok_or_else(|| {
            CredentialsError::Unavailable(
                "this instance has no instance role to sign with".to_owned(),
            )
        })?;
        let answer = self
            .text(
                self.client
                    .get(format!("{roles}{role}"))
                    .header("x-aws-ec2-metadata-token", session.trim()),
            )
            .await?;
        let unreadable = || {
            CredentialsError::Unavailable(
                "the instance role's credentials are unreadable".to_owned(),
            )
        };
        let answer: RoleAnswer = serde_json::from_str(&answer).map_err(|_| unreadable())?;
        Ok(AwsKeys {
            access_key: answer.access_key_id,
            secret_key: SecretValue::new(answer.secret_access_key),
            session_token: Some(SecretValue::new(answer.token)),
            expires_at_ms: Some(expiration_ms(&answer.expiration).ok_or_else(unreadable)?),
        })
    }
}

#[async_trait]
impl AwsCredentials for InstanceRoleKeys {
    async fn keys(&self) -> Result<AwsKeys, CredentialsError> {
        let mut held = self.held.lock().await;
        let fresh = |keys: &AwsKeys| {
            keys.expires_at_ms
                .is_none_or(|expires| expires > wall_ms().saturating_add(RENEW_BEFORE_MS))
        };
        if let Some(keys) = held.as_ref().filter(|keys| fresh(keys)) {
            return Ok(keys.clone());
        }
        match self.fetch().await {
            Ok(keys) => {
                *held = Some(keys.clone());
                Ok(keys)
            }
            Err(error) => held
                .as_ref()
                .filter(|keys| keys.expires_at_ms.is_none_or(|expires| expires > wall_ms()))
                .cloned()
                .ok_or(error),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_expiration_reads_as_unix_milliseconds() {
        assert_eq!(
            expiration_ms("2015-08-30T12:36:00Z"),
            Some(1_440_938_160_000)
        );
        assert_eq!(expiration_ms("1970-01-01T00:00:00Z"), Some(0));
        for (text, at) in [
            ("1970-01-01T00:00:01.5Z", 1_500),
            ("1970-01-01T00:00:01.042Z", 1_042),
            ("1970-01-01T00:00:01.123456Z", 1_123),
        ] {
            assert_eq!(expiration_ms(text), Some(at), "{text}");
        }
        for text in [
            "",
            "2015-08-30",
            "2015-08-30T12:36:00",
            "2015-13-30T12:36:00Z",
            "2015/08/30T12:36:00Z",
            "2015-08-30 12:36:00Z",
            "2015-08-30T25:36:00Z",
            "2015-08-30T12:36:00.xZ",
            "2015-08-30T12:36:00+01Z",
        ] {
            assert_eq!(expiration_ms(text), None, "{text}");
        }
    }

    #[test]
    fn unix_milliseconds_read_as_an_expiration_and_back() {
        for text in ["2015-08-30T12:36:00Z", "1970-01-01T00:00:00Z"] {
            let at = expiration_ms(text).expect("a time");
            assert_eq!(expiration_text(at + 999).as_deref(), Some(text));
        }
        assert_eq!(expiration_text(u64::MAX), None);
    }

    #[test]
    fn the_instance_role_source_needs_no_setup_before_it() {
        assert!(InstanceRoleKeys::new(METADATA_SERVICE, Duration::from_secs(1)).is_ok());
    }

    #[test]
    fn a_role_name_is_one_plain_line() {
        assert_eq!(role_name("nessa-gateway\n"), Some("nessa-gateway"));
        assert_eq!(role_name(""), None);
        assert_eq!(role_name("../etc"), None);
    }
}
