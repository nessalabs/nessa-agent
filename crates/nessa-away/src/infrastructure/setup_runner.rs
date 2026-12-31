use crate::{
    application::{Ran, RanTo, RunsCommands},
    domain::AwayError,
};
use async_trait::async_trait;
use nessa_conversation::{
    application::background_tasks::{BackgroundRunner, BackgroundTarget},
    domain::{BackgroundCommand, TaskCause, TaskInitiator, TaskStop},
};
use nessa_processes::groups;
use nessa_timer::clock;
use std::{
    fs,
    io::{ErrorKind, Write},
    path::Path,
    sync::Arc,
    time::{Duration, UNIX_EPOCH},
};
use tokio::sync::watch;

const LONGEST_COMMAND_SECONDS: u64 = 20 * 60;
const LOOKS_FOR_THE_GROUP: Duration = Duration::from_millis(10);
const BOOT_IS_ABOUT: u64 = 30;
const LOOKS_AGAIN: Duration = Duration::from_millis(50);
const MOST_LOOKS: usize = 60;

pub struct SetupRunner(pub Arc<dyn BackgroundRunner>);

fn not_started(why: &str) -> Ran {
    Ran {
        to: RanTo::BadEnd(None),
        is_gone: true,
        said: why.to_owned(),
    }
}

