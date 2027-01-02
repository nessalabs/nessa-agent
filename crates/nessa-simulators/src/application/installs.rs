use std::{
    collections::VecDeque,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use nessa_timer::clock;
use tokio::sync::{watch, Mutex as Turn};

use crate::domain::{Install, Missing, Part};

use super::{
    Cancel, Change, InstallChange, InstallEnd, NotInstalled, Request, SimulatorError, Simulators,
};

const FOUND_TIME: Duration = Duration::from_secs(10);
const LOOK_AGAIN: Duration = Duration::from_secs(1);

struct Running {
    part: Part,
    cancel: watch::Sender<Option<Request>>,
    recorded: watch::Receiver<Option<bool>>,
}

#[derive(Default)]
struct State {
    told: Option<Install>,
    running: Option<Running>,
    unrecorded: VecDeque<InstallChange>,
}

#[derive(Default)]
pub(super) struct Installs {
    begins: Turn<()>,
    records: Turn<()>,
    state: Mutex<State>,
}

impl Installs {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn told(&self, missing: Option<Missing>) -> Option<Install> {
        let mut state = self.state();
        let is_over = |told: &mut Install| matches!(told, Install::Failed { part, .. } if part.is_there(missing));
        state.told.take_if(is_over);
        let unrecorded = state.unrecorded.back();
        match (&state.told, unrecorded) {
            (None, Some(change)) => Some(Install::Unrecorded { part: change.part }),
            (Some(Install::Failed { part, reason }), Some(_)) => Some(Install::Failed {
                part: *part,
                reason: format!("{reason} (and a record of it could not be written)"),
            }),
            (told, _) => told.clone(),
        }
    }

    fn first_unrecorded(&self) -> Option<InstallChange> {
        self.state().unrecorded.front().cloned()
    }

    fn running(&self) -> Option<Part> {
        self.state().running.as_ref().map(|running| running.part)
    }

    fn reached(&self, now: u8) {
        if let Some(Install::Running { percent, .. }) = &mut self.state().told {
            *percent = Some(now.min(100));
        }
    }

    fn began(&self, part: Part) -> (Cancel, watch::Sender<Option<bool>>) {
        let (cancel, cancelled) = watch::channel(None);
        let (record, recorded) = watch::channel(None);
        let mut state = self.state();
        state.told = Some(Install::Running {
            part,
            percent: None,
        });
        state.running = Some(Running {
            part,
            cancel,
            recorded,
        });
        (Cancel(cancelled), record)
    }

    fn ended(&self, change: InstallChange, is_recorded: bool) {
        let part = change.part;
        let mut state = self.state();
        state.running = None;
        state.told = match &change.end {
            Some(InstallEnd::Failed(reason)) => Some(Install::Failed {
                part,
                reason: reason.clone(),
            }),
            _ => None,
        };
        if !is_recorded {
            state.unrecorded.push_back(change);
        }
    }

    fn cancel(&self, by: Request) -> Option<watch::Receiver<Option<bool>>> {
        let state = self.state();
        let running = state.running.as_ref()?;
        running.cancel.send_if_modified(|asked| {
            let is_first = asked.is_none();
            asked.get_or_insert(by);
            is_first
        });
        Some(running.recorded.clone())
    }
}

impl Cancel {
    fn end(&self, got: Result<(), NotInstalled>) -> InstallEnd {
        match got {
            Ok(()) => InstallEnd::Done,
            Err(NotInstalled::Failed(reason)) => InstallEnd::Failed(reason),
            Err(NotInstalled::Cancelled) => match self.0.borrow().clone() {
                Some(by) => InstallEnd::Cancelled(by),
                None => InstallEnd::Failed("it ended by itself".to_owned()),
            },
        }
    }
}

impl Simulators {
    pub async fn install(
        self: &Arc<Self>,
        request: Request,
        part: Part,
    ) -> Result<(), SimulatorError> {
        let (all, asker) = (self.clone(), request.clone());
        let asked = format!("install {}", part.as_str());
        let work = async move { all.begin(asker, part).await };
        self.requests.once(request, &asked, work).await
    }

    async fn begin(self: Arc<Self>, request: Request, part: Part) -> Result<(), SimulatorError> {
        let _begins = self.installs.begins.lock().await;
        if let Some(running) = self.installs.running() {
            return if running == part {
                Ok(())
            } else {
                Err(SimulatorError::Busy)
            };
        }
        match self.missing().await? {
            missing if part.is_there(missing) => return Ok(()),
            Some(missing) if missing != part.missing() => {
                return Err(SimulatorError::NotReady(missing));
            }
            _ => {}
        }
        let change = InstallChange {
            part,
            end: None,
            request,
        };
        if !self.is_kept(Change::Install(change.clone())).await {
            return Err(SimulatorError::failed(
                "the record of who asked could not be written, so it was not begun",
            ));
        }
        let (cancel, record) = self.installs.began(part);
        let all = self.clone();
        tokio::spawn(async move {
            let change = InstallChange {
                end: Some(cancel.end(all.got(part, cancel.clone()).await)),
                ..change
            };
            let is_recorded = all.is_kept(Change::Install(change.clone())).await;
            all.installs.ended(change, is_recorded);
            record.send_replace(Some(is_recorded));
        });
        Ok(())
    }

    pub(super) async fn record_again(&self) {
        let _records = self.installs.records.lock().await;
        while let Some(change) = self.installs.first_unrecorded() {
            if !self.is_kept(Change::Install(change)).await {
                return;
            }
            self.installs.state().unrecorded.pop_front();
        }
    }

    async fn missing(&self) -> Result<Option<Missing>, SimulatorError> {
        Ok(self.read().await?.missing)
    }

    async fn got(&self, part: Part, cancel: Cancel) -> Result<(), NotInstalled> {
        let percent = |now| self.installs.reached(now);
        self.installer.install(part, &percent, cancel).await?;
        let until = clock::now() + FOUND_TIME;
        loop {
            let why = match self.missing().await {
                Ok(missing) if part.is_there(missing) => return Ok(()),
                Ok(missing) if missing == Some(part.missing()) => {
                    "it was installed, and is still not found".to_owned()
                }
                Err(SimulatorError::Failed { words, .. }) => words,
                _ => "something it needs is no longer there".to_owned(),
            };
            if clock::now() >= until {
                return Err(NotInstalled::Failed(why));
            }
            clock::sleep(LOOK_AGAIN).await;
        }
    }

    pub async fn cancel_install(self: &Arc<Self>, request: Request) -> Result<(), SimulatorError> {
        let (all, asker) = (self.clone(), request.clone());
        let work = async move {
            let cancelled = {
                let _begins = all.installs.begins.lock().await;
                all.installs.cancel(asker)
            };
            let Some(mut recorded) = cancelled else {
                return Ok(());
            };
            let recorded = recorded.wait_for(Option::is_some).await;
            if recorded.is_ok_and(|recorded| *recorded == Some(true)) {
                return Ok(());
            }
            Err(SimulatorError::perhaps(
                "it ended, and the record of how could not be written",
            ))
        };
        self.requests
            .once(request, "cancel the install", work)
            .await
    }
}

#[cfg(test)]
mod tests {
    use async_trait::async_trait;
    use tokio::sync::{Notify, Semaphore};

    use super::*;
    use crate::{
        application::{Apple, Audit, Helper, Helpers, Installer},
        domain::{Look, Mac, SimulatorId},
    };

    struct World {
        missing: Mutex<Option<Missing>>,
        ends: Mutex<VecDeque<Result<Option<Missing>, String>>>,
        may_end: Notify,
        percent: Mutex<Vec<u8>>,
        begun: Mutex<Vec<Part>>,
        stopped: Mutex<usize>,
        is_done_anyway: Mutex<bool>,
        breaks: Mutex<bool>,
        may_look: Semaphore,
        kept: Mutex<Vec<InstallChange>>,
        is_full: Mutex<bool>,
        may_record: Semaphore,
    }

    #[async_trait]
    impl Apple for World {
        async fn read(&self) -> Result<Mac, SimulatorError> {
            let _may = self.may_look.acquire().await.unwrap();
            if *self.breaks.lock().unwrap() {
                return Err(SimulatorError::failed("it broke"));
            }
            Ok(Mac {
                missing: *self.missing.lock().unwrap(),
                ..Mac::default()
            })
        }

        async fn turn_on(&self, _: &SimulatorId) -> Result<(), SimulatorError> {
            Ok(())
        }

        async fn turn_off(&self, _: &SimulatorId) -> Result<(), SimulatorError> {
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

    #[async_trait]
    impl Helpers for World {
        async fn missing(&self) -> Option<Missing> {
            None
        }

        async fn open(&self, _: &SimulatorId, _: bool) -> Result<Box<dyn Helper>, String> {
            Err("none".to_owned())
        }
    }

    #[async_trait]
    impl Installer for World {
        async fn install(
            &self,
            part: Part,
            percent: &(dyn Fn(u8) + Send + Sync),
            mut cancel: Cancel,
        ) -> Result<(), NotInstalled> {
            self.begun.lock().unwrap().push(part);
            self.percent
                .lock()
                .unwrap()
                .iter()
                .for_each(|now| percent(*now));
            tokio::select! {
                () = self.may_end.notified() => {}
                () = cancel.asked() => {
                    *self.stopped.lock().unwrap() += 1;
                    if !*self.is_done_anyway.lock().unwrap() {
                        return Err(NotInstalled::Cancelled);
                    }
                    *self.missing.lock().unwrap() = None;
                    return Ok(());
                }
            }
            let end = self.ends.lock().unwrap().pop_front().unwrap();
            *self.missing.lock().unwrap() = end.map_err(NotInstalled::Failed)?;
            Ok(())
        }
    }

    #[async_trait]
    impl Audit for World {
        async fn record(&self, change: Change) -> Result<(), String> {
            let _may = self.may_record.acquire().await.unwrap();
            if *self.is_full.lock().unwrap() {
                return Err("the disk is full".to_owned());
            }
            let Change::Install(change) = change else {
                panic!("only installs are asked for here");
            };
            self.kept.lock().unwrap().push(change);
            Ok(())
        }
    }

    fn world(missing: Option<Missing>) -> (Arc<World>, Arc<Simulators>) {
        let world = Arc::new(World {
            missing: Mutex::new(missing),
            ends: Mutex::default(),
            may_end: Notify::new(),
            percent: Mutex::default(),
            begun: Mutex::default(),
            stopped: Mutex::default(),
            is_done_anyway: Mutex::default(),
            breaks: Mutex::default(),
            may_look: Semaphore::new(1),
            kept: Mutex::default(),
            is_full: Mutex::default(),
            may_record: Semaphore::new(1),
        });
        let all = Simulators::new(world.clone(), world.clone(), world.clone(), world.clone());
        (world, all)
    }

    fn by(id: &str) -> Request {
        Request {
            id: id.to_owned(),
            by: "person".to_owned(),
        }
    }

    fn change(id: &str, end: Option<InstallEnd>) -> InstallChange {
        InstallChange {
            part: Part::System,
            end,
            request: by(id),
        }
    }

    const fn running(percent: Option<u8>) -> Option<Install> {
        Some(Install::Running {
            part: Part::System,
            percent,
        })
    }

    async fn told(all: &Arc<Simulators>) -> Option<Install> {
        all.list().await.unwrap().install
    }

    async fn settle() {
        tokio::time::sleep(Duration::from_millis(1)).await;
    }

    impl World {
        async fn ends(&self, with: Result<Option<Missing>, &str>) {
            let end = with.map_err(str::to_owned);
            self.ends.lock().unwrap().push_back(end);
            self.may_end.notify_one();
            settle().await;
        }

        fn begun(&self) -> usize {
            self.begun.lock().unwrap().len()
        }
    }

    #[tokio::test(start_paused = true)]
    async fn spec_simsetup_003_004_008_it_answers_once_begun_and_is_told_until_it_ended() {
        let (world, all) = world(Some(Missing::System));
        all.install(by("one"), Part::System).await.unwrap();
        assert_eq!(told(&all).await, running(None));
        assert_eq!(*world.kept.lock().unwrap(), [change("one", None)]);
        world.ends(Ok(None)).await;
        assert_eq!(told(&all).await, None);
        let kept = [change("one", None), change("one", Some(InstallEnd::Done))];
        assert_eq!(*world.kept.lock().unwrap(), kept);
    }

    #[tokio::test(start_paused = true)]
    async fn spec_simsetup_004_the_newest_percent_is_told() {
        let (world, all) = world(Some(Missing::System));
        *world.percent.lock().unwrap() = vec![3, 41];
        all.install(by("one"), Part::System).await.unwrap();
        settle().await;
        assert_eq!(told(&all).await, running(Some(41)));
    }

    #[tokio::test(start_paused = true)]
    async fn spec_simsetup_003_one_that_is_not_the_first_missing_is_not_begun() {
        for (missing, part, answer) in [
            (None, Part::System, Ok(())),
            (Some(Missing::Helper), Part::System, Ok(())),
            (Some(Missing::Xcode), Part::System, Err(Missing::Xcode)),
            (Some(Missing::System), Part::Helper, Err(Missing::System)),
        ] {
            let (world, all) = world(missing);
            let answered = all.install(by("one"), part).await;
            assert_eq!(answered, answer.map_err(SimulatorError::NotReady));
            settle().await;
            assert_eq!(world.begun(), 0);
            assert!(world.kept.lock().unwrap().is_empty());
        }
    }

    #[tokio::test(start_paused = true)]
    async fn spec_simsetup_003_a_second_joins_and_another_part_is_busy() {
        let (world, all) = world(Some(Missing::System));
        let (one, two) = tokio::join!(
            all.install(by("one"), Part::System),
            all.install(by("two"), Part::System)
        );
        assert_eq!((one, two), (Ok(()), Ok(())));
        let other = all.install(by("three"), Part::Helper).await;
        assert_eq!(other, Err(SimulatorError::Busy));
        settle().await;
        assert_eq!(world.begun(), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn spec_simsetup_004_a_failure_is_told_until_the_next_or_until_the_part_is_there() {
        let (world, all) = world(Some(Missing::System));
        let failed = Some(Install::Failed {
            part: Part::System,
            reason: "no network".to_owned(),
        });
        all.install(by("one"), Part::System).await.unwrap();
        world.ends(Err("no network")).await;
        assert_eq!(told(&all).await, failed);
        let end = Some(InstallEnd::Failed("no network".to_owned()));
        assert_eq!(world.kept.lock().unwrap()[1], change("one", end));
        all.install(by("two"), Part::System).await.unwrap();
        assert_eq!(told(&all).await, running(None));
        world.ends(Err("no network")).await;
        *world.missing.lock().unwrap() = Some(Missing::Phone);
        assert_eq!(told(&all).await, None);
        *world.missing.lock().unwrap() = Some(Missing::System);
        assert_eq!(told(&all).await, None);
        all.install(by("three"), Part::System).await.unwrap();
        world.ends(Err("no network")).await;
        *world.missing.lock().unwrap() = Some(Missing::Xcode);
        assert_eq!(told(&all).await, failed);
    }

    #[tokio::test(start_paused = true)]
    async fn spec_simsetup_004_one_that_ended_well_and_is_not_there_failed() {
        let (world, all) = world(Some(Missing::System));
        all.install(by("one"), Part::System).await.unwrap();
        world.ends(Ok(Some(Missing::System))).await;
        assert_eq!(told(&all).await, running(None));
        tokio::time::sleep(FOUND_TIME + LOOK_AGAIN).await;
        assert!(matches!(told(&all).await, Some(Install::Failed { .. })));
        all.install(by("two"), Part::System).await.unwrap();
        world.ends(Ok(Some(Missing::System))).await;
        *world.missing.lock().unwrap() = None;
        tokio::time::sleep(LOOK_AGAIN).await;
        assert_eq!(told(&all).await, None);
    }

    #[tokio::test(start_paused = true)]
    async fn spec_simsetup_005_008_a_cancel_ends_the_work_and_says_who_cancelled() {
        let (world, all) = world(Some(Missing::System));
        all.cancel_install(by("early")).await.unwrap();
        all.install(by("one"), Part::System).await.unwrap();
        settle().await;
        assert_eq!(*world.stopped.lock().unwrap(), 0);
        let (cancel, again) = tokio::join!(
            all.cancel_install(by("cancel")),
            all.cancel_install(by("again"))
        );
        assert_eq!((cancel, again), (Ok(()), Ok(())));
        assert_eq!(*world.stopped.lock().unwrap(), 1);
        assert_eq!(told(&all).await, None);
        let end = Some(InstallEnd::Cancelled(by("cancel")));
        assert_eq!(world.kept.lock().unwrap()[1], change("one", end));
    }

    #[tokio::test(start_paused = true)]
    async fn spec_simsetup_003_the_same_request_begins_one_install() {
        let (world, all) = world(Some(Missing::System));
        all.install(by("one"), Part::System).await.unwrap();
        world.ends(Err("no network")).await;
        all.install(by("one"), Part::System).await.unwrap();
        settle().await;
        assert_eq!(world.begun(), 1);
        let other = all.install(by("one"), Part::Helper).await;
        assert_eq!(other, Err(SimulatorError::RequestReused));
    }

    #[tokio::test(start_paused = true)]
    async fn spec_simsetup_005_a_cancel_asked_again_leaves_the_next_install() {
        let (_world, all) = world(Some(Missing::System));
        all.install(by("one"), Part::System).await.unwrap();
        all.cancel_install(by("cancel")).await.unwrap();
        all.install(by("two"), Part::System).await.unwrap();
        all.cancel_install(by("cancel")).await.unwrap();
        assert_eq!(told(&all).await, running(None));
    }

    #[tokio::test(start_paused = true)]
    async fn spec_simsetup_008_one_whose_record_cannot_be_written_is_not_begun() {
        let (world, all) = world(Some(Missing::System));
        *world.is_full.lock().unwrap() = true;
        let refused = all.install(by("one"), Part::System).await;
        assert!(matches!(refused, Err(SimulatorError::Failed { .. })));
        settle().await;
        assert_eq!((world.begun(), told(&all).await), (0, None));
    }

    #[tokio::test(start_paused = true)]
    async fn spec_simsetup_004_one_that_cannot_be_looked_for_failed() {
        for lack in [None, Some(Missing::Xcode)] {
            let (world, all) = world(Some(Missing::System));
            all.install(by("one"), Part::System).await.unwrap();
            *world.breaks.lock().unwrap() = lack.is_none();
            world.ends(Ok(lack)).await;
            tokio::time::sleep(FOUND_TIME + LOOK_AGAIN).await;
            let end = world.kept.lock().unwrap()[1].end.clone();
            assert!(matches!(end, Some(InstallEnd::Failed(_))), "{lack:?}");
        }
    }

    #[tokio::test(start_paused = true)]
    async fn spec_simsetup_005_a_cancel_while_one_begins_ends_it() {
        let (world, all) = world(Some(Missing::System));
        let held = world.may_look.acquire().await.unwrap();
        let (one, cancel, ()) = tokio::join!(
            all.install(by("one"), Part::System),
            all.cancel_install(by("cancel")),
            async {
                settle().await;
                drop(held);
            }
        );
        assert_eq!((one, cancel), (Ok(()), Ok(())));
        assert_eq!(told(&all).await, None);
        let end = Some(InstallEnd::Cancelled(by("cancel")));
        assert_eq!(world.kept.lock().unwrap()[1], change("one", end));
    }

    #[tokio::test(start_paused = true)]
    async fn spec_simsetup_005_008_one_that_was_done_before_the_cancel_is_recorded_as_installed() {
        let (world, all) = world(Some(Missing::System));
        *world.is_done_anyway.lock().unwrap() = true;
        all.install(by("one"), Part::System).await.unwrap();
        settle().await;
        all.cancel_install(by("cancel")).await.unwrap();
        let end = Some(InstallEnd::Done);
        assert_eq!(world.kept.lock().unwrap()[1], change("one", end));
    }

    #[tokio::test(start_paused = true)]
    async fn spec_simsetup_008_an_end_that_cannot_be_recorded_is_told() {
        let (world, all) = world(Some(Missing::System));
        let unrecorded = Some(Install::Unrecorded { part: Part::System });
        all.install(by("one"), Part::System).await.unwrap();
        *world.is_full.lock().unwrap() = true;
        world.ends(Ok(None)).await;
        assert_eq!(told(&all).await, unrecorded);
        assert_eq!(told(&all).await, unrecorded);
        *world.is_full.lock().unwrap() = false;
        assert_eq!(told(&all).await, None);
        let done = change("one", Some(InstallEnd::Done));
        assert_eq!(world.kept.lock().unwrap().last(), Some(&done));
        *world.missing.lock().unwrap() = Some(Missing::System);
        all.install(by("two"), Part::System).await.unwrap();
        *world.is_full.lock().unwrap() = true;
        let cancelled = all.cancel_install(by("cancel")).await;
        assert!(matches!(
            cancelled,
            Err(SimulatorError::Failed {
                perhaps_done: true,
                ..
            })
        ));
        assert_eq!(told(&all).await, unrecorded);
    }

    #[tokio::test(start_paused = true)]
    async fn spec_simsetup_008_a_failure_stops_saying_it_is_unrecorded_once_it_is_written() {
        let (world, all) = world(Some(Missing::System));
        let failed = |reason: &str| {
            Some(Install::Failed {
                part: Part::System,
                reason: reason.to_owned(),
            })
        };
        all.install(by("one"), Part::System).await.unwrap();
        *world.is_full.lock().unwrap() = true;
        world.ends(Err("no network")).await;
        let unrecorded = failed("no network (and a record of it could not be written)");
        assert_eq!(told(&all).await, unrecorded);
        *world.is_full.lock().unwrap() = false;
        assert_eq!(told(&all).await, failed("no network"));
    }

    #[tokio::test(start_paused = true)]
    async fn spec_simsetup_008_an_end_stays_unrecorded_until_it_is_written() {
        let (world, all) = world(Some(Missing::System));
        all.install(by("one"), Part::System).await.unwrap();
        *world.is_full.lock().unwrap() = true;
        world.ends(Ok(None)).await;
        let held = world.may_record.acquire().await.unwrap();
        for _ in 0..2 {
            let gone = tokio::time::timeout(Duration::from_secs(1), told(&all)).await;
            assert!(gone.is_err());
        }
        let unrecorded = Some(Install::Unrecorded { part: Part::System });
        let both = async { tokio::join!(told(&all), told(&all)) };
        let (both, ()) = tokio::join!(both, async {
            settle().await;
            drop(held);
        });
        assert_eq!(both, (unrecorded.clone(), unrecorded));
        *world.is_full.lock().unwrap() = false;
        assert_eq!(told(&all).await, None);
        let kept = [change("one", None), change("one", Some(InstallEnd::Done))];
        assert_eq!(*world.kept.lock().unwrap(), kept);
    }
}
