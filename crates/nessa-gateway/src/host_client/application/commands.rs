use super::ports::{
    BrowserOpener, HostLink, LinkFailure, Program, Registry, RegistryFailure, RemoteRow, SshHosts,
};
use crate::host_client::domain::Cause;
use serde_json::{json, Value};

#[derive(Debug, Clone, PartialEq)]
pub struct Receipt(Value);

impl Receipt {
    pub fn ok(operation: &str, host: &str, fields: Value) -> Self {
        let mut body = json!({"ok": true, "operation": operation, "host": host});
        if let (Some(body), Value::Object(fields)) = (body.as_object_mut(), fields) {
            body.extend(fields);
        }
        Self(body)
    }

    pub fn refused(operation: &str, host: &str, cause: Cause, detail: String) -> Self {
        Self(json!({
            "ok": false,
            "operation": operation,
            "host": host,
            "refusal": cause.code(),
            "detail": detail,
            "advice": cause.advice(),
        }))
    }

    pub fn is_ok(&self) -> bool {
        self.0["ok"] == Value::Bool(true)
    }

    pub fn refusal(&self) -> Option<&str> {
        self.0["refusal"].as_str()
    }

    pub fn body(&self) -> &Value {
        &self.0
    }

    pub fn sentence(&self) -> String {
        let host = self.0["host"].as_str().unwrap_or_default();
        let operation = self.0["operation"].as_str().unwrap_or_default();
        if !self.is_ok() {
            let detail = self.0["detail"].as_str().unwrap_or_default();
            let mut text = format!(
                "nessa host {operation} {host}: {}",
                self.0["refusal"].as_str().unwrap_or("refused")
            );
            if !detail.is_empty() {
                text.push_str(&format!(" ({detail})"));
            }
            text.push_str(&format!(
                "\nNext: {}",
                self.0["advice"].as_str().unwrap_or_default()
            ));
            return text;
        }
        match operation {
            "add" | "update" => format!(
                "{host} runs Nessa {} (gateway {}), registered with this computer.",
                self.0["version"].as_str().unwrap_or_default(),
                self.0["gatewayId"].as_str().unwrap_or_default()
            ),
            "remove" => format!("{host} is no longer registered with this computer."),
            _ => serde_json::to_string_pretty(&self.0).unwrap_or_default(),
        }
    }
}

fn registry_cause(failure: RegistryFailure) -> (Cause, String) {
    match failure {
        RegistryFailure::WrongGateway => (Cause::WrongGateway, String::new()),
        RegistryFailure::Unavailable(detail) => (Cause::LaptopGateway, detail),
    }
}

fn row_of(
    operation: &str,
    alias: &str,
    registry: &mut dyn Registry,
) -> Result<Option<RemoteRow>, Receipt> {
    registry
        .list()
        .map(|rows| rows.into_iter().find(|row| row.ssh_alias == alias))
        .map_err(|failure| {
            let (cause, detail) = registry_cause(failure);
            Receipt::refused(operation, alias, cause, detail)
        })
}

fn reaches_registered(
    operation: &str,
    alias: &str,
    row: Option<&RemoteRow>,
    link: &mut dyn HostLink,
) -> Result<(), Receipt> {
    let Some(row) = row else { return Ok(()) };
    let reading = link.probe().map_err(|failure| {
        Receipt::refused(operation, alias, failure.cause(), failure.detail().into())
    })?;
    let seen = reading
        .status
        .as_ref()
        .and_then(|status| status["listening"]["gatewayId"].as_str());
    if seen == Some(row.gateway_id.as_str()) {
        return Ok(());
    }
    Err(Receipt::refused(
        operation,
        alias,
        Cause::WrongGateway,
        format!(
            "{alias} reaches gateway {}, registered as {}",
            seen.unwrap_or("none"),
            row.gateway_id
        ),
    ))
}

fn row_json(row: &RemoteRow) -> Value {
    json!({
        "id": row.id,
        "gatewayId": row.gateway_id,
        "buildVersion": row.build_version,
        "localPort": row.local_port,
        "addedAt": row.added_at,
    })
}

pub fn list_hosts(hosts: &dyn SshHosts, registry: &mut dyn Registry) -> Receipt {
    let rows = registry.list().ok();
    let mut names = hosts.names();
    if let Some(rows) = &rows {
        for row in rows {
            if !names.contains(&row.ssh_alias) {
                names.push(row.ssh_alias.clone());
            }
        }
    }
    let listed: Vec<Value> = names
        .iter()
        .map(|name| {
            let row = rows
                .as_ref()
                .map(|rows| rows.iter().find(|row| &row.ssh_alias == name));
            json!({
                "name": name,
                "resolves": hosts.resolve(name).ok(),
                "added": row.map(|row| row.is_some()),
                "gateway": row.flatten().map(row_json),
            })
        })
        .collect();
    Receipt::ok(
        "list",
        "",
        json!({"hosts": listed, "registryReachable": rows.is_some()}),
    )
}

