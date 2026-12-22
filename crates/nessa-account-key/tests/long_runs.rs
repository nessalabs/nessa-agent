mod support;

use std::collections::{BTreeMap, BTreeSet};
use std::future::Future;
use std::pin::pin;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::task::Poll;

use async_trait::async_trait;
use nessa_account_key::application::{AccountKeys, KeyDirectory, Status, Upkept};
use nessa_account_key::domain::{code_of, devices_of, KeyServiceProblem};
use nessa_cloud_contract::*;
use support::{account, halves, key_id, order, Cloud, Device};

type Answer<T> = Result<T, KeyServiceProblem>;

struct Dice(Mutex<u64>);

impl Dice {
    fn new(seed: u64) -> Arc<Self> {
        Arc::new(Self(Mutex::new(
            seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1,
        )))
    }

    fn below(&self, most: usize) -> usize {
        let mut held = self.0.lock().unwrap();
        *held ^= *held << 13;
        *held ^= *held >> 7;
        *held ^= *held << 17;
        usize::try_from((*held >> 11) % most as u64).unwrap()
    }

    fn one_in(&self, many: usize) -> bool {
        self.below(many) == 0
    }
}

struct Weather {
    dice: Arc<Dice>,
    is_bad: Mutex<bool>,
}

struct BadNetwork {
    inner: Arc<dyn KeyDirectory>,
    weather: Arc<Weather>,
}

impl BadNetwork {
    async fn carries<T>(&self, call: impl Future<Output = Answer<T>> + Send) -> Answer<T> {
        let (dice, bad) = (&self.weather.dice, *self.weather.is_bad.lock().unwrap());
        for _ in 0..dice.below(4) {
            tokio::task::yield_now().await;
        }
        if bad && dice.one_in(12) {
            return Err(KeyServiceProblem::Unavailable);
        }
        let answer = call.await;
        for _ in 0..dice.below(4) {
            tokio::task::yield_now().await;
        }
        if bad && dice.one_in(12) {
            return Err(KeyServiceProblem::Unavailable);
        }
        answer
    }
}

#[async_trait]
impl KeyDirectory for BadNetwork {
    async fn account_key(&self) -> Answer<Option<AccountKey>> {
        self.carries(self.inner.account_key()).await
    }
    async fn approved_account_key(&self) -> Answer<Option<AccountKey>> {
        self.carries(self.inner.approved_account_key()).await
    }
    async fn save_account_key(&self, r: &SaveAccountKeyRequest) -> Answer<AccountKey> {
        self.carries(self.inner.save_account_key(r)).await
    }
    async fn account_public_key(
        &self,
        a: &str,
        v: Option<u32>,
    ) -> Answer<Option<AccountPublicKey>> {
        self.carries(self.inner.account_public_key(a, v)).await
    }
    async fn approvals(&self) -> Answer<Vec<Approval>> {
        self.carries(self.inner.approvals()).await
    }
    async fn approval(&self, a: &str) -> Answer<Option<Approval>> {
        self.carries(self.inner.approval(a)).await
    }
    async fn ask_for_approval(&self, r: &AskForApprovalRequest) -> Answer<Approval> {
        self.carries(self.inner.ask_for_approval(r)).await
    }
    async fn answer_approval(&self, a: &str, r: &AnswerApprovalRequest) -> Answer<Approval> {
        self.carries(self.inner.answer_approval(a, r)).await
    }
    async fn show_approval(&self, a: &str, r: &ShowApprovalRequest) -> Answer<Approval> {
        self.carries(self.inner.show_approval(a, r)).await
    }
    async fn close_approval(&self, a: &str, r: &CloseApprovalRequest) -> Answer<()> {
        self.carries(self.inner.close_approval(a, r)).await
    }
    async fn artifact_keys(&self, after: Option<&str>) -> Answer<OwnedKeyPage> {
        self.carries(self.inner.artifact_keys(after)).await
    }
    async fn artifact_key(&self, k: &str, v: Option<u32>) -> Answer<Option<ArtifactKey>> {
        self.carries(self.inner.artifact_key(k, v)).await
    }
    async fn make_artifact_key(&self, r: &MakeArtifactKeyRequest) -> Answer<ArtifactKey> {
        self.carries(self.inner.make_artifact_key(r)).await
    }
    async fn change_artifact_key(
        &self,
        k: &KeyRef,
        r: &ChangeArtifactKeyRequest,
    ) -> Answer<ArtifactKey> {
        self.carries(self.inner.change_artifact_key(k, r)).await
    }
    async fn remove_artifact_key(&self, k: &KeyRef, r: &RemoveArtifactKeyRequest) -> Answer<()> {
        self.carries(self.inner.remove_artifact_key(k, r)).await
    }
    async fn lock_for_servers(&self, r: &LockForServersRequest) -> Answer<ServerLock> {
        self.carries(self.inner.lock_for_servers(r)).await
    }
}

