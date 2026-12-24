use crate::cli::application::{Gateway, GatewayCallError};
use crate::cli::infrastructure::LocalGateway;
use crate::host_install::application::{
    HostFailure, IssuedCredential, Pause, Revoked, RunningGateway,
};
use crate::server::listen_record::{self, ListenRecord};
use nessa_contract_people::shapes::CredentialsListResult;
use nessa_host_core::client::{host_client_credential_prefix, legacy_client_principal};
use nessa_host_core::install::VersionName;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::PathBuf;
use std::time::Duration;

pub struct LocalRunningGateway {
    namespace: PathBuf,
    versions: PathBuf,
}

impl LocalRunningGateway {
    pub fn new(namespace: PathBuf, versions: PathBuf) -> Self {
        Self {
            namespace,
            versions,
        }
    }

    fn session(&self, record: &ListenRecord) -> Result<LocalGateway, HostFailure> {
        let address: SocketAddr = record.tcp.parse()?;
        LocalGateway::connect(
            address,
            &self.namespace.join("auth/surfaces/nessa-cli.token"),
        )
        .map_err(|error| HostFailure(error.to_string()))
    }

    fn call(
        &self,
        record: &ListenRecord,
        method: &str,
        params: Value,
    ) -> Result<Value, HostFailure> {
        self.session(record)?
            .call(method, params)
            .map_err(|error| HostFailure(format!("{method}: {error:?}")))
    }
}

fn health_process(address: &str) -> Option<u32> {
    let address: SocketAddr = address.parse().ok()?;
    let mut stream = TcpStream::connect_timeout(&address, Duration::from_secs(2)).ok()?;
    stream.set_read_timeout(Some(Duration::from_secs(3))).ok()?;
    stream
        .write_all(
            format!("GET /health HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n")
                .as_bytes(),
        )
        .ok()?;
    let mut response = String::new();
    stream.take(64 * 1024).read_to_string(&mut response).ok()?;
    let (head, _) = response.split_once("\r\n\r\n")?;
    let mut lines = head.lines();
    if !lines.next()?.starts_with("HTTP/1.1 200") {
        return None;
    }
    lines.find_map(|line| {
        let (name, value) = line.split_once(':')?;
        name.trim()
            .eq_ignore_ascii_case("x-nessa-endpoint-process-id")
            .then(|| value.trim().parse().ok())
            .flatten()
    })
}

impl RunningGateway for LocalRunningGateway {
    fn listening(&self) -> Result<Option<ListenRecord>, HostFailure> {
        Ok(listen_record::read(&crate::env::listen_record(
            &self.namespace,
        ))?)
    }

    fn serves(&self, record: &ListenRecord, version: &VersionName) -> bool {
        if health_process(&record.tcp) != Some(record.pid) {
            return false;
        }
        let Some(executable) = &record.executable else {
            return false;
        };
        let Ok(expected) = std::fs::canonicalize(self.versions.join(version.as_str())) else {
            return false;
        };
        executable.starts_with(expected)
    }

    fn drain(&self, record: &ListenRecord) -> Result<bool, HostFailure> {
        let answer = self.call(record, "gateway.drain", json!({}))?;
        Ok(answer.get("drained") == Some(&Value::Bool(true)))
    }

    fn reopen(&self, record: &ListenRecord) -> Result<(), HostFailure> {
        self.call(record, "gateway.reopen", json!({})).map(drop)
    }

    fn issue_credential(
        &self,
        record: &ListenRecord,
        client: &str,
    ) -> Result<IssuedCredential, HostFailure> {
        let mut session = self.session(record)?;
        let answer = session
            .call("credentials.issueForWindow", json!({ "client": client }))
            .map_err(|error| HostFailure(format!("credentials.issueForWindow: {error:?}")))?;
        let secret = answer["secret"]
            .as_str()
            .ok_or_else(|| HostFailure("credentials.issueForWindow returned no secret".into()))?;
        let credential_id = answer["credential"]["id"]
            .as_str()
            .ok_or_else(|| HostFailure("credentials.issueForWindow returned no id".into()))?;
        Ok(IssuedCredential {
            credential_id: credential_id.to_owned(),
            secret: secret.to_owned(),
        })
    }

    fn revoke_credential(
        &self,
        record: &ListenRecord,
        credential_id: &str,
    ) -> Result<Revoked, HostFailure> {
        let answer = self.session(record)?.call(
            "credentials.revoke",
            json!({"requestId": uuid::Uuid::new_v4().to_string(), "credentialId": credential_id}),
        );
        match answer {
            Ok(_) => Ok(Revoked::Revoked),
            Err(GatewayCallError::Refused { code }) if code == "credential_not_found" => {
                Ok(Revoked::NeverIssued)
            }
            Err(error) => Err(HostFailure(format!("credentials.revoke: {error:?}"))),
        }
    }

