use super::credential_registry::RegistrySource;
use crate::{core::RunError, env::Environment};
use nessa_auth_adapters::local::PermissionUpdate;

pub(super) trait AuthCommand {
    fn execute(&self, args: &[String]) -> Result<(), RunError>;

    fn initialized(&self, auth: &std::path::Path) -> Result<bool, RunError> {
        Ok(auth.join("credentials.v1.json").exists())
    }

    fn give_new_permissions(
        &self,
        auth: &std::path::Path,
    ) -> Result<Vec<PermissionUpdate>, RunError>;
}

pub(super) struct NessaAuth<'a>(
    pub(super) RegistrySource,
    pub(super) Option<&'a super::leader::Leader>,
);

impl AuthCommand for NessaAuth<'_> {
    fn execute(&self, args: &[String]) -> Result<(), RunError> {
        super::auth_command::execute_with_leader(
            args,
            super::credential_registry::RegistryOpenContext::AutomaticProvisioning,
            &self.0,
            self.1,
        )
    }

    fn initialized(&self, auth: &std::path::Path) -> Result<bool, RunError> {
        self.0.initialized(auth)
    }

    fn give_new_permissions(
        &self,
        auth: &std::path::Path,
    ) -> Result<Vec<PermissionUpdate>, RunError> {
        super::auth_command::give_new_permissions(
            auth,
            super::credential_registry::RegistryOpenContext::AutomaticProvisioning,
            &self.0,
        )
    }
}

pub(super) fn ensure_local_credentials(
    config: &Environment,
    source: RegistrySource,
    leader: Option<&super::leader::Leader>,
) -> Result<(), RunError> {
    provision_with(&NessaAuth(source, leader), config)
}

fn provision_with(auth_command: &dyn AuthCommand, config: &Environment) -> Result<(), RunError> {
    let auth = config
        .auth_directory
        .as_ref()
        .ok_or_else(|| failure("missing data directory"))?;
    let root = auth
        .parent()
        .ok_or_else(|| failure("invalid data directory"))?;
    nessa_local_storage::create_directory(root).map_err(|error| {
        failure(format!(
            "could not create the local data directory {}: {error}",
            root.display()
        ))
    })?;
    if !auth_command.initialized(auth)? {
        let surfaces = auth.join("surfaces");
        nessa_local_storage::create_directory(&surfaces).map_err(|error| {
            failure(format!(
                "could not create the local credential directory {}: {error}",
                surfaces.display()
            ))
        })?;
        let owner_token = surfaces.join("nessa-cli.token");
        tracing::info!(
            stage = config.stage.as_str(),
            registry = %auth.join("credentials.v1.json").display(),
            owner_token = %owner_token.display(),
            "no local credential registry; creating one and an owner credential",
        );
        auth_command
            .execute(&[
                "auth".into(),
                "init".into(),
                "--owner-token-file".into(),
                owner_token.to_string_lossy().into_owned(),
            ])
            .map_err(|error| {
                context("could not initialize the local credential registry", error)
            })?;
    }
    if !auth.join("surfaces/nessa-panel.token").exists() {
        tracing::info!(
            stage = config.stage.as_str(),
            token = %auth.join("surfaces/nessa-panel.token").display(),
            "no chat surface credential; provisioning one for nessa-panel",
        );
        auth_command
            .execute(&[
                "auth".into(),
                "provision-surface".into(),
                "--surface-id".into(),
                "nessa-panel".into(),
            ])
            .map_err(|error| {
                context(
                    "could not provision the nessa-panel surface credential",
                    error,
                )
            })?;
    }
    if !auth.join("surfaces/nessa-mcp.token").exists() {
        tracing::info!(
            stage = config.stage.as_str(),
            token = %auth.join("surfaces/nessa-mcp.token").display(),
            "no MCP surface credential; provisioning one for nessa-mcp",
        );
        auth_command
            .execute(&[
                "auth".into(),
                "provision-surface".into(),
                "--surface-id".into(),
                "nessa-mcp".into(),
            ])
            .map_err(|error| {
                context(
                    "could not provision the nessa-mcp surface credential",
                    error,
                )
            })?;
    }
    let updates = auth_command.give_new_permissions(auth).map_err(|error| {
        context(
            "could not give local credentials their new permissions",
            error,
        )
    })?;
    for update in updates {
        tracing::info!(
            credential = %update.credential_id,
            added = ?update.added,
            "a local credential now holds what this Nessa gives it",
        );
    }
    Ok(())
}

