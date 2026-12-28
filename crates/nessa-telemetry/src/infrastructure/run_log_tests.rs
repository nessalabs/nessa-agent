use super::*;
use crate::{Fact, OutsideCall, Run, RunId, Runs, Telemetry};
use std::time::Duration;

const LIMIT: u64 = 40;

#[derive(Clone, Copy, Debug)]
enum Act {
    Short,
    Long,
    Restart,
    CutOff,
}

fn sequences<Item: Copy>(items: &[Item], length: u32) -> impl Iterator<Item = Vec<Item>> + '_ {
    let count = items.len();
    (0..count.pow(length)).map(move |mut number| {
        (0..length)
            .map(|_| {
                let item = items[number % count];
                number /= count;
                item
            })
            .collect()
    })
}

fn lines(path: &Path) -> Vec<String> {
    let text = |path: &Path| fs::read_to_string(path).unwrap_or_default();
    (text(&previous(path)) + &text(path))
        .lines()
        .map(str::to_owned)
        .collect()
}

#[test]
fn spec_devrun_005_the_latest_lines_stay_whole_within_the_bound_whatever_happens() {
    let home = tempfile::tempdir().unwrap();
    let acts = [Act::Short, Act::Long, Act::Restart, Act::CutOff];
    for (number, sequence) in sequences(&acts, 6).enumerate() {
        let path = home.path().join(format!("{number}.log"));
        let mut file = BoundedFile::open(path.clone(), LIMIT).unwrap();
        let mut told: Vec<String> = Vec::new();
        let mut cuts = 0;
        let mut ended = true;
        for (step, act) in sequence.iter().enumerate() {
            let line = match act {
                Act::Short => format!("{step} short"),
                Act::Long => format!("{step} {}", "l".repeat(28)),
                Act::Restart => {
                    file = BoundedFile::open(path.clone(), LIMIT).unwrap();
                    ended = true;
                    continue;
                }
                Act::CutOff if !ended => continue,
                Act::CutOff => {
                    cuts += 1;
                    ended = false;
                    let mut raw = OpenOptions::new().append(true).open(&path).unwrap();
                    raw.write_all(b"cut").unwrap();
                    file.open = None;
                    told.push("cut".into());
                    continue;
                }
            };
            file.write(&(line.clone() + "\n")).unwrap();
            told.push(line);
            ended = true;

            let kept = lines(&path);
            let latest = &told[told.len() - kept.len()..];
            assert_eq!(kept, latest, "{sequence:?}");
            assert_eq!(kept.last(), told.last(), "{sequence:?}");
            for part in [path.clone(), previous(&path)] {
                let size = fs::metadata(&part).map_or(0, |found| found.len());
                assert!(size <= LIMIT + 4 * cuts, "{size} in {sequence:?}");
            }
        }
    }
}

#[test]
fn spec_devrun_006_a_repeat_is_told_once_in_ten_minutes_and_none_is_lost_from_the_count() {
    #[derive(Clone, Copy, Debug)]
    enum Act {
        Cloud,
        Vault,
        Wait,
    }
    let cloud = Failure::new("nessa-pages", "read", "no_answer");
    let vault = Failure::new("vault", "open", "locked");
    for sequence in sequences(&[Act::Cloud, Act::Vault, Act::Wait], 9) {
        let mut said = Said::default();
        let mut now = SystemTime::UNIX_EPOCH;
        let mut seen: HashMap<&Failure, (u64, u64, Option<SystemTime>)> = HashMap::new();
        for act in &sequence {
            let failure = match act {
                Act::Cloud => &cloud,
                Act::Vault => &vault,
                Act::Wait => {
                    now += Duration::from_secs(4 * 60);
                    continue;
                }
            };
            let (happened, accounted, last) = seen.entry(failure).or_default();
            *happened += 1;
            match said.say(&StartedBy::Work("sync"), failure, now) {
                Some(again) => {
                    *accounted += again + 1;
                    assert_eq!(happened, accounted, "{sequence:?}");
                    if let Some(last) = last.replace(now) {
                        assert!(now.duration_since(last).unwrap() >= ROOM_AGAIN_AFTER);
                    }
                }
                None => {
                    let since = now.duration_since(last.unwrap()).unwrap();
                    assert!(since < ROOM_AGAIN_AFTER, "{sequence:?}");
                }
            }
        }
    }
}

