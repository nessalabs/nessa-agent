use crate::cli::application::{Gateway, GatewayCallError};
use crate::cli::infrastructure::LocalGateway;
use crate::host_install::application::{
    HostFailure, IssuedCredential, Pause, Revoked, RunningGateway,
};
use crate::host_install::domain::VersionName;
use crate::server::listen_record::{self, ListenRecord};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::PathBuf;
use std::time::Duration;

const CLIENT_GRANTS: [&str; 3] = ["server.read", "conversation.read", "conversation.write"];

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
        let Ok(executable) = std::fs::read_link(format!("/proc/{}/exe", record.pid)) else {
            return false;
        };
        let Ok(expected) = std::fs::canonicalize(self.versions.join(version.as_str())) else {
            return false;
        };
        executable.starts_with(expected)
    }

    fn drain(&self, record: &ListenRecord) -> Result<bool, HostFailure> {
        let answer = self.call(record, "server.drain", json!({}))?;
        Ok(answer.get("drained") == Some(&Value::Bool(true)))
    }

    fn reopen(&self, record: &ListenRecord) -> Result<(), HostFailure> {
        self.call(record, "server.reopen", json!({})).map(drop)
    }

    fn issue_credential(
        &self,
        record: &ListenRecord,
        client: &str,
    ) -> Result<IssuedCredential, HostFailure> {
        let mut session = self.session(record)?;
        let identity = session.identity();
        let organization = identity.organization_id.clone();
        let gateway = identity.gateway_id.clone();
        let principal = client_principal(client);
        let answer = session
            .call(
                "credential.issue",
                json!({
                    "requestId": uuid::Uuid::new_v4().to_string(),
                    "principal": {"id": principal, "kind": "integration"},
                    "membership": {
                        "id": principal,
                        "principalId": principal,
                        "organizationId": organization,
                        "role": "member",
                        "state": "active",
                    },
                    "grants": CLIENT_GRANTS.iter().map(|action| json!({
                        "action": action,
                        "resource": {"organizationId": organization, "id": gateway},
                    })).collect::<Vec<_>>(),
                }),
            )
            .map_err(|error| HostFailure(format!("credential.issue: {error:?}")))?;
        let secret = answer["secret"]
            .as_str()
            .ok_or_else(|| HostFailure("credential.issue returned no secret".into()))?;
        let credential_id = answer["credential"]["id"]
            .as_str()
            .ok_or_else(|| HostFailure("credential.issue returned no id".into()))?;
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
            "credential.revoke",
            json!({"requestId": uuid::Uuid::new_v4().to_string(), "credentialId": credential_id}),
        );
        match answer {
            Ok(_) => Ok(Revoked::Revoked),
            Err(GatewayCallError::Refused { code }) if code == "credential_not_found" => {
                Ok(Revoked::NeverIssued)
            }
            Err(error) => Err(HostFailure(format!("credential.revoke: {error:?}"))),
        }
    }

    fn client_credentials(
        &self,
        record: &ListenRecord,
        client: &str,
    ) -> Result<Vec<String>, HostFailure> {
        let principal = client_principal(client);
        let answer = self.call(record, "credential.list", json!({}))?;
        Ok(answer["credentials"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|credential| {
                credential["principalId"] == principal.as_str() && credential["revokedAt"].is_null()
            })
            .filter_map(|credential| credential["id"].as_str().map(str::to_owned))
            .collect())
    }

    fn login_code(&self, record: &ListenRecord) -> Result<Value, HostFailure> {
        self.call(record, "browser.loginCode", json!({}))
    }
}

fn client_principal(client: &str) -> String {
    format!("host-client:{client}")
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
