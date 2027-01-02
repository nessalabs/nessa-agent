#![allow(clippy::disallowed_types)]

use std::{
    cmp::Reverse,
    collections::{BTreeMap, HashSet},
    io,
    path::{Path, PathBuf},
    process::Stdio,
    sync::Arc,
    time::Duration,
};

use async_trait::async_trait;
use nessa_timer::clock;
use serde::Deserialize;
use tokio::{
    io::{AsyncRead, AsyncReadExt},
    process::{Child, Command},
    task::spawn_blocking,
};

use nessa_simulators::{
    application::{Apple, Cancel, NotInstalled, SimulatorError},
    domain::{Appearance, Look, Mac, Missing, Power, Simulator, SimulatorId, System, TextSize},
};

use crate::{installer::why, models, start_screen::is_start_screen, Xcode};

const READ_TIME: Duration = Duration::from_secs(30);
pub const POWER_TIME: Duration = Duration::from_secs(180);
pub const SETTLE_TIME: Duration = Duration::from_millis(1_500);
pub const START_SCREEN_TIME: Duration = Duration::from_secs(30);
const TURNED_OFF: &str = "The simulator was turned off";
const LOOK_AGAIN: Duration = Duration::from_millis(300);
const SIDES_AND_QUALITIES: [(&str, &str); 4] =
    [("1000", "60"), ("1000", "35"), ("800", "35"), ("600", "25")];
const IOS: &str = "com.apple.CoreSimulator.SimRuntime.iOS-";
const XCODE_NOT_AGREED_TO: i32 = 69;
const NO_SUCH_TOOL: i32 = 72;
const MOST_WORDS: usize = 600;
const TOO_LATE: &str = "Apple's Simulator did not answer in time";
const LONGEST_LINE: usize = 4096;
const TOUCH_OFF: &str = "com.apple.coredevice.dtuhidd.active";
const INPUT_SERVICE: &str = "system/com.apple.backboardd";
const HOME_SCREEN: &str = "com.apple.SpringBoard";
const SCREEN_READER: &str = "com.apple.AccessibilityUIServer";
const BACK_TIME: Duration = Duration::from_secs(15);
const APPEARANCE: &str = "appearance";
const TEXT_SIZE: &str = "content_size";
const TWO_SCREENS: &str = "Cannot choose between";
const FIRST_SCREEN: &str = "--display=1";

pub struct Xcrun {
    pub program: Option<PathBuf>,
    pub xcode: Arc<Xcode>,
    pub power_time: Duration,
    pub start_screen_time: Duration,
    pub settle_time: Duration,
    pub models: models::Models,
}

#[derive(Deserialize)]
struct Devices {
    devices: BTreeMap<String, Vec<Device>>,
}

