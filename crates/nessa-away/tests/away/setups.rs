use crate::{chat_work::press, databases::Reader, support::*};
use async_trait::async_trait;
use nessa_away::presentation::WorktreeSettingsArea;
use nessa_away::{
    application::{
        AskForStart, NotAnswered, NotDone, NotSetBack, OwnCopies, Ran, RanTo, RunsCommands,
        SetupRecords, SetupView, Setups, StartsFrom, ThreadStands, WorkDone,
    },
    domain::{
        can_be_commands, cause_of, commands_for, files_that_say, AwayError, OwnCopy, SetupCause,
        SetupFailure, SetupStands, LONGEST_COMMAND, MOST_COMMANDS,
    },
    infrastructure::{FileCopyRecords, FileSetupRecords, GitWorktrees},
};
use nessa_contract_machines::methods::{WorktreesListSetups, WorktreesSetSetup};
use nessa_databases_talk::SqliteFiles;
use nessa_gateway_frame::testing::{ask, owner, person, Happened};
use nessa_timer::clock;
use serde_json::json;
use std::{
    collections::VecDeque,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::sync::{watch, Notify};

const CHAT: &str = "99999999-2222-4333-8444-555555555555";
const OTHER: &str = "99999999-2222-4333-8444-666666666666";
const PNPM: &str = "pnpm install --frozen-lockfile";
const UV: &str = "uv sync --frozen";
const SOON: Duration = Duration::from_secs(10);

fn went_well() -> Ran {
    Ran {
        to: RanTo::GoodEnd,
        is_gone: true,
        said: "Done".into(),
    }
}

fn failed(exit_code: i32, said: &str) -> Ran {
    Ran {
        to: RanTo::BadEnd(Some(exit_code)),
        said: said.into(),
        ..went_well()
    }
}

#[derive(Default)]
struct Runner {
    ran: Mutex<Vec<(String, PathBuf)>>,
    ends: Mutex<VecDeque<Ran>>,
    holds: Mutex<bool>,
    stays: Mutex<bool>,
    started: Notify,
    clearing: Mutex<Option<Arc<Notify>>>,
    clears: Notify,
    folder_at_the_end: Mutex<Vec<bool>>,
}

impl Runner {
    fn ends(&self, ran: impl IntoIterator<Item = Ran>) {
        self.ends.lock().unwrap().extend(ran);
    }

    fn commands(&self) -> Vec<String> {
        let ran = self.ran.lock().unwrap();
        ran.iter().map(|(command, _)| command.clone()).collect()
    }
}

#[async_trait]
impl RunsCommands for Runner {
    async fn run(
        &self,
        command: &str,
        folder: &Path,
        _: &Path,
        mut stop: watch::Receiver<bool>,
    ) -> Ran {
        let ran = (command.to_owned(), folder.to_owned());
        self.ran.lock().unwrap().push(ran);
        self.started.notify_one();
        if *self.holds.lock().unwrap() {
            let _ = stop.wait_for(|stop| *stop).await;
            self.folder_at_the_end.lock().unwrap().push(folder.is_dir());
            return failed(1, "stopped");
        }
        self.ends.lock().unwrap().pop_front().unwrap_or(went_well())
    }

    async fn clear(&self, _: &Path) -> Result<(), AwayError> {
        let held = self.clearing.lock().unwrap().clone();
        if let Some(held) = held {
            self.clears.notify_one();
            held.notified().await;
        }
        match *self.stays.lock().unwrap() {
            true => Err(AwayError::Files("still runs".into())),
            false => Ok(()),
        }
    }
}

struct Setting {
    world: World,
    root: PathBuf,
    notes: Arc<Notes>,
    runner: Arc<Runner>,
    own: OwnCopies,
    setups: Arc<Setups>,
}

impl Setting {
    fn with(files: &[&str]) -> Self {
        let world = World::new();
        for file in files {
            let path = world.project.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "").unwrap();
        }
        if !files.is_empty() {
            git(&world.project, &["add", "-A"]);
            git(&world.project, &["commit", "-qm", "Lock files"]);
        }
        let root = world.dir.path().canonicalize().unwrap().join("own");
        let notes = Arc::new(Notes::default());
        let runner = Arc::new(Runner::default());
        let (own, setups) = Self::opened(&root, &notes, &runner);
        Self {
            world,
            root,
            notes,
            runner,
            own,
            setups,
        }
    }

    fn opened(root: &Path, notes: &Arc<Notes>, runner: &Arc<Runner>) -> (OwnCopies, Arc<Setups>) {
        let own = OwnCopies::new(
            root.join("folders"),
            Arc::new(GitWorktrees::default()),
            Arc::new(FileCopyRecords::new(root.join("records"))),
            notes.clone(),
            sharing_in(root),
        );
        own.bind_chats(Arc::new(Standing(Mutex::new(ThreadStands::Open))));
        let setups = setups_in(root, notes.clone());
        setups.bind_runner(runner.clone());
        own.bind_setups(setups.clone());
        (own, setups)
    }

    fn again(&mut self) {
        (self.own, self.setups) = Self::opened(&self.root, &self.notes, &self.runner);
    }

    fn records(&self) -> FileSetupRecords {
        FileSetupRecords::new(&self.root.join("setups"))
    }

    async fn chat_in(&self, chat: &str, folder: PathBuf, own_copy: bool) -> Option<OwnCopy> {
        let ask = AskForStart {
            chat: chat.into(),
            folder: Some(folder),
            base: Some(StartsFrom::Branch {
                branch: "main".into(),
                own_copy,
            }),
            about: None,
            who: "owner".into(),
        };
        self.own.start(ask).await.unwrap();
        self.own.of(chat).unwrap()
    }

    async fn chat(&self, chat: &str) -> OwnCopy {
        let made = self.chat_in(chat, self.world.project.clone(), true);
        made.await.unwrap()
    }

    async fn answers(&self, copy: &OwnCopy, commands: &[&str], is_on: bool) {
        let commands = owned(commands);
        let answered = self.setups.answer(copy, &commands, is_on, "owner");
        answered.await.unwrap();
    }

    async fn ended(&self, chat: &str) -> Option<SetupStands> {
        let setup = self.setups.wait(chat, SOON).await.unwrap();
        setup.map(|setup| setup.stands)
    }

    fn noted(&self) -> Vec<(String, String, String, String)> {
        let notes = self.notes.0.lock().unwrap();
        let of_setups = notes.iter().filter(|e| e.action.starts_with("setup_"));
        let text = |event: &nessa_away::domain::AwayEvent| {
            (
                event.action.to_string(),
                event.before.to_string(),
                event.after.to_string(),
                event.initiator.to_string(),
            )
        };
        of_setups.map(text).collect()
    }
}

