use super::{check, recreate};
use nessa_deployment::application::{
    DeploymentLease, Initiator, SchemaVersion, DEPLOYMENT_RECREATED,
};
use nessa_deployment::infrastructure::{MemoryAudit, MemoryDeployment, MemoryLease};
use nessa_deployment::{DeploymentId, Epoch, Fenced, SlotId};
use std::{sync::Arc, time::Duration};

fn operator() -> Option<Initiator> {
    Initiator::operator("dana")
}

fn cell() -> (DeploymentId, MemoryDeployment) {
    let id = DeploymentId::new("acme").unwrap();
    let lease = Arc::new(MemoryLease::new(Duration::from_secs(60)));
    (id.clone(), MemoryDeployment::new(id, lease, &["records"]))
}

#[tokio::test]
async fn spec_dadm_002_check_lists_every_part_and_writes_nothing() {
    let (id, cell) = cell();
    assert_eq!(cell.write("records", Epoch::FIRST, "kept"), Fenced::Holds);
    let mut out = Vec::new();
    check(&id, &cell, &mut out).await.unwrap();
    assert_eq!(
        String::from_utf8(out).unwrap(),
        "deployment acme\nrecords.memory_store: version 1, ok\n"
    );
    assert_eq!(cell.rows("records"), ["kept"]);
}

#[tokio::test]
async fn spec_data_002_check_accepts_upgradable_versions_and_refuses_unreached_or_newer_ones() {
    let (id, cell) = cell();
    cell.set_schema_report(vec![
        SchemaVersion {
            schema: "current".to_owned(),
            component: "store",
            found: Some(2),
            expected: 2,
            upgradable: false,
        },
        SchemaVersion {
            schema: "fresh".to_owned(),
            component: "store",
            found: None,
            expected: 2,
            upgradable: false,
        },
        SchemaVersion {
            schema: "older".to_owned(),
            component: "store",
            found: Some(1),
            expected: 2,
            upgradable: true,
        },
    ]);
    let mut out = Vec::new();
    check(&id, &cell, &mut out).await.unwrap();
    assert_eq!(
        String::from_utf8(out).unwrap(),
        concat!(
            "deployment acme\n",
            "current.store: version 2, ok\n",
            "fresh.store: not made yet, the first start makes version 2\n",
            "older.store: version 1, will upgrade to 2 on start\n",
        )
    );

    cell.set_schema_report(vec![
        SchemaVersion {
            schema: "unreached".to_owned(),
            component: "store",
            found: Some(1),
            expected: 2,
            upgradable: false,
        },
        SchemaVersion {
            schema: "newer".to_owned(),
            component: "store",
            found: Some(3),
            expected: 2,
            upgradable: false,
        },
    ]);
    let mut out = Vec::new();
    let refused = check(&id, &cell, &mut out).await.unwrap_err().to_string();
    assert!(refused.contains("another version"), "{refused}");
    assert_eq!(
        String::from_utf8(out).unwrap(),
        concat!(
            "deployment acme\n",
            "unreached.store: version 1, this build needs 2\n",
            "newer.store: version 3, this build needs 2\n",
        )
    );
}

