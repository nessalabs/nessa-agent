use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use nessa_local_storage::physical_operation::Worker;

use async_trait::async_trait;
use chacha20poly1305::{aead::Aead, ChaCha20Poly1305, KeyInit, Nonce};
use hmac::{Hmac, Mac};
use nessa_local_storage::{open, OpenMode, PrivateTempFile};
use serde_json::{json, Value};
use sha2::Sha256;
use subtle::ConstantTimeEq;
use uuid::Uuid;
use zeroize::Zeroizing;

use crate::application::{AuthorizationRecords, RecordFailure, TokenMaterial};
use crate::domain::{
    Attempt, Deletion, Obligation, Phase, Publication, RefreshActivity, RevokeCause, ServerAuth,
    Settlement, TokenAvailability,
};

type HmacSha256 = Hmac<Sha256>;

const SEAL_V2_MAGIC: &[u8; 4] = b"NMC2";
const SEAL_KEY_BYTES: usize = 32;
const SEAL_NONCE_BYTES: usize = 12;
const SEAL_TAG_BYTES: usize = 16;
const LEGACY_KEY_LABEL_ENC: &[u8] = b"nessa-mcp-oauth-enc";
const LEGACY_KEY_LABEL_MAC: &[u8] = b"nessa-mcp-oauth-mac";
const LEGACY_NONCE_BYTES: usize = 16;
const LEGACY_MAC_BYTES: usize = 32;

pub struct FileRecords {
    state: Arc<FileRecordState>,
    worker: Worker,
    #[cfg(test)]
    probe: Arc<super::physical_tests::Probe>,
}

struct FileRecordState {
    directory: PathBuf,
    #[cfg(test)]
    gate: Option<Arc<super::physical_tests::Gate>>,
}

impl FileRecords {
    pub fn new(directory: impl Into<PathBuf>) -> Self {
        Self {
            state: Arc::new(FileRecordState {
                directory: directory.into(),
                #[cfg(test)]
                gate: None,
            }),
            worker: Worker::new(),
            #[cfg(test)]
            probe: Arc::new(super::physical_tests::Probe::default()),
        }
    }

    pub fn writer_available(&self) -> bool {
        true
    }
}

impl FileRecordState {
    fn path(&self, server: Uuid) -> PathBuf {
        self.directory.join(format!("{server}.json"))
    }
}

#[async_trait]
impl AuthorizationRecords for FileRecords {
    async fn load(&self, server: Uuid) -> Result<Option<ServerAuth>, RecordFailure> {
        let permit = self
            .worker
            .admit()
            .await
            .map_err(|_| RecordFailure::Unavailable)?;
        #[cfg(not(test))]
        let state = self.state.clone();
        #[cfg(test)]
        let state = self.probe.clone_input(|| self.state.clone());
        let operation = move || state.load(server);
        #[cfg(test)]
        let operation = self.probe.wrap(operation);
        permit
            .submit(operation)
            .await
            .map_err(|_| RecordFailure::Unavailable)?
    }

    async fn store(&self, auth: &ServerAuth) -> Result<(), RecordFailure> {
        let permit = self
            .worker
            .admit()
            .await
            .map_err(|_| RecordFailure::Unavailable)?;
        let state = self.state.clone();
        #[cfg(not(test))]
        let auth = auth.clone();
        #[cfg(test)]
        let auth = self.probe.clone_input(|| auth.clone());
        let operation = move || state.store(&auth);
        #[cfg(test)]
        let operation = self.probe.wrap(operation);
        permit
            .submit(operation)
            .await
            .map_err(|_| RecordFailure::Unavailable)?
    }

    async fn load_secret(&self, server: Uuid) -> Result<Option<TokenMaterial>, RecordFailure> {
        let permit = self
            .worker
            .admit()
            .await
            .map_err(|_| RecordFailure::Unavailable)?;
        #[cfg(not(test))]
        let state = self.state.clone();
        #[cfg(test)]
        let state = self.probe.clone_input(|| self.state.clone());
        let operation = move || state.load_secret(server);
        #[cfg(test)]
        let operation = self.probe.wrap(operation);
        permit
            .submit(operation)
            .await
            .map_err(|_| RecordFailure::Unavailable)?
    }

