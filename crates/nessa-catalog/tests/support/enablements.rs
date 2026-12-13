use nessa_catalog::application::EnablementStore;
use nessa_types::agents::{AgentId, EnabledLaunch};
use std::collections::BTreeMap;
use std::sync::Mutex;

#[derive(Default)]
pub struct Enablements {
    pub saved: Mutex<BTreeMap<AgentId, EnabledLaunch>>,
    pub failing: Mutex<bool>,
    pub unreadable: Mutex<bool>,
    pub saves: Mutex<usize>,
}

impl EnablementStore for Enablements {
    fn load(&self) -> Result<BTreeMap<AgentId, EnabledLaunch>, String> {
        if *self.unreadable.lock().unwrap() {
            return Err("enablement.json does not parse".into());
        }
        Ok(self.saved.lock().unwrap().clone())
    }

    fn save(&self, enablements: &BTreeMap<AgentId, EnabledLaunch>) -> Result<(), String> {
        *self.saves.lock().unwrap() += 1;
        if *self.failing.lock().unwrap() {
            return Err("the disk is full".into());
        }
        *self.saved.lock().unwrap() = enablements.clone();
        Ok(())
    }
}