#[derive(Deserialize)]
struct Runtimes {
    runtimes: Vec<Runtime>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Runtime {
    identifier: String,
    #[serde(default)]
    is_available: bool,
    #[serde(default)]
    supported_device_types: Vec<Model>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Model {
    identifier: String,
    name: String,
    #[serde(default)]
    product_family: String,
    #[serde(default)]
    min_runtime_version: u64,
    #[serde(default)]
    bundle_path: PathBuf,
}

#[derive(Deserialize)]
struct Models {
    #[serde(rename = "devicetypes")]
    models: Vec<Model>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Device {
    udid: String,
    name: String,
    state: String,
    #[serde(default)]
    is_available: bool,
    device_type_identifier: Option<String>,
}

pub(crate) struct Ended {
    code: Option<i32>,
    stdout: Vec<u8>,
    words: String,
}

impl Ended {
    pub(crate) fn well(self) -> Result<Self, SimulatorError> {
        match (self.code, self.words.is_empty()) {
            (Some(0), _) => Ok(self),
            (_, false) => Err(SimulatorError::failed(self.words)),
            (_, true) => Err(SimulatorError::failed(
                "Apple's program ended and said nothing",
            )),
        }
    }
}

impl Device {
    fn simulator(self, system: &System, models: &models::Models) -> Option<Simulator> {
        let power = match self.state.as_str() {
            "Booted" => Power::On,
            "Booting" => Power::Starting,
            "Shutting Down" => Power::Stopping,
            _ => Power::Off,
        };
        self.is_available.then_some(())?;
        Some(Simulator {
            id: SimulatorId::parse(&self.udid)?,
            name: self.name,
            system: system.clone(),
            power,
            model: self
                .device_type_identifier
                .and_then(|model| models.told(&model).flatten()),
        })
    }
}

impl Runtime {
    fn system(&self) -> Option<System> {
        self.is_available.then_some(())?;
        System::ios(self.identifier.strip_prefix(IOS)?)
    }
}

fn short(words: &str) -> String {
    words.trim().chars().take(MOST_WORDS).collect()
}

fn read<T: for<'a> Deserialize<'a>>(ended: Ended) -> Result<T, SimulatorError> {
    let ended = ended.well()?;
    serde_json::from_slice(&ended.stdout).map_err(|error| SimulatorError::failed(error.to_string()))
}

fn percent(line: &str) -> Option<u8> {
    let (before, _) = line.split_once('%')?;
    let number = before.rsplit(|each: char| !each.is_ascii_digit() && each != '.');
    let number: f64 = number.into_iter().next()?.parse().ok()?;
    (0.0..=100.0).contains(&number).then_some(number as u8)
}

impl Xcrun {
    async fn begin(&self, args: &[&str]) -> Result<Child, SimulatorError> {
        let Some(program) = &self.program else {
            return Err(SimulatorError::NotReady(Missing::Mac));
        };
        let env = self.xcode.env().await.map_err(SimulatorError::NotReady)?;
        let child = Command::new(program)
            .args(args)
            .env_clear()
            .envs(env)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn();
        child.map_err(|error| match error.kind() {
            io::ErrorKind::NotFound => SimulatorError::NotReady(self.xcode.instead()),
            _ => SimulatorError::failed(error.to_string()),
        })
    }

    async fn simctl(&self, args: &[&str], time: Duration) -> Result<Ended, SimulatorError> {
        self.run(&[&["simctl"], args].concat(), time).await
    }

    pub(crate) async fn run(&self, args: &[&str], time: Duration) -> Result<Ended, SimulatorError> {
        let child = self.begin(args).await?;
        match clock::timeout(time, child.wait_with_output()).await {
            Ok(Ok(output)) => Ok(Ended {
                code: output.status.code(),
                stdout: output.stdout,
                words: short(&String::from_utf8_lossy(&output.stderr)),
            }),
            Ok(Err(error)) => Err(SimulatorError::failed(error.to_string())),
            Err(_) => Err(SimulatorError::perhaps(TOO_LATE)),
        }
    }
}

impl Xcrun {
    async fn settled(
        &self,
        id: &SimulatorId,
        wanted: Power,
        why: SimulatorError,
    ) -> Result<(), SimulatorError> {
        let SimulatorError::Failed {
            words,
            perhaps_done,
        } = why
        else {
            return Err(why);
        };
        match self.read().await.map(|mac| mac.power(id)) {
            Ok(Some(power)) if power == wanted => Ok(()),
            Ok(Some(Power::On | Power::Off)) if !perhaps_done => Err(SimulatorError::failed(words)),
            _ => Err(SimulatorError::perhaps(words)),
        }
    }
}

impl Xcrun {
    async fn look(&self) -> Result<Mac, SimulatorError> {
        let ended = match self.simctl(&["list", "devices", "-j"], READ_TIME).await {
            Ok(ended) => ended,
            Err(SimulatorError::NotReady(missing)) => return Ok(Mac::lacking(missing)),
            Err(SimulatorError::Failed { words, .. }) => return Err(SimulatorError::failed(words)),
            Err(error) => return Err(error),
        };
        match ended.code {
            Some(0) => {}
            Some(NO_SUCH_TOOL) => return Ok(Mac::lacking(self.xcode.instead())),
            Some(XCODE_NOT_AGREED_TO) => return Ok(Mac::lacking(Missing::XcodeOpened)),
            _ if !self.was_opened().await? => return Ok(Mac::lacking(Missing::XcodeOpened)),
            _ => return Err(SimulatorError::failed(ended.words)),
        }
        let read: Devices = read(ended)?;
        self.learn_models(&read).await;
        let simulators: Vec<Simulator> = read
            .devices
            .into_iter()
            .filter_map(|(runtime, devices)| {
                let system = System::ios(runtime.strip_prefix(IOS)?)?;
                Some(
                    devices
                        .into_iter()
                        .filter_map(move |device| device.simulator(&system, &self.models)),
                )
            })
            .flatten()
            .collect();
        if simulators.is_empty() {
            return self.without_phones().await;
        }
        Ok(Mac {
            simulators,
            ..Mac::default()
        })
    }

    async fn learn_models(&self, read: &Devices) {
        let phones = read.devices.values().flatten();
        let unknown: HashSet<&String> = phones
            .filter_map(|device| device.device_type_identifier.as_ref())
            .filter(|model| self.models.told(model).is_none())
            .collect();
        if unknown.is_empty() {
            return;
        }
        let listed = self.simctl(&["list", "devicetypes", "-j"], READ_TIME).await;
        let Ok(Models { models }) = listed.and_then(self::read) else {
            return;
        };
        let missing: Vec<_> = unknown
            .iter()
            .map(|model| ((*model).clone(), None))
            .collect();
        let wanted: Vec<Model> = models
            .into_iter()
            .filter(|each| unknown.contains(&each.identifier))
            .collect();
        let read = spawn_blocking(move || {
            let found = wanted.into_iter().map(|each| {
                let model = models::model_in(&each.bundle_path, each.name);
                (each.identifier, model)
            });
            found.collect::<Vec<_>>()
        });
        self.models.learn(missing);
        self.models.learn(read.await.unwrap_or_default());
    }

    async fn shot(
        &self,
        id: &SimulatorId,
        encoding: &str,
        into: &Path,
    ) -> Result<(), SimulatorError> {
        let encoding = format!("--type={encoding}");
        let into = into.to_string_lossy();
        let asked = ["io", id.as_str(), "screenshot", &encoding, &into];
        let mut ended = self.simctl(&asked, READ_TIME).await?;
        if ended.words.contains(TWO_SCREENS) {
            let asked = [
                "io",
                id.as_str(),
                "screenshot",
                &encoding,
                FIRST_SCREEN,
                &into,
            ];
            ended = self.simctl(&asked, READ_TIME).await?;
        }
        ended.well().map(drop)
    }

    async fn inside(&self, id: &SimulatorId, asked: &[&str]) -> Result<Ended, SimulatorError> {
        let asked = [&["spawn", id.as_str()], asked].concat();
        self.simctl(&asked, READ_TIME).await?.well()
    }

    async fn runs_inside(
        &self,
        id: &SimulatorId,
        service: &str,
    ) -> Result<Option<String>, SimulatorError> {
        let listed = self.inside(id, &["launchctl", "list"]).await?;
        Ok(String::from_utf8_lossy(&listed.stdout)
            .lines()
            .filter_map(|line| {
                let mut words = line.split_whitespace();
                Some((words.next()?.to_owned(), words.nth(1)? == service))
            })
            .find_map(|(process, is_it)| (is_it && process != "-").then_some(process)))
    }

    async fn is_back(&self, id: &SimulatorId, service: &str, before: Option<&str>) -> bool {
        let back = async {
            loop {
                let process = self.runs_inside(id, service).await.ok().flatten();
                if process.is_some() && process.as_deref() != before {
                    return;
                }
                clock::sleep(LOOK_AGAIN).await;
            }
        };
        clock::timeout(BACK_TIME, back).await.is_ok()
    }

    async fn shown_now(&self, id: &SimulatorId) -> Option<Vec<u8>> {
        let folder = tempfile::tempdir().ok()?;
        let file = folder.path().join("screen.bmp");
        self.shot(id, "bmp", &file).await.ok()?;
        tokio::fs::read(&file).await.ok()
    }

    async fn start_screen_gone(&self, id: &SimulatorId) -> Result<(), SimulatorError> {
        loop {
            let picture = self.shown_now(id).await;
            match picture.as_deref().and_then(is_start_screen) {
                Some(false) => return Ok(()),
                Some(true) => {}
                None => self.still_on(id).await?,
            }
            clock::sleep(LOOK_AGAIN).await;
        }
    }

    async fn still_on(&self, id: &SimulatorId) -> Result<(), SimulatorError> {
        match self.read().await.map(|mac| mac.power(id)) {
            Ok(Some(Power::Off)) => Err(SimulatorError::failed(TURNED_OFF)),
            _ => Ok(()),
        }
    }

    async fn takes_taps(&self, id: &SimulatorId) -> Result<(), SimulatorError> {
        match clock::timeout(self.start_screen_time, self.start_screen_gone(id)).await {
            Ok(gone) => gone?,
            Err(_) => {
                tracing::warn!(
                    simulator = id.as_str(),
                    "a simulator's start screen was not seen to go; its first taps may be lost"
                );
            }
        }
        clock::sleep(self.settle_time).await;
        self.still_on(id).await
    }

    async fn was_opened(&self) -> Result<bool, SimulatorError> {
        let asked = ["xcodebuild", "-checkFirstLaunchStatus"];
        Ok(self.run(&asked, READ_TIME).await?.code == Some(0))
    }

    async fn newest_system(&self) -> Result<Option<(System, Runtime)>, SimulatorError> {
        let ended = self.simctl(&["list", "runtimes", "-j"], READ_TIME).await?;
        let Runtimes { runtimes } = read(ended)?;
        let able = runtimes
            .into_iter()
            .filter_map(|each| Some((each.system()?, each)));
        Ok(able.max_by(|(left, _), (right, _)| left.cmp(right)))
    }

    async fn without_phones(&self) -> Result<Mac, SimulatorError> {
        if !self.was_opened().await? {
            return Ok(Mac::lacking(Missing::XcodeOpened));
        }
        if self.newest_system().await?.is_some() {
            return Ok(Mac::lacking(Missing::Phone));
        }
        Ok(Mac {
            free_bytes: fs2::available_space(Path::new("/")).ok(),
            ..Mac::lacking(Missing::System)
        })
    }

    pub(crate) async fn make_phone(&self) -> Result<(), SimulatorError> {
        let until = clock::now() + READ_TIME;
        let left = || until.saturating_duration_since(clock::now());
        let (_, runtime) = self
            .newest_system()
            .await?
            .ok_or(SimulatorError::NotReady(Missing::System))?;
        let ended = self.simctl(&["list", "devicetypes", "-j"], left()).await?;
        let Models { models } = read(ended)?;
        let supported = |model: &Model| {
            let mut all = runtime.supported_device_types.iter();
            all.any(|each| each.identifier == model.identifier)
        };
        let model = models
            .into_iter()
            .filter(|model| model.product_family == "iPhone" && supported(model))
            .max_by_key(|model| {
                let words = model.name.split_whitespace().count();
                let is_numbered = model.name.contains(|each: char| each.is_ascii_digit());
                (model.min_runtime_version, is_numbered, Reverse(words))
            })
            .ok_or_else(|| SimulatorError::failed("Xcode has no iPhone for this iOS"))?;
        let asked = [
            "create",
            &model.name,
            &model.identifier,
            &runtime.identifier,
        ];
        self.simctl(&asked, left()).await?.well().map(drop)
    }

    pub(crate) async fn download_ios(
        &self,
        reached: &(dyn Fn(u8) + Send + Sync),
        mut cancel: Cancel,
    ) -> Result<(), NotInstalled> {
        let child = tokio::select! {
            biased;
            () = cancel.asked() => return Err(NotInstalled::Cancelled),
            child = self.begin(&["xcodebuild", "-downloadPlatform", "iOS"]) => child,
        };
        let mut child = child.map_err(why)?;
        let (told, wrong) = (child.stdout.take(), child.stderr.take());
        let said = async {
            tokio::join!(
                last_line(told, |line| {
                    let now = percent(line);
                    now.into_iter().for_each(reached);
                    now.is_none()
                }),
                last_line(wrong, |_| true),
                child.wait()
            )
        };
        let ended = tokio::select! {
            biased;
            ended = said => Some(ended),
            () = cancel.asked() => None,
        };
        let Some((last, words, status)) = ended else {
            let _ = child.kill().await;
            let ended = child.try_wait().ok().flatten();
            let is_done = ended.is_some_and(|status| status.success());
            return is_done.then_some(()).ok_or(NotInstalled::Cancelled);
        };
        let status = status.map_err(|error| NotInstalled::Failed(error.to_string()))?;
        let words = if words.is_empty() { last } else { words };
        let ended = Ended {
            code: status.code(),
            stdout: Vec::new(),
            words,
        };
        ended.well().map(drop).map_err(why)
    }
}

async fn last_line(from: Option<impl AsyncRead + Unpin>, is_kept: impl Fn(&str) -> bool) -> String {
    let (mut last, mut line, mut buffer) = (String::new(), Vec::new(), [0; 4096]);
    let Some(mut from) = from else {
        return last;
    };
    let mut ended = |line: &mut Vec<u8>| {
        let text = short(&String::from_utf8_lossy(line));
        line.clear();
        if !text.is_empty() && is_kept(&text) {
            last = text;
        }
    };
    while let Ok(read @ 1..) = from.read(&mut buffer).await {
        for byte in &buffer[..read] {
            if matches!(byte, b'\n' | b'\r') {
                ended(&mut line);
            } else if line.len() < LONGEST_LINE {
                line.push(*byte);
            }
        }
    }
    ended(&mut line);
    last
}

#[async_trait]
impl Apple for Xcrun {
    async fn read(&self) -> Result<Mac, SimulatorError> {
        let read = clock::timeout(READ_TIME, self.look()).await;
        read.unwrap_or_else(|_| Err(SimulatorError::failed(TOO_LATE)))
    }

    async fn turn_on(&self, id: &SimulatorId) -> Result<(), SimulatorError> {
        let until = clock::now() + self.power_time;
        let boot = self.simctl(&["boot", id.as_str()], self.power_time).await;
        let boot = match boot {
            Ok(ended) => ended,
            Err(error) => return self.settled(id, Power::On, error).await,
        };
        let left = until.saturating_duration_since(clock::now());
        let ready = match self.simctl(&["bootstatus", id.as_str()], left).await {
            Ok(ended) if ended.code == Some(0) => {
                let left = until.saturating_duration_since(clock::now());
                let taken = clock::timeout(left, self.takes_taps(id)).await;
                return taken.unwrap_or_else(|_| Err(SimulatorError::perhaps(TOO_LATE)));
            }
            Ok(ended) => SimulatorError::failed(ended.words),
            Err(error) => error,
        };
        let why = if boot.code == Some(0) {
            ready
        } else {
            SimulatorError::failed(boot.words)
        };
        self.settled(id, Power::On, why).await
    }

    async fn turn_off(&self, id: &SimulatorId) -> Result<(), SimulatorError> {
        let why = match self
            .simctl(&["shutdown", id.as_str()], self.power_time)
            .await
        {
            Ok(ended) if ended.code == Some(0) => return Ok(()),
            Ok(ended) => SimulatorError::failed(ended.words),
            Err(error) => error,
        };
        self.settled(id, Power::Off, why).await
    }

    async fn touch_is_off(&self, id: &SimulatorId) -> Result<bool, SimulatorError> {
        let told = self.inside(id, &["notifyutil", "-g", TOUCH_OFF]).await?;
        let told = String::from_utf8_lossy(&told.stdout).into_owned();
        Ok(told
            .split_whitespace()
            .last()
            .is_some_and(|state| state != "0"))
    }

    async fn repair_touch(&self, id: &SimulatorId) -> Result<(), SimulatorError> {
        let home = self.runs_inside(id, HOME_SCREEN).await?;
        self.inside(id, &["notifyutil", "-s", TOUCH_OFF, "0"])
            .await?;
        self.inside(id, &["launchctl", "kickstart", "-k", INPUT_SERVICE])
            .await?;
        if !self.is_back(id, HOME_SCREEN, home.as_deref()).await {
            return Err(SimulatorError::perhaps(TOO_LATE));
        }
        if let Ok(Some(before)) = self.runs_inside(id, SCREEN_READER).await {
            let reader = format!("system/{SCREEN_READER}");
            let _ = self
                .inside(id, &["launchctl", "kill", "SIGTERM", &reader])
                .await;
            self.is_back(id, SCREEN_READER, Some(&before)).await;
        }
        clock::sleep(self.settle_time).await;
        self.still_on(id).await
    }

    async fn read_look(&self, id: &SimulatorId) -> Result<Look, SimulatorError> {
        let told = |part: &'static str| async move {
            let asked = ["ui", id.as_str(), part];
            let ended = self.simctl(&asked, READ_TIME).await?.well()?;
            let words = String::from_utf8_lossy(&ended.stdout);
            Ok::<_, SimulatorError>(words.trim().to_ascii_lowercase())
        };
        Ok(Look {
            appearance: Appearance::parse(&told(APPEARANCE).await?),
            text_size: TextSize::parse(&told(TEXT_SIZE).await?),
        })
    }

    async fn set_look(&self, id: &SimulatorId, look: Look) -> Result<(), SimulatorError> {
        let appearance = look.appearance.map(|to| (APPEARANCE, to.as_str()));
        let text_size = look.text_size.map(|to| (TEXT_SIZE, to.as_str()));
        let mut is_begun = false;
        for (part, to) in [appearance, text_size].into_iter().flatten() {
            let asked = ["ui", id.as_str(), part, to];
            let done = self.simctl(&asked, READ_TIME).await.and_then(Ended::well);
            done.map_err(|why| match why {
                SimulatorError::Failed { words, .. } if is_begun => SimulatorError::perhaps(words),
                why => why,
            })?;
            is_begun = true;
        }
        Ok(())
    }

    async fn picture(
        &self,
        id: &SimulatorId,
        most_bytes: usize,
    ) -> Result<Vec<u8>, SimulatorError> {
        let failed = |error: io::Error| SimulatorError::failed(error.to_string());
        let folder = tempfile::tempdir().map_err(failed)?;
        let whole = folder.path().join("screen.png");
        let small = folder.path().join("screen.jpg");
        self.shot(id, "png", &whole).await?;
        let (from, to) = (whole.to_string_lossy(), small.to_string_lossy());
        for (side, quality) in SIDES_AND_QUALITIES {
            let format = ["-s", "format", "jpeg", "-s", "formatOptions", quality];
            let size = ["-Z", side, &from, "--out", &to];
            let asked = [&["sips"][..], &format, &size].concat();
            self.run(&asked, READ_TIME).await?.well()?;
            let picture = tokio::fs::read(&small).await.map_err(failed)?;
            if picture.len() <= most_bytes {
                return Ok(picture);
            }
        }
        Err(SimulatorError::failed(
            "The picture of its screen is too large",
        ))
    }
}
