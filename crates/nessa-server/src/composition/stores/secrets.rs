use std::{path::Path, sync::Arc};

use async_trait::async_trait;
use nessa_agent_launch::spec::EgressProvider;
use nessa_aws::AwsCredentials;
use nessa_deployment::Epoch;
#[cfg(unix)]
use nessa_gateway_cloud::live_docs::PersonKeys;
use nessa_gateway_host::env::Environment;
use nessa_kms_aws::{Kms, KmsConfig, DEFAULT_CALL_TIMEOUT};
use nessa_model_egress::application::{
    EgressStoreError, MintError, ModelKeyWriter, ModelKeys, ProviderKey, SignatureCheck,
    TokenSigner,
};
use nessa_sandbox::application::{RunnerTokenSigner, SandboxSecrets, SignError};
use nessa_secrets::{
    application::{
        DeploymentSigner, KeyWrap, KeyWraps, SecretError, SecretReader, SecretStore, SignerPublic,
        SigningDomain, WrapError,
    },
    infrastructure::{FileKeyWrap, SqlSealedReads, SqlSealedRows, SQL_SCHEMA},
    ScopeClass, SecretApplied, SecretBody, SecretRef, SecretRevision, SecretScope,
};
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

use super::super::aws;
use super::super::leader::{Leader, SECRETS};
use crate::core::RunError;

pub(crate) const LOCAL: &str = "local";
const KEY_FOLDER: &str = "secret-keys";
const ATTEMPTS: usize = 8;
const CONNECTOR_ROW_KEY: &str = "connector-credentials-key";
#[cfg(unix)]
const DOC_PERSON_KEY: &str = "live-document-person-key";
const SIGNING_KEY: &str = "the signing key did not open; the store was sealed with another key (restore that key, or remove the secrets store to start empty)";
const RUNNER_TOKENS: SigningDomain = SigningDomain::new(b"nessa-sandbox-runner-token/v1");
const TURN_TOKENS: SigningDomain = SigningDomain::new(nessa_agent_launch::protocol::SIGNING_DOMAIN);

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
    aws::credentials().map_err(|none| failed(none.what)(&none.why))
}

type Wraps = (Arc<dyn KeyWrap>, Arc<dyn KeyWrap>);

pub(crate) fn kms_config(config: &Environment, region: String) -> KmsConfig {
    KmsConfig {
        region,
        endpoint: config.kms_endpoint().map(str::to_owned),
        call_timeout: DEFAULT_CALL_TIMEOUT,
    }
}