#[tokio::test]
async fn spec_dadm_003_recreate_needs_this_deployments_id_and_a_free_lease() {
    let (_, cell) = cell();
    cell.write("records", Epoch::FIRST, "kept");
    let mut out = Vec::new();
    let audit = MemoryAudit::default();
    for other in ["globex", "not an id"] {
        let refused = recreate(other, &cell, &audit, operator(), &mut out)
            .await
            .unwrap_err();
        assert!(
            refused.to_string().contains("another deployment"),
            "{refused}"
        );
    }
    let replica = cell.lease().join(&SlotId::new("a").unwrap()).await.unwrap();
    let grant = cell.lease().acquire(&replica).await.unwrap().unwrap();
    let held = recreate("acme", &cell, &audit, operator(), &mut out)
        .await
        .unwrap_err();
    assert!(held.to_string().contains("still holds"), "{held}");
    assert_eq!(cell.rows("records"), ["kept"]);
    assert!(out.is_empty());

    cell.lease().release(&grant).await.unwrap();
    let nameless = recreate("acme", &cell, &audit, None, &mut out)
        .await
        .unwrap_err();
    assert!(nameless.to_string().contains("no login name"), "{nameless}");
    assert_eq!(cell.rows("records"), ["kept"]);
    assert!(Initiator::operator(" \n").is_none());
    recreate("acme", &cell, &audit, operator(), &mut out)
        .await
        .unwrap();
    assert!(cell.rows("records").is_empty());
    assert!(String::from_utf8(out)
        .unwrap()
        .starts_with("deployment acme was recreated"));
    let events = audit.events();
    assert_eq!(
        events.len(),
        1,
        "only the recreate that happened is recorded"
    );
    assert_eq!(events[0].kind, DEPLOYMENT_RECREATED);
    assert_eq!(events[0].initiator.as_str(), "operator:dana");
    let term = cell.lease().term().unwrap();
    assert_eq!(
        events[0].fields,
        [
            ("deployment", "acme".to_owned()),
            ("cause", "nessa deployment recreate".to_owned()),
            ("epoch", term.epoch.get().to_string()),
            ("store", term.store.to_string()),
            ("epoch_before", grant.epoch.get().to_string()),
            ("store_before", grant.store.to_string()),
        ]
    );
}

struct Refusing;

#[async_trait::async_trait]
impl nessa_deployment::application::AuditSink for Refusing {
    async fn record(&self, _: &nessa_deployment::application::AuditEvent) -> std::io::Result<()> {
        Err(std::io::Error::other("the audit store is down"))
    }
}

struct Silent;

#[async_trait::async_trait]
impl nessa_deployment::application::AuditSink for Silent {
    async fn record(&self, _: &nessa_deployment::application::AuditEvent) -> std::io::Result<()> {
        std::future::pending().await
    }
}

#[tokio::test(start_paused = true)]
async fn spec_dadm_005_an_audit_that_fails_or_stalls_fails_the_command_and_says_the_recreate_happened(
) {
    for sink in [
        &Refusing as &dyn nessa_deployment::application::AuditSink,
        &Silent,
    ] {
        let (_, cell) = cell();
        cell.write("records", Epoch::FIRST, "kept");
        let mut out = Vec::new();
        let failed = recreate("acme", &cell, sink, operator(), &mut out)
            .await
            .unwrap_err()
            .to_string();
        assert!(failed.contains("WAS recreated"), "{failed}");
        assert!(failed.contains("audit record was not written"), "{failed}");
        assert!(
            cell.rows("records").is_empty(),
            "the recreate still happened"
        );
        assert!(
            out.is_empty(),
            "no success is reported without its audit record"
        );
    }
}

fn root() -> (String, String) {
    let made = nessa_sandbox::infrastructure::MemorySandboxSecrets::new();
    nessa_sandbox::infrastructure::write_test_root(&made).unwrap();
    let held = nessa_sandbox::application::SandboxSecrets::read(
        &made,
        &nessa_sandbox::application::sandbox_root_ca(),
    )
    .unwrap()
    .unwrap();
    let material: serde_json::Value = serde_json::from_slice(&held).unwrap();
    (
        material["certPem"].as_str().unwrap().to_owned(),
        material["keyPem"].as_str().unwrap().to_owned(),
    )
}

const CERT: &str = "/run/root.pem";
const KEY: &str = "/run/root.key";

fn importing(deployment: &DeploymentId, initiator: Option<Initiator>) -> super::RootImport<'_> {
    super::RootImport {
        deployment,
        epoch: Epoch::new(7).unwrap(),
        cert: CERT,
        key: KEY,
        now: std::time::SystemTime::now(),
        initiator,
        if_absent: false,
    }
}

