use std::{
    collections::HashMap,
    future::Future,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use nessa_timer::clock;
use tokio::sync::{watch, Mutex as Turn, OwnedMutexGuard};

use crate::domain::{listed, Ask, Element, Listed, Mac, Missing, Power, SimulatorId};

use super::{
    requests::{Request, Requests},
    Apple, Helper, HelperFailure, Helpers, PowerAudit, PowerChange, PowerEnd, SimulatorError,
};

const LONGEST_WAIT: Duration = Duration::from_secs(240);

#[derive(Default)]
struct Phone {
    stops: watch::Sender<u64>,
    turn: Arc<Turn<()>>,
    helper: Turn<Option<Box<dyn Helper>>>,
}

struct Taken {
    stops: watch::Receiver<u64>,
    _turn: OwnedMutexGuard<()>,
}

pub struct Simulators {
    apple: Arc<dyn Apple>,
    helpers: Arc<dyn Helpers>,
    audit: Arc<dyn PowerAudit>,
    phones: Mutex<HashMap<SimulatorId, Arc<Phone>>>,
    requests: Requests,
}

async fn unless_stopped<T>(
    stops: &mut watch::Receiver<u64>,
    perhaps_done: bool,
    work: impl Future<Output = Result<T, SimulatorError>>,
) -> Result<T, SimulatorError> {
    tokio::select! {
        biased;
        _ = stops.changed() => Err(SimulatorError::Stopped { perhaps_done }),
        done = work => done,
    }
}

impl Phone {
    async fn turn(&self) -> Result<Taken, SimulatorError> {
        let mut stops = self.stops.subscribe();
        let turn = clock::timeout(LONGEST_WAIT, self.turn.clone().lock_owned());
        let turn = async { turn.await.map_err(|_| SimulatorError::Busy) };
        let _turn = unless_stopped(&mut stops, false, turn).await?;
        Ok(Taken { stops, _turn })
    }
}

impl Simulators {
    pub fn new(
        apple: Arc<dyn Apple>,
        helpers: Arc<dyn Helpers>,
        audit: Arc<dyn PowerAudit>,
    ) -> Arc<Self> {
        Arc::new(Self {
            apple,
            helpers,
            audit,
            phones: Mutex::default(),
            requests: Requests::default(),
        })
    }

    async fn read(&self) -> Result<Mac, SimulatorError> {
        let mut mac = self.apple.read().await?;
        if mac.missing.is_none() && !self.helpers.are_here() {
            mac.missing = Some(Missing::Helper);
        }
        Ok(mac)
    }

    pub async fn list(&self) -> Result<Listed, SimulatorError> {
        Ok(listed(self.read().await?))
    }

    fn phone(&self, id: &SimulatorId) -> Arc<Phone> {
        let mut phones = self.phones.lock().unwrap_or_else(PoisonError::into_inner);
        phones.entry(id.clone()).or_default().clone()
    }

    fn told<T>(
        &self,
        id: &SimulatorId,
        phone: Arc<Phone>,
        done: Result<T, SimulatorError>,
    ) -> Result<T, SimulatorError> {
        if let Err(SimulatorError::NotFound | SimulatorError::NotReady(_)) = done {
            let mut phones = self.phones.lock().unwrap_or_else(PoisonError::into_inner);
            if Arc::strong_count(&phone) == 2 {
                phones.remove(id);
            }
        }
        done
    }

    pub async fn start(
        self: &Arc<Self>,
        request: Request,
        id: SimulatorId,
    ) -> Result<(), SimulatorError> {
        let (all, by) = (self.clone(), request.by.clone());
        let asked = format!("start {id}");
        let work = async move {
            let phone = all.phone(&id);
            let mut taken = phone.turn().await?;
            let done = async {
                let mac = all.read().await?;
                let before = power_of(&mac, &id)?;
                if let Some(missing) = mac.missing {
                    return Err(SimulatorError::NotReady(missing));
                }
                if before == Power::On {
                    return Ok(());
                }
                let turned = unless_stopped(&mut taken.stops, false, all.apple.turn_on(&id)).await;
                all.keep(&id, (before, Power::On), &turned, by).await;
                turned
            }
            .await;
            all.told(&id, phone, done)
        };
        self.requests.once(request, &asked, work).await
    }

    pub async fn stop(
        self: &Arc<Self>,
        request: Request,
        id: SimulatorId,
    ) -> Result<(), SimulatorError> {
        let (all, by) = (self.clone(), request.by.clone());
        let asked = format!("stop {id}");
        let work = async move {
            let phone = all.phone(&id);
            phone.stops.send_modify(|stops| *stops += 1);
            let turn = phone.turn.clone().lock_owned().await;
            let done = async {
                *phone.helper.lock().await = None;
                let before = power_of(&all.apple.read().await?, &id)?;
                if before == Power::Off {
                    return Ok(());
                }
                let turned = all.apple.turn_off(&id).await;
                all.keep(&id, (before, Power::Off), &turned, by).await;
                turned
            }
            .await;
            drop(turn);
            all.told(&id, phone, done)
        };
        self.requests.once(request, &asked, work).await
    }

    pub async fn act(
        self: &Arc<Self>,
        request: Request,
        id: SimulatorId,
        input: Ask,
    ) -> Result<(), SimulatorError> {
        let all = self.clone();
        let asked = format!("{input:?} {id}");
        let work = async move { all.ask(&id, &input).await.map(drop) };
        self.requests.once(request, &asked, work).await
    }

    pub async fn screen(&self, id: &SimulatorId) -> Result<Vec<Element>, SimulatorError> {
        self.ask(id, &Ask::Describe).await
    }

    async fn ask(&self, id: &SimulatorId, ask: &Ask) -> Result<Vec<Element>, SimulatorError> {
        let phone = self.phone(id);
        let mut taken = phone.turn().await?;
        let done = unless_stopped(&mut taken.stops, true, self.with_helper(id, &phone, ask)).await;
        self.told(id, phone, done)
    }

    async fn with_helper(
        &self,
        id: &SimulatorId,
        phone: &Phone,
        ask: &Ask,
    ) -> Result<Vec<Element>, SimulatorError> {
        let mut held = phone.helper.lock().await;
        let helper = match &mut *held {
            Some(helper) => helper,
            None => held.insert(self.open(id).await?),
        };
        let failure = match helper.ask(ask).await {
            Ok(elements) => return Ok(elements),
            Err(HelperFailure::Gone) => return Err(SimulatorError::ElementGone),
            Err(failure) => failure,
        };
        *held = None;
        Err(self.why(id, failure).await)
    }

    async fn open(&self, id: &SimulatorId) -> Result<Box<dyn Helper>, SimulatorError> {
        let mac = self.read().await?;
        let power = power_of(&mac, id)?;
        if let Some(missing) = mac.missing {
            return Err(SimulatorError::NotReady(missing));
        }
        if power != Power::On {
            return Err(SimulatorError::Off);
        }
        self.helpers.open(id).await.map_err(SimulatorError::failed)
    }

    async fn why(&self, id: &SimulatorId, failure: HelperFailure) -> SimulatorError {
        match failure {
            HelperFailure::Gone => SimulatorError::ElementGone,
            HelperFailure::PerhapsDone(words) => SimulatorError::Failed {
                words,
                perhaps_done: true,
            },
            HelperFailure::NotDone(words) => {
                let on = self.apple.read().await.map(|mac| mac.power(id));
                match on {
                    Ok(Some(Power::On)) | Err(_) => SimulatorError::failed(words),
                    Ok(_) => SimulatorError::Off,
                }
            }
        }
    }

    async fn keep(
        &self,
        simulator: &SimulatorId,
        (before, asked): (Power, Power),
        turned: &Result<(), SimulatorError>,
        by: String,
    ) {
        let end = match turned {
            Ok(()) => PowerEnd::Done,
            Err(error) => PowerEnd::Failed(error.clone()),
        };
        let change = PowerChange {
            simulator: simulator.clone(),
            before,
            asked,
            end,
            by,
        };
        if let Err(error) = self.audit.record(change).await {
            tracing::error!(%error, "a simulator was turned on or off and the record of it failed");
        }
    }
}

fn power_of(mac: &Mac, id: &SimulatorId) -> Result<Power, SimulatorError> {
    match (mac.power(id), mac.missing) {
        (Some(power), _) => Ok(power),
        (None, Some(missing)) if missing != Missing::Helper => {
            Err(SimulatorError::NotReady(missing))
        }
        (None, _) => Err(SimulatorError::NotFound),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, Ordering};

    use async_trait::async_trait;
    use futures_util::FutureExt;
    use tokio::sync::Notify;

    use super::*;
    use crate::{application::Apple, domain::Simulator};

    #[derive(Default)]
    struct Slow {
        off: AtomicBool,
        may_end: Notify,
    }

    #[async_trait]
    impl Apple for Slow {
        async fn read(&self) -> Result<Mac, SimulatorError> {
            Ok(Mac {
                missing: None,
                simulators: vec![Simulator {
                    id: id(),
                    name: "iPhone".to_owned(),
                    system: crate::domain::System::ios("26.2").unwrap(),
                    power: Power::Starting,
                }],
            })
        }

        async fn turn_on(&self, _: &SimulatorId) -> Result<(), SimulatorError> {
            self.may_end.notified().await;
            Ok(())
        }

        async fn turn_off(&self, _: &SimulatorId) -> Result<(), SimulatorError> {
            self.may_end.notified().await;
            self.off.store(true, Ordering::SeqCst);
            Ok(())
        }
    }

    struct Here;

    #[async_trait]
    impl Helpers for Here {
        fn are_here(&self) -> bool {
            true
        }

        async fn open(&self, _: &SimulatorId) -> Result<Box<dyn Helper>, String> {
            Err("none".to_owned())
        }
    }

    #[async_trait]
    impl PowerAudit for Here {
        async fn record(&self, _: PowerChange) -> Result<(), String> {
            Ok(())
        }
    }

    fn id() -> SimulatorId {
        SimulatorId::parse("4F2E1B6A-0000-4000-8000-000000000001").unwrap()
    }

    fn request(id: &str) -> Request {
        Request {
            id: id.to_owned(),
            by: "person".to_owned(),
        }
    }

    fn slow() -> (Arc<Slow>, Arc<Simulators>) {
        let slow = Arc::new(Slow::default());
        let all = Simulators::new(slow.clone(), Arc::new(Here), Arc::new(Here));
        (slow, all)
    }

    #[tokio::test(start_paused = true)]
    async fn spec_sim_008_a_call_that_waits_too_long_is_refused_and_does_nothing() {
        let (slow, all) = slow();
        let first = tokio::spawn({
            let all = all.clone();
            async move { all.start(request("start"), id()).await }
        });
        tokio::task::yield_now().await;
        assert_eq!(all.screen(&id()).await, Err(SimulatorError::Busy));
        slow.may_end.notify_one();
        assert_eq!(first.await.unwrap(), Ok(()));
    }

    #[tokio::test(start_paused = true)]
    async fn spec_sim_004_a_stop_goes_on_when_who_asked_for_it_is_gone() {
        let (slow, all) = slow();
        let start = tokio::spawn({
            let all = all.clone();
            async move { all.start(request("start"), id()).await }
        });
        tokio::task::yield_now().await;
        drop(all.stop(request("stop"), id()).now_or_never());
        assert!(matches!(
            start.await.unwrap(),
            Err(SimulatorError::Stopped { .. })
        ));
        slow.may_end.notify_one();
        for _ in 0..50 {
            tokio::task::yield_now().await;
        }
        assert!(slow.off.load(Ordering::SeqCst));
    }
}