struct Computer {
    device: Device,
    keys: AccountKeys,
    weather: Arc<Weather>,
}

impl Computer {
    fn new(device: Device, weather: &Arc<Weather>) -> Self {
        let keys = Self::starts(&device, weather);
        Self {
            device,
            keys,
            weather: weather.clone(),
        }
    }

    fn starts(device: &Device, weather: &Arc<Weather>) -> AccountKeys {
        device.keys_over(Arc::new(BadNetwork {
            inner: device.directory.clone(),
            weather: weather.clone(),
        }))
    }

    fn restart(&mut self) {
        self.keys = Self::starts(&self.device, &self.weather);
    }

    fn is_well(&mut self) {
        self.device.vault.fail_after(None);
        self.device.vault.lock(false);
        self.device.audit.full.store(false, Ordering::SeqCst);
        self.device.sign_in();
        self.restart();
    }

    async fn opens(&self, key: &str) -> Option<[u8; 32]> {
        let opened = self
            .keys
            .open_artifact_key(&account(1), key, KeyUse::Copy, None)
            .await;
        opened.ok().map(|opened| *opened.secret.expose())
    }
}

async fn stops_after<T>(polls: usize, work: impl Future<Output = T>) -> Option<T> {
    let mut work = pin!(work);
    let mut left = polls;
    std::future::poll_fn(move |context| {
        if left == 0 {
            return Poll::Ready(None);
        }
        left -= 1;
        work.as_mut().poll(context).map(Some)
    })
    .await
}

#[derive(Clone, Copy, Debug)]
enum Does {
    MakesAKey,
    RemovesOne,
    ChangesTheCode,
    Shares,
    Unshares,
    ServersOn,
    ServersOff,
    KeepsUp,
}

const ALL: [Does; 11] = [
    Does::MakesAKey,
    Does::MakesAKey,
    Does::RemovesOne,
    Does::ChangesTheCode,
    Does::Shares,
    Does::Unshares,
    Does::ServersOn,
    Does::ServersOff,
    Does::KeepsUp,
    Does::KeepsUp,
    Does::KeepsUp,
];

struct Run {
    seed: u64,
    dice: Arc<Dice>,
    cloud: Cloud,
    weather: Arc<Weather>,
    computers: Vec<Computer>,
    removed: Vec<(Computer, BTreeSet<[u8; 32]>)>,
    keys: Vec<String>,
    codes: u8,
    next_device: u8,
    said: Mutex<Vec<String>>,
}

impl Run {
    async fn start(seed: u64) -> Self {
        let dice = Dice::new(seed);
        let weather = Arc::new(Weather {
            dice: dice.clone(),
            is_bad: Mutex::new(false),
        });
        let cloud = Cloud::new();
        cloud.first_device(2, 90, 200).await;
        let first = cloud.first_device(1, 1, 1).await;
        let second = cloud.next_device(&first, 2).await;
        let computers = [first, second]
            .into_iter()
            .map(|device| Computer::new(device, &weather))
            .collect();
        Self {
            seed,
            dice,
            cloud,
            weather,
            computers,
            removed: Vec::new(),
            keys: vec![],
            codes: 1,
            next_device: 3,
            said: Mutex::default(),
        }
    }

    fn says(&self, what: String) {
        self.said.lock().unwrap().push(what);
    }

    fn fails(&self, what: &str) -> ! {
        let said = self.said.lock().unwrap().join("\n");
        panic!("seed {}: {what}\n{said}", self.seed);
    }

    fn record(&self) -> AccountKey {
        self.cloud.service.history(&account(1)).pop().unwrap()
    }

    fn code_now(&self) -> u8 {
        let stored = code_of(&self.record()).unwrap().unwrap();
        (1..=self.codes)
            .find(|number| halves(*number) == stored)
            .unwrap_or_else(|| self.fails("a code nobody knows"))
    }