fn context(step: &str, error: RunError) -> RunError {
    match error {
        registry @ RunError::Registry(_) => registry,
        config @ RunError::RuntimeConfig(_) => config,
        RunError::Authentication(message) => failure(format!("{step}: {message}")),
        other => failure(format!("{step}: {other}")),
    }
}

fn failure(error: impl std::fmt::Display) -> RunError {
    RunError::Authentication(error.to_string())
}

#[cfg(test)]
mod tests {
    use super::{minting_tests::FakeAuth, *};
    use crate::env::{MockEnv, Stage, STAGE};
    use std::io::Write;

    fn environment(auth: std::path::PathBuf) -> Environment {
        let mut config =
            Environment::load(&MockEnv::new().set(STAGE, "ci")).expect("isolated ci config");
        assert_eq!(config.stage, Stage::Ci);
        config.auth_directory = Some(auth);
        config
    }

    #[test]
    fn an_already_provisioned_namespace_is_left_untouched() {
        let temporary = tempfile::tempdir().unwrap();
        let root = temporary.path().join("namespace");
        let auth = root.join("auth");
        nessa_local_storage::create_directory(&auth.join("surfaces")).unwrap();
        let mut registry = nessa_local_storage::open(
            &auth.join("credentials.v1.json"),
            nessa_local_storage::OpenMode::CreateNew,
        )
        .unwrap();
        registry.write_all(b"fixture-registry").unwrap();
        let mut token = nessa_local_storage::open(
            &auth.join("surfaces/nessa-panel.token"),
            nessa_local_storage::OpenMode::CreateNew,
        )
        .unwrap();
        token.write_all(b"fixture-token").unwrap();
        let mut mcp = nessa_local_storage::open(
            &auth.join("surfaces/nessa-mcp.token"),
            nessa_local_storage::OpenMode::CreateNew,
        )
        .unwrap();
        mcp.write_all(b"mcp-token").unwrap();
        drop((registry, token, mcp));

        let nothing_new = FakeAuth::succeeding();
        provision_with(&nothing_new, &environment(auth.clone())).unwrap();
        assert!(nothing_new.invocations().is_empty());

        assert_eq!(
            std::fs::read_to_string(auth.join("surfaces/nessa-panel.token")).unwrap(),
            "fixture-token"
        );
        assert_eq!(
            std::fs::read_to_string(auth.join("surfaces/nessa-mcp.token")).unwrap(),
            "mcp-token"
        );
        assert_eq!(
            std::fs::read_to_string(auth.join("credentials.v1.json")).unwrap(),
            "fixture-registry"
        );
        assert!(!auth.join("surfaces/nessa-cli.token").exists());
    }

    #[test]
    fn an_unusable_namespace_is_reported_as_itself() {
        let mut config = environment(std::path::PathBuf::from("/"));
        let error = ensure_local_credentials(&config, RegistrySource::File, None)
            .unwrap_err()
            .to_string();
        assert!(error.contains("invalid data directory"), "{error}");

        config.auth_directory = None;
        assert!(
            ensure_local_credentials(&config, RegistrySource::File, None)
                .unwrap_err()
                .to_string()
                .contains("missing data directory")
        );
    }
}

#[cfg(test)]
mod minting_tests {
    use super::*;
    use crate::env::{MockEnv, Stage, STAGE};
    use std::sync::Mutex;

    pub(super) struct FakeAuth {
        asked: Mutex<Vec<Vec<String>>>,
        outcome: Result<(), RunError>,
    }

    impl FakeAuth {
        pub(super) fn succeeding() -> Self {
            Self {
                asked: Mutex::new(Vec::new()),
                outcome: Ok(()),
            }
        }

        fn refusing(error: RunError) -> Self {
            Self {
                asked: Mutex::new(Vec::new()),
                outcome: Err(error),
            }
        }

        pub(super) fn invocations(&self) -> Vec<Vec<String>> {
            self.asked.lock().unwrap().clone()
        }
    }

