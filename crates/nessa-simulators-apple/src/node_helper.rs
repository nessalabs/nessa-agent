#![allow(clippy::disallowed_types)]

use std::{
    io,
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};

use async_trait::async_trait;
use nessa_local_storage::{create_directory, PrivateTempFile};
use nessa_timer::clock;
use serde::Deserialize;
use serde_json::{json, Value};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines},
    process::{Child, ChildStdin, ChildStdout, Command},
    runtime::Handle,
};

use nessa_simulators::{
    application::{Helper, HelperFailure, Helpers, Picture},
    domain::{Ask, Button, Element, Missing, SimulatorId, Spot, Told},
};

use crate::{
    picture::{self, Asks},
    OwnHand, ProgramEnv, SERVE_SIM_VERSION,
};

const HELPER: &str = include_str!("helper.mjs");
const ANSWERS_ON_THREE: &str = r#"exec "$0" "$@" 3>&1 1>&2"#;
const OPEN_TIME: Duration = Duration::from_secs(30);
const ANSWER_TIME: Duration = Duration::from_secs(40);
const END_TIME: Duration = Duration::from_secs(2);

pub struct NodeHelpers {
    pub node: PathBuf,
    pub serve_sim: PathBuf,
    pub folder: PathBuf,
    pub env: ProgramEnv,
    pub own_hand: OwnHand,
}

struct NodeHelper {
    child: Option<Child>,
    input: Option<ChildStdin>,
    output: Lines<BufReader<ChildStdout>>,
    asked: u64,
    picture: Option<Asks>,
}

#[derive(Deserialize)]
struct Opened {
    ready: bool,
    words: Option<String>,
    picture: Option<Asks>,
}

#[derive(Deserialize)]
struct Answered {
    id: u64,
    ok: Option<Done>,
    why: Option<Why>,
    words: Option<String>,
    #[serde(default)]
    begun: bool,
}

#[derive(Default, Deserialize)]
struct Done {
    #[serde(default)]
    elements: Vec<ToldElement>,
    at: Option<ToldSpot>,
}

#[derive(Deserialize)]
struct ToldSpot {
    x: f64,
    y: f64,
}

#[derive(Deserialize)]
struct ToldElement {
    element: String,
    role: String,
    label: Option<String>,
    value: Option<String>,
    enabled: bool,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum Why {
    Gone,
    TouchOff,
    Refused,
    NotDone,
    PerhapsDone,
}

impl NodeHelpers {
    async fn finds_node(&self) -> bool {
        if self.node.components().count() > 1 {
            return self.node.is_file();
        }
        let env = (self.env)().await;
        let path = env.iter().rfind(|(name, _)| name == "PATH");
        path.is_some_and(|(_, path)| {
            std::env::split_paths(path).any(|folder| folder.join(&self.node).is_file())
        })
    }

    fn write_program(&self) -> io::Result<PathBuf> {
        create_directory(&self.folder)?;
        let path = self.folder.join(format!("helper-{SERVE_SIM_VERSION}.mjs"));
        if std::fs::read(&path).is_ok_and(|kept| kept == HELPER.as_bytes()) {
            return Ok(path);
        }
        let mut file = PrivateTempFile::new_in(&self.folder)?;
        io::Write::write_all(file.as_file_mut(), HELPER.as_bytes())?;
        file.persist(&path)?;
        Ok(path)
    }
}

#[async_trait]
impl Helpers for NodeHelpers {
    async fn missing(&self) -> Option<Missing> {
        if !self.finds_node().await {
            return Some(Missing::Node);
        }
        let program = self.serve_sim.join("dist").join("middleware.js");
        (!program.is_file()).then_some(Missing::Helper)
    }

    async fn open(&self, id: &SimulatorId, folds: bool) -> Result<Box<dyn Helper>, String> {
        let program = self.write_program().map_err(|error| error.to_string())?;
        let hand = self.own_hand.program().await;
        let xcrun = self.own_hand.xcrun.program.as_deref();
        let mut child = Command::new("/bin/sh")
            .args(["-c", ANSWERS_ON_THREE])
            .arg(&self.node)
            .arg(program)
            .arg(&self.serve_sim)
            .arg(id.as_str())
            .arg(xcrun.unwrap_or(Path::new("")))
            .arg(hand.unwrap_or_default())
            .arg(if folds { "folds" } else { "" })
            .env_clear()
            .envs((self.env)().await)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .map_err(|error| format!("{}: {error}", self.node.display()))?;
        let (Some(input), Some(output)) = (child.stdin.take(), child.stdout.take()) else {
            return Err("the helper has no pipes".to_owned());
        };
        let mut helper = NodeHelper {
            child: Some(child),
            input: Some(input),
            output: BufReader::new(output).lines(),
            asked: 0,
            picture: None,
        };
        let opened: Opened = clock::timeout(OPEN_TIME, helper.line())
            .await
            .map_err(|_| "the helper did not start in time".to_owned())??;
        if !opened.ready {
            return Err(opened.words.unwrap_or_default());
        }
        helper.picture = opened.picture;
        Ok(Box::new(helper))
    }
}

impl Drop for NodeHelper {
    fn drop(&mut self) {
        self.input = None;
        let (Some(mut child), Ok(runtime)) = (self.child.take(), Handle::try_current()) else {
            return;
        };
        runtime.spawn(async move {
            let _ = clock::timeout(END_TIME, child.wait()).await;
        });
    }
}

impl NodeHelper {
    async fn line<T: for<'a> Deserialize<'a>>(&mut self) -> Result<T, String> {
        let line = self.output.next_line().await;
        let line = line.map_err(|error| error.to_string())?;
        let line = line.ok_or_else(|| "the helper ended".to_owned())?;
        serde_json::from_str(&line).map_err(|error| error.to_string())
    }

