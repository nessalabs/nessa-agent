use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use nessa_databases_talk::{
    Answer, Engine, NotCopied, ProjectDatabases, Question, Refusal, Secret, ServerDatabases,
    SqliteFiles, MOST_FOR_THE_PROGRAM,
};
use nessa_gateway_readers::{NoAnswer, Reader, MOST_READERS};
use nessa_timer::clock;
use tokio::sync::{watch, Semaphore};

const TO_CLEAR_UP: Duration = Duration::from_secs(3);

pub struct Copying {
    reader: Arc<dyn Reader<Question, Answer>>,
    room: Semaphore,
}

impl Copying {
    pub fn new(reader: Arc<dyn Reader<Question, Answer>>) -> Self {
        Self {
            reader,
            room: Semaphore::new(MOST_READERS),
        }
    }

    async fn ask(&self, question: Question, longest: Duration) -> Result<Answer, NotCopied> {
        let ends = clock::now() + longest;
        let place = clock::timeout_at(ends, self.room.acquire()).await;
        let _place = place.map_err(|_| NotCopied::TooSlow)?;
        let (stops, stop) = watch::channel(false);
        let mut answer = self.reader.read(&question, stop);
        let answered = match clock::timeout_at(ends, &mut answer).await {
            Ok(answered) => answered,
            Err(_) => {
                stops.send_replace(true);
                answer.await
            }
        };
        match answered {
            Ok(Answer::Refused { refusal }) => Err(not_copied(refusal)),
            Ok(answer) => Ok(answer),
            Err(NoAnswer::Late | NoAnswer::Stopped) => Err(NotCopied::TooSlow),
            Err(why) => Err(failed(&format!("{why:?}"))),
        }
    }

    async fn copied(&self, question: Question, longest: Duration) -> Result<(), NotCopied> {
        match self.ask(question, longest).await? {
            Answer::Copied => Ok(()),
            _ => Err(failed("another answer")),
        }
    }
}

#[async_trait]
impl ProjectDatabases for Copying {
    async fn of(&self, project: &Path, longest: Duration) -> Result<SqliteFiles, NotCopied> {
        let question = Question::Find {
            folder: named(project)?,
        };
        let Answer::Found { found } = self.ask(question, longest).await? else {
            return Err(failed("another answer"));
        };
        let files = found.databases.into_iter();
        let files = files.filter(|one| one.engine == Engine::Sqlite);
        Ok(SqliteFiles {
            paths: files.map(|one| one.source).collect(),
            is_all: !found.has_more,
        })
    }

    async fn copy(
        &self,
        project: &Path,
        path: &str,
        to: &Path,
        longest: Duration,
    ) -> Result<(), NotCopied> {
        let question = Question::Copy {
            folder: named(project)?,
            source: path.into(),
            to: named(to)?,
        };
        self.copied(question, longest).await
    }

    async fn put_back(
        &self,
        worktree: &Path,
        path: &str,
        from: &Path,
        longest: Duration,
    ) -> Result<(), NotCopied> {
        let question = Question::PutBack {
            folder: named(worktree)?,
            source: path.into(),
            from: named(from)?,
        };
        self.copied(question, longest).await
    }
}

#[async_trait]
impl ServerDatabases for Copying {
    async fn copy(
        &self,
        address: &Secret,
        name: &str,
        may_replace: bool,
        longest: Duration,
    ) -> Result<(), NotCopied> {
        let question = Question::CopyServer {
            address: address.clone(),
            name: name.into(),
            may_replace,
            most_ms: most_of(longest)?,
        };
        self.copied(question, longest).await
    }

    async fn remove(
        &self,
        address: &Secret,
        name: &str,
        longest: Duration,
    ) -> Result<bool, NotCopied> {
        let question = Question::DropServer {
            address: address.clone(),
            name: name.into(),
            most_ms: most_of(longest)?,
        };
        match self.ask(question, longest).await? {
            Answer::Dropped { was_there } => Ok(was_there),
            _ => Err(failed("another answer")),
        }
    }
}

fn most_of(longest: Duration) -> Result<u64, NotCopied> {
    let most = longest.min(MOST_FOR_THE_PROGRAM);
    let most = most.checked_sub(TO_CLEAR_UP).filter(|most| !most.is_zero());
    let most = most.ok_or(NotCopied::TooSlow)?;
    Ok(u64::try_from(most.as_millis()).unwrap_or(u64::MAX))
}

fn not_copied(refusal: Refusal) -> NotCopied {
    match refusal {
        Refusal::InUse => NotCopied::InUse,
        Refusal::TooLarge => NotCopied::TooLarge,
        Refusal::TooSlow => NotCopied::TooSlow,
        Refusal::NoRoom => NotCopied::NoRoom,
        Refusal::Gone => NotCopied::NotThere,
        Refusal::Unreachable => NotCopied::ServerOff,
        Refusal::NotAllowed | Refusal::SignIn => NotCopied::NotAllowed,
        Refusal::NoProgram => NotCopied::NoProgram,
        other => failed(&format!("{other:?}")),
    }
}

fn failed(why: &str) -> NotCopied {
    tracing::warn!(why, "a project's database can't be copied");
    NotCopied::Failed
}

fn named(path: &Path) -> Result<String, NotCopied> {
    let named = path.to_str().map(str::to_owned);
    named.ok_or_else(|| failed("its folder has a name that can't be read"))
}
