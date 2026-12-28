#![allow(clippy::disallowed_types)]
use std::{
    future::Future,
    sync::{Arc, Mutex},
};
use tokio::sync::watch;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Serving,
    Scheduled,
    Restarting,
    Stopping,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RestartEnd {
    Exec,
    ExecFailed,
    Cancelled,
}

pub type RestartReport = Box<dyn Fn(RestartEnd) + Send + Sync>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scheduled {
    Held,
    AlreadyHeld,
    Refused,
}

struct Holder {
    command: Option<String>,
    report: RestartReport,
}

pub struct SelfRestart {
    phase: watch::Sender<Phase>,
    holder: Mutex<Option<Holder>>,
}

impl Default for SelfRestart {
    fn default() -> Self {
        Self {
            phase: watch::channel(Phase::Serving).0,
            holder: Mutex::new(None),
        }
    }
}

impl SelfRestart {
    pub fn schedule(&self, report: RestartReport) -> bool {
        self.hold(None, report) == Scheduled::Held
    }

    pub fn schedule_for(&self, command: &str, report: RestartReport) -> Scheduled {
        self.hold(Some(command.to_owned()), report)
    }

    pub fn holds(&self, command: &str) -> bool {
        let holder = self
            .holder
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        *self.phase.borrow() != Phase::Stopping
            && holder
                .as_ref()
                .is_some_and(|held| held.command.as_deref() == Some(command))
    }

    fn hold(&self, command: Option<String>, report: RestartReport) -> Scheduled {
        let mut holder = self
            .holder
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        let held = self.phase.send_if_modified(|phase| {
            let serving = *phase == Phase::Serving;
            if serving {
                *phase = Phase::Scheduled;
            }
            serving
        });
        if held {
            *holder = Some(Holder { command, report });
            return Scheduled::Held;
        }
        let stopping = *self.phase.borrow() == Phase::Stopping;
        let same = holder
            .as_ref()
            .is_some_and(|held| command.is_some() && held.command == command);
        if same && !stopping {
            Scheduled::AlreadyHeld
        } else {
            Scheduled::Refused
        }
    }

    pub fn finish(&self, end: RestartEnd) {
        if let Some(holder) = self
            .holder
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .as_ref()
        {
            (holder.report)(end);
        }
    }

    pub fn serving(&self) -> bool {
        *self.phase.borrow() == Phase::Serving
    }

    pub fn request(&self) {
        self.phase.send_if_modified(|phase| {
            let held = *phase == Phase::Scheduled;
            if held {
                *phase = Phase::Restarting;
            }
            held
        });
    }

    pub fn stop(&self) {
        self.phase.send_replace(Phase::Stopping);
    }

    pub fn stop_unless_restarting(&self) {
        self.phase.send_if_modified(|phase| {
            let ends = *phase != Phase::Restarting;
            if ends {
                *phase = Phase::Stopping;
            }
            ends
        });
    }

    pub fn restarts(&self) -> bool {
        *self.phase.borrow() == Phase::Restarting
    }

    pub fn requested(&self) -> impl std::future::Future<Output = ()> + Send + 'static {
        let mut phase = self.phase.subscribe();
        async move {
            if phase
                .wait_for(|phase| *phase == Phase::Restarting)
                .await
                .is_err()
            {
                std::future::pending::<()>().await;
            }
        }
    }
}

pub fn stop_or_restart(
    signal: impl Future<Output = ()> + Send + 'static,
    restart: Arc<SelfRestart>,
) -> impl Future<Output = ()> + Send + 'static {
    let requested = restart.requested();
    async move {
        let mut signal = Box::pin(signal);
        tokio::select! {
            () = &mut signal => restart.stop(),
            () = requested => {
                tokio::spawn(async move {
                    signal.await;
                    restart.stop();
                });
            }
        }
    }
}

#[cfg(unix)]
pub fn exec_again() -> std::io::Error {
    use std::os::unix::process::CommandExt;
    match std::env::current_exe() {
        Ok(executable) => std::process::Command::new(executable)
            .args(std::env::args_os().skip(1))
            .exec(),
        Err(error) => error,
    }
}

#[cfg(test)]
mod tests {
    use super::{stop_or_restart, RestartEnd, Scheduled, SelfRestart};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    fn quiet() -> super::RestartReport {
        Box::new(|_| {})
    }

    #[tokio::test]
    async fn a_request_resolves_waiters_before_and_after_it() {
        let restart = SelfRestart::default();
        let early = restart.requested();
        assert!(restart.schedule(quiet()));
        assert!(
            tokio::time::timeout(Duration::from_millis(20), restart.requested())
                .await
                .is_err(),
            "held, not asked yet"
        );
        restart.request();
        assert!(restart.restarts());
        tokio::time::timeout(Duration::from_secs(1), early)
            .await
            .expect("a waiter from before the request resolves");
        tokio::time::timeout(Duration::from_secs(1), restart.requested())
            .await
            .expect("a waiter from after the request resolves");
    }

