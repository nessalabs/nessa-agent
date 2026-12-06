use std::{path::Path, sync::Arc, time::Duration};

use async_trait::async_trait;
use nessa_agent_launch::spec::EgressProvider;
use nessa_aws::{AwsCredentials, AwsKeys, InstanceRoleKeys, SecretValue, StaticKeys};
use nessa_deployment::Epoch;
use nessa_gateway::env::Environment;
use nessa_kms_aws::{Kms, KmsConfig, DEFAULT_CALL_TIMEOUT};
use nessa_model_egress::application::{EgressStoreError, ModelKeyWriter, ModelKeys, ProviderKey};
use nessa_sandbox::application::{RunnerTokenSigner, SandboxSecrets, SignError};
use nessa_secrets::{
    application::{
        DeploymentSigner, KeyWrap, KeyWraps, SecretError, SecretReader, SecretStore, SignerPublic,
        SigningDomain, WrapError,
    },
    infrastructure::{FileKeyWrap, SqlSealedReads, SqlSealedRows, SQL_SCHEMA},
    ScopeClass, SecretApplied, SecretBody, SecretRef, SecretRevision, SecretScope,
};
use zeroize::Zeroizing;

use super::super::leader::{Leader, SECRETS};
use crate::core::RunError;

pub(crate) const LOCAL: &str = "local";
const KEY_FOLDER: &str = "secret-keys";
const ATTEMPTS: usize = 8;
const RUNNER_TOKENS: SigningDomain = SigningDomain::new(b"nessa-sandbox-runner-token/v1");

fn variable(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}

fn failed(what: &str) -> impl Fn(&dyn std::fmt::Display) -> RunError + '_ {
    move |error| RunError::Authentication(format!("deployment secrets: {what}: {error}"))
}

pub(crate) fn principal(config: &Environment) -> String {
    config.shared_deployment().map_or_else(
        || LOCAL.to_owned(),
        |shared| shared.deployment.as_str().to_owned(),
    )
}

fn aws_keys() -> Result<Arc<dyn AwsCredentials>, RunError> {
    match (
        variable("AWS_ACCESS_KEY_ID"),
        variable("AWS_SECRET_ACCESS_KEY"),
    ) {
        (Some(access_key), Some(secret)) => Ok(Arc::new(StaticKeys(AwsKeys {
            access_key,
            secret_key: SecretValue::new(secret),
            session_token: variable("AWS_SESSION_TOKEN").map(SecretValue::new),
            expires_at_ms: None,
        }))),
        (None, None) => Ok(Arc::new(
            InstanceRoleKeys::new(nessa_aws::METADATA_SERVICE, Duration::from_secs(5))
                .map_err(|error| failed("instance role")(&error))?,
        )),
        _ => Err(failed("AWS keys")(
            &"AWS_ACCESS_KEY_ID and AWS_SECRET_ACCESS_KEY are set together or not at all",
        )),
    }
}

type Wraps = (Arc<dyn KeyWrap>, Arc<dyn KeyWrap>);

fn kms_wraps(org_key: &str) -> Result<Wraps, RunError> {
    let need = |name: &str| {
        variable(name).ok_or_else(|| failed("key service")(&format!("{name} is not set")))
    };
    let kms = Kms::new(
        KmsConfig {
            region: need("NESSA_KMS_REGION")?,
            endpoint: variable("NESSA_KMS_ENDPOINT"),
            call_timeout: DEFAULT_CALL_TIMEOUT,
        },
        aws_keys()?,
    )
    .map_err(|error| failed("key service")(&error))?;
    let cell_key = need("NESSA_CELL_KMS_KEY_ID")?;
    Ok((
        Arc::new(
            kms.key(ScopeClass::Org, org_key)
                .map_err(|error| failed("NESSA_KMS_KEY_ID")(&error))?,
        ),
        Arc::new(
            kms.key(ScopeClass::Cell, &cell_key)
                .map_err(|error| failed("NESSA_CELL_KMS_KEY_ID")(&error))?,
        ),
    ))
}