struct Held(Vec<(super::SecretFile, &'static str, Result<String, String>)>);

impl Held {
    fn pair(pair: &(String, String)) -> Self {
        Self(vec![
            (super::SecretFile::Certificate, CERT, Ok(pair.0.clone())),
            (super::SecretFile::Key, KEY, Ok(pair.1.clone())),
        ])
    }
}

impl super::SecretFiles for Held {
    fn read(
        &self,
        file: super::SecretFile,
        path: &str,
    ) -> Result<zeroize::Zeroizing<String>, String> {
        self.0
            .iter()
            .find(|(kind, at, _)| *kind == file && *at == path)
            .map_or(Err("no such file".to_owned()), |(_, _, held)| held.clone())
            .map(zeroize::Zeroizing::new)
    }
}

fn held(secrets: &nessa_sandbox::infrastructure::MemorySandboxSecrets) -> Option<String> {
    nessa_sandbox::application::SandboxSecrets::read(
        secrets,
        &nessa_sandbox::application::sandbox_root_ca(),
    )
    .unwrap()
    .map(|held| String::from_utf8_lossy(&held).into_owned())
}

#[tokio::test]
async fn spec_srca_005_an_import_if_absent_stores_the_first_root_and_keeps_it_afterwards() {
    let deployment = DeploymentId::new("acme").unwrap();
    let secrets = nessa_sandbox::infrastructure::MemorySandboxSecrets::new();
    let audit = MemoryAudit::default();
    let (first, second) = (root(), root());
    let mut out = Vec::new();
    for pair in [&first, &second] {
        super::import_root(
            super::RootImport {
                if_absent: true,
                ..importing(&deployment, operator())
            },
            &Held::pair(pair),
            &secrets,
            &audit,
            &mut out,
        )
        .await
        .unwrap();
    }
    assert_eq!(audit.events().len(), 1, "the second run recorded nothing");
    assert!(held(&secrets)
        .unwrap()
        .contains(first.1.lines().nth(1).unwrap()));
    assert!(!held(&secrets)
        .unwrap()
        .contains(second.1.lines().nth(1).unwrap()));
    let said = String::from_utf8(out).unwrap();
    assert!(said.contains("already stored"), "{said}");
    assert!(!held(&secrets).unwrap().contains("unrecorded"));
    let mut out = Vec::new();
    super::import_root(
        super::RootImport {
            if_absent: true,
            ..importing(&deployment, None)
        },
        &Held(Vec::new()),
        &secrets,
        &audit,
        &mut out,
    )
    .await
    .expect("a stored root is kept without an operator or files");
    assert_eq!(audit.events().len(), 1);
}

struct Unread;

impl nessa_sandbox::application::SandboxSecrets for Unread {
    fn read(
        &self,
        _: &nessa_sandbox::domain::SecretRef,
    ) -> Result<Option<zeroize::Zeroizing<Vec<u8>>>, nessa_sandbox::application::SecretError> {
        Err(nessa_sandbox::application::SecretError(
            "the key service did not answer".to_owned(),
        ))
    }

    fn write(
        &self,
        _: &nessa_sandbox::domain::SecretRef,
        _: &[u8],
    ) -> Result<(), nessa_sandbox::application::SecretError> {
        panic!("a root that could not be read is never written over")
    }

    fn delete(
        &self,
        _: &nessa_sandbox::domain::SecretRef,
    ) -> Result<(), nessa_sandbox::application::SecretError> {
        panic!("a root that could not be read is never deleted")
    }
}

#[tokio::test]
async fn spec_srca_005_a_stored_root_that_cannot_be_read_is_not_written_over() {
    let deployment = DeploymentId::new("acme").unwrap();
    let audit = MemoryAudit::default();
    let pair = root();
    let mut out = Vec::new();
    let refused = super::import_root(
        super::RootImport {
            if_absent: true,
            ..importing(&deployment, operator())
        },
        &Held::pair(&pair),
        &Unread,
        &audit,
        &mut out,
    )
    .await
    .expect_err("refused");
    let refused = format!("{refused:?}");
    assert!(refused.contains("nothing was changed"), "{refused}");
    assert!(audit.events().is_empty());
    assert!(out.is_empty());
}

#[tokio::test]
async fn spec_srca_003_an_import_records_who_ran_it_which_root_and_which_it_replaced() {
    let deployment = DeploymentId::new("acme").unwrap();
    let secrets = nessa_sandbox::infrastructure::MemorySandboxSecrets::new();
    let audit = MemoryAudit::default();
    let (first, second) = (root(), root());
    let mut out = Vec::new();
    for pair in [&first, &second] {
        super::import_root(
            importing(&deployment, operator()),
            &Held::pair(pair),
            &secrets,
            &audit,
            &mut out,
        )
        .await
        .unwrap();
    }
    let events = audit.events();
    assert_eq!(events.len(), 2);
    let field = |event: &nessa_deployment::application::AuditEvent, name: &str| {
        event
            .fields
            .iter()
            .find(|(key, _)| *key == name)
            .map(|(_, value)| value.clone())
    };
    for event in &events {
        assert_eq!(
            event.kind,
            nessa_deployment::application::DEPLOYMENT_SANDBOX_CA_IMPORTED
        );
        assert_eq!(event.initiator.as_str(), "operator:dana");
        assert_eq!(field(event, "deployment").as_deref(), Some("acme"));
        assert_eq!(field(event, "epoch").as_deref(), Some("7"));
        assert_eq!(
            field(event, "cause").as_deref(),
            Some("nessa deployment import-sandbox-ca")
        );
        assert!(!event
            .fields
            .iter()
            .any(|(_, value)| value.contains("PRIVATE KEY")));
    }
    assert_eq!(field(&events[0], "replaced"), None);
    assert_eq!(
        field(&events[1], "replaced"),
        field(&events[0], "fingerprint")
    );
    assert!(held(&secrets)
        .unwrap()
        .contains(second.1.lines().nth(1).unwrap()));
    let said = String::from_utf8(out).unwrap();
    assert!(!said.contains("PRIVATE KEY"), "{said}");
    assert!(
        said.contains(&field(&events[1], "fingerprint").unwrap()),
        "{said}"
    );
}

#[tokio::test]
async fn spec_srca_003_an_import_with_no_one_to_name_an_unread_file_or_a_bad_root_writes_nothing() {
    let deployment = DeploymentId::new("acme").unwrap();
    let secrets = nessa_sandbox::infrastructure::MemorySandboxSecrets::new();
    let audit = MemoryAudit::default();
    let pair = root();
    let mismatched = (pair.0.clone(), root().1);
    let mut out = Vec::new();
    let unreadable = Held(vec![
        (super::SecretFile::Certificate, CERT, Ok(pair.0.clone())),
        (
            super::SecretFile::Key,
            KEY,
            Err("permission denied".to_owned()),
        ),
    ]);
    let absent = Held(vec![(super::SecretFile::Key, KEY, Ok(pair.1.clone()))]);
    for (initiator, files, said) in [
        (None, Held::pair(&pair), "no login name"),
        (
            operator(),
            Held::pair(&mismatched),
            "not the certificate's key",
        ),
        (
            operator(),
            unreadable,
            "the key file /run/root.key was not read: permission denied",
        ),
        (
            operator(),
            absent,
            "the certificate file /run/root.pem was not read: no such file",
        ),
    ] {
        let refused = super::import_root(
            importing(&deployment, initiator),
            &files,
            &secrets,
            &audit,
            &mut out,
        )
        .await
        .unwrap_err()
        .to_string();
        assert!(refused.contains("nothing was changed"), "{refused}");
        assert!(refused.contains(said), "{refused}");
    }
    assert_eq!(held(&secrets), None);
    assert!(audit.events().is_empty());
    assert!(out.is_empty());
}

#[tokio::test(start_paused = true)]
async fn spec_srca_006_an_import_whose_record_failed_is_recorded_by_the_next_run_before_it_succeeds(
) {
    let deployment = DeploymentId::new("acme").unwrap();
    let (first, second) = (root(), root());
    for (again_if_absent, kept) in [(true, &first), (false, &second)] {
        let secrets = nessa_sandbox::infrastructure::MemorySandboxSecrets::new();
        let mut out = Vec::new();
        super::import_root(
            importing(&deployment, operator()),
            &Held::pair(&first),
            &secrets,
            &Refusing,
            &mut out,
        )
        .await
        .expect_err("the record was refused");
        let still = super::import_root(
            super::RootImport {
                if_absent: again_if_absent,
                epoch: Epoch::new(9).unwrap(),
                ..importing(&deployment, Initiator::operator("erin"))
            },
            &Held::pair(&second),
            &secrets,
            &Silent,
            &mut out,
        )
        .await
        .expect_err("a run that cannot write the record does not succeed")
        .to_string();
        assert!(still.contains("audit record was not written"), "{still}");
        assert!(out.is_empty());
        let owed = held(&secrets).unwrap();
        assert!(owed.contains("unrecorded"));
        assert!(owed.contains(first.1.lines().nth(1).unwrap()));
        let audit = MemoryAudit::default();
        super::import_root(
            super::RootImport {
                if_absent: again_if_absent,
                epoch: Epoch::new(9).unwrap(),
                ..importing(&deployment, Initiator::operator("erin"))
            },
            &Held::pair(&second),
            &secrets,
            &audit,
            &mut out,
        )
        .await
        .unwrap();
        let events = audit.events();
        let field = |event: &nessa_deployment::application::AuditEvent, name: &str| {
            event
                .fields
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| value.clone())
        };
        assert_eq!(events[0].initiator.as_str(), "operator:dana");
        assert_eq!(field(&events[0], "epoch").as_deref(), Some("7"));
        assert_eq!(field(&events[0], "replaced"), None);
        assert_eq!(events.len(), if again_if_absent { 1 } else { 2 });
        if let Some(next) = events.get(1) {
            assert_eq!(next.initiator.as_str(), "operator:erin");
            assert_eq!(field(next, "epoch").as_deref(), Some("9"));
            assert_eq!(field(next, "replaced"), field(&events[0], "fingerprint"));
        }
        let stored = held(&secrets).unwrap();
        assert!(!stored.contains("unrecorded"), "{stored}");
        assert!(stored.contains(kept.1.lines().nth(1).unwrap()));
        let before = audit.events().len();
        super::import_root(
            super::RootImport {
                if_absent: true,
                ..importing(&deployment, None)
            },
            &Held(Vec::new()),
            &secrets,
            &audit,
            &mut out,
        )
        .await
        .unwrap();
        assert_eq!(
            audit.events().len(),
            before,
            "a recorded root is left alone"
        );
    }
}

struct WritesOnce {
    inner: nessa_sandbox::infrastructure::MemorySandboxSecrets,
    left: std::sync::atomic::AtomicUsize,
}

impl nessa_sandbox::application::SandboxSecrets for WritesOnce {
    fn read(
        &self,
        at: &nessa_sandbox::domain::SecretRef,
    ) -> Result<Option<zeroize::Zeroizing<Vec<u8>>>, nessa_sandbox::application::SecretError> {
        self.inner.read(at)
    }

    fn write(
        &self,
        at: &nessa_sandbox::domain::SecretRef,
        value: &[u8],
    ) -> Result<(), nessa_sandbox::application::SecretError> {
        let left = self.left.load(std::sync::atomic::Ordering::SeqCst);
        if left == 0 {
            return Err(nessa_sandbox::application::SecretError(
                "the key service did not answer".to_owned(),
            ));
        }
        self.left
            .store(left - 1, std::sync::atomic::Ordering::SeqCst);
        self.inner.write(at, value)
    }

    fn delete(
        &self,
        at: &nessa_sandbox::domain::SecretRef,
    ) -> Result<(), nessa_sandbox::application::SecretError> {
        self.inner.delete(at)
    }
}

#[tokio::test]
async fn spec_srca_006_a_record_whose_mark_stayed_is_written_once_more() {
    let deployment = DeploymentId::new("acme").unwrap();
    let secrets = WritesOnce {
        inner: nessa_sandbox::infrastructure::MemorySandboxSecrets::new(),
        left: std::sync::atomic::AtomicUsize::new(1),
    };
    let audit = MemoryAudit::default();
    let mut out = Vec::new();
    let failed = super::import_root(
        importing(&deployment, operator()),
        &Held::pair(&root()),
        &secrets,
        &audit,
        &mut out,
    )
    .await
    .unwrap_err()
    .to_string();
    assert!(failed.contains("not marked as recorded"), "{failed}");
    assert!(out.is_empty());
    assert_eq!(audit.events().len(), 1);
    secrets.left.store(1, std::sync::atomic::Ordering::SeqCst);
    super::import_root(
        super::RootImport {
            if_absent: true,
            ..importing(&deployment, None)
        },
        &Held(Vec::new()),
        &secrets,
        &audit,
        &mut out,
    )
    .await
    .unwrap();
    let events = audit.events();
    assert_eq!(events.len(), 2);
    assert_eq!(events[0], events[1]);
    assert!(!held(&secrets.inner).unwrap().contains("unrecorded"));
}

#[tokio::test(start_paused = true)]
async fn spec_srca_003_an_audit_that_fails_or_stalls_fails_the_command_and_says_the_import_happened(
) {
    let deployment = DeploymentId::new("acme").unwrap();
    let pair = root();
    for sink in [
        &Refusing as &dyn nessa_deployment::application::AuditSink,
        &Silent,
    ] {
        let secrets = nessa_sandbox::infrastructure::MemorySandboxSecrets::new();
        let mut out = Vec::new();
        let failed = super::import_root(
            importing(&deployment, operator()),
            &Held::pair(&pair),
            &secrets,
            sink,
            &mut out,
        )
        .await
        .unwrap_err()
        .to_string();
        assert!(failed.contains("WAS imported"), "{failed}");
        assert!(failed.contains("audit record was not written"), "{failed}");
        assert!(held(&secrets).is_some(), "the import still happened");
        assert!(out.is_empty());
    }
}

const BOAT_KEY_FILE: &str = "/run/boat.key";
const FIRST_KEY: &str = "boat_live_first_key_never_shown";
const SECOND_KEY: &str = "boat_live_second_key_never_shown";

fn boat_file(key: &str) -> Held {
    Held(vec![(
        super::SecretFile::Key,
        BOAT_KEY_FILE,
        Ok(format!("{key}\n")),
    )])
}

fn setting(deployment: &DeploymentId, if_absent: bool) -> super::KeySetting<'_> {
    super::KeySetting {
        deployment,
        epoch: Epoch::new(7).unwrap(),
        key_file: BOAT_KEY_FILE,
        initiator: operator(),
        if_absent,
    }
}