    impl AuthCommand for FakeAuth {
        fn execute(&self, args: &[String]) -> Result<(), RunError> {
            self.asked.lock().unwrap().push(args.to_vec());
            match &self.outcome {
                Ok(()) => Ok(()),
                Err(RunError::Authentication(message)) => {
                    Err(RunError::Authentication(message.clone()))
                }
                Err(RunError::RuntimeConfig(message)) => {
                    Err(RunError::RuntimeConfig(message.clone()))
                }
                Err(other) => Err(failure(other.to_string())),
            }
        }

        fn give_new_permissions(
            &self,
            _auth: &std::path::Path,
        ) -> Result<Vec<PermissionUpdate>, RunError> {
            Ok(Vec::new())
        }
    }

    fn surface_argument(args: &[String]) -> Option<&str> {
        let index = args.iter().position(|arg| arg == "--surface-id")?;
        args.get(index + 1).map(String::as_str)
    }

    fn namespace() -> (tempfile::TempDir, Environment) {
        let temporary = tempfile::tempdir().unwrap();
        let auth = temporary.path().join("namespace/auth");
        let mut config =
            Environment::load(&MockEnv::new().set(STAGE, "ci")).expect("isolated ci config");
        assert_eq!(config.stage, Stage::Ci);
        config.auth_directory = Some(auth);
        (temporary, config)
    }

    #[test]
    fn refused_runtime_configuration_survives_provisioning() {
        let (_temporary, config) = namespace();
        let auth = FakeAuth::refusing(RunError::RuntimeConfig("unknown field `tls`".into()));

        let error = provision_with(&auth, &config).unwrap_err();

        assert!(matches!(error, RunError::RuntimeConfig(_)), "{error}");
    }

    #[test]
    fn an_empty_namespace_mints_an_owner_and_its_surfaces() {
        let (_temporary, config) = namespace();
        let auth = FakeAuth::succeeding();

        provision_with(&auth, &config).expect("a fresh namespace provisions");

        let asked = auth.invocations();
        assert_eq!(asked.len(), 3);
        assert_eq!(asked[0].get(1).map(String::as_str), Some("init"));
        let auth_directory = config.auth_directory.clone().unwrap();
        assert_eq!(
            asked[0].get(3).map(std::path::PathBuf::from),
            Some(auth_directory.join("surfaces/nessa-cli.token"))
        );
        assert_eq!(surface_argument(&asked[1]), Some("nessa-panel"));
        assert_eq!(surface_argument(&asked[2]), Some("nessa-mcp"));
    }

    #[test]
    fn an_existing_registry_is_not_initialised_again() {
        let (_temporary, config) = namespace();
        let auth_directory = config.auth_directory.clone().unwrap();
        nessa_local_storage::create_directory(&auth_directory).unwrap();
        std::fs::write(auth_directory.join("credentials.v1.json"), b"{}").unwrap();
        let auth = FakeAuth::succeeding();

        provision_with(&auth, &config).expect("provisioning continues");

        let asked = auth.invocations();
        assert_eq!(asked.len(), 2);
        assert!(asked
            .iter()
            .all(|args| args.get(1).map(String::as_str) == Some("provision-surface")));
        assert_eq!(surface_argument(&asked[0]), Some("nessa-panel"));
        assert_eq!(surface_argument(&asked[1]), Some("nessa-mcp"));
    }

    #[test]
    fn a_failure_says_which_step_it_was() {
        let (_temporary, config) = namespace();
        let auth = FakeAuth::refusing(RunError::Authentication("keyring locked".into()));

        let failed = provision_with(&auth, &config).expect_err("the command refused");

        let message = failed.to_string();
        assert!(message.contains("credential registry"), "{message}");
        assert!(message.contains("keyring locked"), "{message}");
    }

    #[test]
    fn an_authentication_failure_is_not_announced_twice() {
        let wrapped = context(
            "could not do the thing",
            RunError::Authentication("keyring locked".into()),
        );

        let message = wrapped.to_string();
        assert_eq!(
            message.matches("authentication setup failed").count(),
            1,
            "{message}"
        );
        assert!(
            message.contains("could not do the thing: keyring locked"),
            "{message}"
        );
    }

    #[test]
    fn another_failure_keeps_its_own_display() {
        let wrapped = context("could not do the thing", failure("disk fell off"));

        assert!(
            wrapped.to_string().contains("could not do the thing:"),
            "{wrapped}"
        );
    }
}
