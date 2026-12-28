use nessa_gateway_machines::workspaces::{
    application::{
        BoxFuture, BoxHomes, BoxSetup, CloudBoxAudit, CloudBoxAuditEvent, CloudBoxStore,
        CloudBoxes, GatewayProbe, SetUp,
    },
    domain::{CloudBoxError, CloudBoxId, CloudBoxUrl, MadeFor},
};
use std::sync::{Arc, Mutex};
use workspace_sdk::ports::IConnection;

#[derive(Default)]
pub struct Kept(pub Mutex<Vec<CloudBoxAuditEvent>>);
impl CloudBoxAudit for Kept {
    fn record(&self, event: &CloudBoxAuditEvent) -> Result<(), CloudBoxError> {
        self.0.lock().unwrap().push(event.clone());
        Ok(())
    }
}
impl BoxHomes for Kept {
    fn is_home<'a>(
        &'a self,
        _: &'a CloudBoxId,
    ) -> BoxFuture<'a, Result<bool, CloudBoxError>> {
        Box::pin(async { Ok(true) })
    }
}
impl GatewayProbe for Kept {
    fn opens<'a>(&'a self, _: &'a CloudBoxUrl) -> BoxFuture<'a, bool> {
        Box::pin(async { false })
    }
}
#[async_trait::async_trait]
impl BoxSetup for Kept {
    async fn check(&self) -> Result<(), CloudBoxError> {
        Ok(())
    }
    async fn install(&self, _: &dyn IConnection, _: MadeFor) -> Result<(), CloudBoxError> {
        Err(CloudBoxError::NotActive)
    }
    async fn enroll(&self, _: &dyn IConnection) -> Result<SetUp, CloudBoxError> {
        Err(CloudBoxError::NotActive)
    }
    async fn start(&self, _: &dyn IConnection) -> Result<CloudBoxUrl, CloudBoxError> {
        Err(CloudBoxError::NotActive)
    }
    async fn drain(&self, _: &dyn IConnection) -> Result<bool, CloudBoxError> {
        Ok(true)
    }
    async fn reopen(&self, _: &dyn IConnection) -> Result<(), CloudBoxError> {
        Ok(())
    }
    fn port(&self) -> Option<u16> {
        None
    }
}

pub fn boxes_over(store: Arc<dyn CloudBoxStore>, kept: Arc<Kept>) -> Arc<CloudBoxes> {
    let boxes = Arc::new(CloudBoxes::new(
        Vec::new(),
        store,
        kept.clone(),
        kept.clone(),
        kept.clone(),
    ));
    boxes.bind_homes(kept);
    boxes
}