    async fn store_secret(
        &self,
        server: Uuid,
        secret: &TokenMaterial,
    ) -> Result<Publication, RecordFailure> {
        let permit = self
            .worker
            .admit()
            .await
            .map_err(|_| RecordFailure::Unavailable)?;
        let state = self.state.clone();
        #[cfg(not(test))]
        let secret = secret.clone();
        #[cfg(test)]
        let secret = self.probe.clone_input(|| secret.clone());
        let operation = move || state.store_secret(server, &secret);
        #[cfg(test)]
        let operation = self.probe.wrap(operation);
        permit
            .submit(operation)
            .await
            .unwrap_or(Ok(Publication::Unknown))
    }

    async fn delete_secret(&self, server: Uuid) -> Result<Deletion, RecordFailure> {
        let permit = self
            .worker
            .admit()
            .await
            .map_err(|_| RecordFailure::Unavailable)?;
        #[cfg(not(test))]
        let state = self.state.clone();
        #[cfg(test)]
        let state = self.probe.clone_input(|| self.state.clone());
        let operation = move || state.delete_secret(server);
        #[cfg(test)]
        let operation = self.probe.wrap(operation);
        permit
            .submit(operation)
            .await
            .unwrap_or(Ok(Deletion::Unknown))
    }
}

impl FileRecordState {
    fn load(&self, server: Uuid) -> Result<Option<ServerAuth>, RecordFailure> {
        #[cfg(test)]
        if let Some(gate) = &self.gate {
            gate.enter();
        }
        let path = self.path(server);
        let bytes = match std::fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(_) => return Err(RecordFailure::Unavailable),
        };
        let value: Value =
            serde_json::from_slice(&bytes).map_err(|_| RecordFailure::Unavailable)?;
        from_json(&value)
            .ok_or(RecordFailure::Unavailable)
            .map(Some)
    }

    fn store(&self, auth: &ServerAuth) -> Result<(), RecordFailure> {
        #[cfg(test)]
        if let Some(gate) = &self.gate {
            gate.enter();
        }
        nessa_local_storage::create_directory(&self.directory)
            .map_err(|_| RecordFailure::Unavailable)?;
        let path = self.path(auth.server);
        let body =
            serde_json::to_vec_pretty(&to_json(auth)).map_err(|_| RecordFailure::Unavailable)?;
        write_new(&path, &body)
    }

    fn load_secret(&self, server: Uuid) -> Result<Option<TokenMaterial>, RecordFailure> {
        #[cfg(test)]
        if let Some(gate) = &self.gate {
            gate.enter();
        }
        read_secret(&self.directory, server)
    }

    fn store_secret(
        &self,
        server: Uuid,
        secret: &TokenMaterial,
    ) -> Result<Publication, RecordFailure> {
        #[cfg(test)]
        if let Some(gate) = &self.gate {
            gate.enter();
        }
        write_secret(&self.directory, server, secret)
    }

    fn delete_secret(&self, server: Uuid) -> Result<Deletion, RecordFailure> {
        #[cfg(test)]
        if let Some(gate) = &self.gate {
            gate.enter();
        }
        delete_secret(&self.directory, server)
    }
}

fn write_new(path: &Path, body: &[u8]) -> Result<(), RecordFailure> {
    let directory = path.parent().ok_or(RecordFailure::Unavailable)?;
    write_private(directory, path, body)?;
    nessa_local_storage::sync_directory(directory).map_err(|_| RecordFailure::Unavailable)
}

fn to_json(auth: &ServerAuth) -> Value {
    json!({
        "server": auth.server.to_string(),
        "name": auth.name,
        "resource": auth.resource,
        "phase": phase_json(&auth.phase),
        "generation": auth.generation,
        "issuer": auth.issuer,
        "clientId": auth.client_id,
        "scopes": auth.scopes,
        "expiresAtMs": auth.expires_at_ms,
        "refreshDispatched": auth.refresh_dispatched,
        "dispatchFenced": auth.dispatch_fenced,
        "nextAttempt": auth.next_attempt,
        "pkceS256": auth.pkce_s256,
        "registrationOffered": auth.registration_offered,
        "revocationOffered": auth.revocation_offered,
        "tokenEndpoint": auth.token_endpoint,
        "revocationEndpoint": auth.revocation_endpoint,
        "authorizationEndpoint": auth.authorization_endpoint,
        "acknowledgedDomains": auth.acknowledged_domains,
        "attempt": auth.attempt.as_ref().map(|attempt| json!({
            "id": attempt.id,
            "state": attempt.state,
            "deadlineMs": attempt.deadline_ms,
            "consumed": attempt.consumed,
        })),
    })
}