pub(crate) fn key_wraps(config: &Environment, auth: &Path) -> Result<KeyWraps, RunError> {
    let (org, cell): Wraps = match variable("NESSA_KMS_KEY_ID") {
        Some(org_key) => kms_wraps(&org_key)?,
        None if config.shared_deployment().is_some() => {
            return Err(failed("key service")(
                &"a shared deployment seals its secrets with a key service; set NESSA_KMS_KEY_ID, NESSA_CELL_KMS_KEY_ID and NESSA_KMS_REGION",
            ));
        }
        None => {
            let folder = auth.join(KEY_FOLDER);
            let open = |class| {
                FileKeyWrap::open(&folder, class)
                    .map(|wrap| Arc::new(wrap) as Arc<dyn KeyWrap>)
                    .map_err(|error| failed("key file")(&error))
            };
            (open(ScopeClass::Org)?, open(ScopeClass::Cell)?)
        }
    };
    KeyWraps::new(&principal(config), org, LOCAL, cell).map_err(|error| failed("key wraps")(&error))
}

pub(crate) fn reader(config: &Environment) -> Result<SecretReader, RunError> {
    if config.shared_deployment().is_some() {
        return Err(failed("store")(
            &"a shared deployment's secrets are read with the database its caller owns",
        ));
    }
    let auth = config
        .auth_directory
        .as_deref()
        .ok_or_else(|| failed("store")(&"no private directory is configured"))?;
    let wraps = key_wraps(config, auth)?;
    let rows = nessa_sql::SqlReader::sqlite(&auth.join(SECRETS.file()), SQL_SCHEMA)
        .map_err(|error| failed("store")(&error))?;
    Ok(SecretReader::new(
        Arc::new(SqlSealedReads::new(rows)),
        wraps,
    ))
}

#[derive(Clone)]
pub(crate) struct DeploymentSecrets {
    store: SecretStore,
    signer: Arc<DeploymentSigner>,
    epoch: Epoch,
}

impl DeploymentSecrets {
    pub(crate) async fn compose(
        config: &Environment,
        leader: &Leader,
    ) -> Result<Option<Self>, RunError> {
        let (Some(opened), Some(auth)) = (leader.sql(&SECRETS), config.auth_directory.clone())
        else {
            return Ok(None);
        };
        let config = config.clone();
        let epoch = leader.epoch();
        tokio::task::spawn_blocking(move || {
            let wraps = key_wraps(&config, &auth)?;
            let store = SecretStore::new(Arc::new(SqlSealedRows::new(opened.store)), wraps);
            let signer = DeploymentSigner::ensure(&store, epoch)
                .map_err(|error| failed("signing key")(&error))?;
            Ok(Some(Self {
                store,
                signer: Arc::new(signer),
                epoch,
            }))
        })
        .await
        .map_err(|error| failed("signing key")(&error))?
    }

    pub(crate) fn sandbox_secrets(&self) -> Arc<dyn SandboxSecrets> {
        Arc::new(self.clone())
    }

    pub(crate) fn runner_tokens(&self) -> Arc<dyn RunnerTokenSigner> {
        Arc::new(SignedRunnerTokens {
            public: self.signer.public(),
            signer: Arc::clone(&self.signer),
        })
    }

    fn swap(
        &self,
        at: &SecretRef,
        body: Option<&SecretBody>,
    ) -> Result<Option<SecretBody>, SecretError> {
        for _ in 0..ATTEMPTS {
            let found = self.store.load(at)?;
            let expected = found
                .as_ref()
                .map_or(SecretRevision::ABSENT, |stored| stored.revision);
            let applied = match body {
                Some(body) => self.store.apply(self.epoch, at, expected, body)?,
                None if found.is_none() => return Ok(None),
                None => self.store.remove(self.epoch, at, expected)?,
            };
            match applied {
                SecretApplied::Applied(_) => return Ok(found.map(|stored| stored.body)),
                SecretApplied::Stale(_) => {}
                SecretApplied::Deposed => {
                    return Err(SecretError::Unavailable(
                        "a newer leader holds the secrets".into(),
                    ))
                }
            }
        }
        Err(SecretError::Unavailable(format!(
            "{at} kept changing while it was written"
        )))
    }

    async fn change_model_key(
        &self,
        at: SecretRef,
        key: Option<SecretBody>,
    ) -> Result<Option<ProviderKey>, EgressStoreError> {
        let secrets = self.clone();
        let previous = tokio::task::spawn_blocking(move || secrets.swap(&at, key.as_ref()))
            .await
            .map_err(|error| EgressStoreError::Unavailable(error.to_string()))?
            .map_err(egress)?;
        previous.as_ref().map(provider_key).transpose()
    }
}

fn model_key(
    org: &str,
    group: &str,
    provider: EgressProvider,
) -> Result<SecretRef, EgressStoreError> {
    let provider = match provider {
        EgressProvider::Anthropic => "anthropic",
        EgressProvider::Openai => "openai",
    };
    SecretRef::new(
        SecretScope::Org,
        &format!("model-key:{org}:{group}:{provider}"),
    )
    .map_err(|error| EgressStoreError::Unavailable(error.to_string()))
}