async fn usable(
    secrets: &Arc<nessa_sandbox::infrastructure::MemorySandboxSecrets>,
) -> Result<Option<String>, nessa_sandbox::application::SandboxError> {
    use nessa_sandbox::infrastructure::BoatKeys;
    nessa_sandbox::infrastructure::StoredBoatKey(secrets.clone())
        .key()
        .await
        .map(|key| key.map(|key| key.expose().to_owned()))
}

fn fields(event: &nessa_deployment::application::AuditEvent) -> String {
    format!("{:?}", event.fields)
}

#[tokio::test]
async fn spec_bsbx_012_setting_the_boat_key_seals_it_and_records_who_and_which() {
    let deployment = DeploymentId::new("acme").unwrap();
    let secrets = Arc::new(nessa_sandbox::infrastructure::MemorySandboxSecrets::new());
    let audit = MemoryAudit::default();
    let mut out = Vec::new();
    assert_eq!(usable(&secrets).await, Ok(None));
    for key in [FIRST_KEY, SECOND_KEY] {
        super::set_boat_key(
            setting(&deployment, false),
            &boat_file(key),
            secrets.as_ref(),
            &audit,
            &mut out,
        )
        .await
        .unwrap();
        assert_eq!(usable(&secrets).await, Ok(Some(key.to_owned())));
    }
    let events = audit.events();
    assert_eq!(events.len(), 2);
    let first = nessa_sandbox::infrastructure::key_fingerprint(FIRST_KEY);
    let second = nessa_sandbox::infrastructure::key_fingerprint(SECOND_KEY);
    for (event, fingerprint) in events.iter().zip([&first, &second]) {
        assert_eq!(
            event.kind,
            nessa_deployment::application::DEPLOYMENT_BOAT_KEY_SET
        );
        assert_eq!(event.initiator.as_str(), "operator:dana");
        assert!(fields(event).contains(fingerprint.as_str()));
        assert!(fields(event).contains("\"epoch\", \"7\""));
        assert!(!fields(event).contains("boat_live"), "{}", fields(event));
    }
    assert!(fields(&events[1]).contains(&format!("(\"replaced\", \"{first}\")")));
    let said = String::from_utf8(out).unwrap();
    assert!(!said.contains("boat_live"), "{said}");
    assert!(said.contains(&format!("it replaces {first}")), "{said}");
    let mut out = Vec::new();
    super::set_boat_key(
        setting(&deployment, true),
        &Held(Vec::new()),
        secrets.as_ref(),
        &audit,
        &mut out,
    )
    .await
    .expect("a stored key is kept without reading a file");
    assert_eq!(audit.events().len(), 2);
    assert_eq!(usable(&secrets).await, Ok(Some(SECOND_KEY.to_owned())));
}

