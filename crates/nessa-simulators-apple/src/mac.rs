use std::{path::PathBuf, sync::Arc};

use nessa_simulators::application::{Audit, Simulators};

use crate::{
    AppleInstaller, MakeArchives, Models, NodeHelpers, OwnHand, ProgramEnv, ServeSim, Xcode, Xcrun,
    POWER_TIME, SETTLE_TIME, START_SCREEN_TIME,
};

pub struct OnThisMac {
    pub xcrun: Option<PathBuf>,
    pub xcode: Option<PathBuf>,
    pub node: PathBuf,
    pub serve_sim: Option<PathBuf>,
    pub folder: PathBuf,
    pub env: ProgramEnv,
    pub archives: MakeArchives,
    pub audit: Arc<dyn Audit>,
}

impl OnThisMac {
    pub fn simulators(self) -> Arc<Simulators> {
        let own = ServeSim {
            folder: self.folder.clone(),
            archives: self.archives,
        };
        let at = self.serve_sim.clone().unwrap_or_else(|| own.at());
        let on_a_mac = || cfg!(target_os = "macos").then(|| "/usr/bin/xcrun".into());
        let xcode = Xcode::on_this_mac(self.env, self.xcode);
        let env = xcode.program_env();
        let xcrun = Arc::new(Xcrun {
            program: self.xcrun.or_else(on_a_mac),
            xcode,
            power_time: POWER_TIME,
            start_screen_time: START_SCREEN_TIME,
            settle_time: SETTLE_TIME,
            models: Models::default(),
        });
        let helpers = NodeHelpers {
            node: self.node,
            serve_sim: at,
            folder: self.folder.join("helper"),
            env,
            own_hand: OwnHand {
                xcrun: xcrun.clone(),
                folder: self.folder.join("hand"),
            },
        };
        let installer = AppleInstaller {
            xcrun: xcrun.clone(),
            serve_sim: self.serve_sim.is_none().then_some(own),
        };
        Simulators::new(xcrun, Arc::new(helpers), Arc::new(installer), self.audit)
    }
}