const PRELUDE: &str = r#"nessa_group=$(ps -o pgid= -p $$ 2>/dev/null || cut -d' ' -f5 /proc/$$/stat)
nessa_group=${nessa_group// /}
echo "$nessa_group" > {asks} || exit 1
for _ in {1..200}; do
  [ -e {mark} ] && read -r nessa_known _ < {mark} && [ "$nessa_known" = "$nessa_group" ] && break
  sleep 0.05
done
[ -n "$nessa_group" ] && [ "$nessa_known" = "$nessa_group" ] || { echo "Nessa can't keep track of this command." >&2; exit 1; }
unset nessa_group nessa_known
"#;

fn held_until_marked(command: &str, asks: &Path, mark: &Path) -> Option<String> {
    let quoted = |path: &Path| Some(format!("'{}'", path.to_str()?.replace('\'', r"'\''")));
    let prelude = PRELUDE.replace("{asks}", &quoted(asks)?);
    Some(prelude.replace("{mark}", &quoted(mark)?) + command)
}

struct Group {
    id: u32,
    started: u64,
    boot: u64,
}

fn is_from_before_this_boot(mark: &Path) -> bool {
    let kept = fs::metadata(mark).and_then(|found| found.modified()).ok();
    let kept = kept.and_then(|kept| kept.duration_since(UNIX_EPOCH).ok());
    kept.zip(groups::boot())
        .is_some_and(|(kept, boot)| kept.as_secs() + BOOT_IS_ABOUT < boot)
}

impl Group {
    fn known_as(id: u32) -> Option<Self> {
        Some(Self {
            id,
            started: groups::started(id)?,
            boot: groups::boot().unwrap_or_default(),
        })
    }

    fn read(mark: &Path) -> Result<Option<Self>, AwayError> {
        let kept = match fs::read_to_string(mark) {
            Ok(kept) => kept,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(files(error)),
        };
        let mut parts = kept.split_whitespace().map(str::parse::<u64>);
        let (Some(Ok(id)), Some(Ok(started)), Some(Ok(boot))) =
            (parts.next(), parts.next(), parts.next())
        else {
            return match is_from_before_this_boot(mark) {
                true => Ok(None),
                false => Err(AwayError::Files(
                    "what a setup started can't be read".into(),
                )),
            };
        };
        let id = u32::try_from(id).map_err(|error| AwayError::Files(error.to_string()))?;
        Ok(Some(Self { id, started, boot }))
    }

    fn keep(&self, mark: &Path) -> std::io::Result<()> {
        let written = mark.with_extension("new");
        let mut file = fs::File::create(&written)?;
        writeln!(file, "{} {} {}", self.id, self.started, self.boot)?;
        file.sync_all()?;
        fs::rename(written, mark)
    }

    fn still_runs(&self) -> bool {
        let boot = groups::boot().unwrap_or_default();
        boot.abs_diff(self.boot) <= BOOT_IS_ABOUT && groups::still_runs(self.id, self.started)
    }
}

async fn marks(asks: &Path, mark: &Path) {
    loop {
        let asked = fs::read_to_string(asks).unwrap_or_default();
        let group = asked.ends_with('\n').then(|| asked.trim().parse().ok());
        if let Some(group) = group.flatten().and_then(Group::known_as) {
            if let Err(error) = group.keep(mark) {
                tracing::warn!(%error, "which programs a setup starts can't be kept; it doesn't start");
            }
            return;
        }
        clock::sleep(LOOKS_FOR_THE_GROUP).await;
    }
}

fn files(error: std::io::Error) -> AwayError {
    AwayError::Files(error.to_string())
}

#[async_trait]
impl RunsCommands for SetupRunner {
    async fn run(
        &self,
        command: &str,
        folder: &Path,
        mark: &Path,
        mut stop: watch::Receiver<bool>,
    ) -> Ran {
        if let Err(error) = mark.parent().map_or(Ok(()), fs::create_dir_all) {
            return not_started(&error.to_string());
        }
        let asks = mark.with_extension("asks");
        let _ = fs::remove_file(&asks);
        let command = held_until_marked(command, &asks, mark)
            .and_then(|command| BackgroundCommand::new(command, LONGEST_COMMAND_SECONDS).ok());
        let Some(command) = command else {
            return not_started("Nessa can't run this command.");
        };
        let Some(folder) = folder.to_str() else {
            return not_started("Nessa can't run a command in a folder with this name.");
        };
        let by = TaskInitiator::new("nessa".into(), "gateway".into(), "worktree-goes".into());
        let Ok(by) = by else {
            return not_started("Nessa can't run this command.");
        };
        let (stops, stopped) = watch::channel(None);
        let target = BackgroundTarget::Local(folder.to_owned());
        let runs = self.0.run(command, target, stopped);
        tokio::pin!(runs);
        let marked = marks(&asks, mark);
        let stopped = async { stop.wait_for(|stop| *stop).await.is_ok() };
        tokio::pin!(marked, stopped);
        let mut is_marked = false;
        let ended = loop {
            tokio::select! {
                ended = &mut runs => break ended,
                () = &mut marked, if !is_marked => is_marked = true,
                is_asked = &mut stopped, if stops.borrow().is_none() => {
                    if !is_asked {
                        break runs.await;
                    }
                    stops.send_replace(Some(TaskStop::ConversationStopped(by.clone())));
                }
            }
        };
        let _ = fs::remove_file(&asks);
        if ended.cleanup_verified {
            let _ = fs::remove_file(mark);
        }
        let said = [ended.stdout, ended.stderr, ended.error.unwrap_or_default()];
        let said: Vec<_> = said.iter().map(|said| said.trim()).collect();
        let said: Vec<_> = said.into_iter().filter(|said| !said.is_empty()).collect();
        Ran {
            to: match ended.cause {
                TaskCause::Exited if ended.exit_code == Some(0) => RanTo::GoodEnd,
                TaskCause::Exited | TaskCause::SpawnFailed | TaskCause::WorkerFailed => {
                    RanTo::BadEnd(ended.exit_code)
                }
                TaskCause::TimedOut => RanTo::TimeLimit,
                TaskCause::Cancelled | TaskCause::Interrupted => RanTo::NessaStop,
            },
            is_gone: ended.cleanup_verified,
            said: said.join("\n"),
        }
    }

    async fn clear(&self, mark: &Path) -> Result<(), AwayError> {
        let group = Group::read(mark)?;
        let mut looks = 0;
        while let Some(group) = group.as_ref().filter(|group| group.still_runs()) {
            if looks == MOST_LOOKS {
                return Err(AwayError::Files("a setup's programs still run".into()));
            }
            groups::end(group.id, group.started);
            clock::sleep(LOOKS_AGAIN).await;
            looks += 1;
        }
        match fs::remove_file(mark) {
            Err(error) if error.kind() != ErrorKind::NotFound => Err(files(error)),
            _ => Ok(()),
        }
    }
}