#[tokio::test]
async fn spec_bsbx_012_a_key_whose_record_failed_is_not_used_until_the_next_run_records_it() {
    let deployment = DeploymentId::new("acme").unwrap();
    let secrets = Arc::new(nessa_sandbox::infrastructure::MemorySandboxSecrets::new());
    let mut out = Vec::new();
    let failed = super::set_boat_key(
        setting(&deployment, false),
        &boat_file(FIRST_KEY),
        secrets.as_ref(),
        &Refusing,
        &mut out,
    )
    .await
    .unwrap_err()
    .to_string();
    assert!(failed.contains("WAS set"), "{failed}");
    assert!(!failed.contains("boat_live"), "{failed}");
    assert!(matches!(
        usable(&secrets).await,
        Err(nessa_sandbox::application::SandboxError::Unavailable(_))
    ));
    let refused = super::set_boat_key(
        setting(&deployment, false),
        &boat_file(SECOND_KEY),
        secrets.as_ref(),
        &Refusing,
        &mut out,
    )
    .await
    .unwrap_err()
    .to_string();
    assert!(
        refused.contains("audit record was not written"),
        "{refused}"
    );
    let audit = MemoryAudit::default();
    super::set_boat_key(
        setting(&deployment, true),
        &Held(Vec::new()),
        secrets.as_ref(),
        &audit,
        &mut out,
    )
    .await
    .unwrap();
    let events = audit.events();
    assert_eq!(events.len(), 1, "the owed record is written once");
    assert!(fields(&events[0]).contains(&nessa_sandbox::infrastructure::key_fingerprint(FIRST_KEY)));
    assert_eq!(usable(&secrets).await, Ok(Some(FIRST_KEY.to_owned())));
}

#[tokio::test]
async fn spec_bsbx_012_no_one_to_name_an_unread_file_or_a_bad_key_writes_nothing() {
    let deployment = DeploymentId::new("acme").unwrap();
    let secrets = Arc::new(nessa_sandbox::infrastructure::MemorySandboxSecrets::new());
    let audit = MemoryAudit::default();
    for (initiator, files, said) in [
        (None, boat_file(FIRST_KEY), "no login name"),
        (operator(), Held(Vec::new()), "was not read"),
        (operator(), boat_file(""), "must hold one Boat API key"),
        (
            operator(),
            boat_file("two words"),
            "must hold one Boat API key",
        ),
    ] {
        let mut out = Vec::new();
        let refused = super::set_boat_key(
            super::KeySetting {
                initiator,
                ..setting(&deployment, false)
            },
            &files,
            secrets.as_ref(),
            &audit,
            &mut out,
        )
        .await
        .unwrap_err()
        .to_string();
        assert!(refused.contains(said), "{refused}");
        assert!(refused.contains("nothing was changed"), "{refused}");
        assert!(out.is_empty());
    }
    assert_eq!(usable(&secrets).await, Ok(None));
    assert!(audit.events().is_empty());
}
