use std::time::Duration;

use async_trait::async_trait;
use serde::Deserialize;

use super::api::{Answer, GithubHttps};
use crate::github::application::{
    AppApiFailure, AppPrivateKey, ConvertedApp, GithubAppApi, InstallationFacts, MintedToken,
};
use crate::github::domain::AccessToken;

const APP_BODY_LIMIT: usize = 65_536;
const MAX_SLUG_BYTES: usize = 100;
const MAX_LOGIN_BYTES: usize = 256;
const MAX_TOKEN_LIFETIME: Duration = Duration::from_secs(2 * 60 * 60);

#[derive(Deserialize)]
struct Account {
    login: String,
}

#[derive(Deserialize)]
struct Installation {
    app_id: u64,
    account: Account,
}

#[derive(Deserialize)]
struct Token {
    token: String,
    expires_at: String,
}

#[derive(Deserialize)]
struct Conversion {
    id: u64,
    slug: String,
    owner: Account,
    pem: String,
}

impl GithubHttps {
    async fn app_call(&self, request: reqwest::RequestBuilder) -> Result<Answer, AppApiFailure> {
        let request = request
            .header(reqwest::header::ACCEPT, "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28");
        let answer = self
            .send_within(request, APP_BODY_LIMIT)
            .await
            .map_err(|_| AppApiFailure::Unreachable)?;
        match answer.status {
            200 | 201 => Ok(answer),
            401 | 403 => Err(AppApiFailure::Unauthorized {
                github_now: answer
                    .meta
                    .date
                    .and_then(|seconds| u64::try_from(seconds).ok()),
            }),
            404 | 422 => Err(AppApiFailure::NotFound),
            _ => Err(AppApiFailure::Unreachable),
        }
    }
}

#[async_trait]
impl GithubAppApi for GithubHttps {
    async fn installation(
        &self,
        jwt: &str,
        installation: u64,
    ) -> Result<InstallationFacts, AppApiFailure> {
        let url = self.app.at(
            &self.app.api_url,
            &format!("app/installations/{installation}"),
        );
        let answer = self.app_call(self.client.get(url).bearer_auth(jwt)).await?;
        installation_facts(&answer.body)
    }

    async fn installation_token(
        &self,
        jwt: &str,
        installation: u64,
    ) -> Result<MintedToken, AppApiFailure> {
        let url = self.app.at(
            &self.app.api_url,
            &format!("app/installations/{installation}/access_tokens"),
        );
        let answer = self
            .app_call(self.client.post(url).bearer_auth(jwt))
            .await?;
        let now = answer
            .meta
            .date
            .and_then(|seconds| u64::try_from(seconds).ok());
        minted_token(&answer.body, now)
    }

    async fn convert_manifest(&self, code: &str) -> Result<ConvertedApp, AppApiFailure> {
        if code.is_empty()
            || code.len() > 256
            || !code
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
        {
            return Err(AppApiFailure::NotFound);
        }
        let url = self.app.at(
            &self.app.api_url,
            &format!("app-manifests/{code}/conversions"),
        );
        let answer = self.app_call(self.client.post(url)).await?;
        converted_app(&answer.body)
    }
}

fn plain(value: &str, limit: usize) -> bool {
    !value.is_empty()
        && value.len() <= limit
        && value.bytes().all(|byte| {
            byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_' || byte == b'.'
        })
}

pub(super) fn installation_facts(body: &[u8]) -> Result<InstallationFacts, AppApiFailure> {
    let read: Installation = serde_json::from_slice(body).map_err(|_| AppApiFailure::Malformed)?;
    if !plain(&read.account.login, MAX_LOGIN_BYTES) {
        return Err(AppApiFailure::Malformed);
    }
    Ok(InstallationFacts {
        app_id: read.app_id,
        account: read.account.login,
    })
}

pub(super) fn minted_token(
    body: &[u8],
    github_now: Option<u64>,
) -> Result<MintedToken, AppApiFailure> {
    let read: Token = serde_json::from_slice(body).map_err(|_| AppApiFailure::Malformed)?;
    let expires = iso_seconds(&read.expires_at).ok_or(AppApiFailure::Malformed)?;
    let now = github_now.ok_or(AppApiFailure::Malformed)?;
    let lifetime = Duration::from_secs(expires.saturating_sub(now)).min(MAX_TOKEN_LIFETIME);
    let token = AccessToken::new(read.token).ok_or(AppApiFailure::Malformed)?;
    Ok(MintedToken { token, lifetime })
}