fn owned(commands: &[&str]) -> Vec<String> {
    commands.iter().map(|one| (*one).to_owned()).collect()
}

fn asks(commands: &[&str]) -> Option<SetupView> {
    Some(SetupView::Asks(owned(commands)))
}

#[test]
fn spec_wtsetup_001_what_each_lock_file_needs() {
    for (files, commands) in [
        (&["pnpm-lock.yaml"][..], &[PNPM][..]),
        (&["package-lock.json"], &["npm ci"]),
        (&["npm-shrinkwrap.json", "package-lock.json"], &["npm ci"]),
        (&["yarn.lock"], &["yarn install --frozen-lockfile"]),
        (&["yarn.lock", ".yarnrc.yml"], &["yarn install --immutable"]),
        (&["bun.lock"], &["bun install --frozen-lockfile"]),
        (
            &["bun.lockb", "bun.lock"],
            &["bun install --frozen-lockfile"],
        ),
        (&["uv.lock"], &[UV]),
        (&["poetry.lock"], &["poetry install"]),
        (&["Pipfile.lock"], &["pipenv sync"]),
        (&["Gemfile.lock"], &["bundle install"]),
        (&["composer.lock"], &["composer install"]),
        (&["uv.lock", "pnpm-lock.yaml"], &[PNPM, UV]),
        (&["Cargo.lock", ".yarnrc.yml"], &[]),
        (&[], &[]),
    ] {
        assert_eq!(commands_for(files), owned(commands), "{files:?}");
        assert!(commands.is_empty() || can_be_commands(&owned(commands)));
        let known: Vec<_> = files_that_say().collect();
        let known = files.iter().filter(|file| known.contains(file)).count();
        assert!(known >= commands.len());
    }
}

#[test]
fn spec_wtsetup_001_two_that_disagree() {
    let two = ["package-lock.json", "pnpm-lock.yaml", "uv.lock"];
    assert_eq!(commands_for(&two), [UV]);
    assert_eq!(commands_for(&two[..2]), Vec::<String>::new());
}

#[tokio::test]
async fn spec_wtsetup_001_the_folder_before_the_root() {
    let setting = Setting::with(&["pnpm-lock.yaml", "tools/uv.lock"]);
    let tools = setting.world.project.join("tools");
    let app = setting.world.project.join("app");
    let of_the_folder = setting.chat_in(CHAT, tools, true).await.unwrap();
    assert_eq!(setting.setups.view(&of_the_folder).unwrap(), asks(&[UV]));
    let of_the_root = setting.chat_in(OTHER, app, true).await.unwrap();
    assert_eq!(setting.setups.view(&of_the_root).unwrap(), asks(&[PNPM]));

    let nothing = Setting::with(&[]);
    let copy = nothing.chat(CHAT).await;
    assert_eq!(nothing.setups.view(&copy).unwrap(), None);
    let answered = nothing.setups.answer(&copy, &[], true, "owner").await;
    assert_eq!(answered, Err(NotAnswered::NothingToAsk));
}