fn phase_json(phase: &Phase) -> Value {
    match phase {
        Phase::Unauthenticated => json!({"kind": "unauthenticated"}),
        Phase::ConsentNeeded => json!({"kind": "consent_needed"}),
        Phase::Discovering { attempt } => json!({"kind": "discovering", "attempt": attempt}),
        Phase::PendingConsent { attempt } => json!({"kind": "pending_consent", "attempt": attempt}),
        Phase::Exchanging { attempt } => json!({"kind": "exchanging", "attempt": attempt}),
        Phase::Ready {
            availability,
            refresh,
            scope_required,
        } => json!({
            "kind": "ready",
            "availability": match availability {
                TokenAvailability::Usable => "usable",
                TokenAvailability::Unavailable => "unavailable",
            },
            "refresh": match refresh {
                RefreshActivity::Idle => "idle",
                RefreshActivity::Refreshing => "refreshing",
            },
            "scopeRequired": scope_required,
        }),
        Phase::AuthorizationIncomplete { obligation } => json!({
            "kind": "authorization_incomplete",
            "obligation": match obligation {
                Obligation::ExchangeUnknown => "exchange_unknown",
                Obligation::StoreUnknown => "store_unknown",
                Obligation::EvidencePending => "evidence_pending",
                Obligation::RefreshUnknown => "refresh_unknown",
            },
        }),
        Phase::Revoking { cause, settlement } => json!({
            "kind": "revoking",
            "cause": cause_name(*cause),
            "settlement": settlement_json(settlement),
        }),
        Phase::RevocationIncomplete { cause, settlement } => json!({
            "kind": "revocation_incomplete",
            "cause": cause_name(*cause),
            "settlement": settlement_json(settlement),
        }),
    }
}

fn settlement_json(settlement: &Settlement) -> Value {
    json!({
        "localDrained": settlement.local_drained,
        "secretDeleted": settlement.secret_deleted,
        "remote": settlement.remote.map(|observation| match observation {
            crate::domain::RemoteObservation::Acknowledged => "acknowledged",
            crate::domain::RemoteObservation::Unsupported => "unsupported",
            crate::domain::RemoteObservation::Unconfirmed => "unconfirmed",
        }),
        "evidenceAcked": settlement.evidence_acked,
    })
}

fn cause_name(cause: RevokeCause) -> &'static str {
    match cause {
        RevokeCause::Revoke => "revoke",
        RevokeCause::Removed => "removed",
        RevokeCause::ResourceChanged => "resource_changed",
        RevokeCause::InvalidGrant => "invalid_grant",
    }
}

fn from_json(value: &Value) -> Option<ServerAuth> {
    let server = Uuid::parse_str(value.get("server")?.as_str()?).ok()?;
    let mut auth = ServerAuth::consent_needed(
        server,
        value.get("name")?.as_str()?,
        value.get("resource")?.as_str()?,
    );
    auth.generation = value.get("generation")?.as_u64()?;
    auth.issuer = optional_string(value, "issuer");
    auth.client_id = optional_string(value, "clientId");
    auth.scopes = value
        .get("scopes")?
        .as_array()?
        .iter()
        .filter_map(|item| item.as_str().map(str::to_owned))
        .collect();
    auth.expires_at_ms = value.get("expiresAtMs").and_then(|item| item.as_u64());
    auth.refresh_dispatched = value.get("refreshDispatched")?.as_bool()?;
    auth.dispatch_fenced = value.get("dispatchFenced")?.as_bool()?;
    auth.next_attempt = value.get("nextAttempt")?.as_u64()?;
    auth.pkce_s256 = value.get("pkceS256")?.as_bool()?;
    auth.registration_offered = value.get("registrationOffered")?.as_bool()?;
    auth.revocation_offered = value.get("revocationOffered")?.as_bool()?;
    auth.token_endpoint = optional_string(value, "tokenEndpoint");
    auth.revocation_endpoint = optional_string(value, "revocationEndpoint");
    auth.authorization_endpoint = optional_string(value, "authorizationEndpoint");
    auth.acknowledged_domains = optional_string(value, "acknowledgedDomains");
    auth.attempt = value.get("attempt").and_then(|attempt| {
        Some(Attempt {
            id: attempt.get("id")?.as_u64()?,
            state: attempt.get("state")?.as_str()?.to_owned(),
            deadline_ms: attempt.get("deadlineMs")?.as_u64()?,
            consumed: attempt.get("consumed")?.as_bool()?,
        })
    });
    auth.phase = phase_of(value.get("phase")?)?;
    Some(auth)
}

