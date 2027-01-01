use std::{
    collections::HashMap,
    future::Future,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, PoisonError,
    },
    time::Duration,
};

use nessa_timer::clock;
use tokio::sync::{watch, Mutex as Turn, OwnedMutexGuard};

use crate::domain::{listed, Ask, Element, Listed, Look, Mac, Power, SimulatorId, Spot, Told};

use super::{
    installs::Installs,
    requests::{Request, Requests},
    Apple, Audit, Change, Helper, HelperFailure, Helpers, Installer, Picture, PowerChange,
    PowerEnd, Repair, SimulatorError,
};

const MOST_FAILURES: u8 = 3;
const LONGEST_WAIT: Duration = Duration::from_secs(240);

#[derive(Default)]
struct Phone {
    stops: watch::Sender<u64>,
    may_still_start: AtomicBool,
    is_half_repaired: AtomicBool,
    has_refused_touch: AtomicBool,
    turn: Arc<Turn<()>>,
    helper: Turn<Option<Held>>,
}

struct Held {
    helper: Box<dyn Helper>,
    failures: u8,
    watched: Arc<()>,
}

struct Taken {
    stops: watch::Receiver<u64>,
    _turn: OwnedMutexGuard<()>,
}

pub struct Watched {
    stops: watch::Receiver<u64>,
    picture: Box<dyn Picture>,
    _watched: Arc<()>,
}

pub struct Simulators {
    apple: Arc<dyn Apple>,
    helpers: Arc<dyn Helpers>,
    pub(super) installer: Arc<dyn Installer>,
    audit: Arc<dyn Audit>,
    phones: Mutex<HashMap<SimulatorId, Arc<Phone>>>,
    pub(super) installs: Installs,
    pub(super) requests: Requests,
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

impl Watched {
    pub fn stopped(&self) -> impl Future<Output = ()> + Send + 'static {
        let mut stops = self.stops.clone();
        async move { drop(stops.changed().await) }
    }

    pub async fn next(&mut self) -> Option<Vec<u8>> {
        tokio::select! {
            biased;
            _ = self.stops.changed() => None,
            packet = self.picture.next() => packet,
        }
    }
}

impl Phone {
    async fn turn(&self) -> Result<Taken, SimulatorError> {
        let mut stops = self.stops.subscribe();
        let _turn = unless_stopped(&mut stops, false, self.next()).await?;
        Ok(Taken { stops, _turn })
    }

    async fn next(&self) -> Result<OwnedMutexGuard<()>, SimulatorError> {
        let turn = clock::timeout(LONGEST_WAIT, self.turn.clone().lock_owned());
        turn.await.map_err(|_| SimulatorError::Busy)
    }
}

impl Simulators {
    pub fn new(
        apple: Arc<dyn Apple>,
        helpers: Arc<dyn Helpers>,
        installer: Arc<dyn Installer>,
        audit: Arc<dyn Audit>,
    ) -> Arc<Self> {
        Arc::new(Self {
            apple,
            helpers,
            installer,
            audit,
            phones: Mutex::default(),
            installs: Installs::default(),
            requests: Requests::default(),
        })
    }

    pub(super) async fn read(&self) -> Result<Mac, SimulatorError> {
        let mut mac = self.apple.read().await?;
        if mac.missing.is_none() {
            mac.missing = self.helpers.missing().await;
        }
        Ok(mac)
    }

