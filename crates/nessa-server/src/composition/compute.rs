use std::{
    ffi::OsString,
    path::{Path, PathBuf},
    sync::Arc,
};

#[cfg(unix)]
use nessa_compute::infrastructure::{BoatConfig, BoatProvider};
use nessa_compute::{
    application::{Compute, ComputeProvider},
    domain::ComputeCloud,
    infrastructure::{
        lambda::LambdaConfig, modal::ModalConfig, LambdaProvider, ModalProvider, ProgramEnv,
        SystemPrograms,
    },
};
#[cfg(unix)]
use nessa_gateway_machines::compute::infrastructure::SavedBoat;
#[cfg(unix)]
use nessa_gateway_machines::workspaces::application::Settings;
use nessa_gateway_machines::{
    agents::application::{launch_search_path, settled, HostEnvironment},
    compute::{
        application::{AccountKey, AccountMaker, ComputeAccount, ComputeDesk},
        infrastructure::{
            DownloadedPrices, DurableComputeAudit, LambdaMaker, ModalMaker, SavedLambda,
            SavedModal, PUBLISHED_PRICES,
        },
    },
};
use nessa_lambda_client::{Pace, LAMBDA_API};
use nessa_vault::{
    application::{SecretStore, Vault, VaultSecret},
    domain::EntryName,
};

use super::local_auth::{conversation_root, SystemClock};

const PRICES_OVERRIDE: &str = "NESSA_COMPUTE_PRICES_URL";
const LAMBDA_API_OVERRIDE: &str = "NESSA_COMPUTE_LAMBDA_API";
const MODAL_NODE_OVERRIDE: &str = "NESSA_COMPUTE_MODAL_NODE";
const SSH_OVERRIDE: &str = "NESSA_SSH_PROGRAM";
const KEPT_VARIABLES: [&str; 7] = [
    "HOME",
    "USER",
    "LOGNAME",
    "TMPDIR",
    "SystemRoot",
    "USERPROFILE",
    "TEMP",
];

pub(super) fn program(named_by: &str, usual: &str) -> PathBuf {
    std::env::var_os(named_by).map_or_else(|| usual.into(), PathBuf::from)
}

pub(super) fn program_env(host: Arc<dyn HostEnvironment>) -> ProgramEnv {
    Arc::new(move || {
        let host = host.clone();
        Box::pin(async move {
            let inherited = std::env::var_os("PATH").unwrap_or_default();
            let process: Vec<_> = std::env::split_paths(&inherited).collect();
            let captured = settled(&*host).await;
            let path = std::env::join_paths(launch_search_path(&captured, &process));
            KEPT_VARIABLES
                .into_iter()
                .filter_map(|name| Some((OsString::from(name), std::env::var_os(name)?)))
                .chain([("PATH".into(), path.unwrap_or(inherited))])
                .collect()
        })
    })
}

#[cfg(unix)]
pub(super) struct BoatAccount {
    pub(super) settings: Arc<dyn Settings>,
    pub(super) api: String,
}

pub(super) fn compose(
    namespace: &Path,
    vault: &Arc<Vault>,
    host: Arc<dyn HostEnvironment>,
    #[cfg(unix)] boat: BoatAccount,
) -> Arc<ComputeDesk> {
    let folder = namespace.join("compute");
    let env = program_env(host);
    let programs = Arc::new(SystemPrograms);
    let audit = Arc::new(DurableComputeAudit::new(
        conversation_root(namespace).join("audit").join("compute"),
        Arc::new(SystemClock),
    ));
    let entry = |name: &str| -> Arc<dyn SecretStore> {
        let name = EntryName::new(name).expect("static vault entry");
        Arc::new(VaultSecret::new(vault.clone(), name))
    };
    let account = |cloud, provider: Arc<dyn ComputeProvider>, key| ComputeAccount {
        cloud,
        ends_machines_itself: cloud != ComputeCloud::Lambda,
        compute: Compute::new(provider, audit.clone()),
        key,
    };
    let mut accounts = Vec::new();

    #[cfg(unix)]
    {
        let sign_in = Arc::new(SavedBoat(boat.settings));
        let provider = BoatProvider::new(BoatConfig { api: boat.api }, sign_in.clone());
        accounts.push(account(
            ComputeCloud::Boat,
            Arc::new(provider),
            AccountKey::SignedIn(sign_in),
        ));
    }

    let modal_entry = entry("compute-modal");
    let modal = ModalConfig {
        node: program(MODAL_NODE_OVERRIDE, "node"),
        env: env.clone(),
        folder: folder.clone(),
    };
    let modal_maker: Arc<dyn AccountMaker> = Arc::new(ModalMaker {
        config: modal.clone(),
        programs: programs.clone(),
    });
    let modal_keys = Arc::new(SavedModal(modal_entry.clone()));
    let modal_provider = Arc::new(ModalProvider::new(modal, modal_keys, programs.clone()));
    let modal_key = AccountKey::Saved {
        entry: modal_entry,
        maker: modal_maker,
    };
    accounts.push(account(ComputeCloud::Modal, modal_provider, modal_key));

    let lambda_entry = entry("compute-lambda");
    let lambda = LambdaConfig {
        api: std::env::var(LAMBDA_API_OVERRIDE).unwrap_or_else(|_| LAMBDA_API.to_owned()),
        ssh: program(SSH_OVERRIDE, "ssh"),
        env,
        folder: folder.clone(),
        pace: Pace::default(),
    };
    let lambda_keys = Arc::new(SavedLambda(lambda_entry.clone()));
    match LambdaProvider::new(lambda, lambda_keys, programs) {
        Ok(provider) => {
            let provider = Arc::new(provider);
            let maker = Arc::new(LambdaMaker(provider.clone()));
            let key = AccountKey::Saved {
                entry: lambda_entry,
                maker,
            };
            accounts.push(account(ComputeCloud::Lambda, provider, key));
        }
        Err(error) => tracing::error!(%error, "Lambda is off this run"),
    }
    let url = std::env::var(PRICES_OVERRIDE).unwrap_or_else(|_| PUBLISHED_PRICES.to_owned());
    let prices = Arc::new(DownloadedPrices::new(url, folder.join("prices.json")));
    Arc::new(ComputeDesk::new(accounts, audit).with_prices(prices))
}

#[cfg(all(test, unix))]
#[path = "../../tests/composition/compute.rs"]
mod tests;