#[tokio::test]
async fn spec_wtsetup_002_nothing_runs_before_a_yes() {
    let setting = Setting::with(&["pnpm-lock.yaml"]);
    let first = setting.chat(CHAT).await;
    assert_eq!(setting.setups.view(&first).unwrap(), asks(&[PNPM]));
    let others = owned(&["pnpm install"]);
    let answered = setting.setups.answer(&first, &others, true, "owner").await;
    assert_eq!(answered, Err(NotAnswered::OtherCommands));
    assert_eq!(setting.setups.answers().unwrap(), []);

    setting.answers(&first, &[PNPM], true).await;
    assert_eq!(setting.setups.view(&first).unwrap(), None);
    assert_eq!(setting.ended(CHAT).await, None);
    assert_eq!(setting.runner.commands(), Vec::<String>::new());

    let second = setting.chat(OTHER).await;
    assert_eq!(setting.ended(OTHER).await, Some(SetupStands::Done));
    assert_eq!(setting.runner.commands(), [PNPM]);
    let stands = setting.setups.view(&second).unwrap();
    let is_done =
        matches!(&stands, Some(SetupView::Stands(setup)) if setup.stands == SetupStands::Done);
    assert!(is_done, "{stands:?}");
}

#[tokio::test]
async fn spec_threadbranch_002_the_project_of_a_thread_of_a_thread() {
    let setting = Setting::with(&["pnpm-lock.yaml"]);
    let first = setting.chat(CHAT).await;
    setting.answers(&first, &[PNPM], true).await;
    let ask = AskForStart {
        chat: OTHER.into(),
        folder: Some(first.folder.clone()),
        base: Some(StartsFrom::ByItself),
        about: None,
        who: "owner".into(),
    };
    setting.own.start(ask).await.unwrap();
    let below = setting.own.of(OTHER).unwrap().unwrap();
    assert_eq!(below.project, first.project);
    assert_eq!(below.from, first.branch);
    assert_eq!(setting.ended(OTHER).await, Some(SetupStands::Done));
    assert_eq!(setting.runner.commands(), [PNPM]);

    std::fs::write(below.folder.join("more.txt"), "more\n").unwrap();
    setting.own.add_work(OTHER, &press("owner")).await.unwrap();
    assert!(first.folder.join("more.txt").exists());

    let gone = first.folder.to_str().unwrap();
    git(&first.project, &["worktree", "remove", "--force", gone]);
    std::fs::write(below.folder.join("last.txt"), "last\n").unwrap();
    assert!(setting.own.start_of_work(OTHER).await.unwrap().is_some());
    setting.own.add_work(OTHER, &press("owner")).await.unwrap();
    let added = format!("{}:last.txt", first.branch);
    assert_eq!(git(&first.project, &["show", &added]), "last");
}

#[tokio::test]
async fn spec_wtsetup_002_other_commands_ask_again() {
    let setting = Setting::with(&["pnpm-lock.yaml"]);
    let first = setting.chat(CHAT).await;
    setting.answers(&first, &[PNPM], true).await;
    std::fs::write(setting.world.project.join("uv.lock"), "").unwrap();
    git(&setting.world.project, &["add", "-A"]);
    git(&setting.world.project, &["commit", "-qm", "Python too"]);

    let second = setting.chat(OTHER).await;
    assert_eq!(setting.ended(OTHER).await, None);
    assert_eq!(setting.runner.commands(), Vec::<String>::new());
    assert_eq!(setting.setups.view(&second).unwrap(), asks(&[PNPM, UV]));
    setting.answers(&second, &[PNPM, UV], true).await;
    let kept = setting.setups.answers().unwrap();
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].commands, [PNPM, UV]);
}

#[tokio::test]
async fn spec_wtsetup_002_a_no_holds() {
    let mut setting = Setting::with(&["pnpm-lock.yaml"]);
    let first = setting.chat(CHAT).await;
    setting.answers(&first, &[PNPM], false).await;
    setting.again();
    std::fs::write(setting.world.project.join("uv.lock"), "").unwrap();
    git(&setting.world.project, &["add", "-A"]);
    git(&setting.world.project, &["commit", "-qm", "Python too"]);
    let second = setting.chat(OTHER).await;
    for copy in [&first, &second] {
        assert_eq!(setting.setups.view(copy).unwrap(), None);
    }
    assert_eq!(setting.runner.commands(), Vec::<String>::new());
}

#[tokio::test]
async fn spec_wtsetup_002_a_late_answer() {
    let setting = Setting::with(&["pnpm-lock.yaml"]);
    let first = setting.chat(CHAT).await;
    let second = setting.chat(OTHER).await;
    setting.answers(&first, &[PNPM], false).await;
    let same = owned(&[PNPM]);
    let late = setting.setups.answer(&second, &same, true, "owner");
    assert_eq!(late.await, Err(NotAnswered::NothingToAsk));
    assert!(!setting.setups.answers().unwrap()[0].is_on);
}

