use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use async_trait::async_trait;
use nessa_conversation_core::ConversationId;
use nessa_databases_talk::{Answer, Asked, Database, Found, Question, Refusal, Rows, Tables};
use nessa_gateway_readers::{NoAnswer, Reader, Stop, MOST_READERS};
use tokio::sync::{watch, Semaphore};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Who {
    Person {
        principal: String,
        credential: String,
    },
    Agent {
        turn: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum About {
    Tables,
    Table {
        schema: Option<String>,
        name: String,
    },
    Sql,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Progress {
    Asked,
    Done,
    Refused(&'static str),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub request: String,
    pub who: Who,
    pub chat: ConversationId,
    pub database: Option<Database>,
    pub about: About,
    pub progress: Progress,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotKept;

#[async_trait]
pub trait Record: Send + Sync {
    async fn keep(&self, entry: &Entry) -> Result<(), NotKept>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotRead {
    NoSuchChat,
    ChatIsElsewhere,
    NoRight,
    Refused(Refusal),
    Busy,
    Late,
    Stopped,
    Broken,
    NotOnRecord,
}

impl NotRead {
    pub fn word(&self) -> &'static str {
        match self {
            Self::NoSuchChat => "no_such_chat",
            Self::ChatIsElsewhere => "chat_is_elsewhere",
            Self::NoRight => "right_not_decided",
            Self::Busy => "busy",
            Self::Late => "late",
            Self::Stopped => "stopped",
            Self::Broken => "broken",
            Self::NotOnRecord => "not_on_record",
            Self::Refused(why) => match why {
                Refusal::Gone => "gone",
                Refusal::AnotherNow => "another_now",
                Refusal::Elsewhere => "elsewhere",
                Refusal::NoTable => "no_table",
                Refusal::Query(_) => "query",
                Refusal::TooSlow => "too_slow",
                Refusal::Unreachable => "unreachable",
                Refusal::SignIn => "sign_in",
                Refusal::NotUnderstood => "not_understood",
                Refusal::Interrupted => "interrupted",
                Refusal::InUse => "in_use",
                Refusal::TooLarge => "too_large",
                Refusal::NoRoom => "no_room",
                Refusal::NotAllowed => "not_allowed",
                Refusal::NoProgram => "no_program",
            },
        }
    }
}

impl From<NoAnswer> for NotRead {
    fn from(why: NoAnswer) -> Self {
        match why {
            NoAnswer::Late => Self::Late,
            NoAnswer::Stopped => Self::Stopped,
            NoAnswer::Broken => Self::Broken,
            NoAnswer::TooLongAQuestion => Self::Refused(Refusal::NotUnderstood),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Asking {
    pub request: String,
    pub who: Who,
    pub chat: ConversationId,
}

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub struct View {
    pub of: String,
    pub id: String,
}

struct Going {
    number: u64,
    ends: Arc<watch::Sender<bool>>,
}

pub struct Reading {
    reader: Arc<dyn Reader<Question, Answer>>,
    record: Arc<dyn Record>,
    room: Semaphore,
    newest: Mutex<HashMap<View, Going>>,
}

struct Newest<'a> {
    reading: &'a Reading,
    view: View,
    mine: Arc<watch::Sender<bool>>,
}

impl Drop for Newest<'_> {
    fn drop(&mut self) {
        let mut newest = self.reading.newest();
        if newest
            .get(&self.view)
            .is_some_and(|one| Arc::ptr_eq(&one.ends, &self.mine))
        {
            newest.remove(&self.view);
        }
    }
}

impl About {
    pub fn of(asked: &Asked) -> Self {
        match asked {
            Asked::Table { schema, table, .. } => Self::Table {
                schema: schema.clone(),
                name: table.clone(),
            },
            Asked::Sql { .. } => Self::Sql,
        }
    }
}

impl Reading {
    pub fn new(reader: Arc<dyn Reader<Question, Answer>>, record: Arc<dyn Record>) -> Arc<Self> {
        Arc::new(Self {
            reader,
            record,
            room: Semaphore::new(MOST_READERS),
            newest: Mutex::default(),
        })
    }

    fn newest(&self) -> std::sync::MutexGuard<'_, HashMap<View, Going>> {
        self.newest.lock().unwrap_or_else(PoisonError::into_inner)
    }

    async fn takes_over(&self, view: View, number: u64) -> Result<(Newest<'_>, Stop), NotRead> {
        let (mine, stop) = watch::channel(false);
        let mine = Arc::new(mine);
        let before = {
            let mut newest = self.newest();
            if newest.get(&view).is_some_and(|one| one.number > number) {
                return Err(NotRead::Stopped);
            }
            let ends = mine.clone();
            newest.insert(view.clone(), Going { number, ends })
        };
        let newest = Newest {
            reading: self,
            view,
            mine,
        };
        if let Some(before) = before {
            before.ends.send_replace(true);
            before.ends.closed().await;
        }
        Ok((newest, stop))
    }

    async fn read(&self, question: &Question, stop: Stop) -> Result<Answer, NotRead> {
        let _place = self.room.try_acquire().map_err(|_| NotRead::Busy)?;
        match self.reader.read(question, stop).await? {
            Answer::Refused { refusal } => Err(NotRead::Refused(refusal)),
            answer => Ok(answer),
        }
    }

    pub async fn find(&self, folder: &Path, stop: Stop) -> Result<Found, NotRead> {
        let folder = folder.to_str().ok_or(NotRead::Broken)?.to_owned();
        match self.read(&Question::Find { folder }, stop).await? {
            Answer::Found { found } => Ok(found),
            _ => Err(NotRead::Broken),
        }
    }

    pub async fn find_unasked(&self, folder: &Path) -> Result<Found, NotRead> {
        let (_going, stop) = watch::channel(false);
        self.find(folder, stop).await
    }

    pub async fn tables(
        &self,
        asking: Asking,
        folder: Result<&Path, NotRead>,
        database: Database,
        until: Until,
    ) -> Result<Tables, NotRead> {
        let question = folder.and_then(|folder| {
            Ok(Question::Tables {
                folder: folder.to_str().ok_or(NotRead::Broken)?.into(),
                database: database.clone(),
            })
        });
        let answer = self
            .on_record(asking, Some(database), About::Tables, question, until)
            .await?;
        match answer {
            Answer::Tables { tables } => Ok(tables),
            _ => Err(NotRead::Broken),
        }
    }

    pub async fn rows(
        &self,
        asking: Asking,
        folder: Result<&Path, NotRead>,
        database: Database,
        (asked, from): (Asked, usize),
        until: Until,
    ) -> Result<Rows, NotRead> {
        let about = About::of(&asked);
        let question = folder.and_then(|folder| {
            Ok(Question::Rows {
                folder: folder.to_str().ok_or(NotRead::Broken)?.into(),
                database: database.clone(),
                asked,
                from,
            })
        });
        match self
            .on_record(asking, Some(database), about, question, until)
            .await?
        {
            Answer::Rows { rows } => Ok(rows),
            _ => Err(NotRead::Broken),
        }
    }

    pub async fn refuse(&self, asking: Asking, about: About, why: NotRead) -> NotRead {
        let (_going, stop) = watch::channel(false);
        let refused = self.on_record(asking, None, about, Err(why.clone()), Until::Stopped(stop));
        refused.await.err().unwrap_or(why)
    }

    async fn on_record(
        &self,
        Asking { request, who, chat }: Asking,
        database: Option<Database>,
        about: About,
        question: Result<Question, NotRead>,
        until: Until,
    ) -> Result<Answer, NotRead> {
        let entry = |progress| Entry {
            request: request.clone(),
            who: who.clone(),
            chat: chat.clone(),
            database: database.clone(),
            about: about.clone(),
            progress,
        };
        let keep = |progress| {
            let entry = entry(progress);
            async move {
                let kept = self.record.keep(&entry).await;
                kept.map_err(|NotKept| NotRead::NotOnRecord)
            }
        };
        let turn = match until {
            Until::Stopped(stop) => Ok((None, stop)),
            Until::NewerIn(view, number) => {
                let taken = self.takes_over(view, number).await;
                taken.map(|(newest, stop)| (Some(newest), stop))
            }
        };
        let (_newest, answered) = match (question, turn) {
            (Ok(question), Ok((newest, stop))) => {
                keep(Progress::Asked).await?;
                (newest, self.read(&question, stop).await)
            }
            (Err(why), _) | (_, Err(why)) => (None, Err(why)),
        };
        keep(match &answered {
            Ok(_) => Progress::Done,
            Err(why) => Progress::Refused(why.word()),
        })
        .await?;
        answered
    }
}

pub enum Until {
    Stopped(Stop),
    NewerIn(View, u64),
}
