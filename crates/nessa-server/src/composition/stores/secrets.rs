use std::{path::Path, sync::Arc, time::Duration};

use nessa_aws::{AwsCredentials, AwsKeys, InstanceRoleKeys, SecretValue, StaticKeys};
use nessa_deployment::Epoch;
use nessa_gateway::env::Environment;
use nessa_kms_aws::{Kms, KmsConfig, DEFAULT_CALL_TIMEOUT};
use nessa_sandbox::application::{RunnerTokenSigner, SandboxSecrets, SignError};
use nessa_secrets::{
    application::{
        DeploymentSigner, KeyWrap, KeyWraps, SecretError, SecretReader, SecretStore, SignerPublic,
        SigningDomain,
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

fn kms_wraps(org_key: &str) -> Result<(Arc<dyn KeyWrap>, Arc<dyn KeyWrap>), RunError> {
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
    let (org, cell): (Arc<dyn KeyWrap>, Arc<dyn KeyWrap>) = match variable("NESSA_KMS_KEY_ID") {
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
    let auth = config
        .auth_directory
        .as_deref()
        .ok_or_else(|| failed("store")(&"no private directory is configured"))?;
    let wraps = key_wraps(config, auth)?;
    let rows = match config.shared_deployment() {
        None => nessa_sql::SqlReader::sqlite(&auth.join(SECRETS.file()), SQL_SCHEMA),
        Some(shared) => {
            let database = nessa_sql::BlockingDatabase::open(
                &shared.database_url,
                nessa_sql::PoolOptions::default(),
            )
            .map_err(|error| failed("database")(&error))?;
            let schema = nessa_postgres::DeploymentSchemas::store(&shared.deployment, SECRETS.name)
                .map_err(|error| failed("schema")(&error))?;
            nessa_sql::SqlReader::postgres(
                &nessa_sql::PostgresTarget { database, schema },
                SQL_SCHEMA,
            )
        }
    }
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

    fn put(&self, at: &SecretRef, body: Option<&SecretBody>) -> Result<(), SecretError> {
        for _ in 0..ATTEMPTS {
            let expected = self
                .store
                .load(at)?
                .map_or(SecretRevision::ABSENT, |stored| stored.revision);
            let applied = match body {
                Some(body) => self.store.apply(self.epoch, at, expected, body)?,
                None if expected == SecretRevision::ABSENT => return Ok(()),
                None => self.store.remove(self.epoch, at, expected)?,
            };
            match applied {
                SecretApplied::Applied(_) => return Ok(()),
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
        blocking(|| self.put(&at, Some(&SecretBody::new(value)))).map_err(sandbox)
    }

    fn delete(
        &self,
        at: &nessa_sandbox::SecretRef,
    ) -> Result<(), nessa_sandbox::application::SecretError> {
        let at = place(at)?;
        blocking(|| self.put(&at, None)).map_err(sandbox)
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