#[tokio::test]
async fn spec_wtsetup_002_two_branches_that_differ() {
    let setting = Setting::with(&["pnpm-lock.yaml"]);
    let first = setting.chat(CHAT).await;
    setting.answers(&first, &[PNPM], true).await;
    std::fs::write(setting.world.project.join("uv.lock"), "").unwrap();
    git(&setting.world.project, &["add", "-A"]);
    git(&setting.world.project, &["commit", "-qm", "Python too"]);
    let second = setting.chat(OTHER).await;
    setting.answers(&second, &[PNPM, UV], true).await;
    for copy in [&first, &second] {
        assert_eq!(setting.setups.view(copy).unwrap(), None);
    }
    setting.setups.begin(&first).await.unwrap();
    assert_eq!(setting.ended(CHAT).await, Some(SetupStands::Done));
    assert_eq!(setting.runner.commands(), [PNPM]);
}

#[tokio::test]
async fn spec_wtsetup_002_each_folder_its_own() {
    let setting = Setting::with(&["app/pnpm-lock.yaml", "tools/uv.lock"]);
    let project = setting.world.project.clone();
    let (app, tools) = (project.join("app"), project.join("tools"));
    let first = setting.chat_in(CHAT, app.clone(), true).await.unwrap();
    setting.answers(&first, &[PNPM], true).await;
    let second = setting.chat_in(OTHER, tools.clone(), true).await.unwrap();
    assert_eq!(setting.setups.view(&second).unwrap(), asks(&[UV]));
    setting.answers(&second, &[UV], true).await;
    let kept = setting.setups.answers().unwrap();
    let folders: Vec<_> = kept.into_iter().map(|answer| answer.folder).collect();
    assert_eq!(folders, [app, tools]);
}

#[tokio::test]
async fn spec_wtsetup_005_work_waits_for_it() {
    let setting = Setting::with(&["pnpm-lock.yaml"]);
    let first = setting.chat(CHAT).await;
    setting.answers(&first, &[PNPM], true).await;
    *setting.runner.holds.lock().unwrap() = true;
    setting.chat(OTHER).await;
    clock::timeout(SOON, setting.runner.started.notified())
        .await
        .unwrap();
    let added = setting.own.add_work(OTHER, &press("owner")).await;
    assert!(matches!(added, Err(NotDone::SetupRuns)), "{added:?}");
    setting.setups.end(OTHER).await.unwrap();
    let added = setting.own.add_work(OTHER, &press("owner")).await;
    assert_eq!(added.unwrap(), WorkDone::NothingNew);
}

#[tokio::test]
async fn spec_owndata_006_not_while_its_setup_runs() {
    let setting = Setting::with(&["pnpm-lock.yaml"]);
    let first = setting.chat(CHAT).await;
    setting.answers(&first, &[PNPM], true).await;
    *setting.runner.holds.lock().unwrap() = true;
    setting.chat(OTHER).await;
    let started = clock::timeout(SOON, setting.runner.started.notified());
    started.await.unwrap();
    let back = || {
        setting
            .own
            .set_back_database(OTHER, "dev.db", true, ("owner", "one"))
    };
    assert_eq!(back().await, Err(NotSetBack::SetupRuns));
    setting.setups.end(OTHER).await.unwrap();
    assert_eq!(back().await, Err(NotSetBack::NoCopy));
}

#[tokio::test]
async fn spec_owndata_006_no_setup_starts_meanwhile() {
    let setting = Setting::with(&["pnpm-lock.yaml"]);
    std::fs::write(setting.world.project.join("dev.db"), "the project's").unwrap();
    std::fs::write(setting.world.project.join(".gitignore"), "*.db\n").unwrap();
    git(&setting.world.project, &["add", "-A"]);
    git(
        &setting.world.project,
        &["commit", "-qm", "Ignore databases"],
    );
    let reader = Arc::new(Reader::default());
    *reader.files.lock().unwrap() = Some(SqliteFiles {
        paths: vec!["dev.db".into()],
        is_all: true,
    });
    setting.own.bind_databases(reader.clone());
    let first = setting.chat(OTHER).await;
    setting.answers(&first, &[PNPM], true).await;
    setting.runner.ends([failed(1, "no")]);
    let copy = setting.chat(CHAT).await;
    let ended = setting.ended(CHAT).await;
    assert_eq!(setting.runner.commands().len(), 1, "{ended:?}");

    let (setups, runner) = (setting.setups.clone(), setting.runner.clone());
    let ran = Arc::new(Mutex::new(None));
    let (sees, theirs) = (ran.clone(), copy.clone());
    *reader.meanwhile.lock().unwrap() = Some(Box::new(move || {
        let tries = async move { setups.try_again(&theirs, "owner").await };
        *sees.lock().unwrap() = Some((tokio::spawn(tries), runner));
    }));
    let back = setting
        .own
        .set_back_database(CHAT, "dev.db", true, ("owner", "one"));
    back.await.unwrap();
    let (tries, runner) = ran.lock().unwrap().take().unwrap();
    assert_eq!(runner.commands().len(), 1);
    tries.await.unwrap().unwrap();
    setting.ended(CHAT).await;
    assert_eq!(runner.commands().len(), 2);
}

