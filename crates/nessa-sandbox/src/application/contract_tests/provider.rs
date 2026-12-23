use std::{collections::BTreeMap, time::Duration};

use async_trait::async_trait;
use nessa_deployment_core::{CellId, DeploymentId, StoreIncarnation};

use crate::{
    application::{
        Asked, Destroyed, EgressEnforcement, InstanceState, SandboxError, SandboxProvider,
        SandboxRefusal, SnapshotRequest,
    },
    domain::{
        EgressRule, EnvName, EnvValue, Generation, HostName, ImageRef, InstanceKey, SandboxId,
        SandboxLabels, SandboxSize, SandboxSpec, SecretRef,
    },
};

pub const SETTLE_WITHIN: Duration = Duration::from_secs(180);

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct EgressReport {
    pub turn_reaches_only_forwarder_and_proxy: bool,
    pub proxy_refuses_outside_policy: bool,
    pub task_curl_without_flags_uses_proxy: bool,
    pub task_git_fetch_uses_proxy_and_helper: bool,
    pub runner_reaches_only_allowed_hosts: bool,
    pub client_certificate_passes_unchanged: bool,
}

#[async_trait]
pub trait ProviderHarness: Send + Sync {
    fn secret(&self) -> (SecretRef, String);
    fn snapshot_max_bytes(&self) -> u64;
    async fn write_workspace(&self, key: &InstanceKey, path: &str, bytes: &[u8]);
    async fn workspace_digest(&self, key: &InstanceKey) -> [u8; 32];
    async fn runner_environment(&self, key: &InstanceKey) -> BTreeMap<String, String>;
    async fn adapter_log(&self) -> String;
    fn lose_next_answer(&self);
    async fn egress(&self, key: &InstanceKey) -> Option<EgressReport>;
    async fn hello_within(&self, key: &InstanceKey, budget: Duration) -> Option<bool>;
}

pub struct Fixture {
    pub deployment: DeploymentId,
    pub other_deployment: DeploymentId,
    pub cell: CellId,
    pub store: StoreIncarnation,
    pub older_store: StoreIncarnation,
}

impl Fixture {
    pub fn new() -> Self {
        Self {
            deployment: DeploymentId::new("acme").unwrap(),
            other_deployment: DeploymentId::new("globex").unwrap(),
            cell: CellId::new("cell-1").unwrap(),
            store: StoreIncarnation::from_bytes([0x5a; 16]),
            older_store: StoreIncarnation::from_bytes([0x17; 16]),
        }
    }

    pub fn key(&self, conversation: &str, generation: u64) -> InstanceKey {
        InstanceKey {
            sandbox: SandboxId::for_conversation(conversation).unwrap(),
            store: self.store,
            generation: Generation::new(generation).unwrap(),
        }
    }

    pub fn spec(
        &self,
        key: &InstanceKey,
        deployment: &DeploymentId,
        image: &ImageRef,
        secret: &SecretRef,
    ) -> SandboxSpec {
        SandboxSpec {
            image: image.clone(),
            size: SandboxSize {
                vcpu_milli: 1000,
                memory_mib: 2048,
                disk_gib: 8,
            },
            egress: vec![EgressRule::Allow {
                host: HostName::new("egress.acme.example").unwrap(),
                port: 443,
            }],
            environment: BTreeMap::from([
                (
                    EnvName::new("NESSA_SANDBOX").unwrap(),
                    EnvValue::Literal(key.sandbox.to_string()),
                ),
                (
                    EnvName::new("NESSA_BOOTSTRAP_TOKEN").unwrap(),
                    EnvValue::Secret(secret.clone()),
                ),
            ]),
            labels: SandboxLabels {
                deployment: deployment.clone(),
                cell: self.cell.clone(),
                conversation: key.sandbox.conversation().to_owned(),
                store: key.store,
                generation: key.generation,
            },
        }
    }
}

impl Default for Fixture {
    fn default() -> Self {
        Self::new()
    }
}

const A: &str = "0b7c2f4e-1a2b-4c3d-8e9f-a0b1c2d3e4f5";
const B: &str = "7e6d5c4b-3a29-4817-8f6e-5d4c3b2a1908";
const C: &str = "c0ffee00-1234-4abc-9def-0123456789ab";

async fn settled(provider: &dyn SandboxProvider, key: &InstanceKey) -> InstanceState {
    let deadline = nessa_timer::clock::now() + SETTLE_WITHIN;
    loop {
        let state = provider.state(key).await.unwrap();
        if matches!(state, InstanceState::Running) || state.at_rest() {
            return state;
        }
        assert!(
            nessa_timer::clock::now() < deadline,
            "{key} did not settle within {SETTLE_WITHIN:?}, still {state:?}"
        );
        nessa_timer::clock::sleep(Duration::from_millis(250)).await;
    }
}