fn kms_wraps(config: &Environment, org_key: &str) -> Result<Wraps, RunError> {
    let need = |name: &str| {
        variable(name).ok_or_else(|| failed("key service")(&format!("{name} is not set")))
    };
    let kms = Kms::new(kms_config(config, need("NESSA_KMS_REGION")?), aws_keys()?)
        .map_err(|error| failed("key service")(&error))?;
    let cell_key = need("NESSA_CELL_KMS_KEY_ID")?;
    if cell_key == org_key {
        return Err(failed("key service")(
            &"NESSA_KMS_KEY_ID and NESSA_CELL_KMS_KEY_ID name one key; the cell and the organization each have their own",
        ));
    }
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
        Some(org_key) => kms_wraps(config, &org_key)?,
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

pub(crate) async fn checked(wraps: KeyWraps) -> Result<KeyWraps, RunError> {
    nessa_telemetry::blocking(move || {
        wraps
            .check()
            .map(|()| wraps)
            .map_err(|error| failed("key service")(&error))
    })
    .await
    .map_err(|error| failed("key service")(&error))?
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
    let rows = nessa_data::SqlReader::sqlite(&auth.join(SECRETS.file()), SQL_SCHEMA)
        .map_err(|error| failed("store")(&error))?;
    #[cfg(feature = "eval")]
    let rows = rows.with_eval_hooks(super::super::eval_control::data_eval_hooks());
    Ok(SecretReader::new(
        Arc::new(SqlSealedReads::new(rows)),
        wraps,
    ))
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum Previous {
    Answered,
    Unread,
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
        let held = leader.key_wraps();
        nessa_telemetry::blocking(move || {
            let wraps = match held {
                Some(wraps) => wraps,
                None => key_wraps(&config, &auth)?,
            };
            let store = SecretStore::new(Arc::new(SqlSealedRows::new(opened.store)), wraps);
            let signer = DeploymentSigner::ensure(&store, epoch)
                .map_err(|error| failed(SIGNING_KEY)(&error))?;
            Ok(Some(Self {
                store,
                signer: Arc::new(signer),
                epoch,
            }))
        })
        .await
        .map_err(|error| failed("signing key")(&error))?
    }

    pub(crate) fn model_keys(&self) -> StoredModelKeys {
        StoredModelKeys(self.store.reader())
    }

    pub(crate) fn sandbox_secrets(&self) -> Arc<dyn SandboxSecrets> {
        Arc::new(self.clone())
    }

    pub(crate) fn turn_tokens(&self) -> Arc<dyn TokenSigner> {
        Arc::new(SignedTurnTokens(Arc::clone(&self.signer)))
    }

    pub(crate) fn runner_tokens(&self) -> Arc<dyn RunnerTokenSigner> {
        Arc::new(SignedRunnerTokens {
            public: self.signer.public(),
            signer: Arc::clone(&self.signer),
        })
    }

    fn held(
        &self,
        at: &SecretRef,
        previous: Previous,
    ) -> Result<(SecretRevision, Option<SecretBody>), SecretError> {
        if previous == Previous::Answered {
            match self.store.load(at) {
                Ok(Some(stored)) => return Ok((stored.revision, Some(stored.body))),
                Ok(None) => return Ok((SecretRevision::ABSENT, None)),
                Err(SecretError::Corrupt(_) | SecretError::Wrap(WrapError::Damaged(_))) => {}
                Err(error) => return Err(error),
            }
        }
        Ok((self.store.revision(at)?, None))
    }

    fn swap(
        &self,
        at: &SecretRef,
        body: Option<&SecretBody>,
        previous: Previous,
    ) -> Result<Option<SecretBody>, SecretError> {
        for _ in 0..ATTEMPTS {
            let (expected, found) = self.held(at, previous)?;
            let applied = match body {
                Some(body) => self.store.apply(self.epoch, at, expected, body)?,
                None if expected == SecretRevision::ABSENT => return Ok(None),
                None => self.store.remove(self.epoch, at, expected)?,
            };
            match applied {
                SecretApplied::Applied(_) => return Ok(found),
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

    pub(crate) fn ensure_key(&self, at: &SecretRef) -> Result<SecretBody, SecretError> {
        for _ in 0..ATTEMPTS {
            if let Some(stored) = self.store.load(at)? {
                return Ok(stored.body);
            }
            let made = nessa_secrets::application::DataKey::generate()?;
            let body = SecretBody::new(made.expose());
            match self
                .store
                .apply(self.epoch, at, SecretRevision::ABSENT, &body)?
            {
                SecretApplied::Applied(_) => return Ok(body),
                SecretApplied::Stale(_) => {}
                SecretApplied::Deposed => {
                    return Err(SecretError::Unavailable(
                        "a newer leader holds the secrets".into(),
                    ))
                }
            }
        }
        Err(SecretError::Unavailable(format!(
            "{at} kept changing while it was made"
        )))
    }

    pub(crate) async fn connector_row_key(&self) -> Result<SecretBody, RunError> {
        let secrets = self.clone();
        nessa_telemetry::blocking(move || {
            let at = SecretRef::new(SecretScope::Org, CONNECTOR_ROW_KEY)
                .map_err(|error| failed("connector key")(&error))?;
            secrets
                .ensure_key(&at)
                .map_err(|error| failed("connector key")(&error))
        })
        .await
        .map_err(|error| failed("connector key")(&error))?
    }

    #[cfg(unix)]
    pub(crate) async fn doc_person_keys(&self) -> Result<PersonKeys, RunError> {
        let secrets = self.clone();
        nessa_telemetry::blocking(move || {
            let at = SecretRef::new(SecretScope::Deployment, DOC_PERSON_KEY)
                .map_err(|error| failed("document person key")(&error))?;
            let root = secrets
                .ensure_key(&at)
                .map_err(|error| failed("document person key")(&error))?;
            Ok(PersonKeys::new(root.expose()))
        })
        .await
        .map_err(|error| failed("document person key")(&error))?
    }

    async fn change_model_key(
        &self,
        at: SecretRef,
        key: Option<SecretBody>,
    ) -> Result<Option<ProviderKey>, EgressStoreError> {
        let secrets = self.clone();
        let previous =
            nessa_telemetry::blocking(move || secrets.swap(&at, key.as_ref(), Previous::Answered))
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
    let mut address = Sha256::new();
    for part in [org, group, provider] {
        address.update(u64::try_from(part.len()).unwrap_or(u64::MAX).to_be_bytes());
        address.update(part.as_bytes());
    }
    SecretRef::new(
        SecretScope::Org,
        &format!("model-key:{}", nessa_aws::hex(&address.finalize())),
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

struct SignedTurnTokens(Arc<DeploymentSigner>);

impl TokenSigner for SignedTurnTokens {
    fn sign(&self, body: &[u8]) -> Result<Vec<u8>, MintError> {
        Ok(self.0.sign(TURN_TOKENS, body))
    }
}

pub(crate) struct StoredTurnTokenCheck {
    reader: SecretReader,
    public: std::sync::OnceLock<SignerPublic>,
}

impl StoredTurnTokenCheck {
    pub(crate) fn new(reader: SecretReader) -> Self {
        Self {
            reader,
            public: std::sync::OnceLock::new(),
        }
    }

    fn public(&self) -> Option<&SignerPublic> {
        if let Some(public) = self.public.get() {
            return Some(public);
        }
        match blocking(|| SignerPublic::read(&self.reader)) {
            Ok(public) => Some(self.public.get_or_init(|| public)),
            Err(error) => {
                tracing::warn!(%error, "a turn token was checked before the deployment's signing key could be read");
                None
            }
        }
    }
}

impl SignatureCheck for StoredTurnTokenCheck {
    fn verify(&self, body: &[u8], signature: &[u8]) -> bool {
        self.public()
            .is_some_and(|public| public.verify(TURN_TOKENS, body, signature))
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
        let found = nessa_telemetry::blocking(move || reader.load(&at))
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
        blocking(|| self.swap(&at, Some(&SecretBody::new(value)), Previous::Unread))
            .map(|_| ())
            .map_err(sandbox)
    }

    fn delete(
        &self,
        at: &nessa_sandbox::SecretRef,
    ) -> Result<(), nessa_sandbox::application::SecretError> {
        let at = place(at)?;
        blocking(|| self.swap(&at, None, Previous::Unread))
            .map(|_| ())
            .map_err(sandbox)
    }
}

pub(crate) struct ReadSandboxSecrets(pub(crate) SecretReader);

impl SandboxSecrets for ReadSandboxSecrets {
    fn read(
        &self,
        at: &nessa_sandbox::SecretRef,
    ) -> Result<Option<Zeroizing<Vec<u8>>>, nessa_sandbox::application::SecretError> {
        let at = place(at)?;
        blocking(|| self.0.load(&at))
            .map(|found| found.map(|stored| Zeroizing::new(stored.body.expose().to_vec())))
            .map_err(sandbox)
    }

    fn write(
        &self,
        _at: &nessa_sandbox::SecretRef,
        _value: &[u8],
    ) -> Result<(), nessa_sandbox::application::SecretError> {
        Err(nessa_sandbox::application::SecretError(
            "the egress reads deployment secrets only".to_owned(),
        ))
    }

    fn delete(
        &self,
        _at: &nessa_sandbox::SecretRef,
    ) -> Result<(), nessa_sandbox::application::SecretError> {
        Err(nessa_sandbox::application::SecretError(
            "the egress reads deployment secrets only".to_owned(),
        ))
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

const GITHUB_APP: &str = "github-app";

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StoredGithubApp {
    app_id: u64,
    slug: String,
    owner: String,
    private_key: String,
}

#[async_trait]
impl nessa_github_access::GithubAppRegistry for DeploymentSecrets {
    async fn read(
        &self,
    ) -> Result<
        Option<nessa_github_access::GithubAppRegistration>,
        nessa_github_access::RegistryFailure,
    > {
        use nessa_github::application::AppPrivateKey;
        use nessa_github_access::{GithubAppRegistration, RegistryFailure};
        let secrets = self.clone();
        let found = nessa_telemetry::blocking(move || {
            let at = SecretRef::new(SecretScope::Org, GITHUB_APP).map_err(|_| ())?;
            secrets.store.load(&at).map_err(|_| ())
        })
        .await
        .map_err(|_| RegistryFailure::Unavailable)?
        .map_err(|()| RegistryFailure::Unavailable)?;
        let Some(stored) = found else {
            return Ok(None);
        };
        let read: StoredGithubApp = serde_json::from_slice(stored.body.expose())
            .map_err(|_| RegistryFailure::Unavailable)?;
        let key = AppPrivateKey::new(read.private_key).ok_or(RegistryFailure::Unavailable)?;
        Ok(Some(GithubAppRegistration {
            app_id: read.app_id,
            slug: read.slug,
            owner: read.owner,
            key,
        }))
    }

    async fn create(
        &self,
        registration: &nessa_github_access::GithubAppRegistration,
    ) -> Result<nessa_github_access::Registered, nessa_github_access::RegistryFailure> {
        use nessa_github_access::{Registered, RegistryFailure};
        let body = Zeroizing::new(
            serde_json::to_vec(&StoredGithubApp {
                app_id: registration.app_id,
                slug: registration.slug.clone(),
                owner: registration.owner.clone(),
                private_key: registration.key.expose().to_owned(),
            })
            .map_err(|_| RegistryFailure::Unavailable)?,
        );
        let secrets = self.clone();
        nessa_telemetry::blocking(move || {
            let at = SecretRef::new(SecretScope::Org, GITHUB_APP).map_err(|_| ())?;
            match secrets.store.apply(
                secrets.epoch,
                &at,
                SecretRevision::ABSENT,
                &SecretBody::new(&body),
            ) {
                Ok(SecretApplied::Applied(_)) => Ok(Registered::Created),
                Ok(SecretApplied::Stale(_)) => Ok(Registered::AlreadyRegistered),
                Ok(SecretApplied::Deposed) | Err(_) => Err(()),
            }
        })
        .await
        .map_err(|_| RegistryFailure::Unavailable)?
        .map_err(|()| RegistryFailure::Unavailable)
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

    #[test]
    fn spec_ttoken_005_turn_tokens_are_checked_with_the_deployment_signers_public_row() {
        let (rows, wraps) = (MemorySealedRows::new(), wraps());
        let deployment = leader(&rows, &wraps, 2);
        let signature = deployment.turn_tokens().sign(b"claims").unwrap();
        let check = StoredTurnTokenCheck::new(SecretReader::new(Arc::new(rows.clone()), wraps));
        assert!(check.verify(b"claims", &signature));
        assert!(!check.verify(b"other", &signature));
        let runner = deployment.runner_tokens().sign(b"claims").unwrap();
        assert!(
            !check.verify(b"claims", &runner),
            "a runner token's signature is not a turn token's"
        );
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
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn spec_dsec_007_every_organization_and_team_has_a_key_row_of_its_own() {
        let (rows, wraps) = (MemorySealedRows::new(), wraps());
        let leader = leader(&rows, &wraps, 2);
        let reader = StoredModelKeys(leader.store.reader());
        let owners = [
            ("a", "b:c"),
            ("a:b", "c"),
            ("a", "data team"),
            ("a", "équipe"),
            ("a", "team\n"),
            ("a", ""),
        ];
        let long = "g".repeat(256);
        let owners = owners.into_iter().chain([("o", long.as_str())]);
        let providers = [EgressProvider::Anthropic, EgressProvider::Openai];
        let mut written = Vec::new();
        for (org, group) in owners {
            for provider in providers {
                let text = format!("sk-{}", written.len());
                let replaced = leader
                    .set(org, group, provider, &ProviderKey::new(text.clone()))
                    .await
                    .unwrap();
                assert!(replaced.is_none(), "{org:?} {group:?} shares a row");
                written.push((org, group, provider, text));
            }
        }
        for (org, group, provider, text) in written {
            let found = reader.key(org, group, provider).await.unwrap().unwrap();
            assert_eq!(found.expose(), text);
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn spec_dsec_007_a_row_that_does_not_open_is_replaced_and_removed() {
        let rows = MemorySealedRows::new();
        let lost = leader(&rows, &wraps(), 2);
        let anthropic = EgressProvider::Anthropic;
        let key = |text: &str| ProviderKey::new(text.to_owned());
        lost.set("org", "team", anthropic, &key("sk-one"))
            .await
            .unwrap();
        lost.set("org", "other", anthropic, &key("sk-other"))
            .await
            .unwrap();
        let token = bootstrap_token("instance-1");
        let kept = bootstrap_token("instance-2");
        lost.sandbox_secrets().write(&token, b"one").unwrap();
        lost.sandbox_secrets().write(&kept, b"one").unwrap();

        let rows_only = MemorySealedRows::new();
        let signer_wraps = wraps();
        leader(&rows_only, &signer_wraps, 2);
        let store = SecretStore::new(Arc::new(rows.clone()), signer_wraps.clone());
        let epoch = Epoch::new(3).unwrap();
        rows.raise(epoch);
        let next = DeploymentSecrets {
            signer: Arc::new(
                DeploymentSigner::ensure(
                    &SecretStore::new(Arc::new(rows_only), signer_wraps),
                    Epoch::new(2).unwrap(),
                )
                .unwrap(),
            ),
            store,
            epoch,
        };
        let reader = StoredModelKeys(next.store.reader());
        assert!(reader.key("org", "team", anthropic).await.is_err());
        assert!(next.sandbox_secrets().read(&token).is_err());

        let replaced = next
            .set("org", "team", anthropic, &key("sk-two"))
            .await
            .unwrap();
        assert!(replaced.is_none(), "the lost key is not answered");
        let found = reader.key("org", "team", anthropic).await.unwrap().unwrap();
        assert_eq!(found.expose(), "sk-two");
        assert!(next
            .clear("org", "other", anthropic)
            .await
            .unwrap()
            .is_none());
        assert!(reader
            .key("org", "other", anthropic)
            .await
            .unwrap()
            .is_none());

        let sandbox = next.sandbox_secrets();
        sandbox.write(&token, b"two").unwrap();
        assert_eq!(sandbox.read(&token).unwrap().unwrap().as_slice(), b"two");
        sandbox.delete(&kept).unwrap();
        assert!(sandbox.read(&kept).unwrap().is_none());
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn spec_dsec_007_the_connector_row_key_is_made_once() {
        let (rows, wraps) = (MemorySealedRows::new(), wraps());
        let first = leader(&rows, &wraps, 2);
        let made = first.connector_row_key().await.unwrap();
        assert_eq!(made.expose().len(), 32);
        let again = first.connector_row_key().await.unwrap();
        assert_eq!(again.expose(), made.expose());

        let second = leader(&rows, &wraps, 3);
        let inherited = second.connector_row_key().await.unwrap();
        assert_eq!(inherited.expose(), made.expose());
        assert!(first.connector_row_key().await.is_ok());

        let other = leader(&MemorySealedRows::new(), &wraps, 2);
        let unrelated = other.connector_row_key().await.unwrap();
        assert_ne!(unrelated.expose(), made.expose());
    }

    #[test]
    fn spec_srca_004_a_shared_deployment_outside_ci_starts_only_with_an_imported_root() {
        use crate::composition::sandboxes::{ensure_root, RootSource};
        use nessa_gateway_host::env::Stage;
        for (shared, stage, source) in [
            (true, Stage::Prod, RootSource::Imported),
            (true, Stage::Dev, RootSource::Imported),
            (true, Stage::Ci, RootSource::MadeHere),
            (false, Stage::Prod, RootSource::MadeHere),
            (false, Stage::Ci, RootSource::MadeHere),
        ] {
            assert_eq!(RootSource::of(shared, stage), source, "{shared} {stage:?}");
        }
        let (rows, wraps) = (MemorySealedRows::new(), wraps());
        let secrets = leader(&rows, &wraps, 2).sandbox_secrets();
        let refused = ensure_root(secrets.as_ref(), RootSource::Imported).unwrap_err();
        assert!(refused.contains("import-sandbox-ca"), "{refused}");
        assert!(secrets.read(&sandbox_root_ca()).unwrap().is_none());
        ensure_root(secrets.as_ref(), RootSource::MadeHere).unwrap();
        ensure_root(secrets.as_ref(), RootSource::Imported).unwrap();
    }

    #[test]
    fn spec_srca_006_a_gateway_does_not_start_on_a_root_whose_import_is_not_recorded() {
        use crate::composition::sandboxes::{ensure_root, RootSource};
        use nessa_sandbox::infrastructure::{
            import_recorded, import_root, write_test_root, ImportedBy, MemorySandboxSecrets,
        };
        let made = MemorySandboxSecrets::new();
        write_test_root(&made).unwrap();
        let pair: serde_json::Value =
            serde_json::from_slice(&made.read(&sandbox_root_ca()).unwrap().unwrap()).unwrap();
        let (rows, wraps) = (MemorySealedRows::new(), wraps());
        let secrets = leader(&rows, &wraps, 2).sandbox_secrets();
        let imported = import_root(
            secrets.as_ref(),
            pair["certPem"].as_str().unwrap(),
            pair["keyPem"].as_str().unwrap(),
            std::time::SystemTime::now(),
            &ImportedBy {
                initiator: "operator:dana".to_owned(),
                epoch: 2,
            },
        )
        .unwrap();
        let refused = ensure_root(secrets.as_ref(), RootSource::Imported).unwrap_err();
        assert!(refused.contains("no audit record yet"), "{refused}");
        assert!(
            refused.contains("import-sandbox-ca --cert FILE --key FILE --if-absent"),
            "the command it names is one the command line takes: {refused}"
        );
        assert!(refused.contains(&imported.fingerprint), "{refused}");
        import_recorded(secrets.as_ref(), &imported.fingerprint).unwrap();
        ensure_root(secrets.as_ref(), RootSource::Imported).unwrap();
    }

    #[test]
    fn spec_dsec_007_the_sandbox_root_is_made_once() {
        let (rows, wraps) = (MemorySealedRows::new(), wraps());
        let first = leader(&rows, &wraps, 2).sandbox_secrets();
        assert!(first.read(&sandbox_root_ca()).unwrap().is_none());
        crate::composition::sandboxes::ensure_root(
            first.as_ref(),
            crate::composition::sandboxes::RootSource::MadeHere,
        )
        .unwrap();
        let made = first.read(&sandbox_root_ca()).unwrap().unwrap();
        crate::composition::sandboxes::ensure_root(
            first.as_ref(),
            crate::composition::sandboxes::RootSource::MadeHere,
        )
        .unwrap();

        let second = leader(&rows, &wraps, 3).sandbox_secrets();
        crate::composition::sandboxes::ensure_root(
            second.as_ref(),
            crate::composition::sandboxes::RootSource::MadeHere,
        )
        .unwrap();
        assert_eq!(
            second.read(&sandbox_root_ca()).unwrap().unwrap().as_slice(),
            made.as_slice()
        );
    }
}