pub fn host_status(alias: &str, link: &mut dyn HostLink, registry: &mut dyn Registry) -> Receipt {
    let row = match row_of("status", alias, registry) {
        Ok(row) => row,
        Err(receipt) => return receipt,
    };
    match link.probe() {
        Ok(reading) => Receipt::ok(
            "status",
            alias,
            json!({
                "added": row.is_some(),
                "gateway": row.as_ref().map(row_json),
                "system": format!("{} {}", reading.platform.system, reading.platform.machine),
                "libc": reading.platform.libc,
                "host": reading.status,
                "matches": match (&row, &reading.status) {
                    (Some(row), Some(status)) => Some(status["listening"]["gatewayId"] == row.gateway_id.as_str()),
                    _ => None,
                },
            }),
        ),
        Err(failure) => Receipt::refused("status", alias, failure.cause(), failure.detail().into()),
    }
}

pub fn remove_host(
    alias: &str,
    uninstall: Option<(bool, &mut dyn HostLink)>,
    registry: &mut dyn Registry,
) -> Receipt {
    let row = match row_of("remove", alias, registry) {
        Ok(Some(row)) => Some(row),
        Ok(None) if uninstall.is_some() => None,
        Ok(None) => return Receipt::refused("remove", alias, Cause::NotAdded, String::new()),
        Err(receipt) => return receipt,
    };
    let mut uninstalled = Value::Null;
    if let Some((purge, link)) = uninstall {
        if let Err(receipt) = reaches_registered("remove", alias, row.as_ref(), link) {
            return receipt;
        }
        let mut args = vec!["uninstall"];
        if purge {
            args.push("--purge");
        }
        if let Some(row) = &row {
            args.extend(["--gateway", row.gateway_id.as_str()]);
        }
        match link.service(&Program::Current, &args) {
            Ok(answer) => uninstalled = answer,
            Err(failure) => {
                return Receipt::refused("remove", alias, failure.cause(), failure.detail().into())
            }
        }
    }
    if let Some(row) = &row {
        if let Err(failure) = registry.remove(&row.id) {
            let (cause, detail) = registry_cause(failure);
            return Receipt::refused("remove", alias, cause, detail);
        }
    }
    Receipt::ok(
        "remove",
        alias,
        json!({"forgot": row.as_ref().map(row_json), "uninstalled": uninstalled}),
    )
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenSession {
    pub alias: String,
    pub address: std::net::SocketAddr,
    pub credential_id: String,
}

impl OpenSession {
    pub fn end(&self, link: &mut dyn HostLink) -> Receipt {
        link.unforward();
        match link.service(
            &Program::Current,
            &["revoke", "--credential", &self.credential_id],
        ) {
            Ok(answer) => Receipt::ok(
                "open",
                &self.alias,
                json!({
                    "ended": true,
                    "revoked": self.credential_id,
                    "signedIn": answer["issued"] == Value::Bool(true),
                }),
            ),
            Err(failure) => Receipt::refused(
                "open",
                &self.alias,
                failure.cause(),
                failure.detail().into(),
            ),
        }
    }
}

pub fn open_host(
    alias: &str,
    link: &mut dyn HostLink,
    browser: &dyn BrowserOpener,
    registry: &mut dyn Registry,
) -> Result<(OpenSession, String), Receipt> {
    let refuse = |failure: LinkFailure| {
        Receipt::refused("open", alias, failure.cause(), failure.detail().into())
    };
    let row = row_of("open", alias, registry)?;
    reaches_registered("open", alias, row.as_ref(), link)?;
    let status = link
        .service(&Program::Current, &["status"])
        .map_err(refuse)?;
    if status["serving"] != Value::Bool(true) {
        return Err(Receipt::refused(
            "open",
            alias,
            Cause::Host(crate::host_install::domain::Refusal::GatewayNotRunning),
            "the host's gateway is not answering; run `nessa host status`".into(),
        ));
    }
    let Some(socket) = status["listening"]["socket"].as_str() else {
        return Err(Receipt::refused(
            "open",
            alias,
            Cause::Host(crate::host_install::domain::Refusal::DesktopGatewayNoSocket),
            "the host's gateway published no unix socket".into(),
        ));
    };
    let address = link.forward(socket).map_err(refuse)?;
    let code = link
        .service(&Program::Current, &["login-code"])
        .map_err(refuse)?;
    let (Some(code), Some(credential_id)) = (code["code"].as_str(), code["credentialId"].as_str())
    else {
        return Err(Receipt::refused(
            "open",
            alias,
            Cause::Protocol,
            "login-code answered no code".into(),
        ));
    };
    if code.len() != 64 || !code.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(Receipt::refused(
            "open",
            alias,
            Cause::Protocol,
            "login-code answered a malformed code".into(),
        ));
    }
    let session = OpenSession {
        alias: alias.to_owned(),
        address,
        credential_id: credential_id.to_owned(),
    };
    let sign_in = format!("http://{address}/#login={code}");
    if let Err(detail) = browser.open(&sign_in) {
        let _ = session.end(link);
        return Err(Receipt::refused("open", alias, Cause::Protocol, detail));
    }
    Ok((session, format!("http://{address}/")))
}

#[cfg(test)]
#[path = "../../../tests/host_client/commands.rs"]
mod tests;