    pub async fn list(&self) -> Result<Listed, SimulatorError> {
        let mac = self.read().await?;
        self.record_again().await;
        let install = self.installs.told(mac.missing);
        Ok(listed(mac, install))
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
            if Arc::strong_count(&phone) == 2
                && !phone.may_still_start.load(Ordering::Relaxed)
                && !phone.is_half_repaired.load(Ordering::Relaxed)
            {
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
        let (all, asker) = (self.clone(), request.clone());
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
                let change = PowerChange::asked(&id, before, Power::On, asker);
                if !all.is_kept(Change::Power(change.clone())).await {
                    return Err(SimulatorError::failed(
                        "the record of who asked could not be written, so it was not turned on",
                    ));
                }
                let turned = unless_stopped(&mut taken.stops, true, all.apple.turn_on(&id)).await;
                let may_still_start = matches!(&turned, Err(error) if error.is_final());
                phone
                    .may_still_start
                    .store(may_still_start, Ordering::Relaxed);
                all.ended(change, true, turned).await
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
        let (all, asker) = (self.clone(), request.clone());
        let asked = format!("stop {id}");
        let work = async move {
            let phone = all.phone(&id);
            phone.stops.send_modify(|stops| *stops += 1);
            let turn = phone.next().await?;
            let done = async {
                *phone.helper.lock().await = None;
                let mut before = power_of(&all.apple.read().await?, &id)?;
                if before == Power::Off {
                    if !phone.may_still_start.load(Ordering::Relaxed) {
                        return Ok(());
                    }
                    before = Power::Starting;
                }
                let change = PowerChange::asked(&id, before, Power::Off, asker);
                let asked_is_kept = all.is_kept(Change::Power(change.clone())).await;
                let turned = all.apple.turn_off(&id).await;
                if turned.is_ok() {
                    phone.may_still_start.store(false, Ordering::Relaxed);
                }
                all.ended(change, asked_is_kept, turned).await
            }
            .await;
            drop(turn);
            all.told(&id, phone, done)
        };
        self.requests.once(request, &asked, work).await
    }

    pub async fn repair(
        self: &Arc<Self>,
        request: Request,
        id: SimulatorId,
    ) -> Result<(), SimulatorError> {
        let (all, asker) = (self.clone(), request.clone());
        let asked = format!("repair {id}");
        let work = async move {
            let phone = all.phone(&id);
            let mut taken = phone.turn().await?;
            let done = async {
                all.is_on(&id).await?;
                let is_half_done = phone.is_half_repaired.load(Ordering::Relaxed);
                if !all.apple.touch_is_off(&id).await? && !is_half_done {
                    let open = all.answers(&id, &phone);
                    return unless_stopped(&mut taken.stops, false, open).await;
                }
                let mut change = Repair {
                    simulator: id.clone(),
                    end: None,
                    request: asker,
                };
                if !all.is_kept(Change::Repair(change.clone())).await {
                    return Err(SimulatorError::failed(
                        "the record of who asked could not be written, so nothing was repaired",
                    ));
                }
                phone.is_half_repaired.store(true, Ordering::Relaxed);
                let work = all.apple.repair_touch(&id);
                let repaired = unless_stopped(&mut taken.stops, true, work).await;
                phone
                    .is_half_repaired
                    .store(repaired.is_err(), Ordering::Relaxed);
                *phone.helper.lock().await = None;
                change.end = Some(match &repaired {
                    Ok(()) => PowerEnd::Done,
                    Err(error) => PowerEnd::Failed(error.clone()),
                });
                let end_is_kept = all.is_kept(Change::Repair(change)).await;
                repaired?;
                if !end_is_kept {
                    return Err(SimulatorError::perhaps(
                        "it was repaired, and the record of it could not be written",
                    ));
                }
                if all.apple.touch_is_off(&id).await? {
                    return Err(SimulatorError::TouchOff { perhaps_done: true });
                }
                unless_stopped(&mut taken.stops, true, all.answers(&id, &phone)).await
            }
            .await;
            all.told(&id, phone, done)
        };
        self.requests.once(request, &asked, work).await
    }

    pub async fn act(
        self: &Arc<Self>,
        request: Request,
        id: SimulatorId,
        input: Ask,
    ) -> Result<Option<Spot>, SimulatorError> {
        let all = self.clone();
        let asked = format!("{input:?} {id}");
        let work = async move { all.ask(&id, &input).await.map(|told| told.at) };
        self.requests.touch_once(request, &asked, work).await
    }

    pub async fn touch(
        &self,
        id: &SimulatorId,
        touch: String,
        step: u64,
        at: Spot,
        lifted: bool,
    ) -> Result<(), SimulatorError> {
        let ask = Ask::Touch {
            touch,
            step,
            at,
            lifted,
        };
        self.ask(id, &ask).await.map(drop)
    }

    pub async fn tap(
        self: &Arc<Self>,
        request: Request,
        id: SimulatorId,
        tap: Ask,
    ) -> Result<Spot, SimulatorError> {
        let at = self.act(request, id, tap).await?;
        at.ok_or_else(|| SimulatorError::perhaps("the simulator did not say where it touched"))
    }

    pub async fn screen(&self, id: &SimulatorId) -> Result<Vec<Element>, SimulatorError> {
        Ok(self.ask(id, &Ask::Describe).await?.elements)
    }

    pub async fn picture(
        &self,
        id: &SimulatorId,
        most_bytes: usize,
    ) -> Result<Vec<u8>, SimulatorError> {
        let phone = self.phone(id);
        let mut taken = phone.turn().await?;
        let look = async {
            self.is_on(id).await?;
            self.apple.picture(id, most_bytes).await
        };
        let done = unless_stopped(&mut taken.stops, false, look).await;
        self.told(id, phone, done)
    }

    pub async fn look(&self, id: &SimulatorId) -> Result<Look, SimulatorError> {
        let phone = self.phone(id);
        let mut taken = phone.turn().await?;
        let read = async {
            self.is_on(id).await?;
            self.apple.read_look(id).await
        };
        let done = unless_stopped(&mut taken.stops, false, read).await;
        self.told(id, phone, done)
    }

    pub async fn set_look(
        self: &Arc<Self>,
        request: Request,
        id: SimulatorId,
        look: Look,
    ) -> Result<(), SimulatorError> {
        let all = self.clone();
        let asked = format!("{look:?} {id}");
        let work = async move {
            let phone = all.phone(&id);
            let mut taken = phone.turn().await?;
            let set = async {
                all.is_on(&id).await?;
                all.apple.set_look(&id, look).await
            };
            let done = unless_stopped(&mut taken.stops, true, set).await;
            all.told(&id, phone, done)
        };
        self.requests.once(request, &asked, work).await
    }

    async fn ask(&self, id: &SimulatorId, ask: &Ask) -> Result<Told, SimulatorError> {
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
    ) -> Result<Told, SimulatorError> {
        let mut held = phone.helper.lock().await;
        let done = self.held(id, &mut held).await?.helper.ask(ask).await;
        if matches!(done, Err(HelperFailure::TouchOff { .. })) {
            phone.has_refused_touch.store(true, Ordering::Relaxed);
        }
        self.kept_if_well(id, &mut held, done).await
    }

    pub async fn watch(&self, id: &SimulatorId) -> Result<Watched, SimulatorError> {
        let phone = self.phone(id);
        let mut taken = phone.turn().await?;
        let opened = async {
            let mut held = phone.helper.lock().await;
            let from = self.held(id, &mut held).await?;
            let watched = from.watched.clone();
            let done = from.helper.picture().await;
            let is_alone = Arc::strong_count(&watched) == 2;
            if done.is_err() && is_alone {
                *held = None;
            }
            let picture = self.kept_if_well(id, &mut held, done).await?;
            Ok((picture, watched))
        };
        let done = unless_stopped(&mut taken.stops, false, opened).await;
        let done = done.map(|(picture, watched)| Watched {
            stops: taken.stops.clone(),
            picture,
            _watched: watched,
        });
        self.told(id, phone, done)
    }

    async fn answers(&self, id: &SimulatorId, phone: &Phone) -> Result<(), SimulatorError> {
        let mut held = phone.helper.lock().await;
        if phone.has_refused_touch.swap(false, Ordering::Relaxed) {
            *held = None;
        }
        self.held(id, &mut held).await.map(drop)
    }

    async fn held<'a>(
        &self,
        id: &SimulatorId,
        held: &'a mut Option<Held>,
    ) -> Result<&'a mut Held, SimulatorError> {
        match held {
            Some(held) => Ok(held),
            None => Ok(held.insert(Held {
                helper: self.open(id).await?,
                failures: 0,
                watched: Arc::default(),
            })),
        }
    }

    async fn kept_if_well<T>(
        &self,
        id: &SimulatorId,
        held: &mut Option<Held>,
        done: Result<T, HelperFailure>,
    ) -> Result<T, SimulatorError> {
        let failures = match &done {
            Ok(_) => Some(0),
            Err(
                HelperFailure::Gone | HelperFailure::TouchOff { .. } | HelperFailure::Refused(_),
            ) => held.as_ref().map(|held| held.failures),
            Err(HelperFailure::NotDone(_) | HelperFailure::PerhapsDone(_)) => {
                held.as_ref().map(|held| held.failures + 1)
            }
            Err(HelperFailure::Lost { .. }) => None,
        };
        match (failures, held.as_mut()) {
            (Some(failures), Some(kept)) if failures < MOST_FAILURES => kept.failures = failures,
            _ => *held = None,
        }
        match done {
            Ok(done) => Ok(done),
            Err(failure) => Err(self.why(id, failure).await),
        }
    }

    async fn is_on(&self, id: &SimulatorId) -> Result<(), SimulatorError> {
        let mac = self.read().await?;
        let power = power_of(&mac, id)?;
        if let Some(missing) = mac.missing {
            return Err(SimulatorError::NotReady(missing));
        }
        if power != Power::On {
            return Err(SimulatorError::Off);
        }
        Ok(())
    }

    async fn open(&self, id: &SimulatorId) -> Result<Box<dyn Helper>, SimulatorError> {
        self.is_on(id).await?;
        self.helpers.open(id).await.map_err(SimulatorError::failed)
    }

    async fn why(&self, id: &SimulatorId, failure: HelperFailure) -> SimulatorError {
        match failure {
            HelperFailure::Gone => SimulatorError::ElementGone,
            HelperFailure::TouchOff { perhaps_done } => SimulatorError::TouchOff { perhaps_done },
            HelperFailure::PerhapsDone(words)
            | HelperFailure::Lost {
                words,
                perhaps_done: true,
            } => SimulatorError::perhaps(words),
            HelperFailure::Refused(words)
            | HelperFailure::NotDone(words)
            | HelperFailure::Lost { words, .. } => {
                let on = self.apple.read().await.map(|mac| mac.power(id));
                match on {
                    Ok(Some(Power::On)) | Err(_) => SimulatorError::failed(words),
                    Ok(_) => SimulatorError::Off,
                }
            }
        }
    }

    pub(super) async fn is_kept(&self, change: Change) -> bool {
        let kept = self.audit.record(change).await;
        if let Err(error) = &kept {
            tracing::error!(%error, "a record of a change to the simulators could not be written");
        }
        kept.is_ok()
    }

    async fn ended(
        &self,
        mut change: PowerChange,
        asked_is_kept: bool,
        turned: Result<(), SimulatorError>,
    ) -> Result<(), SimulatorError> {
        change.end = Some(match &turned {
            Ok(()) => PowerEnd::Done,
            Err(error) => PowerEnd::Failed(error.clone()),
        });
        let end_is_kept = self.is_kept(Change::Power(change.clone())).await;
        turned?;
        if asked_is_kept && end_is_kept {
            return Ok(());
        }
        Err(SimulatorError::perhaps(format!(
            "it was turned {}, and the record of it could not be written",
            change.asked.as_str()
        )))
    }
}