#[tokio::test]
async fn spec_wtsetup_003_one_after_the_other() {
    let setting = Setting::with(&["app/pnpm-lock.yaml", "app/uv.lock"]);
    let app = setting.world.project.join("app");
    let first = setting.chat_in(CHAT, app.clone(), true).await.unwrap();
    setting.answers(&first, &[PNPM, UV], true).await;

    *setting.runner.holds.lock().unwrap() = true;
    let second = setting.chat_in(OTHER, app, true).await.unwrap();
    clock::timeout(SOON, setting.runner.started.notified())
        .await
        .unwrap();
    let runs = setting.setups.view(&second).unwrap().unwrap();
    let SetupView::Stands(runs) = runs else {
        panic!("it asks");
    };
    assert_eq!(runs.stands, SetupStands::Running { at: 0 });
    assert_eq!(runs.folder, second.folder.join("app"));
    assert_eq!(setting.runner.commands(), [PNPM]);
    let short = Duration::from_millis(20);
    let still = setting.setups.wait(OTHER, short).await.unwrap().unwrap();
    assert_eq!(still.stands, SetupStands::Running { at: 0 });
    setting.setups.end(OTHER).await.unwrap();
    assert_eq!(setting.setups.stands(OTHER).unwrap(), None);
    assert_eq!(setting.runner.commands(), [PNPM]);

    *setting.runner.holds.lock().unwrap() = false;
    setting.setups.begin(&second).await.unwrap();
    assert_eq!(setting.ended(OTHER).await, Some(SetupStands::Done));
    let ran = setting.runner.ran.lock().unwrap()[1..].to_vec();
    let there = second.folder.join("app");
    assert_eq!(ran, [(PNPM.into(), there.clone()), (UV.into(), there)]);
}

#[tokio::test]
async fn spec_wtsetup_003_only_in_its_own_worktree() {
    let setting = Setting::with(&["pnpm-lock.yaml"]);
    let first = setting.chat(CHAT).await;
    setting.answers(&first, &[PNPM], true).await;
    let project = setting.world.project.clone();
    assert_eq!(setting.chat_in(OTHER, project, false).await, None);
    assert_eq!(setting.ended(OTHER).await, None);
    assert_eq!(setting.runner.commands(), Vec::<String>::new());
}

#[tokio::test]
async fn spec_wtsetup_004_a_command_that_fails() {
    let setting = Setting::with(&["pnpm-lock.yaml", "uv.lock", "Gemfile.lock"]);
    let commands = [PNPM, UV, "bundle install"];
    let first = setting.chat(CHAT).await;
    setting.answers(&first, &commands, true).await;
    let long = format!("{}\nthe end é", "é".repeat(4_000));
    setting.runner.ends([went_well(), failed(2, &long)]);
    let second = setting.chat(OTHER).await;
    let Some(SetupStands::Failed(failure)) = setting.ended(OTHER).await else {
        panic!("it did not fail");
    };
    assert_eq!((failure.at, failure.cause), (1, SetupCause::Unknown));
    assert!(failure.said.len() <= 4_096 && failure.said.ends_with("the end é"));
    assert_eq!(setting.runner.commands(), [PNPM, UV]);
    let shown = setting.setups.view(&second).unwrap();
    assert!(matches!(shown, Some(SetupView::Stands(_))));

    let late = Ran {
        to: RanTo::TimeLimit,
        ..failed(0, "")
    };
    setting.runner.ends([late]);
    setting.setups.try_again(&second, "owner").await.unwrap();
    let too_long = SetupFailure {
        at: 0,
        cause: SetupCause::TookTooLong,
        said: String::new(),
    };
    let stands = setting.ended(OTHER).await;
    assert_eq!(stands, Some(SetupStands::Failed(too_long)));
}

#[test]
fn spec_wtsetup_004_a_cause_nessa_knows() {
    for (exit_code, said, cause) in [
        (Some(127), "sh: pnpm: not found", SetupCause::ToolMissing),
        (
            Some(127),
            "/bin/bash: line 2: pnpm: command not found",
            SetupCause::ToolMissing,
        ),
        (Some(127), "sh: 1: husky: not found", SetupCause::Unknown),
        (Some(127), "", SetupCause::Unknown),
        (
            Some(1),
            "ERR_PNPM_OUTDATED_LOCKFILE  Cannot install",
            SetupCause::LockFileOld,
        ),
        (
            Some(1),
            "npm error code ENOSPC and ENOTFOUND",
            SetupCause::DiskFull,
        ),
        (
            Some(1),
            "getaddrinfo EAI_AGAIN registry",
            SetupCause::NoNetwork,
        ),
        (Some(1), "a test failed", SetupCause::Unknown),
        (None, "", SetupCause::Unknown),
    ] {
        assert_eq!(cause_of(PNPM, exit_code, said), cause, "{said}");
    }
}