#[test]
fn what_was_said_is_remembered_within_a_bound() {
    let mut said = Said::default();
    for line in 0..MOST_REMEMBERED as u32 * 2 {
        let failure = Failure::in_program("logged", "nessa_docs", line);
        let now = SystemTime::UNIX_EPOCH + Duration::from_millis(u64::from(line));
        assert_eq!(said.say(&StartedBy::Work("sync"), &failure, now), Some(0));
        assert!(said.0.len() <= MOST_REMEMBERED);
    }
}

#[test]
fn spec_devrun_006_a_count_not_told_yet_outlives_other_failures() {
    let by = StartedBy::Work("sync");
    let at = |ms: u64| SystemTime::UNIX_EPOCH + Duration::from_millis(ms);
    let failure = |line| Failure::in_program("logged", "nessa_docs", line);
    let mut said = Said::default();
    assert_eq!(said.say(&by, &failure(0), at(0)), Some(0));
    assert_eq!(said.say(&by, &failure(0), at(1)), None);
    for line in 1..=MOST_REMEMBERED as u32 {
        said.say(&by, &failure(line), at(u64::from(line) + 1));
    }
    let later = at(0) + ROOM_AGAIN_AFTER;
    assert_eq!(said.say(&by, &failure(0), later), Some(1));
}

struct Told {
    home: tempfile::TempDir,
    telemetry: Telemetry,
}

impl Told {
    fn new() -> Self {
        let home = tempfile::tempdir().unwrap();
        let log = RunLog::open(home.path().join("runs.log")).unwrap();
        Self {
            telemetry: Telemetry::new(vec![Box::new(log)], 64).unwrap(),
            home,
        }
    }

    fn begin(&self, by: StartedBy) -> Run {
        let id = RunId::read("0123456789AB");
        Runs::new(self.telemetry.clone()).begin(id, by)
    }

    fn lines(&self) -> Vec<Json> {
        assert!(self.telemetry.flush(Duration::from_secs(10)));
        lines(&self.home.path().join("runs.log"))
            .iter()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }
}

fn asked() -> StartedBy {
    StartedBy::Request("pages.publish")
}

#[tokio::test]
async fn spec_devrun_001_a_failure_tells_its_run_and_every_step_before_it() {
    let told = Told::new();
    let run = told.begin(asked());
    run.carry(async {
        let call = OutsideCall::begin("nessa-pages", "POST", &["pages", "p_9", "releases"]);
        assert_eq!(call.run_id(), "0123456789AB");
        call.answered(200);
        call.answered(404);
        Run::here().raise(
            Fact::new("page.published")
                .id("page", "p_9")
                .number("version", 3),
        );
        OutsideCall::begin("nessa-pages", "GET", &["pages", "p_9"]).answered(503);
    })
    .await;
    assert!(run.has_failed());
    let lines = told.lines();
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert_eq!(lines[0]["event"], "page.published");
    assert_eq!(lines[0]["details"], json!({"page": "p_9", "version": 3}));
    let failed = &lines[1];
    for line in &lines {
        assert_eq!(line["run"], "0123456789AB");
        assert_eq!(line["by"], "pages.publish");
    }
    assert_eq!(failed["event"], "failed");
    assert_eq!(failed["part"], "nessa-pages");
    assert_eq!(failed["step"], "GET /pages/*");
    assert_eq!(failed["problem"], "service_failed");
    assert_eq!(failed["status"], 503);
    let steps: Vec<&Json> = failed["before"]
        .as_array()
        .unwrap()
        .iter()
        .map(|step| &step[1])
        .collect();
    assert_eq!(
        steps,
        [
            "nessa-pages POST /pages/*/releases",
            "page.published",
            "nessa-pages GET /pages/*"
        ]
    );
}