    async fn does(&self, at: usize, what: Does, code: u8, key: &str, new_code: u8) {
        let one = &self.computers[at];
        let Ok(asked) = one.keys.admits(support::by_person()) else {
            return;
        };
        let code = format!("code {code}");
        let friend = account(2);
        let said = match what {
            Does::MakesAKey => {
                let made = one.keys.artifact_key_for(asked, key, KeyUse::Copy).await;
                format!("{:?}", made.map(|_| ()))
            }
            Does::RemovesOne => {
                let other = &self.computers[(at + 1) % self.computers.len()].device.name;
                let done = one.keys.remove_device(asked, other, Some(&code)).await;
                format!("{other} {done:?}")
            }
            Does::ChangesTheCode => {
                one.device.vault.new_code(new_code);
                format!(
                    "{new_code} {:?}",
                    one.keys.replace_code(asked, Some(&code)).await
                )
            }
            Does::Shares => {
                let done = one.keys.share_artifact_key(asked, key, &friend).await;
                format!("{:?}", done.map(|_| ()))
            }
            Does::Unshares => {
                let done = one
                    .keys
                    .stop_sharing_artifact_key(asked, key, &friend)
                    .await;
                format!("{:?}", done.map(|_| ()))
            }
            Does::ServersOn | Does::ServersOff => {
                let on = matches!(what, Does::ServersOn);
                format!("{:?}", one.keys.set_server_access(asked, on).await)
            }
            Does::KeepsUp => format!("{:?}", one.keys.keep_up().await),
        };
        self.says(format!("{} {what:?} {key}: {said}", one.device.name));
    }
}

impl Run {
    async fn lets_one_in(&mut self) {
        let number = self.next_device;
        self.next_device += 1;
        let new = self.cloud.device(1, number, None);
        if self.dice.one_in(3) {
            let code = format!("code {}", self.code_now());
            let done = new.keys().recover(order(new.keys()), &code).await;
            if let Err(problem) = done {
                self.fails(&format!("the code lets nobody in: {problem:?}"));
            }
        } else {
            let on = self.dice.below(self.computers.len());
            support::lets_in(&self.computers[on].device, &new).await;
        }
        self.says(format!("{} in", new.name));
        self.computers.push(Computer::new(new, &self.weather));
    }

    async fn known_to_each(&self) -> BTreeMap<String, BTreeSet<[u8; 32]>> {
        let mut all = BTreeMap::new();
        for one in &self.computers {
            let mut known = BTreeSet::new();
            for key in &self.keys {
                known.extend(one.opens(key).await);
            }
            all.insert(one.device.name.clone(), known);
        }
        all
    }

    fn shuts_out(&mut self, known: &BTreeMap<String, BTreeSet<[u8; 32]>>) {
        let record = self.record();
        let named: BTreeSet<&str> = devices_of(&record).collect();
        let (stay, out): (Vec<_>, Vec<_>) = std::mem::take(&mut self.computers)
            .into_iter()
            .partition(|one| named.contains(one.device.name.as_str()));
        self.computers = stay;
        for one in out {
            let name = one.device.name.clone();
            let knew = known.get(&name).cloned().unwrap_or_default();
            self.says(format!("{name} is out"));
            self.removed.push((one, knew));
        }
        if self.computers.is_empty() {
            self.fails("nobody is left");
        }
    }

    fn trouble(&mut self) {
        let at = self.dice.below(self.computers.len());
        let kind = self.dice.below(14);
        let one = &mut self.computers[at];
        match kind {
            0 => one.device.vault.fail_after(Some(1)),
            1 => one.device.vault.fail_after(Some(0)),
            2 => one.device.audit.full.store(true, Ordering::SeqCst),
            3 => one.device.vault.lock(true),
            4 => one.device.sign_out(),
            5 => one.restart(),
            6 => self.cloud.clock.pass_ms(11 * 60_000),
            _ => return,
        }
        self.says(format!("trouble {kind} at {at}"));
    }

    fn calm(&mut self) {
        *self.weather.is_bad.lock().unwrap() = false;
        for one in &mut self.computers {
            one.is_well();
        }
    }