#[tokio::test]
async fn spec_wtsetup_004_tried_again() {
    let setting = Setting::with(&["pnpm-lock.yaml"]);
    let first = setting.chat(CHAT).await;
    setting.answers(&first, &[PNPM], true).await;
    let again = setting.setups.try_again(&first, "owner").await;
    assert_eq!(again, Err(NotAnswered::NotFailed));

    setting.runner.ends([failed(1, "no")]);
    let second = setting.chat(OTHER).await;
    let stands = setting.ended(OTHER).await;
    assert!(matches!(stands, Some(SetupStands::Failed(_))));
    let project = &second.project;
    let turned_off = setting.setups.set(project, owned(&[PNPM]), false, "owner");
    turned_off.await.unwrap();
    let again = setting.setups.try_again(&second, "owner").await;
    assert_eq!(again, Err(NotAnswered::TurnedOff));
    let own = setting.setups.set(project, owned(&["make"]), true, "owner");
    own.await.unwrap();
    setting.setups.try_again(&second, "owner").await.unwrap();
    assert_eq!(setting.ended(OTHER).await, Some(SetupStands::Done));
    assert_eq!(setting.runner.commands(), [PNPM, "make"]);
    let again = setting.setups.try_again(&second, "owner").await;
    assert_eq!(again, Err(NotAnswered::NotFailed));
}

#[tokio::test]
async fn spec_wtsetup_004_turned_off_while_it_clears() {
    let setting = Setting::with(&["pnpm-lock.yaml"]);
    let first = setting.chat(CHAT).await;
    setting.answers(&first, &[PNPM], true).await;
    setting.runner.ends([failed(1, "no")]);
    let second = setting.chat(OTHER).await;
    let stands = setting.ended(OTHER).await;
    assert!(matches!(stands, Some(SetupStands::Failed(_))));
    let held = Arc::new(Notify::new());
    *setting.runner.clearing.lock().unwrap() = Some(held.clone());
    let turned_off = async {
        setting.runner.clears.notified().await;
        let commands = owned(&["make"]);
        let set = setting
            .setups
            .set(&second.project, commands, false, "owner");
        set.await.unwrap();
        held.notify_one();
    };
    let again = setting.setups.try_again(&second, "owner");
    let both = async { tokio::join!(again, turned_off) };
    let (again, ()) = clock::timeout(SOON, both).await.unwrap();
    assert_eq!(again, Err(NotAnswered::TurnedOff));
    assert_eq!(setting.runner.commands(), [PNPM]);
}

#[tokio::test]
async fn spec_wtsetup_004_nessa_stopped_meanwhile() {
    let mut setting = Setting::with(&["pnpm-lock.yaml"]);
    let first = setting.chat(CHAT).await;
    setting.answers(&first, &[PNPM], true).await;
    *setting.runner.holds.lock().unwrap() = true;
    let second = setting.chat(OTHER).await;
    clock::timeout(SOON, setting.runner.started.notified())
        .await
        .unwrap();
    setting.again();
    setting.own.look().await;
    let last = setting.noted().pop().unwrap();
    assert_eq!((last.0.as_str(), last.3.as_str()), ("setup_ended", "nessa"));
    let ends = |setting: &Setting| {
        let noted = setting.noted();
        noted.iter().filter(|note| note.0 == "setup_ended").count()
    };
    assert_eq!(ends(&setting), 1);
    setting.own.look().await;
    assert_eq!(ends(&setting), 1);
    let stopped = SetupStands::Failed(SetupFailure {
        at: 0,
        cause: SetupCause::NessaStopped,
        said: String::new(),
    });
    assert_eq!(setting.ended(OTHER).await, Some(stopped));
    assert_eq!(setting.runner.commands(), [PNPM]);
    *setting.runner.holds.lock().unwrap() = false;
    *setting.runner.stays.lock().unwrap() = true;
    let again = setting.setups.try_again(&second, "owner").await;
    assert!(matches!(again, Err(NotAnswered::Failed(_))), "{again:?}");
    assert_eq!(setting.runner.commands(), [PNPM]);
    *setting.runner.stays.lock().unwrap() = false;
    setting.setups.try_again(&second, "owner").await.unwrap();
    assert_eq!(setting.ended(OTHER).await, Some(SetupStands::Done));
}

#[tokio::test]
async fn spec_wtsetup_005_ends_before_the_folder_goes() {
    let setting = Setting::with(&["pnpm-lock.yaml"]);
    let first = setting.chat(CHAT).await;
    setting.answers(&first, &[PNPM], true).await;
    *setting.runner.holds.lock().unwrap() = true;
    let second = setting.chat(OTHER).await;
    clock::timeout(SOON, setting.runner.started.notified())
        .await
        .unwrap();
    let gone = Standing(Mutex::new(ThreadStands::Deleted));
    let own = OwnCopies::new(
        setting.root.join("folders"),
        Arc::new(GitWorktrees::default()),
        Arc::new(FileCopyRecords::new(setting.root.join("records"))),
        setting.notes.clone(),
        sharing_in(&setting.root),
    );
    own.bind_chats(Arc::new(gone));
    own.bind_setups(setting.setups.clone());
    *setting.runner.stays.lock().unwrap() = true;
    own.look().await;
    assert!(second.folder.exists());
    *setting.runner.stays.lock().unwrap() = false;
    let record = setting.root.join(format!("setups/chats/{OTHER}.json"));
    assert!(record.exists());
    std::fs::write(&record, "half").unwrap();
    own.look().await;
    assert!(!second.folder.exists());
    let there = setting.runner.folder_at_the_end.lock().unwrap().clone();
    assert_eq!(there, [true]);
    assert_eq!(setting.records().read(OTHER).unwrap(), None);
}