    async fn answered(&mut self, mut asked: Value) -> Result<Answered, String> {
        self.asked += 1;
        asked["id"] = json!(self.asked);
        let line = format!("{asked}\n");
        let input = self.input.as_mut().ok_or("the helper ended")?;
        let sent = input.write_all(line.as_bytes()).await;
        sent.map_err(|error| error.to_string())?;
        loop {
            let answered: Answered = self.line().await?;
            if answered.id == self.asked {
                return Ok(answered);
            }
        }
    }
}

fn spot(spot: Spot) -> Value {
    json!({ "x": spot.x(), "y": spot.y() })
}

fn asked(ask: &Ask) -> Value {
    match ask {
        Ask::Ready { touch_is_off } => {
            json!({ "ask": "ready", "isTouchOff": touch_is_off })
        }
        Ask::Describe => json!({ "ask": "describe" }),
        Ask::TapElement(element) => json!({ "ask": "tapElement", "element": element }),
        Ask::TapSpot(at) => json!({ "ask": "tapSpot", "at": spot(*at) }),
        Ask::Drag { from, to, time } => json!({
            "ask": "drag",
            "from": spot(*from),
            "to": spot(*to),
            "milliseconds": time.as_millis() as u64,
        }),
        Ask::Touch {
            touch,
            step,
            at,
            lifted,
        } => json!({
            "ask": "touch",
            "touch": touch,
            "step": step,
            "at": spot(*at),
            "lifted": lifted,
        }),
        Ask::Type { text, by_keys } => {
            json!({ "ask": "type", "text": text, "byKeys": by_keys })
        }
        Ask::Fold { degrees } => json!({ "ask": "fold", "degrees": degrees }),
        Ask::Turn(orientation) => json!({ "ask": "turn", "to": orientation.as_str() }),
        Ask::Press(button) => json!({
            "ask": "press",
            "button": match button {
                Button::Home => "home",
                Button::Side => "side",
                Button::Delete => "delete",
                Button::Return => "return",
            },
        }),
    }
}

#[async_trait]
impl Helper for NodeHelper {
    async fn ask(&mut self, ask: &Ask) -> Result<Told, HelperFailure> {
        let lost = |words: String| HelperFailure::Lost {
            words,
            perhaps_done: *ask != Ask::Describe,
        };
        let answered = match clock::timeout(ANSWER_TIME, self.answered(asked(ask))).await {
            Ok(Ok(answered)) => answered,
            Ok(Err(words)) => return Err(lost(words)),
            Err(_) => return Err(lost("the simulator did not answer in time".to_owned())),
        };
        let words = answered.words.unwrap_or_default();
        match (answered.ok, answered.why) {
            (Some(done), _) => Ok(Told {
                elements: done.elements.into_iter().map(Element::from).collect(),
                at: done.at.and_then(|at| Spot::new(at.x, at.y)),
            }),
            (None, Some(Why::Gone)) => Err(HelperFailure::Gone),
            (None, Some(Why::TouchOff)) => Err(HelperFailure::TouchOff {
                perhaps_done: answered.begun,
            }),
            (None, Some(Why::Refused)) => Err(HelperFailure::Refused(words)),
            (None, Some(Why::NotDone)) => Err(HelperFailure::NotDone(words)),
            (None, Some(Why::PerhapsDone)) => Err(HelperFailure::PerhapsDone(words)),
            (None, None) => Err(lost(words)),
        }
    }

    async fn picture(&mut self) -> Result<Box<dyn Picture>, HelperFailure> {
        let asks = self.picture.as_ref().ok_or_else(|| {
            HelperFailure::NotDone("the helper tells no way to its picture".to_owned())
        })?;
        picture::open(asks).await
    }
}

impl From<ToldElement> for Element {
    fn from(told: ToldElement) -> Self {
        Self {
            element: told.element,
            role: told.role,
            label: told.label,
            value: told.value,
            enabled: told.enabled,
            x: told.x,
            y: told.y,
            width: told.width,
            height: told.height,
        }
    }
}