fn egress(error: SecretError) -> EgressStoreError {
    match error {
        SecretError::Corrupt(_) | SecretError::Wrap(WrapError::Damaged(_)) => {
            EgressStoreError::Corrupt("a stored model key".into())
        }
        other => EgressStoreError::Unavailable(other.to_string()),
    }
}

fn provider_key(body: &SecretBody) -> Result<ProviderKey, EgressStoreError> {
    std::str::from_utf8(body.expose())
        .map(|key| ProviderKey::new(key.to_owned()))
        .map_err(|_| EgressStoreError::Corrupt("a stored model key".into()))
}

#[async_trait]
impl ModelKeyWriter for DeploymentSecrets {
    async fn set(
        &self,
        org: &str,
        group: &str,
        provider: EgressProvider,
        key: &ProviderKey,
    ) -> Result<Option<ProviderKey>, EgressStoreError> {
        let body = SecretBody::new(key.expose().as_bytes());
        self.change_model_key(model_key(org, group, provider)?, Some(body))
            .await
    }

    async fn clear(
        &self,
        org: &str,
        group: &str,
        provider: EgressProvider,
    ) -> Result<Option<ProviderKey>, EgressStoreError> {
        self.change_model_key(model_key(org, group, provider)?, None)
            .await
    }
}

pub(crate) struct StoredModelKeys(pub(crate) SecretReader);

#[async_trait]
impl ModelKeys for StoredModelKeys {
    async fn key(
        &self,
        org: &str,
        group: &str,
        provider: EgressProvider,
    ) -> Result<Option<ProviderKey>, EgressStoreError> {
        let at = model_key(org, group, provider)?;
        let reader = self.0.clone();
        let found = tokio::task::spawn_blocking(move || reader.load(&at))
            .await
            .map_err(|error| EgressStoreError::Unavailable(error.to_string()))?
            .map_err(egress)?;
        found
            .as_ref()
            .map(|stored| provider_key(&stored.body))
            .transpose()
    }
}

fn blocking<T>(work: impl FnOnce() -> T) -> T {
    match tokio::runtime::Handle::try_current() {
        Ok(handle) if handle.runtime_flavor() == tokio::runtime::RuntimeFlavor::MultiThread => {
            tokio::task::block_in_place(work)
        }
        _ => work(),
    }
}

fn place(
    at: &nessa_sandbox::SecretRef,
) -> Result<SecretRef, nessa_sandbox::application::SecretError> {
    let scope = SecretScope::parse(&at.scope).ok_or_else(|| {
        nessa_sandbox::application::SecretError(format!("{} is not a secret scope", at.scope))
    })?;
    SecretRef::new(scope, &at.name)
        .map_err(|error| nessa_sandbox::application::SecretError(error.to_string()))
}

fn sandbox(error: SecretError) -> nessa_sandbox::application::SecretError {
    nessa_sandbox::application::SecretError(error.to_string())
}

impl SandboxSecrets for DeploymentSecrets {
    fn read(
        &self,
        at: &nessa_sandbox::SecretRef,
    ) -> Result<Option<Zeroizing<Vec<u8>>>, nessa_sandbox::application::SecretError> {
        let at = place(at)?;
        blocking(|| self.store.load(&at))
            .map(|found| found.map(|stored| Zeroizing::new(stored.body.expose().to_vec())))
            .map_err(sandbox)
    }

    fn write(
        &self,
        at: &nessa_sandbox::SecretRef,
        value: &[u8],
    ) -> Result<(), nessa_sandbox::application::SecretError> {
        let at = place(at)?;
        blocking(|| self.swap(&at, Some(&SecretBody::new(value))))
            .map(|_| ())
            .map_err(sandbox)
    }

    fn delete(
        &self,
        at: &nessa_sandbox::SecretRef,
    ) -> Result<(), nessa_sandbox::application::SecretError> {
        let at = place(at)?;
        blocking(|| self.swap(&at, None))
            .map(|_| ())
            .map_err(sandbox)
    }
}

struct SignedRunnerTokens {
    signer: Arc<DeploymentSigner>,
    public: SignerPublic,
}

impl RunnerTokenSigner for SignedRunnerTokens {
    fn sign(&self, bytes: &[u8]) -> Result<Vec<u8>, SignError> {
        Ok(self.signer.sign(RUNNER_TOKENS, bytes))
    }

