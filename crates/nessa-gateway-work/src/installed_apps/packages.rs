use async_trait::async_trait;
use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use nessa_app_package::{fits_inline, InlinePackage, ServerRuntime};
use nessa_contract_work::methods::{
    AppsApproveVersionError, AppsCatalogue, AppsCatalogueError, AppsCatalogueRead,
    AppsCatalogueReadError, AppsInstallError, AppsRead, AppsReadError, AppsReview, AppsReviewError,
    AppsStarter, AppsStarterError, AppsTransferBegin, AppsTransferBeginError, AppsTransferRead,
    AppsTransferReadError, AppsTransferWrite, AppsTransferWriteError, AppsUpdateError,
};
use nessa_contract_work::{
    limits::{MAX_APP_TRANSFER_BYTES, MAX_APP_TRANSFER_PART_BYTES},
    shapes::{
        AppPackage, AppReview, AppServerRuntime, AppTransfer, AppsCatalogueReadParams,
        AppsCatalogueResult, AppsPackageResult, AppsReadParams, AppsReviewParams,
        AppsStarterParams, AppsTransferBeginParams, AppsTransferBeginResult,
        AppsTransferReadParams, AppsTransferReadResult, AppsTransferWriteParams,
        AppsTransferWriteResult,
    },
};
use nessa_gateway_frame::{Caller, ConnectionId, Handle, Refused};
use nessa_installed_apps::application::Checked;
use nessa_installed_apps::transfer::{MAX_TRANSFER_BYTES, MAX_TRANSFER_PART_BYTES};
use nessa_product_values::NoParams;
use nessa_timer::clock;

use super::refusals::{not_held, unread, FromTransfer};
use super::wire::{inline, wire_entry, wire_package, wire_review};
use super::{is_digest, malformed, named, InstalledAppsArea};

const _: () = assert!(MAX_TRANSFER_BYTES == MAX_APP_TRANSFER_BYTES);
const _: () = assert!(MAX_TRANSFER_PART_BYTES == MAX_APP_TRANSFER_PART_BYTES);

pub(super) trait TakesPackage: FromTransfer {
    const PACKAGE_INVALID: Self;
}

macro_rules! takes_package {
    ($($error:ident)*) => {$(
        impl TakesPackage for $error {
            const PACKAGE_INVALID: Self = Self::AppPackageInvalid;
        }
    )*};
}

takes_package! {
    AppsReviewError
    AppsInstallError
    AppsUpdateError
    AppsApproveVersionError
    AppsStarterError
    AppsReadError
    AppsCatalogueReadError
}

impl InstalledAppsArea {
    pub(super) fn package<E: TakesPackage>(
        &self,
        connection: ConnectionId,
        package: Option<AppPackage>,
        transfer: Option<String>,
    ) -> Result<InlinePackage, Refused<E>> {
        match (package, transfer) {
            (Some(package), None) => Ok(inline(package)),
            (None, Some(transfer)) => {
                let bytes = self.taken(connection, &transfer)?;
                serde_json::from_slice(&bytes)
                    .map(inline)
                    .map_err(|_| Refused::Because(E::PACKAGE_INVALID))
            }
            (Some(_), Some(_)) | (None, None) => Err(malformed()),
        }
    }

    fn taken<E: FromTransfer>(
        &self,
        connection: ConnectionId,
        transfer: &str,
    ) -> Result<Vec<u8>, Refused<E>> {
        self.transfers
            .step(connection, |held| held.take(transfer, clock::now()))
            .map_err(not_held)
    }

    fn answer<E: TakesPackage>(
        &self,
        connection: ConnectionId,
        checked: Checked,
    ) -> Result<AppsPackageResult, Refused<E>> {
        let review = wire_review(checked.review);
        let fits = fits_inline(&checked.package);
        let package = wire_package(checked.package);
        if fits {
            return Ok(AppsPackageResult {
                package: Some(package),
                transfer: None,
                review,
            });
        }
        let bytes =
            serde_json::to_vec(&package).map_err(|_| Refused::Because(E::PACKAGE_INVALID))?;
        let held = self
            .transfers
            .step(connection, |held| held.hold(bytes, clock::now()))
            .map_err(not_held)?;
        Ok(AppsPackageResult {
            package: None,
            transfer: Some(AppTransfer {
                transfer_id: held.transfer_id,
                size: held.size,
                digest: held.digest,
            }),
            review,
        })
    }

