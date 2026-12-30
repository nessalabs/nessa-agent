use super::*;
use nessa_auth_ports::application::ports::Clock;
use std::sync::Mutex;

struct Fixed;
impl Clock for Fixed {
    fn unix_milliseconds(&self) -> u64 {
        1_700_000_000_000
    }
    fn unix_seconds(&self) -> u64 {
        1_700_000_000
    }
}

struct Ids(Mutex<Vec<String>>);
impl ActiveDeviceCredentials for Ids {
    fn ids(&self) -> Result<Vec<String>, SecretError> {
        Ok(self.0.lock().unwrap().clone())
    }
}

fn store(active: Vec<String>) -> (tempfile::TempDir, FileDeviceSecrets, Arc<Ids>) {
    let directory = tempfile::tempdir().unwrap();
    let ids = Arc::new(Ids(Mutex::new(active)));
    let secrets = FileDeviceSecrets::new(
        directory.path().join("tunnel"),
        directory.path().join("audit"),
        Arc::new(Fixed),
        ids.clone(),
    );
    (directory, secrets, ids)
}

#[test]
fn issuing_and_revoking_a_secret_is_audited_and_a_revoked_one_is_refused() {
    let (_directory, secrets, ids) = store(vec!["device-1".into()]);
    let secret = secrets.issue("device-1", &[7; 32], "owner").unwrap();
    assert_eq!(
        secrets.issue("device-1", &[7; 32], "owner").unwrap(),
        secret,
        "a second status returns the same secret"
    );
    assert!(secrets.accepts(&secret));
    let records = audit_records(_directory.path());
    let intents: Vec<_> = records
        .iter()
        .filter(|record| record["phase"] == "intent" && record["action"] == "issue")
        .collect();
    let published: Vec<_> = records
        .iter()
        .filter(|record| record["phase"] == "published" && record["action"] == "issue")
        .collect();
    assert_eq!(intents.len(), 1, "one issue intent, not one per status");
    assert_eq!(published.len(), 1, "one publication confirms it");
    assert_eq!(intents[0]["operationId"], published[0]["operationId"]);
    assert!(intents[0]["after"].is_null());
    let record = published[0];
    assert_eq!(record["credentialId"], "device-1");
    assert_eq!(record["cause"], "device_paired");
    assert_eq!(record["after"], "active");
    assert_eq!(record["initiator"]["principalId"], "owner");
    assert!(record["fingerprint"].as_str().unwrap().len() == 16);
    assert!(record.get("secret").is_none());
    let encoded = TunnelSecret::new(secret).encode();
    for record in records.iter().filter(|record| record["action"] == "issue") {
        let text = record.to_string();
        assert!(!text.contains(&encoded));
    }
    assert!(
        !pending_dir(_directory.path()).exists()
            || std::fs::read_dir(pending_dir(_directory.path()))
                .unwrap()
                .next()
                .is_none(),
        "the pending secret is removed once the publication is stored"
    );

    ids.0.lock().unwrap().clear();
    assert!(
        !secrets.accepts(&secret),
        "a credential that is no longer active is refused before the file is updated"
    );
    ids.0.lock().unwrap().push("device-1".into());
    secrets
        .revoke("device-1", SecretRevocation::CredentialRevoked, "owner")
        .unwrap();
    assert!(!secrets.accepts(&secret));
    let records = audit_records(_directory.path());
    let intents: Vec<_> = records
        .iter()
        .filter(|record| record["phase"] == "intent" && record["action"] == "revoke")
        .collect();
    let published: Vec<_> = records
        .iter()
        .filter(|record| record["phase"] == "published" && record["action"] == "revoke")
        .collect();
    assert_eq!(intents.len(), 1);
    assert_eq!(published.len(), 1);
    assert_eq!(intents[0]["operationId"], published[0]["operationId"]);
    assert!(intents[0]["after"].is_null());
    assert_eq!(published[0]["cause"], "credential_revoked");
    assert_eq!(published[0]["before"], "active");
    assert_eq!(published[0]["after"], "revoked");
    assert_eq!(published[0]["initiator"]["principalId"], "owner");
}

