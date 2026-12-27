use std::sync::Arc;

use async_trait::async_trait;
use nessa_simulators::{
    application::{Cancel, Installer, NotInstalled, SimulatorError},
    domain::Part,
};

use crate::{ServeSim, Xcrun};

pub struct AppleInstaller {
    pub xcrun: Arc<Xcrun>,
    pub serve_sim: Option<ServeSim>,
}

pub(crate) fn why(error: SimulatorError) -> NotInstalled {
    NotInstalled::Failed(match error {
        SimulatorError::Failed { words, .. } => words,
        _ => "something it needs was removed from this Mac".to_owned(),
    })
}

#[async_trait]
impl Installer for AppleInstaller {
    async fn install(
        &self,
        part: Part,
        percent: &(dyn Fn(u8) + Send + Sync),
        cancel: Cancel,
    ) -> Result<(), NotInstalled> {
        match part {
            Part::System => self.xcrun.download_ios(percent, cancel).await,
            Part::Phone => self.xcrun.make_phone().await.map_err(why),
            Part::Helper => match &self.serve_sim {
                Some(serve_sim) => serve_sim.install(cancel).await,
                None => Err(NotInstalled::Failed(
                    "this Nessa was told to use a serve-sim of your own".to_owned(),
                )),
            },
        }
    }
}
