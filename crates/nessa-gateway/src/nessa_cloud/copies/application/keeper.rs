use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use nessa_account_key::application::SignedIn as AccountSignedIn;
use nessa_copies::application::{Copies, CopyPorts, CopyReader};
use nessa_copies::domain::{ByPerson, SignedIn, Span};
use nessa_timer::clock;
use tokio::sync::watch;
use url::Url;
use zeroize::Zeroizing;

use crate::nessa_cloud::account_key::application::KnownDevices;
use crate::nessa_cloud::application::{CloudCaller, CloudConnectionWatcher, CloudDeparture};
use crate::nessa_cloud::domain::VerifiedCloudConnection;

const CHANGES_GATHER_FOR: Duration = Duration::from_secs(2);

pub struct CopyKeeper {
    pub copies: Arc<Copies>,
    pub reader: CopyReader,
    pub devices: Arc<KnownDevices>,
    pub signed_in: Arc<AccountSignedIn>,
    base: Url,
}

impl CopyKeeper {
    pub fn new(
        ports: CopyPorts,
        devices: Arc<KnownDevices>,
        signed_in: Arc<AccountSignedIn>,
        base: Url,
    ) -> Self {
        Self {
            reader: CopyReader::new(ports.clone()),
            copies: Arc::new(Copies::new(ports)),
            devices,
            signed_in,
            base,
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
    async fn departing(&self, _: u64, connection: &VerifiedCloudConnection, caller: &CloudCaller) {
        let token = connection
            .account_access()
            .map_or_else(String::new, |access| access.token.as_str().to_owned());
        let signed_in = SignedIn {
            account: connection.account().user_id().to_owned(),
            gateway: connection.gateway_key().device_id(),
            base: self.base.clone(),
            token: Zeroizing::new(token),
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
