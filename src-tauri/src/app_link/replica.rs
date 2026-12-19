use crate::host::GatewayStartup;
use crate::updater::Release;

use super::NessaState;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Replica {
    nessa: NessaState,
    revision: u64,
    installing: Option<u64>,
    session: Option<u64>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Applied {
    pub above_setup: Option<bool>,
    pub offered: Option<Release>,
    pub withdrawn: bool,
    pub gateway: Option<GatewayStartup>,
    pub recorded: bool,
    pub install_lost: bool,
}

impl Default for Replica {
    fn default() -> Self {
        Self {
            nessa: NessaState::unconnected(),
            revision: 0,
            installing: None,
            session: None,
        }
    }
}

impl Replica {
    pub fn above_setup(&self) -> bool {
        self.nessa.above_setup
    }

    pub fn update(&self) -> Option<Release> {
        self.nessa.update.clone()
    }

    pub fn gateway(&self) -> GatewayStartup {
        with_revision(&self.nessa.gateway, self.revision)
    }

    pub fn connected(&mut self, session: u64) -> Applied {
        self.session = Some(session);
        let install_lost = self.installing.is_some_and(|asked_of| asked_of != session);
        if install_lost {
            self.installing = None;
        }
        Applied {
            install_lost,
            ..Applied::default()
        }
    }

    pub fn state(&mut self, state: NessaState) -> Applied {
        if self.session.is_none() {
            return Applied::default();
        }
        let recorded = state.setups_recorded != self.nessa.setups_recorded;
        Applied {
            recorded,
            ..self.replace(state)
        }
    }

    pub fn disconnected(&mut self) -> Applied {
        self.session = None;
        self.replace(NessaState::unconnected())
    }

    pub fn install_asked(&mut self) {
        self.installing = self.session;
    }

    pub fn install_failed(&mut self) {
        self.installing = None;
    }

    pub fn install_lost(&mut self) -> bool {
        self.session.is_none() && self.installing.take().is_some()
    }

    fn replace(&mut self, state: NessaState) -> Applied {
        let above_setup =
            (state.above_setup != self.nessa.above_setup).then_some(state.above_setup);
        let withdrawn = self.nessa.update.is_some() && state.update.is_none();
        let offered = state
            .update
            .clone()
            .filter(|release| self.nessa.update.as_ref() != Some(release));
        let gateway = (state.gateway != self.nessa.gateway).then(|| {
            self.revision += 1;
            with_revision(&state.gateway, self.revision)
        });
        self.nessa = state;
        Applied {
            above_setup,
            offered,
            withdrawn,
            gateway,
            recorded: false,
            install_lost: false,
        }
    }
}

fn with_revision(startup: &GatewayStartup, revision: u64) -> GatewayStartup {
    match startup.clone() {
        GatewayStartup::Unmanaged { .. } => GatewayStartup::Unmanaged { revision },
        GatewayStartup::Starting { step, .. } => GatewayStartup::Starting { revision, step },
        GatewayStartup::Ready { .. } => GatewayStartup::Ready { revision },
        GatewayStartup::Failed { message, .. } => GatewayStartup::Failed { revision, message },
    }
}

#[cfg(test)]
mod tests {
    use super::{Applied, Replica};
    use crate::app_link::NessaState;
    use crate::host::{GatewayStartup, StartupStep};
    use crate::updater::Release;

    fn release(version: &str) -> Release {
        serde_json::from_value(
            serde_json::json!({ "from": "1.0.0", "version": version, "notes": null }),
        )
        .expect("a release reads")
    }

    fn state(above_setup: bool, update: Option<Release>, gateway: GatewayStartup) -> NessaState {
        NessaState {
            above_setup,
            update,
            gateway,
            setups_recorded: 0,
        }
    }

    fn revision(startup: &GatewayStartup) -> u64 {
        match startup {
            GatewayStartup::Unmanaged { revision }
            | GatewayStartup::Starting { revision, .. }
            | GatewayStartup::Ready { revision }
            | GatewayStartup::Failed { revision, .. } => *revision,
        }
    }

    #[test]
    fn a_state_before_the_link_is_up_changes_nothing() {
        let mut replica = Replica::default();
        let applied = replica.state(state(true, None, GatewayStartup::Ready { revision: 4 }));
        assert_eq!(applied, Applied::default());
        assert!(!replica.above_setup());
    }

    #[test]
    fn the_panel_numbers_gateway_startup_itself_so_a_restarted_nessa_is_never_older() {
        let mut replica = Replica::default();
        replica.connected(1);
        let first = replica
            .state(state(false, None, GatewayStartup::Ready { revision: 9 }))
            .gateway
            .expect("the first startup is shown");
        replica.disconnected();
        replica.connected(2);
        let restarted = replica
            .state(state(
                false,
                None,
                GatewayStartup::Starting {
                    revision: 1,
                    step: StartupStep::Preparing,
                },
            ))
            .gateway
            .expect("the restarted startup is shown");
        assert!(revision(&restarted) > revision(&first));
        assert_eq!(revision(&replica.gateway()), revision(&restarted));
    }

    #[test]
    fn the_same_state_twice_announces_nothing_the_second_time() {
        let mut replica = Replica::default();
        replica.connected(1);
        let same = state(
            true,
            Some(release("1.2.0")),
            GatewayStartup::Ready { revision: 2 },
        );
        let first = replica.state(same.clone());
        assert_eq!(first.above_setup, Some(true));
        assert_eq!(first.offered, Some(release("1.2.0")));
        assert!(first.gateway.is_some());
        assert_eq!(replica.state(same), Applied::default());
    }

    #[test]
    fn losing_nessa_lowers_the_panel_and_withdraws_the_update() {
        let mut replica = Replica::default();
        replica.connected(1);
        replica.state(state(
            true,
            Some(release("1.2.0")),
            GatewayStartup::Ready { revision: 2 },
        ));
        let applied = replica.disconnected();
        assert_eq!(applied.above_setup, Some(false));
        assert!(
            applied.withdrawn,
            "the panel page is told the offer is gone"
        );
        assert_eq!(replica.update(), None);
        assert!(matches!(
            replica.gateway(),
            GatewayStartup::Unmanaged { .. }
        ));
        assert_eq!(
            replica.state(state(true, None, GatewayStartup::Ready { revision: 3 })),
            Applied::default()
        );
    }

    #[test]
    fn an_install_that_outlives_its_nessa_is_reported_lost_once() {
        let mut replica = Replica::default();
        replica.connected(1);
        replica.install_asked();
        assert!(!replica.install_lost(), "Nessa is still there");
        replica.disconnected();
        assert!(replica.install_lost());
        assert!(!replica.install_lost());
    }

    #[test]
    fn a_nessa_that_comes_back_on_this_build_did_not_install() {
        let mut replica = Replica::default();
        replica.connected(1);
        replica.install_asked();
        replica.disconnected();
        assert!(replica.connected(2).install_lost);
        assert!(!replica.install_lost());
    }

    #[test]
    fn a_refused_install_is_not_reported_again_when_nessa_goes() {
        let mut replica = Replica::default();
        replica.connected(1);
        replica.install_asked();
        replica.install_failed();
        replica.disconnected();
        assert!(!replica.install_lost());
    }

    #[test]
    fn the_same_nessa_reconnecting_keeps_its_install_in_flight() {
        let mut replica = Replica::default();
        replica.connected(1);
        replica.install_asked();
        replica.disconnected();
        assert!(!replica.connected(1).install_lost);
        replica.disconnected();
        assert!(replica.install_lost());
    }

    #[test]
    fn each_setup_nessa_records_is_announced_once() {
        let mut replica = Replica::default();
        replica.connected(1);
        let recorded = |count| NessaState {
            setups_recorded: count,
            ..NessaState::unconnected()
        };
        assert!(!replica.state(recorded(0)).recorded);
        assert!(replica.state(recorded(1)).recorded);
        assert!(!replica.state(recorded(1)).recorded);
        assert!(!replica.disconnected().recorded);
    }
}
