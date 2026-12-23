use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use nessa_account_key::application::SignedIn as AccountSignedIn;
use nessa_copies::application::{Copies, CopyPorts, CopyReader, SignedIn, Span};
use nessa_copies::domain::ByPerson;
use nessa_timer::clock;
use tokio::sync::watch;

use crate::nessa_cloud::account_key::application::KnownDevices;
use crate::nessa_cloud::application::{CloudConnectionWatcher, CloudDeparture, Departing};

const CHANGES_GATHER_FOR: Duration = Duration::from_secs(2);

pub struct CopyKeeper {
    pub copies: Arc<Copies>,
    pub reader: CopyReader,
    pub devices: Arc<KnownDevices>,
    pub signed_in: Arc<AccountSignedIn>,
}

impl CopyKeeper {
    pub fn new(
        ports: CopyPorts,
        devices: Arc<KnownDevices>,
        signed_in: Arc<AccountSignedIn>,
    ) -> Self {
        Self {
            reader: CopyReader::new(ports.clone()),
            copies: Arc::new(Copies::new(ports)),
            devices,
            signed_in,
        }
    }

    pub async fn run(
        self: Arc<Self>,
        ready: watch::Receiver<Option<u32>>,
        replaced: watch::Receiver<u64>,
    ) {
        tokio::join!(
            self.copies.run(),
            self.follows(ready),
            self.follows(replaced)
        );
    }

    pub async fn follows_artifacts(self: Arc<Self>, mut changes: watch::Receiver<u64>) {
        while changes.changed().await.is_ok() {
            clock::sleep(CHANGES_GATHER_FOR).await;
            changes.borrow_and_update();
            self.copies.artifacts_changed();
        }
    }

    async fn follows<Seen>(&self, mut key: watch::Receiver<Seen>) {
        while key.changed().await.is_ok() {
            self.reader.forget();
            self.copies.look_now();
        }
    }
}

#[async_trait]
impl CloudDeparture for CopyKeeper {
    async fn departing(&self, departing: &Departing) {
        let caller = &departing.caller;
        let signed_in = SignedIn {
            account: departing.account.clone(),
            gateway: departing.device.clone(),
            calls: Arc::new(departing.calls.clone()),
            span: Span::default(),
        };
        let by = ByPerson {
            organization: caller.organization_id.clone(),
            principal: caller.principal_id.clone(),
            credential: caller.credential_id.clone(),
            account: None,
        };
        self.copies.departing(&signed_in, by).await;
    }
}

impl CloudConnectionWatcher for CopyKeeper {
    fn connection_changed(&self) {
        self.reader.forget();
        self.copies.sign_in_changed();
    }
}