pub async fn provider_contract(
    provider: &dyn SandboxProvider,
    image: &ImageRef,
    harness: &dyn ProviderHarness,
) {
    let fixture = Fixture::new();
    let (secret, secret_value) = harness.secret();
    let spec = |key: &InstanceKey| fixture.spec(key, &fixture.deployment, image, &secret);
    let capabilities = provider.capabilities();

    let a1 = fixture.key(A, 1);
    let first = provider.create(&a1, &spec(&a1)).await.unwrap();
    let again = provider.create(&a1, &spec(&a1)).await.unwrap();
    assert_eq!(
        first.instance, again.instance,
        "case 1: one key, one instance"
    );
    assert_eq!(provider.list(&a1.sandbox).await.unwrap().len(), 1, "case 1");
    assert_eq!(settled(provider, &a1).await, InstanceState::Running);

    assert_eq!(provider.stop(&a1).await.unwrap(), Asked::Asked, "case 3");
    assert!(
        settled(provider, &a1).await.at_rest(),
        "case 3: a stop settles at rest"
    );
    assert_eq!(
        provider.stop(&a1).await.unwrap(),
        Asked::Asked,
        "case 3: twice"
    );
    assert_eq!(
        provider.stop(&fixture.key(C, 9)).await.unwrap(),
        Asked::Asked,
        "case 3: stopping an absent key is asked"
    );

    assert_eq!(provider.start(&a1).await.unwrap(), Asked::Asked);
    assert_eq!(
        settled(provider, &a1).await,
        InstanceState::Running,
        "case 5: a late start brings a stopped key up"
    );
    assert!(
        provider
            .list(&a1.sandbox)
            .await
            .unwrap()
            .iter()
            .any(|listed| listed.key == a1 && listed.state == InstanceState::Running),
        "case 5: the sweep can see it"
    );

    harness
        .write_workspace(&a1, "src/main.rs", b"fn main() {}")
        .await;
    harness
        .write_workspace(&a1, "notes/todo.md", b"ship it")
        .await;
    let digest = harness.workspace_digest(&a1).await;
    let snapshot = provider
        .snapshot(&a1, SnapshotRequest::default())
        .await
        .unwrap();
    assert_eq!(snapshot.generation, a1.generation);
    harness
        .write_workspace(&a1, "after-snapshot.txt", b"not in the snapshot")
        .await;
    let moved_on = harness.workspace_digest(&a1).await;
    assert_ne!(moved_on, digest);

    let a2 = a1.next_generation().unwrap();
    let restored = provider.restore(&a2, &spec(&a2), &snapshot).await.unwrap();
    assert_eq!(settled(provider, &a2).await, InstanceState::Running);
    assert_eq!(
        harness.workspace_digest(&a2).await,
        digest,
        "case 6: a restore holds the snapshotted tree, not the source's later disk"
    );

    provider.stop(&a1).await.unwrap();
    assert!(settled(provider, &a1).await.at_rest());
    assert_eq!(
        provider.state(&a2).await.unwrap(),
        InstanceState::Running,
        "case 4: stop(g) never touches g+1"
    );

    let mut noise = 0x9e37_79b9_7f4a_7c15_u64;
    let filler: Vec<u8> = (0..=harness.snapshot_max_bytes())
        .map(|_| {
            noise ^= noise << 13;
            noise ^= noise >> 7;
            noise ^= noise << 17;
            noise.to_le_bytes()[0]
        })
        .collect();
    harness.write_workspace(&a2, "big.bin", &filler).await;
    assert_eq!(
        provider.snapshot(&a2, SnapshotRequest::default()).await,
        Err(SandboxError::SnapshotTooLarge {
            max_bytes: capabilities.snapshots.max_bytes()
        }),
        "case 7"
    );

    let environment = harness.runner_environment(&a2).await;
    assert_eq!(
        environment.get("NESSA_BOOTSTRAP_TOKEN"),
        Some(&secret_value),
        "case 9: the runner receives the secret"
    );
    let shown = [
        format!("{:?}", spec(&a2)),
        format!("{:?}", provider.create(&a2, &spec(&a2)).await.unwrap()),
        format!("{:?}", provider.list(&a2.sandbox).await.unwrap()),
        format!(
            "{:?}",
            provider.list_deployment(&fixture.deployment).await.unwrap()
        ),
        format!("{:?}", provider.state(&a2).await.unwrap()),
        harness.adapter_log().await,
    ];
    for text in shown {
        assert!(
            !text.contains(&secret_value),
            "case 9: a secret value leaked into {text}"
        );
    }

    let b1 = fixture.key(B, 1);
    let foreign = fixture.spec(&b1, &fixture.other_deployment, image, &secret);
    provider.create(&b1, &foreign).await.unwrap();
    assert!(
        provider
            .list(&a1.sandbox)
            .await
            .unwrap()
            .iter()
            .all(|listed| listed.key.sandbox == a1.sandbox),
        "case 11: list is per sandbox"
    );
    let ours = provider.list_deployment(&fixture.deployment).await.unwrap();
    assert!(ours.iter().all(|listed| listed.key.sandbox == a1.sandbox));
    assert!(
        ours.iter().any(|listed| listed.key == a1) && ours.iter().any(|listed| listed.key == a2)
    );
    let theirs = provider
        .list_deployment(&fixture.other_deployment)
        .await
        .unwrap();
    assert_eq!(
        theirs.iter().map(|listed| &listed.key).collect::<Vec<_>>(),
        vec![&b1],
        "case 11: list_deployment is per deployment"
    );

    if capabilities.egress != EgressEnforcement::None {
        let report = harness
            .egress(&a2)
            .await
            .expect("case 8: a provider that enforces egress runs the egress probes");
        assert_eq!(
            report,
            EgressReport {
                turn_reaches_only_forwarder_and_proxy: true,
                proxy_refuses_outside_policy: true,
                task_curl_without_flags_uses_proxy: true,
                task_git_fetch_uses_proxy_and_helper: true,
                runner_reaches_only_allowed_hosts: true,
                client_certificate_passes_unchanged: true,
            },
            "case 8"
        );
    }

    if let Some(arrived) = harness.hello_within(&a2, SETTLE_WITHIN).await {
        assert!(
            arrived,
            "case 13: the runner says hello within the wake budget"
        );
    }

    harness.lose_next_answer();
    let c1 = fixture.key(C, 1);
    match provider
        .create(&c1, &spec_for(&fixture, &c1, image, &secret))
        .await
    {
        Err(SandboxError::Uncertain(_)) => {}
        other => panic!("case 12: a lost answer is Uncertain, not {other:?}"),
    }
    assert!(
        matches!(
            provider.state(&c1).await.unwrap(),
            InstanceState::Starting | InstanceState::Running
        ),
        "case 12: state tells the truth after a lost answer"
    );

    match provider.destroy(&a1).await.unwrap() {
        Destroyed::Confirmed => {}
        Destroyed::NotFound => panic!("case 10: the machine was listed"),
        Destroyed::Uncertain => assert_eq!(
            settled(provider, &a1).await,
            InstanceState::Gone,
            "case 10: an uncertain destroy settles Gone"
        ),
    }
    assert!(matches!(
        provider.state(&a1).await.unwrap(),
        InstanceState::Gone | InstanceState::Absent
    ));
    assert_eq!(
        provider.destroy(&a1).await.unwrap(),
        Destroyed::NotFound,
        "case 10: a machine that is gone is not destroyed again"
    );
    assert_eq!(
        provider.create(&a1, &spec(&a1)).await,
        Err(SandboxError::Refused(SandboxRefusal::KeyRetired)),
        "case 2: a destroyed key is retired"
    );

    let old = InstanceKey {
        store: fixture.older_store,
        ..fixture.key(C, 3)
    };
    let old_spec = spec_for(&fixture, &old, image, &secret);
    provider.create(&old, &old_spec).await.unwrap();
    provider.destroy(&old).await.unwrap();
    assert_eq!(
        provider.create(&old, &old_spec).await,
        Err(SandboxError::Refused(SandboxRefusal::KeyRetired)),
        "case 2: a destroyed key of an older store incarnation stays retired"
    );
    let renewed = InstanceKey {
        store: fixture.store,
        ..old.clone()
    };
    assert_ne!(renewed.name(), old.name());
    provider
        .create(&renewed, &spec_for(&fixture, &renewed, image, &secret))
        .await
        .expect("the same generation under the new incarnation is a new key");

    assert_eq!(
        provider.delete_snapshot(&snapshot).await.unwrap(),
        Asked::Asked
    );
    let again = provider.restore(&a2, &spec(&a2), &snapshot).await;
    assert!(
        matches!(&again, Ok(created) if created.instance == restored.instance),
        "case 1: a repeated restore answers its instance after the snapshot is gone, not {again:?}"
    );
    let a3 = a2.next_generation().unwrap();
    assert_eq!(
        provider.restore(&a3, &spec(&a3), &snapshot).await,
        Err(SandboxError::NotFound),
        "case 10: a deleted snapshot restores nothing"
    );

    assert_eq!(
        provider
            .destroy(&a3.next_generation().unwrap())
            .await
            .unwrap(),
        Destroyed::NotFound,
        "case 10: a machine that never was is not found"
    );

    for key in [a2, b1, c1, renewed] {
        provider.destroy(&key).await.unwrap();
    }
}

fn spec_for(
    fixture: &Fixture,
    key: &InstanceKey,
    image: &ImageRef,
    secret: &SecretRef,
) -> SandboxSpec {
    fixture.spec(key, &fixture.deployment, image, secret)
}