fn optional_string(value: &Value, key: &str) -> Option<String> {
    value
        .get(key)
        .and_then(|item| item.as_str())
        .map(str::to_owned)
}

fn phase_of(value: &Value) -> Option<Phase> {
    match value.get("kind")?.as_str()? {
        "unauthenticated" => Some(Phase::Unauthenticated),
        "consent_needed" => Some(Phase::ConsentNeeded),
        "discovering" => Some(Phase::Discovering {
            attempt: value.get("attempt")?.as_u64()?,
        }),
        "pending_consent" => Some(Phase::PendingConsent {
            attempt: value.get("attempt")?.as_u64()?,
        }),
        "exchanging" => Some(Phase::Exchanging {
            attempt: value.get("attempt")?.as_u64()?,
        }),
        "ready" => Some(Phase::Ready {
            availability: match value.get("availability")?.as_str()? {
                "usable" => TokenAvailability::Usable,
                "unavailable" => TokenAvailability::Unavailable,
                _ => return None,
            },
            refresh: match value.get("refresh")?.as_str()? {
                "idle" => RefreshActivity::Idle,
                "refreshing" => RefreshActivity::Refreshing,
                _ => return None,
            },
            scope_required: value.get("scopeRequired")?.as_bool()?,
        }),
        "authorization_incomplete" => Some(Phase::AuthorizationIncomplete {
            obligation: match value.get("obligation")?.as_str()? {
                "exchange_unknown" => Obligation::ExchangeUnknown,
                "store_unknown" => Obligation::StoreUnknown,
                "evidence_pending" => Obligation::EvidencePending,
                "refresh_unknown" => Obligation::RefreshUnknown,
                _ => return None,
            },
        }),
        "revoking" => Some(Phase::Revoking {
            cause: cause_of(value.get("cause")?.as_str()?)?,
            settlement: settlement_of(value.get("settlement")?)?,
        }),
        "revocation_incomplete" => Some(Phase::RevocationIncomplete {
            cause: cause_of(value.get("cause")?.as_str()?)?,
            settlement: settlement_of(value.get("settlement")?)?,
        }),
        _ => None,
    }
}

fn cause_of(name: &str) -> Option<RevokeCause> {
    match name {
        "revoke" => Some(RevokeCause::Revoke),
        "removed" => Some(RevokeCause::Removed),
        "resource_changed" => Some(RevokeCause::ResourceChanged),
        "invalid_grant" => Some(RevokeCause::InvalidGrant),
        _ => None,
    }
}

fn settlement_of(value: &Value) -> Option<Settlement> {
    Some(Settlement {
        local_drained: value.get("localDrained")?.as_bool()?,
        secret_deleted: value.get("secretDeleted")?.as_bool()?,
        remote: match value.get("remote").and_then(|item| item.as_str()) {
            Some("acknowledged") => Some(crate::domain::RemoteObservation::Acknowledged),
            Some("unsupported") => Some(crate::domain::RemoteObservation::Unsupported),
            Some("unconfirmed") => Some(crate::domain::RemoteObservation::Unconfirmed),
            None => None,
            _ => return None,
        },
        evidence_acked: value.get("evidenceAcked")?.as_bool()?,
    })
}

fn secrets_dir(directory: &Path) -> PathBuf {
    directory.join("secrets")
}

fn seal_path(directory: &Path, server: Uuid) -> PathBuf {
    secrets_dir(directory).join(format!("{server}.seal"))
}

fn ensure_secrets(directory: &Path) -> Result<PathBuf, RecordFailure> {
    let secrets = secrets_dir(directory);
    nessa_local_storage::create_directory(&secrets).map_err(|_| RecordFailure::Unavailable)?;
    Ok(secrets)
}