    fn client_credentials(
        &self,
        record: &ListenRecord,
        client: &str,
    ) -> Result<Vec<String>, HostFailure> {
        let mut session = self.session(record)?;
        client_credential_ids(client, |after| {
            let params = after.map_or_else(|| json!({}), |id| json!({"after":id}));
            let answer = session
                .call("credentials.list", params)
                .map_err(|error| HostFailure(format!("credentials.list: {error:?}")))?;
            serde_json::from_value(answer)
                .map_err(|error| HostFailure(format!("invalid credentials.list answer: {error}")))
        })
    }

    fn login_code(&self, record: &ListenRecord) -> Result<Value, HostFailure> {
        self.call(record, "credentials.createLoginCode", json!({}))
    }
}

fn client_credential_ids(
    client: &str,
    mut read: impl FnMut(Option<&str>) -> Result<CredentialsListResult, HostFailure>,
) -> Result<Vec<String>, HostFailure> {
    let prefix = host_client_credential_prefix(client);
    let legacy = legacy_client_principal(client);
    let mut ids = Vec::new();
    let mut after: Option<String> = None;
    loop {
        let page = read(after.as_deref())?;
        let ordered = after
            .as_deref()
            .into_iter()
            .chain(page.items.iter().map(|row| row.id.as_str()))
            .is_sorted_by(|left, right| left < right);
        if !ordered
            || page
                .next
                .as_deref()
                .is_some_and(|next| page.items.last().map(|row| row.id.as_str()) != Some(next))
        {
            return Err(HostFailure(
                "credentials.list returned an invalid continuation".into(),
            ));
        }
        ids.extend(
            page.items
                .into_iter()
                .filter(|row| {
                    row.revoked_at_seconds.is_none()
                        && (row.id.starts_with(&prefix) || row.principal_id == legacy)
                })
                .map(|row| row.id),
        );
        after = page.next;
        if after.is_none() {
            return Ok(ids);
        }
    }
}

pub struct SleepPause {
    pub attempts: u32,
    pub interval: Duration,
}

impl Pause for SleepPause {
    fn health_attempts(&self) -> u32 {
        self.attempts
    }

    fn pause(&self) {
        crate::timer::clock::os::sleep(self.interval);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_credential_rotation_reads_every_page_before_returning_live_keys() {
        let row = |id: &str, principal: &str, revoked: Option<u64>| {
            json!({
                "id":id, "principalId":principal, "audienceId":"gateway", "organizationId":"org",
                "issuedAtSeconds":1, "expiresAtSeconds":null, "revokedAtSeconds":revoked, "grants": []
            })
        };
        let pages = [
            (
                None,
                json!({"credentials":[
                    row("browser-1","surface:nessa-panel",None),
                    row("host-client:laptop-2:1","surface:nessa-panel",None),
                    row("host-client:laptop:1","surface:nessa-panel",None),
                    row("host-client:laptop:2","surface:nessa-panel",Some(2)),
                ],"next":"host-client:laptop:2"}),
            ),
            (
                Some("host-client:laptop:2"),
                json!({"credentials":[
                    row("host-client:laptop:3","surface:nessa-panel",None),
                    row("legacy-1","host-client:laptop",None),
                    row("panel-1","surface:nessa-panel",None),
                ]}),
            ),
        ];
        let mut pages = pages.into_iter();
        let ids = client_credential_ids("laptop", |after| {
            let (expected, page) = pages.next().unwrap();
            assert_eq!(after, expected);
            Ok(serde_json::from_value(page).unwrap())
        })
        .unwrap();
        assert_eq!(
            ids,
            ["host-client:laptop:1", "host-client:laptop:3", "legacy-1"]
        );
        let mut bad = [
            json!({"credentials":[row("host-client:laptop:b","surface:nessa-panel",None)], "next":"host-client:laptop:b"}),
            json!({"credentials":[row("host-client:laptop:a","surface:nessa-panel",None),row("host-client:laptop:b","surface:nessa-panel",None)]}),
        ]
        .into_iter();
        assert!(client_credential_ids("laptop", |_| {
            Ok(serde_json::from_value(bad.next().unwrap()).unwrap())
        })
        .is_err());
        let unicode = client_credential_ids("laptop", |_| {
            Ok(serde_json::from_value(
                json!({"credentials":[row("host-client:laptop:\u{e000}", "surface:nessa-panel", None), row("host-client:laptop:😀","surface:nessa-panel",None)]}),
            )
            .unwrap())
        })
        .unwrap();
        assert_eq!(
            unicode,
            ["host-client:laptop:\u{e000}", "host-client:laptop:😀"]
        );
        assert!(client_credential_ids("laptop", |_| {
            Ok(
                serde_json::from_value(json!({"credentials":[row("host-client:laptop:a","surface:nessa-panel",None)], "next":"host-client:laptop:a"}))
                    .unwrap(),
            )
        })
        .is_err());
    }
}