    async fn one_step(&mut self) {
        if self.computers.len() < 5 && self.dice.one_in(5) {
            self.calm();
            self.settle(1).await;
            self.lets_one_in().await;
        }
        let count = self.computers.len();
        let first = self.dice.below(count);
        let second = (first + 1 + self.dice.below(count.max(2) - 1)) % count;
        let does = [(); 2].map(|()| ALL[self.dice.below(ALL.len())]);
        if self.keys.is_empty() || does.iter().any(|one| matches!(one, Does::MakesAKey)) {
            self.keys.push(key_id());
        }
        let keys = does.map(|one| {
            let at = match one {
                Does::MakesAKey => self.keys.len() - 1,
                _ => self.dice.below(self.keys.len()),
            };
            self.keys[at].clone()
        });
        let known = if does.iter().any(|one| matches!(one, Does::RemovesOne)) {
            self.known_to_each().await
        } else {
            BTreeMap::new()
        };
        self.trouble();
        *self.weather.is_bad.lock().unwrap() = self.dice.one_in(2);
        let code = self.code_now();
        let new_codes = [self.codes + 1, self.codes + 2];
        self.codes += 2;
        let polls = [(); 2].map(|()| {
            if self.dice.one_in(3) {
                self.dice.below(80)
            } else {
                usize::MAX
            }
        });
        let one = self.does(first, does[0], code, &keys[0], new_codes[0]);
        let other = async {
            if second != first {
                self.does(second, does[1], code, &keys[1], new_codes[1])
                    .await;
            }
        };
        let thief = async {
            if let Some((thief, _)) = self.removed.last() {
                let _ = thief.keys.keep_up().await;
                if let Ok(asked) = thief.keys.admits(support::by_person()) {
                    let made = thief.keys.artifact_key_for(asked, &keys[0], KeyUse::Copy);
                    let _ = made.await;
                }
            }
        };
        let ended = tokio::join!(
            stops_after(polls[0], one),
            stops_after(polls[1], other),
            thief
        );
        for (at, stopped) in [(first, ended.0.is_none()), (second, ended.1.is_none())] {
            if stopped {
                self.says(format!("{at} crashed at {:?}", polls));
                self.computers[at].restart();
            }
        }
        *self.weather.is_bad.lock().unwrap() = false;
        self.shuts_out(&known);
    }

    async fn settle(&mut self, rounds: usize) -> Vec<String> {
        self.calm();
        let mut last = Vec::new();
        for _ in 0..rounds {
            last.clear();
            for one in &self.computers {
                let kept = one.keys.keep_up().await;
                if kept != Ok(Upkept::Resting) {
                    last.push(format!("{} {kept:?}", one.device.name));
                }
            }
            if last.is_empty() {
                break;
            }
        }
        last
    }

    async fn ends_well(&mut self) {
        let left = self.settle(30).await;
        if !left.is_empty() {
            self.fails(&format!("never rests: {left:?}"));
        }
        let versions: Vec<_> = self
            .keys
            .iter()
            .filter(|key| !self.cloud.service.versions(key).is_empty())
            .cloned()
            .collect();
        let code = self.code_now();
        let fresh = self.cloud.device(1, 250, None);
        fresh
            .keys()
            .recover(order(fresh.keys()), &format!("code {code}"))
            .await
            .unwrap_or_else(|problem| self.fails(&format!("the code does not open: {problem:?}")));
        let fresh = Computer::new(fresh, &self.weather);
        while fresh.keys.keep_up().await == Ok(Upkept::MoreToDo) {}
        for one in self.computers.iter().chain([&fresh]) {
            let name = &one.device.name;
            let status = one.keys.status().await.map(|view| view.status);
            if status != Ok(Status::Ready) {
                self.fails(&format!("{name} is {status:?}"));
            }
            for key in &versions {
                let Some(secret) = one.opens(key).await else {
                    self.fails(&format!("{name} can't open {key}"));
                };
                for (out, knew) in &self.removed {
                    if knew.contains(&secret) || out.opens(key).await == Some(secret) {
                        self.fails(&format!("{} still has the key {key}", out.device.name));
                    }
                }
            }
        }
    }
}

#[tokio::test]
async fn spec_acctkey_015_long_runs_end_with_everybody_in_and_the_removed_out() {
    let read = |name: &str, or: u64| {
        std::env::var(name)
            .ok()
            .and_then(|text| text.parse().ok())
            .unwrap_or(or)
    };
    let (from, runs) = (read("NESSA_RUN_FROM", 1), read("NESSA_RUNS", 20));
    for seed in from..from + runs {
        let mut run = Run::start(seed).await;
        for _ in 0..25 {
            run.one_step().await;
        }
        run.ends_well().await;
        if std::env::var_os("NESSA_RUN_SAYS").is_some() {
            println!("{}", run.said.lock().unwrap().join("\n"));
            println!(
                "known {:?}",
                run.removed
                    .iter()
                    .map(|(_, knew)| knew.len())
                    .collect::<Vec<_>>()
            );
        }
    }
}