fn read_secret(directory: &Path, server: Uuid) -> Result<Option<TokenMaterial>, RecordFailure> {
    let path = seal_path(directory, server);
    let sealed = match read_private(&path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(RecordFailure::Unavailable),
    };
    let key = Zeroizing::new(
        read_private(&secrets_dir(directory).join("key"))
            .map_err(|_| RecordFailure::Unavailable)?,
    );
    let plain = Zeroizing::new(unseal(&key, &sealed).ok_or(RecordFailure::Unavailable)?);
    material_of(&plain)
}

fn write_secret(
    directory: &Path,
    server: Uuid,
    secret: &TokenMaterial,
) -> Result<crate::domain::Publication, RecordFailure> {
    let secrets = ensure_secrets(directory)?;
    let key = load_or_create_key(&secrets)?;
    let plain = Zeroizing::new(
        serde_json::to_vec(&json!({
            "access": secret.access_token,
            "refresh": secret.refresh_token,
            "generation": secret.generation,
        }))
        .map_err(|_| RecordFailure::Unavailable)?,
    );
    let sealed = seal(&key, &plain).map_err(|_| RecordFailure::Unavailable)?;
    write_private(&secrets, &seal_path(directory, server), &sealed)?;
    Ok(crate::domain::Publication::Acknowledged)
}

fn delete_secret(directory: &Path, server: Uuid) -> Result<crate::domain::Deletion, RecordFailure> {
    match std::fs::remove_file(seal_path(directory, server)) {
        Ok(()) => Ok(crate::domain::Deletion::Deleted),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            Ok(crate::domain::Deletion::Deleted)
        }
        Err(_) => Ok(crate::domain::Deletion::Failed),
    }
}

pub(crate) fn load_or_create_key(secrets: &Path) -> Result<Zeroizing<Vec<u8>>, RecordFailure> {
    let path = secrets.join("key");
    if let Ok(bytes) = read_private(&path) {
        let bytes = Zeroizing::new(bytes);
        if bytes.len() == SEAL_KEY_BYTES {
            return Ok(bytes);
        }
        return Err(RecordFailure::Unavailable);
    }
    let mut key = Zeroizing::new(vec![0; SEAL_KEY_BYTES]);
    getrandom::fill(&mut key).map_err(|_| RecordFailure::Unavailable)?;
    match publish_exclusive(secrets, &path, &key) {
        Ok(()) => Ok(key),
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => read_private(&path)
            .ok()
            .map(Zeroizing::new)
            .filter(|bytes| bytes.len() == SEAL_KEY_BYTES)
            .ok_or(RecordFailure::Unavailable),
        Err(_) => Err(RecordFailure::Unavailable),
    }
}

fn publish_exclusive(directory: &Path, path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut file = PrivateTempFile::new_in(directory)?;
    file.as_file_mut().write_all(bytes)?;
    file.as_file().sync_all()?;
    file.publish(path)?;
    nessa_local_storage::sync_directory(directory)
}

fn read_private(path: &Path) -> std::io::Result<Vec<u8>> {
    let mut file = open(path, OpenMode::ReadNonblocking)?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    Ok(bytes)
}

fn write_private(directory: &Path, path: &Path, bytes: &[u8]) -> Result<(), RecordFailure> {
    let mut file = PrivateTempFile::new_in(directory).map_err(|_| RecordFailure::Unavailable)?;
    file.as_file_mut()
        .write_all(bytes)
        .map_err(|_| RecordFailure::Unavailable)?;
    file.as_file()
        .sync_all()
        .map_err(|_| RecordFailure::Unavailable)?;
    file.persist(path).map_err(|_| RecordFailure::Unavailable)?;
    nessa_local_storage::sync_directory(directory).map_err(|_| RecordFailure::Unavailable)?;
    Ok(())
}

fn material_of(bytes: &[u8]) -> Result<Option<TokenMaterial>, RecordFailure> {
    let value: Value = serde_json::from_slice(bytes).map_err(|_| RecordFailure::Unavailable)?;
    let access = value
        .get("access")
        .and_then(Value::as_str)
        .ok_or(RecordFailure::Unavailable)?;
    let generation = value
        .get("generation")
        .and_then(Value::as_u64)
        .ok_or(RecordFailure::Unavailable)?;
    Ok(Some(TokenMaterial {
        access_token: access.to_owned(),
        refresh_token: value
            .get("refresh")
            .and_then(Value::as_str)
            .map(str::to_owned),
        generation,
    }))
}