pub(super) fn converted_app(body: &[u8]) -> Result<ConvertedApp, AppApiFailure> {
    let read: Conversion = serde_json::from_slice(body).map_err(|_| AppApiFailure::Malformed)?;
    if !plain(&read.slug, MAX_SLUG_BYTES) || !plain(&read.owner.login, MAX_LOGIN_BYTES) {
        return Err(AppApiFailure::Malformed);
    }
    let key = AppPrivateKey::new(read.pem).ok_or(AppApiFailure::Malformed)?;
    Ok(ConvertedApp {
        app_id: read.id,
        slug: read.slug,
        owner: read.owner.login,
        key,
    })
}

pub(super) fn iso_seconds(text: &str) -> Option<u64> {
    let bytes = text.as_bytes();
    if bytes.len() != 20
        || bytes[4] != b'-'
        || bytes[7] != b'-'
        || bytes[10] != b'T'
        || bytes[13] != b':'
        || bytes[16] != b':'
        || bytes[19] != b'Z'
    {
        return None;
    }
    let number = |from: usize, to: usize| -> Option<u64> {
        let part = &text[from..to];
        part.bytes()
            .all(|byte| byte.is_ascii_digit())
            .then(|| part.parse().ok())
            .flatten()
    };
    let (year, month, day) = (number(0, 4)?, number(5, 7)?, number(8, 10)?);
    let (hour, minute, second) = (number(11, 13)?, number(14, 16)?, number(17, 19)?);
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days_in = [
        31,
        if leap { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    if year < 1970
        || !(1..=12).contains(&month)
        || day == 0
        || day > days_in[usize::try_from(month - 1).ok()?]
        || hour > 23
        || minute > 59
        || second > 59
    {
        return None;
    }
    let (y, m) = if month <= 2 {
        (year - 1, month + 9)
    } else {
        (year, month - 3)
    };
    let era = y / 400;
    let year_of_era = y - era * 400;
    let day_of_year = (153 * m + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    let days = era * 146_097 + day_of_era - 719_468;
    Some(days * 86_400 + hour * 3600 + minute * 60 + second)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iso_seconds_reads_github_times() {
        assert_eq!(iso_seconds("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(iso_seconds("2016-07-11T22:14:10Z"), Some(1_468_275_250));
        assert_eq!(iso_seconds("2000-02-29T12:00:00Z"), Some(951_825_600));
        assert_eq!(iso_seconds("2026-12-06T13:00:00Z"), Some(1_796_562_000));
        assert_eq!(iso_seconds("2023-02-29T00:00:00Z"), None);
        assert_eq!(iso_seconds("2026-12-06T13:00:00+00:00"), None);
        assert_eq!(iso_seconds("2026-13-06T13:00:00Z"), None);
        assert_eq!(iso_seconds("2026-12-06T24:00:00Z"), None);
        assert_eq!(iso_seconds("+026-12-06T13:00:00Z"), None);
    }

    #[test]
    fn a_token_lives_until_its_expiry_on_github_clock() {
        let minted = minted_token(
            br#"{"token":"ghs_x","expires_at":"2026-12-06T14:00:00Z","permissions":{}}"#,
            Some(1_796_562_000),
        )
        .unwrap();
        assert_eq!(minted.lifetime, Duration::from_secs(3600));
        assert_eq!(minted.token.expose(), "ghs_x");
        assert!(minted_token(
            br#"{"token":"","expires_at":"2026-12-06T14:00:00Z"}"#,
            Some(0)
        )
        .is_err());
        assert_eq!(
            minted_token(
                br#"{"token":"ghs_x","expires_at":"2026-12-06T14:00:00Z"}"#,
                None
            )
            .err(),
            Some(AppApiFailure::Malformed)
        );
    }

    #[test]
    fn a_conversion_names_the_app_and_its_key() {
        let converted = converted_app(
            br#"{"id":7,"slug":"nessa-team","owner":{"login":"acme"},"pem":"-----BEGIN RSA PRIVATE KEY-----\nx\n-----END RSA PRIVATE KEY-----\n","webhook_secret":null,"client_id":"Iv1","client_secret":"s"}"#,
        )
        .unwrap();
        assert_eq!(
            (
                converted.app_id,
                converted.slug.as_str(),
                converted.owner.as_str()
            ),
            (7, "nessa-team", "acme")
        );
        assert!(
            converted_app(br#"{"id":7,"slug":"a b","owner":{"login":"acme"},"pem":"k"}"#).is_err()
        );
    }
}