    #[test]
    fn a_request_without_a_held_restart_does_nothing() {
        let restart = SelfRestart::default();
        restart.request();
        assert!(!restart.restarts());
        assert!(restart.serving());
    }

    #[test]
    fn one_restart_is_held_at_a_time() {
        let restart = SelfRestart::default();
        assert!(restart.schedule(quiet()));
        assert!(!restart.serving());
        assert!(!restart.schedule(quiet()), "a second change waits");
    }

    #[test]
    fn a_stop_before_the_request_cancels_the_restart() {
        let restart = SelfRestart::default();
        assert!(restart.schedule(quiet()));
        restart.stop();
        restart.request();
        assert!(!restart.restarts());
        assert!(!restart.schedule(quiet()), "nothing is held once stopping");
    }

    #[test]
    fn a_stop_during_the_restart_s_drain_wins() {
        let restart = SelfRestart::default();
        assert!(restart.schedule(quiet()));
        restart.request();
        assert!(restart.restarts());
        restart.stop();
        assert!(!restart.restarts());
    }

    #[test]
    fn a_run_ending_on_its_own_closes_a_held_restart_only() {
        let held = SelfRestart::default();
        assert!(held.schedule(quiet()));
        held.stop_unless_restarting();
        held.request();
        assert!(!held.restarts());
        let asked = SelfRestart::default();
        assert!(asked.schedule(quiet()));
        asked.request();
        asked.stop_unless_restarting();
        assert!(asked.restarts());
    }

    #[test]
    fn a_retry_of_the_holding_command_is_told_it_holds_the_restart() {
        let restart = SelfRestart::default();
        assert!(!restart.holds("r1"));
        assert_eq!(restart.schedule_for("r1", quiet()), Scheduled::Held);
        assert!(restart.holds("r1") && !restart.holds("r2"));
        assert_eq!(restart.schedule_for("r1", quiet()), Scheduled::AlreadyHeld);
        assert_eq!(restart.schedule_for("r2", quiet()), Scheduled::Refused);
        assert!(!restart.schedule(quiet()));
        restart.request();
        assert_eq!(restart.schedule_for("r1", quiet()), Scheduled::AlreadyHeld);
        assert!(restart.holds("r1"));
        restart.stop();
        assert!(!restart.holds("r1"));
        assert_eq!(restart.schedule_for("r1", quiet()), Scheduled::Refused);
        let unnamed = SelfRestart::default();
        assert!(unnamed.schedule(quiet()));
        assert_eq!(unnamed.schedule_for("r1", quiet()), Scheduled::Refused);
    }

    #[test]
    fn the_held_restart_is_told_how_it_ended() {
        let restart = SelfRestart::default();
        restart.finish(RestartEnd::Exec);
        let told = Arc::new(Mutex::new(Vec::new()));
        let seen = told.clone();
        assert!(restart.schedule(Box::new(move |end| seen.lock().unwrap().push(end))));
        assert!(!restart.schedule(quiet()), "the first report stays");
        restart.finish(RestartEnd::Exec);
        restart.finish(RestartEnd::ExecFailed);
        assert_eq!(
            *told.lock().unwrap(),
            [RestartEnd::Exec, RestartEnd::ExecFailed]
        );
    }

    #[tokio::test]
    async fn a_signal_during_the_restart_s_drain_still_stops_for_good() {
        let restart = Arc::new(SelfRestart::default());
        let (signal, signalled) = tokio::sync::oneshot::channel::<()>();
        let stop = stop_or_restart(
            async move {
                let _ = signalled.await;
            },
            restart.clone(),
        );
        assert!(restart.schedule(quiet()));
        restart.request();
        tokio::time::timeout(Duration::from_secs(1), stop)
            .await
            .expect("the restart stops the run");
        assert!(restart.restarts());
        signal.send(()).unwrap();
        tokio::time::timeout(Duration::from_secs(1), async {
            while restart.restarts() {
                tokio::task::yield_now().await;
            }
        })
        .await
        .expect("the signal is still heard during the drain");
    }

    #[tokio::test]
    async fn a_signal_first_stops_the_run_and_cancels_what_is_held() {
        let restart = Arc::new(SelfRestart::default());
        assert!(restart.schedule(quiet()));
        let stop = stop_or_restart(async {}, restart.clone());
        tokio::time::timeout(Duration::from_secs(1), stop)
            .await
            .unwrap();
        restart.request();
        assert!(!restart.restarts());
    }
}