#[test]
fn a_failed_publication_is_retried_as_the_same_operation() {
    let (directory, secrets, _) = store(vec!["device-1".into()]);
    secrets.fail_next_publications(1);
    assert_eq!(
        secrets.issue("device-1", &[7; 32], "owner"),
        Err(SecretError::Storage)
    );
    assert!(!secrets.accepts(&[7; 32]));
    let records = audit_records(directory.path());
    let intents: Vec<_> = records
        .iter()
        .filter(|record| record["action"] == "issue" && record["phase"] == "intent")
        .collect();
    assert_eq!(intents.len(), 1);
    assert!(records.iter().all(|record| record["phase"] != "published"));
    assert!(intents[0]["after"].is_null());
    let operation = intents[0]["operationId"].as_str().unwrap().to_owned();
    let fingerprint = intents[0]["fingerprint"].as_str().unwrap().to_owned();
    let pending = std::fs::read_dir(pending_dir(directory.path())).unwrap();
    let pending: Vec<_> = pending.map(|entry| entry.unwrap().path()).collect();
    assert_eq!(pending.len(), 1);
    assert_eq!(std::fs::read(&pending[0]).unwrap().len(), 32);
    assert!(
        !directory.path().join("tunnel").join(SECRETS_FILE).exists(),
        "the secret file was not written"
    );

    let secret = secrets.issue("device-1", &[7; 32], "owner").unwrap();
    assert!(secrets.accepts(&secret));
    let records = audit_records(directory.path());
    let intents: Vec<_> = records
        .iter()
        .filter(|record| record["action"] == "issue" && record["phase"] == "intent")
        .collect();
    let published: Vec<_> = records
        .iter()
        .filter(|record| record["action"] == "issue" && record["phase"] == "published")
        .collect();
    assert_eq!(intents.len(), 1, "the retry does not write a second intent");
    assert_eq!(published.len(), 1);
    assert_eq!(published[0]["operationId"], operation);
    assert_eq!(published[0]["after"], "active");
    assert_eq!(published[0]["fingerprint"], fingerprint);
    assert!(published[0].get("secret").is_none());
    let encoded = TunnelSecret::new(secret).encode();
    assert!(!published[0].to_string().contains(&encoded));
    assert!(!intents[0].to_string().contains(&encoded));

    secrets.fail_next_publications(1);
    assert_eq!(
        secrets.revoke("device-1", SecretRevocation::Unpaired, "owner"),
        Err(SecretError::Storage)
    );
    assert!(
        secrets.accepts(&secret),
        "a failed revocation leaves the secret in place"
    );
    let records = audit_records(directory.path());
    let revoke_intents: Vec<_> = records
        .iter()
        .filter(|record| record["action"] == "revoke" && record["phase"] == "intent")
        .collect();
    assert_eq!(revoke_intents.len(), 1);
    assert!(revoke_intents[0]["after"].is_null());
    let revoke_operation = revoke_intents[0]["operationId"]
        .as_str()
        .unwrap()
        .to_owned();
    secrets
        .revoke("device-1", SecretRevocation::Unpaired, "owner")
        .unwrap();
    assert!(!secrets.accepts(&secret));
    let records = audit_records(directory.path());
    let revoke_intents: Vec<_> = records
        .iter()
        .filter(|record| record["action"] == "revoke" && record["phase"] == "intent")
        .collect();
    let revoke_published: Vec<_> = records
        .iter()
        .filter(|record| record["action"] == "revoke" && record["phase"] == "published")
        .collect();
    assert_eq!(revoke_intents.len(), 1);
    assert_eq!(revoke_published.len(), 1);
    assert_eq!(revoke_published[0]["operationId"], revoke_operation);
    assert_eq!(revoke_published[0]["before"], "active");
    assert_eq!(revoke_published[0]["after"], "revoked");
    assert_ne!(revoke_operation, operation);
}