pub(crate) fn seal(key: &[u8], plain: &[u8]) -> Result<Vec<u8>, RecordFailure> {
    let cipher = ChaCha20Poly1305::new_from_slice(key).map_err(|_| RecordFailure::Unavailable)?;
    let mut nonce = [0_u8; SEAL_NONCE_BYTES];
    getrandom::fill(&mut nonce).map_err(|_| RecordFailure::Unavailable)?;
    let ciphertext = cipher
        .encrypt(Nonce::from_slice(&nonce), plain)
        .map_err(|_| RecordFailure::Unavailable)?;
    let mut sealed = Vec::with_capacity(SEAL_V2_MAGIC.len() + SEAL_NONCE_BYTES + ciphertext.len());
    sealed.extend_from_slice(SEAL_V2_MAGIC);
    sealed.extend_from_slice(&nonce);
    sealed.extend_from_slice(&ciphertext);
    Ok(sealed)
}

pub(crate) fn unseal(key: &[u8], sealed: &[u8]) -> Option<Vec<u8>> {
    if let Some(rest) = sealed.strip_prefix(SEAL_V2_MAGIC) {
        if rest.len() >= SEAL_NONCE_BYTES + SEAL_TAG_BYTES {
            if let Ok(cipher) = ChaCha20Poly1305::new_from_slice(key) {
                let (nonce, ciphertext) = rest.split_at(SEAL_NONCE_BYTES);
                if let Ok(plain) = cipher.decrypt(Nonce::from_slice(nonce), ciphertext) {
                    return Some(plain);
                }
            }
        }
    }
    unseal_legacy(key, sealed)
}

fn unseal_legacy(key: &[u8], sealed: &[u8]) -> Option<Vec<u8>> {
    if sealed.len() < LEGACY_NONCE_BYTES + LEGACY_MAC_BYTES {
        return None;
    }
    let (nonce, rest) = sealed.split_at(LEGACY_NONCE_BYTES);
    let (body, mac) = rest.split_at(rest.len() - LEGACY_MAC_BYTES);
    let expected = legacy_tag(
        legacy_derive(key, LEGACY_KEY_LABEL_MAC).as_slice(),
        nonce,
        body,
    );
    if !bool::from(mac.ct_eq(expected.as_slice())) {
        return None;
    }
    let mut plain = body.to_vec();
    legacy_apply_keystream(
        legacy_derive(key, LEGACY_KEY_LABEL_ENC).as_slice(),
        nonce,
        &mut plain,
    );
    Some(plain)
}

fn legacy_derive(key: &[u8], label: &[u8]) -> Zeroizing<[u8; 32]> {
    let mut mac =
        <HmacSha256 as hmac::Mac>::new_from_slice(key).expect("hmac accepts this key length");
    mac.update(label);
    Zeroizing::new(mac.finalize().into_bytes().into())
}

fn legacy_tag(mac_key: &[u8], nonce: &[u8], body: &[u8]) -> [u8; 32] {
    let mut mac =
        <HmacSha256 as hmac::Mac>::new_from_slice(mac_key).expect("hmac accepts this key length");
    mac.update(nonce);
    mac.update(body);
    mac.finalize().into_bytes().into()
}

fn legacy_apply_keystream(enc_key: &[u8], nonce: &[u8], data: &mut [u8]) {
    let mut offset = 0;
    let mut counter = 0_u32;
    while offset < data.len() {
        let mut mac = <HmacSha256 as hmac::Mac>::new_from_slice(enc_key)
            .expect("hmac accepts this key length");
        mac.update(nonce);
        mac.update(&counter.to_be_bytes());
        let block = mac.finalize().into_bytes();
        let take = (data.len() - offset).min(block.len());
        for (slot, byte) in data[offset..offset + take].iter_mut().zip(block) {
            *slot ^= byte;
        }
        offset += take;
        counter = counter.saturating_add(1);
    }
}

pub type SecretStore = FileRecords;

#[cfg(test)]
mod tests;
