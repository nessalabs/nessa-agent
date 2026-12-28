use crate::core::RunError;
use nessa_auth::application::credential_registry::LocalStoreError;
use nessa_auth_adapters::local::SignInStore;
use std::path::{Path, PathBuf};

pub(super) fn accepted_restore_live(namespace: &Path) -> Option<PathBuf> {
    let text =
        std::fs::read_to_string(namespace.join("backup").join("accepted-restore.txt")).ok()?;
    let pointer = nessa_backup::domain::decode_accepted_restore(&text).ok()?;
    Some(PathBuf::from(pointer.live))
}

pub(super) fn bind_restored_catalogue_owner(
    store: &SignInStore,
    namespace: &Path,
    live: &Path,
    hosted_identity_configured: bool,
    artifacts: Option<&nessa_artifacts::infrastructure::SqlArtifactRecords>,
) -> Result<(), RunError> {
    if !nessa_server_backup::serving_restore::restore_install_matches(namespace, live) {
        return Ok(());
    }
    match store.catalogue_owner() {
        Ok((organization_id, principal_id)) => {
            nessa_server_backup::serving_restore::bind_installed_owner(
                namespace,
                &organization_id,
                &principal_id,
                artifacts,
            )
            .map_err(|error| {
                RunError::Restore(format!(
                    "restored conversations were not bound to this owner: {error}"
                ))
            })
        }
        Err(LocalStoreError::NotInitialized) if hosted_identity_configured => {
            tracing::info!(
                "skipping local owner rebinding for restored conversations on hosted registry without a local owner",
            );
            artifacts
                .map_or(Ok(()), |artifacts| {
                    nessa_server_backup::serving_restore::settle_restored_artifacts(
                        namespace, artifacts, None,
                    )
                })
                .map_err(|error| {
                    RunError::Restore(format!("restored artifacts were not settled: {error}"))
                })
        }
        Err(error) => Err(RunError::Authentication(format!(
            "the local owner could not be read: {error}"
        ))),
    }
}