#[test]
fn a_revoke_whose_confirmation_failed_is_confirmed_on_retry() {
    let (directory, secrets, _) = store(vec!["device-1".into()]);
    let secret = secrets.issue("device-1", &[7; 32], "owner").unwrap();
    secrets.fail_next_confirmations(1);
    assert_eq!(
        secrets.revoke("device-1", SecretRevocation::Unpaired, "owner"),
        Err(SecretError::Audit)
    );
    assert!(
        !secrets.accepts(&secret),
        "the secret file already lost the row"
    );
    let records = audit_records(directory.path());
    let intents: Vec<_> = records
        .iter()
        .filter(|record| record["action"] == "revoke" && record["phase"] == "intent")
        .collect();
    assert_eq!(intents.len(), 1);
    assert!(records
        .iter()
        .all(|record| record["action"] != "revoke" || record["phase"] != "published"));
    let operation = intents[0]["operationId"].as_str().unwrap().to_owned();
    secrets
        .revoke("device-1", SecretRevocation::Unpaired, "owner")
        .unwrap();
    assert!(!secrets.accepts(&secret));
    let records = audit_records(directory.path());
    let intents: Vec<_> = records
        .iter()
        .filter(|record| record["action"] == "revoke" && record["phase"] == "intent")
        .collect();
    let published: Vec<_> = records
        .iter()
        .filter(|record| record["action"] == "revoke" && record["phase"] == "published")
        .collect();
    assert_eq!(intents.len(), 1, "the retry does not write a second intent");
    assert_eq!(published.len(), 1);
    assert_eq!(published[0]["operationId"], operation);
    assert_eq!(published[0]["before"], "active");
    assert_eq!(published[0]["after"], "revoked");
}

#[test]
fn a_revoke_confirms_the_issuance_the_file_already_holds() {
    let (directory, secrets, _) = store(vec!["device-1".into()]);
    secrets.fail_next_confirmations(1);
    assert_eq!(
        secrets.issue("device-1", &[7; 32], "owner"),
        Err(SecretError::Audit)
    );
    let pending = std::fs::read_dir(pending_dir(directory.path())).unwrap();
    let pending: Vec<_> = pending.map(|entry| entry.unwrap().path()).collect();
    assert_eq!(pending.len(), 1, "the unpublished copy is still aside");
    let secret: [u8; 32] = std::fs::read(&pending[0]).unwrap().try_into().unwrap();
    assert!(secrets.accepts(&secret), "the secret file holds the row");
    let records = audit_records(directory.path());
    let issue_intent = records
        .iter()
        .find(|record| record["action"] == "issue" && record["phase"] == "intent")
        .unwrap();
    let issue_operation = issue_intent["operationId"].as_str().unwrap().to_owned();
    assert!(records
        .iter()
        .all(|record| record["action"] != "issue" || record["phase"] != "published"));

    secrets
        .revoke("device-1", SecretRevocation::CredentialRevoked, "owner")
        .unwrap();
    assert!(!secrets.accepts(&secret));
    assert!(
        std::fs::read_dir(pending_dir(directory.path()))
            .map(|entries| entries.count())
            .unwrap_or(0)
            == 0,
        "the pending secret is deleted once the issuance is confirmed"
    );
    let records = audit_records(directory.path());
    let issued: Vec<_> = records
        .iter()
        .filter(|record| record["action"] == "issue" && record["phase"] == "published")
        .collect();
    let revoked: Vec<_> = records
        .iter()
        .filter(|record| record["action"] == "revoke" && record["phase"] == "published")
        .collect();
    assert_eq!(issued.len(), 1);
    assert_eq!(issued[0]["operationId"], issue_operation);
    assert_eq!(issued[0]["after"], "active");
    assert_eq!(revoked.len(), 1);
    assert_eq!(revoked[0]["before"], "active");
    assert_eq!(revoked[0]["after"], "revoked");
    assert_ne!(revoked[0]["operationId"], issue_operation);
}

