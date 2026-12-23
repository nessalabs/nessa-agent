use std::{ffi::OsString, path::Path, sync::Arc};

use nessa_compute::{
    application::{Compute, ComputeProvider},
    domain::ComputeCloud,
    infrastructure::{
        lambda::LambdaConfig, modal::ModalConfig, LambdaProvider, ModalProvider, ProgramEnv,
        SystemPrograms,
    },
};
use nessa_gateway_machines::{
    agents::application::{launch_search_path, HostEnvironment},
    compute::{
        application::{AccountMaker, ComputeAccount, ComputeDesk},
        infrastructure::{DurableComputeAudit, LambdaMaker, ModalMaker, SavedLambda, SavedModal},
    },
};
use nessa_lambda_client::{Pace, LAMBDA_API};
use nessa_vault::{
    application::{SecretStore, Vault, VaultSecret},
    domain::EntryName,
};

use super::local_auth::{conversation_root, SystemClock};

const LAMBDA_API_OVERRIDE: &str = "NESSA_COMPUTE_LAMBDA_API";
const KEPT_VARIABLES: [&str; 7] = [
    "HOME",
    "USER",
    "LOGNAME",
    "TMPDIR",
    "SystemRoot",
    "USERPROFILE",
    "TEMP",
];

fn program_env(host: Arc<dyn HostEnvironment>) -> ProgramEnv {
    Arc::new(move || {
        let inherited = std::env::var_os("PATH").unwrap_or_default();
        let process: Vec<_> = std::env::split_paths(&inherited).collect();
        let path = std::env::join_paths(launch_search_path(&host.current(), &process));
        KEPT_VARIABLES
            .into_iter()
            .filter_map(|name| Some((OsString::from(name), std::env::var_os(name)?)))
            .chain([("PATH".into(), path.unwrap_or(inherited))])
            .collect()
    })
}

pub(super) fn compose(
    namespace: &Path,
    vault: &Arc<Vault>,
    host: Arc<dyn HostEnvironment>,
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
    let account = |cloud, entry, provider: Arc<dyn ComputeProvider>, maker| ComputeAccount {
        cloud,
        ends_machines_itself: cloud == ComputeCloud::Modal,
        compute: Compute::new(provider, audit.clone()),
        entry,
        maker,
    };

    let modal_entry = entry("compute-modal");
    let modal = ModalConfig {
        node: "node".into(),
        env: env.clone(),
        folder: folder.clone(),
    };
    let modal_maker: Arc<dyn AccountMaker> = Arc::new(ModalMaker {
        config: modal.clone(),
        programs: programs.clone(),
    });
    let modal_keys = Arc::new(SavedModal(modal_entry.clone()));
    let modal_provider = Arc::new(ModalProvider::new(modal, modal_keys, programs.clone()));
    let mut accounts = vec![account(
        ComputeCloud::Modal,
        modal_entry,
        modal_provider,
        modal_maker,
    )];

    let lambda_entry = entry("compute-lambda");
    let lambda = LambdaConfig {
        api: std::env::var(LAMBDA_API_OVERRIDE).unwrap_or_else(|_| LAMBDA_API.to_owned()),
        ssh: "ssh".into(),
        env,
        folder,
        pace: Pace::default(),
    };
    let lambda_keys = Arc::new(SavedLambda(lambda_entry.clone()));
    match LambdaProvider::new(lambda, lambda_keys, programs) {
        Ok(provider) => {
            let provider = Arc::new(provider);
            let maker = Arc::new(LambdaMaker(provider.clone()));
            accounts.push(account(ComputeCloud::Lambda, lambda_entry, provider, maker));
        }
        Err(error) => tracing::error!(%error, "Lambda is off this run"),
    }
    Arc::new(ComputeDesk::new(accounts, audit))
}