#[tokio::test]
async fn spec_wtsetup_006_on_record() {
    let setting = Setting::with(&["pnpm-lock.yaml"]);
    let first = setting.chat(CHAT).await;
    setting.answers(&first, &[PNPM], true).await;
    setting.answers(&first, &[PNPM], true).await;
    setting.runner.ends([failed(1, "no")]);
    let second = setting.chat(OTHER).await;
    setting.ended(OTHER).await;
    setting.setups.try_again(&second, "someone").await.unwrap();
    setting.ended(OTHER).await;
    let runs = format!("runs {PNPM}");
    let failed = "failed at command 1";
    let line = |action: &str, before: &str, after: &str, who: &str| {
        (action.into(), before.into(), after.into(), who.into())
    };
    assert_eq!(
        setting.noted(),
        [
            line(
                "setup_answered",
                "none",
                &format!("allowed: {PNPM}"),
                "owner"
            ),
            line("setup_began", "none", &runs, "owner"),
            line("setup_ended", "runs command 1", failed, "nessa"),
            line("setup_began", failed, &runs, "someone"),
            line("setup_ended", "runs command 1", "done", "nessa"),
        ]
    );
}

#[tokio::test]
async fn spec_wtsetup_006_no_record_no_setup() {
    let setting = Setting::with(&["pnpm-lock.yaml"]);
    let first = setting.chat(CHAT).await;
    let commands = owned(&[PNPM]);
    *setting.notes.1.lock().unwrap() = Some("setup_answered");
    let answered = setting
        .setups
        .answer(&first, &commands, true, "owner")
        .await;
    assert!(matches!(answered, Err(NotAnswered::Failed(_))));
    assert_eq!(setting.setups.answers().unwrap(), []);
    *setting.notes.1.lock().unwrap() = Some("setup_began");
    setting.answers(&first, &[PNPM], true).await;
    setting.chat(OTHER).await;
    assert_eq!(setting.ended(OTHER).await, None);
    assert_eq!(setting.runner.commands(), Vec::<String>::new());
}

#[tokio::test]
async fn spec_wtsetup_008_own_commands() {
    let setting = Setting::with(&["pnpm-lock.yaml"]);
    let first = setting.chat(CHAT).await;
    let project = first.project.clone();
    let early = setting
        .setups
        .set(&project, owned(&["make"]), true, "owner");
    assert_eq!(early.await, Err(NotAnswered::NothingToAsk));
    setting.answers(&first, &[PNPM], true).await;
    let too_many = vec!["make".to_owned(); MOST_COMMANDS + 1];
    let too_long = vec!["m".repeat(LONGEST_COMMAND + 1)];
    for wrong in [vec![], owned(&[" "]), owned(&["a\nb"]), too_many, too_long] {
        let set = setting.setups.set(&project, wrong, true, "owner").await;
        assert_eq!(set, Err(NotAnswered::NotCommands));
    }
    let own = setting
        .setups
        .set(&project, owned(&["make"]), true, "owner");
    assert!(own.await.unwrap().is_own);
    std::fs::write(setting.world.project.join("uv.lock"), "").unwrap();
    git(&setting.world.project, &["add", "-A"]);
    git(&setting.world.project, &["commit", "-qm", "Python too"]);
    let second = setting.chat(OTHER).await;
    assert_eq!(setting.ended(OTHER).await, Some(SetupStands::Done));
    assert_eq!(setting.runner.commands(), ["make"]);
    assert!(!matches!(
        setting.setups.view(&second).unwrap(),
        Some(SetupView::Asks(_))
    ));
}

#[tokio::test]
async fn spec_wtsetup_008_own_commands_without_a_lock_file() {
    let setting = Setting::with(&["pnpm-lock.yaml", "tools/uv.lock", "tools/Makefile"]);
    let project = setting.world.project.clone();
    let tools = project.join("tools");
    let first = setting.chat_in(CHAT, tools.clone(), true).await.unwrap();
    setting.answers(&first, &[UV], true).await;
    let own = setting.setups.set(&tools, owned(&["make"]), true, "owner");
    own.await.unwrap();
    git(&project, &["rm", "-q", "tools/uv.lock"]);
    git(&project, &["commit", "-qm", "Without a lock file"]);
    let second = setting.chat_in(OTHER, tools, true).await.unwrap();
    assert_eq!(setting.ended(OTHER).await, Some(SetupStands::Done));
    let ran = setting.runner.ran.lock().unwrap().clone();
    assert_eq!(ran, [("make".to_owned(), second.folder.join("tools"))]);
}