#[tokio::test]
async fn spec_devrun_006_each_failure_somebody_waited_for_is_kept_up_to_a_bound() {
    let told = Told::new();
    for by in [
        asked(),
        asked(),
        StartedBy::Work("sync"),
        StartedBy::Work("sync"),
    ] {
        let run = told.begin(by);
        run.raise_failed(Failure::new("vault", "open", "locked"), None);
    }
    let by: Vec<Json> = told.lines().iter().map(|line| line["by"].clone()).collect();
    assert_eq!(by, ["pages.publish", "pages.publish", "sync"]);

    let mut said = Said::default();
    let failure = Failure::new("vault", "open", "locked");
    let mut say = |now| said.say(&asked(), &failure, SystemTime::UNIX_EPOCH + now);
    let kept = (0..100).filter(|second| say(Duration::from_secs(*second)).is_some());
    assert_eq!(kept.count(), MOST_ALIKE as usize);
    assert_eq!(say(ROOM_AGAIN_AFTER), Some(100 - u64::from(MOST_ALIKE)));
    assert_eq!(say(ROOM_AGAIN_AFTER), Some(0));
}

#[tokio::test]
async fn spec_devrun_002_a_spawned_task_belongs_to_the_run_it_was_given() {
    let told = Told::new();
    let run = told.begin(asked());
    let (lost, given) = run
        .carry(async {
            let run = Run::here();
            let lost = tokio::spawn(async { Run::current().is_none() });
            let given = tokio::spawn(run.carry(async { Run::here().id() }));
            let blocked = crate::blocking(|| Run::here().id());
            let spawned = crate::spawn(async { Run::here().id() });
            assert_eq!(spawned.await.unwrap(), Run::here().id());
            assert_eq!(blocked.await.unwrap(), run.id());
            (lost.await.unwrap(), given.await.unwrap())
        })
        .await;
    assert!(lost);
    assert_eq!(given, run.id());
    assert!(Run::current().is_none());
    assert!(crate::blocking(|| Run::current().is_none()).await.unwrap());
    assert!(crate::spawn(async { Run::current().is_none() })
        .await
        .unwrap());
    assert_ne!(Run::here().id(), Run::here().id());
}

#[tokio::test]
async fn spec_devrun_002_work_in_the_background_gets_runs_with_its_name() {
    let by = || Run::here().started_by().name();
    assert_eq!(by(), "background");
    let told = Told::new();
    crate::background("copies", async {
        assert_eq!(by(), "copies");
        assert_ne!(Run::here().id(), Run::here().id());
        assert_eq!(crate::blocking(by).await.unwrap(), "copies");
        assert_eq!(crate::spawn(async move { by() }).await.unwrap(), "copies");
        let asked = told.begin(asked());
        asked
            .carry(async { assert_eq!(by(), "pages.publish") })
            .await;
    })
    .await;
}

#[test]
fn a_run_log_keeps_no_spans() {
    let told = Told::new();
    assert!(!told.telemetry.keeps_spans());
    told.telemetry
        .emit(Event::point("nessa.turn.admitted", SystemTime::UNIX_EPOCH));
    assert!(told.lines().is_empty());
}

#[cfg(unix)]
#[test]
fn only_this_person_reads_the_file_and_a_link_is_not_followed() {
    use std::os::unix::fs::PermissionsExt;
    let told = Told::new();
    let path = told.home.path().join("runs.log");
    let mode = fs::metadata(&path).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
    let link = told.home.path().join("link.log");
    std::os::unix::fs::symlink(&path, &link).unwrap();
    assert!(RunLog::open(link).is_err());
}