    fn page(
        &self,
        connection: ConnectionId,
        params: &AppsStarterParams,
    ) -> Result<Option<Vec<u8>>, Refused<AppsStarterError>> {
        match (&params.page, &params.page_transfer, &params.server) {
            (None, None, _) => Ok(None),
            (Some(page), None, None) => STANDARD.decode(page).map(Some).map_err(|_| malformed()),
            (None, Some(transfer), None) => self.taken(connection, transfer).map(Some),
            (Some(_), Some(_), _) | (_, _, Some(_)) => Err(malformed()),
        }
    }
}

#[async_trait]
impl Handle<AppsStarter> for InstalledAppsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: AppsStarterParams,
    ) -> Result<AppsPackageResult, Refused<AppsStarterError>> {
        let apps = self.apps()?;
        let checked = match self.page(caller.connection(), &params)? {
            Some(page) => {
                apps.page_starter(params.app_id, params.package_version, &page)
                    .await
            }
            None => {
                let server = params.server.map(|runtime| match runtime {
                    AppServerRuntime::Node => ServerRuntime::Node,
                    AppServerRuntime::Bun => ServerRuntime::Bun,
                });
                apps.starter(params.app_id, params.package_version, server)
                    .await
            }
        };
        self.answer(caller.connection(), checked.map_err(unread)?)
    }
}

#[async_trait]
impl Handle<AppsReview> for InstalledAppsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: AppsReviewParams,
    ) -> Result<AppReview, Refused<AppsReviewError>> {
        let apps = self.apps()?;
        let package = self.package(caller.connection(), params.package, params.transfer)?;
        apps.review(&package).await.map(wire_review).map_err(unread)
    }
}

#[async_trait]
impl Handle<AppsRead> for InstalledAppsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: AppsReadParams,
    ) -> Result<AppsPackageResult, Refused<AppsReadError>> {
        let app = named(&params.app_id)?;
        let checked = self.apps()?.read(app).await.map_err(unread)?;
        self.answer(caller.connection(), checked)
    }
}

#[async_trait]
impl Handle<AppsCatalogue> for InstalledAppsArea {
    async fn handle(
        &self,
        _: &Caller,
        _: NoParams,
    ) -> Result<AppsCatalogueResult, Refused<AppsCatalogueError>> {
        let entries = self.apps()?.catalogue().await.map_err(unread)?;
        Ok(AppsCatalogueResult {
            entries: entries.into_iter().filter_map(wire_entry).collect(),
        })
    }
}

#[async_trait]
impl Handle<AppsCatalogueRead> for InstalledAppsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: AppsCatalogueReadParams,
    ) -> Result<AppsPackageResult, Refused<AppsCatalogueReadError>> {
        let app = named(&params.app_id)?;
        if !is_digest(&params.digest) {
            return Err(malformed());
        }
        let read = self.apps()?.catalogue_read(app, params.digest).await;
        self.answer(caller.connection(), read.map_err(unread)?)
    }
}

#[async_trait]
impl Handle<AppsTransferBegin> for InstalledAppsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: AppsTransferBeginParams,
    ) -> Result<AppsTransferBeginResult, Refused<AppsTransferBeginError>> {
        self.apps::<AppsTransferBeginError>()?;
        let transfer_id = self
            .transfers
            .step(caller.connection(), |held| {
                held.begin(params.size, &params.digest, clock::now())
            })
            .map_err(not_held)?;
        Ok(AppsTransferBeginResult { transfer_id })
    }
}

#[async_trait]
impl Handle<AppsTransferWrite> for InstalledAppsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: AppsTransferWriteParams,
    ) -> Result<AppsTransferWriteResult, Refused<AppsTransferWriteError>> {
        self.apps::<AppsTransferWriteError>()?;
        let part = STANDARD.decode(&params.data).map_err(|_| malformed())?;
        let written = self
            .transfers
            .step(caller.connection(), |held| {
                held.write(
                    &params.transfer_id,
                    params.offset,
                    &part,
                    params.last,
                    clock::now(),
                )
            })
            .map_err(not_held)?;
        Ok(AppsTransferWriteResult {
            received: written.received,
            complete: written.complete,
        })
    }
}

#[async_trait]
impl Handle<AppsTransferRead> for InstalledAppsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: AppsTransferReadParams,
    ) -> Result<AppsTransferReadResult, Refused<AppsTransferReadError>> {
        self.apps::<AppsTransferReadError>()?;
        let most = usize::try_from(params.max_bytes).map_err(|_| malformed())?;
        let bytes = self
            .transfers
            .step(caller.connection(), |held| {
                held.read(&params.transfer_id, params.offset, most, clock::now())
            })
            .map_err(not_held)?;
        Ok(AppsTransferReadResult {
            offset: params.offset,
            data: STANDARD.encode(bytes),
        })
    }
}