#[tokio::test]
async fn spec_wtsetup_008_on_and_off() {
    let setting = Setting::with(&["pnpm-lock.yaml"]);
    let first = setting.chat(CHAT).await;
    let project = first.project.clone();
    setting.answers(&first, &[PNPM], false).await;
    let set = setting.setups.set(&project, owned(&[PNPM]), true, "owner");
    assert!(!set.await.unwrap().is_own);
    setting.chat(OTHER).await;
    assert_eq!(setting.ended(OTHER).await, Some(SetupStands::Done));
}

#[tokio::test]
async fn spec_wtsetup_008_the_list_over_the_gateway() {
    let setting = Setting::with(&["pnpm-lock.yaml"]);
    let first = setting.chat(CHAT).await;
    setting.answers(&first, &[PNPM], true).await;
    let area = WorktreeSettingsArea {
        sharing: sharing_in(&setting.root),
        clearing: clearing_in(&setting.root),
        setups: setting.setups.clone(),
    };
    let ada = owner(person("ada", "org"));
    let folder = first.project.to_str().unwrap();
    let one = |commands: &[&str], is_on: bool| json!({ "folder": folder, "commands": commands, "isOn": is_on });
    let lists = || ask::<WorktreesListSetups>(&area, &ada, json!({}));
    let kept = json!({ "items": [one(&[PNPM], true)], "truncated": false });
    assert_eq!(lists().await, Ok(kept));
    let sets = |to: serde_json::Value| {
        let mut to = to;
        to["requestId"] = "one".into();
        ask::<WorktreesSetSetup>(&area, &ada, to)
    };
    let own = one(&["make"], false);
    assert_eq!(sets(own.clone()).await, Ok(own.clone()));
    let kept = json!({ "items": [own], "truncated": false });
    assert_eq!(lists().await, Ok(kept));
    let elsewhere = json!({ "folder": "/nowhere", "commands": ["make"], "isOn": true });
    for wrong in [one(&[" "], true), elsewhere] {
        let refused = sets(wrong).await.unwrap_err();
        assert_eq!(
            (refused.0, refused.1),
            (Happened::Nothing, "invalid_request")
        );
    }
    *setting.notes.1.lock().unwrap() = Some("setup_answered");
    let unsure = sets(one(&["make"], true)).await.unwrap_err();
    assert_eq!((unsure.0, unsure.1), (Happened::Unknown, "unavailable"));
    let last = setting.notes.0.lock().unwrap().last().unwrap().clone();
    assert_eq!(last.initiator, "ada");
}

#[tokio::test]
async fn spec_wtsetup_004_closed() {
    let setting = Setting::with(&["pnpm-lock.yaml"]);
    let first = setting.chat(CHAT).await;
    setting.answers(&first, &[PNPM], true).await;
    let early = setting.setups.close(CHAT, "owner").await;
    assert_eq!(early, Err(NotAnswered::NotFailed));
    setting.runner.ends([failed(1, "no")]);
    let second = setting.chat(OTHER).await;
    setting.ended(OTHER).await;
    *setting.notes.1.lock().unwrap() = Some("setup_closed");
    assert!(setting.setups.close(OTHER, "owner").await.is_err());
    assert!(setting.setups.view(&second).unwrap().is_some());
    *setting.notes.1.lock().unwrap() = None;
    setting.setups.close(OTHER, "owner").await.unwrap();
    let Some(SetupView::Stands(closed)) = setting.setups.view(&second).unwrap() else {
        panic!("its agent can't read it");
    };
    assert!(closed.is_closed && matches!(closed.stands, SetupStands::Failed(_)));
    let again = setting.setups.close(OTHER, "owner").await;
    assert_eq!(again, Err(NotAnswered::NotFailed));
    let again = setting.setups.try_again(&second, "owner").await;
    assert_eq!(again, Err(NotAnswered::NotFailed));
    assert_eq!(setting.runner.commands(), [PNPM]);
}

#[tokio::test]
async fn spec_wtsetup_006_an_end_written_down_later() {
    let setting = Setting::with(&["pnpm-lock.yaml"]);
    let first = setting.chat(CHAT).await;
    setting.answers(&first, &[PNPM], true).await;
    *setting.notes.1.lock().unwrap() = Some("setup_ended");
    setting.chat(OTHER).await;
    assert_eq!(setting.ended(OTHER).await, Some(SetupStands::Done));
    let ends = || {
        let noted = setting.noted().into_iter();
        let ends = noted.filter(|note| note.0 == "setup_ended");
        ends.map(|note| note.2).collect::<Vec<_>>()
    };
    assert!(setting.setups.end(OTHER).await.is_err());
    assert_eq!(ends(), Vec::<String>::new());
    *setting.notes.1.lock().unwrap() = None;
    setting.own.look().await;
    setting.own.look().await;
    assert_eq!(ends(), ["done"]);
}