fn power_of(mac: &Mac, id: &SimulatorId) -> Result<Power, SimulatorError> {
    match (mac.power(id), mac.missing) {
        (Some(power), _) => Ok(power),
        (None, Some(missing)) if !missing.has_simulators() => {
            Err(SimulatorError::NotReady(missing))
        }
        (None, _) => Err(SimulatorError::NotFound),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicUsize;

    use async_trait::async_trait;
    use futures_util::FutureExt;
    use tokio::sync::Notify;

    use super::*;
    use crate::{
        application::{Apple, Cancel, NotInstalled},
        domain::{Missing, Part, Simulator},
    };

    #[derive(Default)]
    struct Slow {
        off: AtomicBool,
        is_off: AtomicBool,
        is_gone: AtomicBool,
        may_be_on: AtomicBool,
        turned_off: AtomicUsize,
        may_end: Notify,
    }

    #[async_trait]
    impl Apple for Slow {
        async fn read(&self) -> Result<Mac, SimulatorError> {
            if self.is_gone.load(Ordering::SeqCst) {
                return Ok(Mac::default());
            }
            Ok(Mac {
                simulators: vec![Simulator {
                    id: id(),
                    name: "iPhone".to_owned(),
                    system: crate::domain::System::ios("26.2").unwrap(),
                    power: if self.is_off.load(Ordering::SeqCst) {
                        Power::Off
                    } else {
                        Power::Starting
                    },
                    model: None,
                }],
                ..Mac::default()
            })
        }

        async fn turn_on(&self, _: &SimulatorId) -> Result<(), SimulatorError> {
            if self.may_be_on.load(Ordering::SeqCst) {
                return Err(SimulatorError::perhaps("it took too long"));
            }
            self.may_end.notified().await;
            Ok(())
        }

        async fn turn_off(&self, _: &SimulatorId) -> Result<(), SimulatorError> {
            self.turned_off.fetch_add(1, Ordering::SeqCst);
            self.may_end.notified().await;
            self.off.store(true, Ordering::SeqCst);
            Ok(())
        }

        async fn touch_is_off(&self, _: &SimulatorId) -> Result<bool, SimulatorError> {
            Ok(true)
        }

        async fn repair_touch(&self, _: &SimulatorId) -> Result<(), SimulatorError> {
            Ok(())
        }

        async fn read_look(&self, _: &SimulatorId) -> Result<Look, SimulatorError> {
            Ok(Look::default())
        }

        async fn set_look(&self, _: &SimulatorId, _: Look) -> Result<(), SimulatorError> {
            Ok(())
        }

        async fn picture(&self, _: &SimulatorId, _: usize) -> Result<Vec<u8>, SimulatorError> {
            Ok(Vec::new())
        }
    }

    struct Here;

    #[async_trait]
    impl Helpers for Here {
        async fn missing(&self) -> Option<Missing> {
            None
        }

        async fn open(&self, _: &SimulatorId) -> Result<Box<dyn Helper>, String> {
            Err("none".to_owned())
        }
    }

    #[async_trait]
    impl Installer for Here {
        async fn install(
            &self,
            _: Part,
            _: &(dyn Fn(u8) + Send + Sync),
            _: Cancel,
        ) -> Result<(), NotInstalled> {
            Err(NotInstalled::Cancelled)
        }
    }

    #[async_trait]
    impl Audit for Here {
        async fn record(&self, _: Change) -> Result<(), String> {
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
        let all = Simulators::new(slow.clone(), Arc::new(Here), Arc::new(Here), Arc::new(Here));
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
    async fn spec_sim_008_a_stop_that_waits_too_long_is_refused_too() {
        let (slow, all) = slow();
        let first = tokio::spawn({
            let all = all.clone();
            async move { all.stop(request("stop"), id()).await }
        });
        tokio::task::yield_now().await;
        let second = all.stop(request("again"), id()).await;
        assert_eq!(second, Err(SimulatorError::Busy));
        slow.may_end.notify_one();
        assert_eq!(first.await.unwrap(), Ok(()));
        assert_eq!(slow.turned_off.load(Ordering::SeqCst), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn spec_sim_004_a_start_that_was_cut_is_turned_off_though_it_still_looks_off() {
        let (slow, all) = slow();
        slow.is_off.store(true, Ordering::SeqCst);
        let start = tokio::spawn({
            let all = all.clone();
            async move { all.start(request("start"), id()).await }
        });
        tokio::task::yield_now().await;
        let stop = tokio::spawn({
            let all = all.clone();
            async move { all.stop(request("stop"), id()).await }
        });
        start.await.unwrap().unwrap_err();
        slow.may_end.notify_one();
        assert_eq!(stop.await.unwrap(), Ok(()));
        all.stop(request("once more"), id()).await.unwrap();
        assert_eq!(slow.turned_off.load(Ordering::SeqCst), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn spec_sim_004_a_start_that_was_cut_is_turned_off_by_the_stop_that_finds_it_again() {
        let (slow, all) = slow();
        slow.is_off.store(true, Ordering::SeqCst);
        let start = tokio::spawn({
            let all = all.clone();
            async move { all.start(request("start"), id()).await }
        });
        tokio::task::yield_now().await;
        slow.is_gone.store(true, Ordering::SeqCst);
        let first = all.stop(request("stop"), id()).await;
        assert_eq!(first, Err(SimulatorError::NotFound));
        start.await.unwrap().unwrap_err();
        slow.is_gone.store(false, Ordering::SeqCst);
        slow.may_end.notify_one();
        all.stop(request("again"), id()).await.unwrap();
        assert_eq!(slow.turned_off.load(Ordering::SeqCst), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn spec_sim_004_a_start_that_took_too_long_is_turned_off_though_it_still_looks_off() {
        let (slow, all) = slow();
        slow.is_off.store(true, Ordering::SeqCst);
        slow.may_be_on.store(true, Ordering::SeqCst);
        all.start(request("start"), id()).await.unwrap_err();
        slow.may_end.notify_one();
        all.stop(request("stop"), id()).await.unwrap();
        assert_eq!(slow.turned_off.load(Ordering::SeqCst), 1);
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