#[test]
fn an_intent_that_lands_keeps_its_pending_secret_when_the_directory_sync_fails() {
    let (directory, secrets, _) = store(vec!["device-1".into()]);
    secrets.fail_next_audit_syncs(1);
    assert_eq!(
        secrets.issue("device-1", &[7; 32], "owner"),
        Err(SecretError::Audit)
    );
    let pending = std::fs::read_dir(pending_dir(directory.path())).unwrap();
    let pending: Vec<_> = pending.map(|entry| entry.unwrap().path()).collect();
    assert_eq!(pending.len(), 1, "the pending secret is kept");
    let secret: [u8; 32] = std::fs::read(&pending[0]).unwrap().try_into().unwrap();
    let records = audit_records(directory.path());
    let intents: Vec<_> = records
        .iter()
        .filter(|record| record["action"] == "issue" && record["phase"] == "intent")
        .collect();
    assert_eq!(intents.len(), 1, "the renamed intent is visible");
    assert!(records.iter().all(|record| record["phase"] != "published"));
    let operation = intents[0]["operationId"].as_str().unwrap().to_owned();
    assert!(!secrets.accepts(&secret), "the secret file was not written");

    let issued = secrets.issue("device-1", &[7; 32], "owner").unwrap();
    assert_eq!(issued, secret);
    assert!(secrets.accepts(&secret));
    let records = audit_records(directory.path());
    let intents: Vec<_> = records
        .iter()
        .filter(|record| record["action"] == "issue" && record["phase"] == "intent")
        .collect();
    let published: Vec<_> = records
        .iter()
        .filter(|record| record["action"] == "issue" && record["phase"] == "published")
        .collect();
    assert_eq!(intents.len(), 1, "the retry reuses the intent");
    assert_eq!(published.len(), 1);
    assert_eq!(published[0]["operationId"], operation);
    assert_eq!(published[0]["after"], "active");
    assert_eq!(
        std::fs::read_dir(pending_dir(directory.path()))
            .map(|entries| entries.count())
            .unwrap_or(0),
        0
    );
}

#[test]
fn a_publication_that_lands_is_synced_again_when_the_directory_sync_fails() {
    let (directory, secrets, _) = store(vec!["device-1".into()]);
    secrets.fail_audit_sync_after(1);
    assert_eq!(
        secrets.issue("device-1", &[7; 32], "owner"),
        Err(SecretError::Audit)
    );
    let records = audit_records(directory.path());
    let published: Vec<_> = records
        .iter()
        .filter(|record| record["action"] == "issue" && record["phase"] == "published")
        .collect();
    assert_eq!(published.len(), 1, "the confirmation rename is visible");
    assert_eq!(published[0]["after"], "active");
    let operation = published[0]["operationId"].as_str().unwrap().to_owned();
    let pending = std::fs::read_dir(pending_dir(directory.path())).unwrap();
    let pending: Vec<_> = pending.map(|entry| entry.unwrap().path()).collect();
    let secret: [u8; 32] = std::fs::read(&pending[0]).unwrap().try_into().unwrap();
    assert!(
        secrets.accepts(&secret),
        "the secret file was written before the confirmation sync"
    );
    secrets.fail_next_audit_syncs(1);
    assert_eq!(
        secrets.issue("device-1", &[7; 32], "owner"),
        Err(SecretError::Audit),
        "an existing publication is not complete until the directory sync succeeds"
    );
    let issued = secrets.issue("device-1", &[7; 32], "owner").unwrap();
    assert!(secrets.accepts(&issued));
    assert_eq!(
        std::fs::read_dir(pending_dir(directory.path()))
            .map(|entries| entries.count())
            .unwrap_or(0),
        0,
        "the pending secret is deleted once the publication is durable"
    );
    let records = audit_records(directory.path());
    let published: Vec<_> = records
        .iter()
        .filter(|record| record["action"] == "issue" && record["phase"] == "published")
        .collect();
    assert_eq!(
        published.len(),
        1,
        "the retry does not write a second publication"
    );
    assert_eq!(published[0]["operationId"], operation);
    assert_eq!(published[0]["after"], "active");
}