    fn verify(&self, bytes: &[u8], signature: &[u8]) -> bool {
        self.public.verify(RUNNER_TOKENS, bytes, signature)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nessa_sandbox::application::{bootstrap_token, sandbox_root_ca};
    use nessa_secrets::infrastructure::{MemoryKeyWrap, MemorySealedRows};

    fn wraps() -> KeyWraps {
        KeyWraps::new(
            "deployment-1",
            Arc::new(MemoryKeyWrap::generate(ScopeClass::Org).unwrap()),
            LOCAL,
            Arc::new(MemoryKeyWrap::generate(ScopeClass::Cell).unwrap()),
        )
        .unwrap()
    }

    fn leader(rows: &MemorySealedRows, wraps: &KeyWraps, epoch: u64) -> DeploymentSecrets {
        let epoch = Epoch::new(epoch).unwrap();
        rows.raise(epoch);
        let store = SecretStore::new(Arc::new(rows.clone()), wraps.clone());
        let signer = DeploymentSigner::ensure(&store, epoch).unwrap();
        DeploymentSecrets {
            store,
            signer: Arc::new(signer),
            epoch,
        }
    }

    #[test]
    fn spec_dsec_007_sandbox_secrets_and_runner_tokens_outlive_their_leader() {
        let (rows, wraps) = (MemorySealedRows::new(), wraps());
        let first = leader(&rows, &wraps, 2);
        let secrets = first.sandbox_secrets();
        let token = bootstrap_token("instance-1");
        assert!(secrets.read(&token).unwrap().is_none());
        secrets.delete(&token).unwrap();
        secrets.write(&sandbox_root_ca(), b"root").unwrap();
        secrets.write(&token, b"one").unwrap();
        secrets.write(&token, b"two").unwrap();
        let signed = first.runner_tokens().sign(b"claims").unwrap();

        let second = leader(&rows, &wraps, 3);
        let inherited = second.sandbox_secrets();
        assert_eq!(inherited.read(&token).unwrap().unwrap().as_slice(), b"two");
        assert_eq!(
            inherited
                .read(&sandbox_root_ca())
                .unwrap()
                .unwrap()
                .as_slice(),
            b"root"
        );
        assert!(second.runner_tokens().verify(b"claims", &signed));
        assert!(!second.runner_tokens().verify(b"other", &signed));
        inherited.delete(&token).unwrap();
        assert!(inherited.read(&token).unwrap().is_none());

        assert!(
            secrets.write(&token, b"late").is_err(),
            "a deposed leader's write is refused"
        );
        assert!(inherited.read(&token).unwrap().is_none());
        let unknown = nessa_sandbox::SecretRef {
            scope: "galaxy".to_owned(),
            name: "x".to_owned(),
        };
        assert!(inherited.read(&unknown).is_err());
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn spec_dsec_007_a_model_key_change_answers_the_key_it_replaced() {
        let (rows, wraps) = (MemorySealedRows::new(), wraps());
        let first = leader(&rows, &wraps, 2);
        let reader = StoredModelKeys(first.store.reader());
        let read = |group: &'static str| {
            let reader = &reader;
            async move {
                reader
                    .key("org", group, EgressProvider::Anthropic)
                    .await
                    .unwrap()
                    .map(|key| key.expose().to_owned())
            }
        };
        let anthropic = EgressProvider::Anthropic;
        assert!(read("team").await.is_none());
        assert!(first
            .clear("org", "team", anthropic)
            .await
            .unwrap()
            .is_none());
        let key = |text: &str| ProviderKey::new(text.to_owned());
        assert!(first
            .set("org", "team", anthropic, &key("sk-one"))
            .await
            .unwrap()
            .is_none());
        assert_eq!(read("team").await.as_deref(), Some("sk-one"));
        assert!(read("other").await.is_none());
        assert!(reader
            .key("org", "team", EgressProvider::Openai)
            .await
            .unwrap()
            .is_none());

        let second = leader(&rows, &wraps, 3);
        let replaced = second
            .set("org", "team", anthropic, &key("sk-two"))
            .await
            .unwrap();
        assert_eq!(replaced.unwrap().expose(), "sk-one");
        assert!(first
            .set("org", "team", anthropic, &key("sk-late"))
            .await
            .is_err());
        assert_eq!(read("team").await.as_deref(), Some("sk-two"));
        let cleared = second.clear("org", "team", anthropic).await.unwrap();
        assert_eq!(cleared.unwrap().expose(), "sk-two");
        assert!(read("team").await.is_none());
        assert!(second
            .set("org", "team\n", anthropic, &key("sk"))
            .await
            .is_err());
    }
}
