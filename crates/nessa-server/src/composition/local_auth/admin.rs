use super::SystemClock;
use nessa_auth::application::{
    credential_admin::{
        CredentialAdmin, CredentialAdminError, CredentialListing, IssueCredentialOutcome,
        IssueCredentialRequest, IssueWindowRequest, ListCredentialsRequest,
        RevokeCredentialOutcome, RevokeCredentialRequest, WindowCredentials,
    },
    ports::{AccessError, AccessReader, AccessSnapshot, PortFuture},
};
use nessa_auth::domain::CredentialId;
use nessa_auth_adapters::local::SignInStore;
use nessa_session_view::fence_capture::FenceCapture;
use std::sync::Arc;

pub(super) struct LocalAdmin {
    pub(super) store: Arc<SignInStore>,
    pub(super) inventory: Option<Arc<dyn FenceCapture>>,
}

impl WindowCredentials for LocalAdmin {
    fn issue_window<'a>(
        &'a self,
        request: IssueWindowRequest,
    ) -> PortFuture<'a, IssueCredentialOutcome, CredentialAdminError> {
        let store = self.store.clone();
        Box::pin(async move {
            nessa_telemetry::blocking(move || {
                store.issue_window(
                    request.credential_id,
                    &request.minter_credential_id,
                    &SystemClock,
                    request.lifetime_seconds,
                )
            })
            .await
            .map_err(|_| CredentialAdminError::Unavailable)?
            .map_err(CredentialAdminError::from)
        })
    }
}

impl CredentialAdmin for LocalAdmin {
    fn issue<'a>(
        &'a self,
        request: IssueCredentialRequest,
    ) -> PortFuture<'a, IssueCredentialOutcome, CredentialAdminError> {
        let store = self.store.clone();
        Box::pin(async move {
            nessa_telemetry::blocking(move || store.issue_sync(request))
                .await
                .map_err(|_| CredentialAdminError::Unavailable)?
                .map_err(CredentialAdminError::from)
        })
    }

    fn list<'a>(
        &'a self,
        request: ListCredentialsRequest,
    ) -> PortFuture<'a, CredentialListing, CredentialAdminError> {
        let store = self.store.clone();
        Box::pin(async move {
            nessa_telemetry::blocking(move || store.listing_sync(&request))
                .await
                .map_err(|_| CredentialAdminError::Unavailable)?
                .map_err(CredentialAdminError::from)
        })
    }

    fn revoke<'a>(
        &'a self,
        request: RevokeCredentialRequest,
    ) -> PortFuture<'a, RevokeCredentialOutcome, CredentialAdminError> {
        let store = self.store.clone();
        let inventory = self.inventory.clone();
        Box::pin(async move {
            let runtime = tokio::runtime::Handle::current();
            let outcome =
                nessa_telemetry::blocking(move || runtime.block_on(store.revoke(request)))
                    .await
                    .map_err(|_| CredentialAdminError::Unavailable)??;
            if let Some(inventory) = inventory {
                if let Err(error) = inventory.capture().await {
                    tracing::warn!(
                        ?error,
                        "the deletion inventory was not updated after a credential revocation"
                    );
                }
            }
            Ok(outcome)
        })
    }
}

pub(super) struct AdmissionAccess<A: ?Sized>(pub(super) Arc<A>);

impl<A: AccessReader + ?Sized> AccessReader for AdmissionAccess<A> {
    fn read<'a>(&'a self, credential: &'a CredentialId) -> PortFuture<'a, AccessSnapshot> {
        if nessa_eval_control::flag(nessa_eval_control::Flag::AccessUnavailable) {
            return Box::pin(async { Err(AccessError::Unavailable) });
        }
        self.0.read(credential)
    }
}