#[test]
fn a_secret_file_that_lands_is_synced_again_before_it_is_confirmed() {
    let (directory, secrets, _) = store(vec!["device-1".into()]);
    secrets.fail_next_secret_syncs(1);
    assert_eq!(
        secrets.issue("device-1", &[7; 32], "owner"),
        Err(SecretError::Storage)
    );
    let secret: [u8; 32] = {
        let pending = std::fs::read_dir(pending_dir(directory.path())).unwrap();
        let pending: Vec<_> = pending.map(|entry| entry.unwrap().path()).collect();
        assert_eq!(pending.len(), 1, "the pending secret is kept");
        std::fs::read(&pending[0]).unwrap().try_into().unwrap()
    };
    assert!(
        secrets.accepts(&secret),
        "the renamed secret file is already visible"
    );
    let records = audit_records(directory.path());
    assert!(
        records.iter().all(|record| record["phase"] != "published"),
        "the issue is not confirmed while the folder sync is outstanding"
    );
    let operation = records
        .iter()
        .find(|record| record["action"] == "issue" && record["phase"] == "intent")
        .unwrap()["operationId"]
        .as_str()
        .unwrap()
        .to_owned();
    secrets.fail_next_secret_syncs(1);
    assert_eq!(
        secrets.issue("device-1", &[7; 32], "owner"),
        Err(SecretError::Storage),
        "the folder sync runs again before the issue is confirmed"
    );
    assert!(audit_records(directory.path())
        .iter()
        .all(|record| record["phase"] != "published"));
    let issued = secrets.issue("device-1", &[7; 32], "owner").unwrap();
    assert_eq!(issued, secret);
    assert!(secrets.accepts(&secret));
    let records = audit_records(directory.path());
    let published: Vec<_> = records
        .iter()
        .filter(|record| record["action"] == "issue" && record["phase"] == "published")
        .collect();
    assert_eq!(published.len(), 1);
    assert_eq!(published[0]["operationId"], operation);
    assert_eq!(published[0]["after"], "active");
    assert_eq!(
        std::fs::read_dir(pending_dir(directory.path()))
            .map(|entries| entries.count())
            .unwrap_or(0),
        0
    );
}

#[test]
fn oversized_secrets_file_is_rejected() {
    let (directory, secrets, _) = store(vec!["device-1".into()]);
    let tunnel_dir = directory.path().join("tunnel");
    std::fs::create_dir_all(&tunnel_dir).unwrap();
    let secrets_path = tunnel_dir.join(SECRETS_FILE);
    std::fs::write(&secrets_path, vec![b' '; MAX_SECRETS_FILE_BYTES + 1]).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&secrets_path, std::fs::Permissions::from_mode(0o600)).unwrap();
    }
    assert_eq!(
        secrets.issue("device-1", &[7; 32], "owner"),
        Err(SecretError::Storage)
    );
}

#[cfg(unix)]
#[test]
fn symlinked_secrets_file_is_rejected() {
    let (directory, secrets, _) = store(vec!["device-1".into()]);
    let tunnel_dir = directory.path().join("tunnel");
    std::fs::create_dir_all(&tunnel_dir).unwrap();
    let target = directory.path().join("elsewhere.json");
    std::fs::write(&target, br#"{"devices":[]}"#).unwrap();
    std::os::unix::fs::symlink(&target, tunnel_dir.join(SECRETS_FILE)).unwrap();
    assert_eq!(
        secrets.issue("device-1", &[7; 32], "owner"),
        Err(SecretError::Storage)
    );
}

#[test]
fn oversized_audit_intent_is_rejected() {
    let (directory, secrets, _) = store(vec!["device-1".into()]);
    let audit_dir = directory.path().join("audit");
    std::fs::create_dir_all(&audit_dir).unwrap();
    let intent_path = audit_dir.join("intent-oversized.json");
    std::fs::write(&intent_path, vec![b' '; MAX_AUDIT_RECORD_BYTES + 1]).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&intent_path, std::fs::Permissions::from_mode(0o600)).unwrap();
    }
    assert_eq!(
        secrets.issue("device-1", &[7; 32], "owner"),
        Err(SecretError::Audit)
    );
}

fn audit_records(root: &std::path::Path) -> Vec<Value> {
    std::fs::read_dir(root.join("audit"))
        .unwrap()
        .map(|entry| {
            serde_json::from_slice(&std::fs::read(entry.unwrap().path()).unwrap()).unwrap()
        })
        .collect()
}

fn pending_dir(root: &std::path::Path) -> std::path::PathBuf {
    root.join("tunnel").join("pending")
}
