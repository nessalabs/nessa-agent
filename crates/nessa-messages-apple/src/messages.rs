use std::collections::HashMap;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::Duration;

use nessa_messages::{
    same_address, Address, Behind, Chat, File, From, Library, Message, Missing, Moment, Part,
    Person, Reaction, ReactionKind, Refused, Time, Which,
};
use rusqlite::types::Value;
use rusqlite::{params_from_iter, Connection, OpenFlags, OptionalExtension, Row, Statement};

use crate::body::words;
use crate::contacts::Contacts;

const NANOSECONDS: i64 = 1_000_000_000;
const APPLES_FIRST_SECOND: i64 = 978_307_200;
const GROUP: i64 = 43;
const MOST_LOOKED_AT: usize = 200_000;
const WAITS_FOR_A_WRITER: Duration = Duration::from_secs(5);
const UNREAD: &str = "(m.is_read = 0 and m.is_from_me = 0 and m.item_type = 0
    and coalesce(m.associated_message_type, 0) < 2000)";
const WEEKDAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];

#[derive(Clone, Debug)]
pub struct OnThisMac {
    home: PathBuf,
}

impl OnThisMac {
    pub fn new(home: PathBuf) -> Self {
        Self { home }
    }

    fn database(&self) -> PathBuf {
        self.home.join("Library/Messages/chat.db")
    }

    fn contacts(&self) -> Result<Contacts, String> {
        Contacts::read(&self.home.join("Library/Application Support/AddressBook"))
    }

    fn open(&self) -> Result<Open, Refused> {
        if let Some(missing) = self.missing()? {
            return Err(Refused::NotReady(missing));
        }
        let database = open(&self.database()).map_err(failed)?;
        database.execute_batch("begin").map_err(failed)?;
        let contacts = self.contacts().unwrap_or_else(|error| {
            tracing::warn!(%error, "Contacts could not be read; messages are told by number");
            Contacts::default()
        });
        let chats = chats(&database).map_err(failed)?;
        Ok(Open {
            home: self.home.clone(),
            database,
            contacts,
            chats,
        })
    }
}

pub(crate) fn open(path: &Path) -> rusqlite::Result<Connection> {
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let database = Connection::open_with_flags(path, flags)?;
    database.busy_timeout(WAITS_FOR_A_WRITER)?;
    database.pragma_update(None, "temp_store", "memory")?;
    Ok(database)
}

fn failed(error: rusqlite::Error) -> Refused {
    Refused::Failed(error.to_string())
}

struct KnownChat {
    row: i64,
    id: String,
    title: String,
    group: bool,
    addresses: Vec<String>,
    last: Option<i64>,
}

struct Open {
    home: PathBuf,
    database: Connection,
    contacts: Contacts,
    chats: Vec<KnownChat>,
}

fn bare(address: &str) -> String {
    let written = |letter: &char| !letter.is_whitespace() && !"().-".contains(*letter);
    address.chars().filter(written).collect()
}

fn chats(database: &Connection) -> rusqlite::Result<Vec<KnownChat>> {
    let mut addresses: HashMap<i64, Vec<String>> = HashMap::new();
    let mut members = database.prepare(
        "select j.chat_id, h.id from chat_handle_join j join handle h on h.ROWID = j.handle_id",
    )?;
    let mut rows = members.query([])?;
    while let Some(row) = rows.next()? {
        addresses.entry(row.get(0)?).or_default().push(row.get(1)?);
    }
    let mut chats = database.prepare(
        "select c.ROWID, c.guid, c.display_name, c.style, c.chat_identifier,
                (select max(message_date) from chat_message_join where chat_id = c.ROWID)
         from chat c",
    )?;
    let chats = chats.query_map([], |row| {
        let known: i64 = row.get(0)?;
        let group = row.get::<_, Option<i64>>(3)? == Some(GROUP);
        let mut addresses = addresses.remove(&known).unwrap_or_default();
        if addresses.is_empty() && !group {
            addresses.extend(row.get::<_, Option<String>>(4)?);
        }
        Ok(KnownChat {
            row: known,
            id: row.get(1)?,
            title: row.get::<_, Option<String>>(2)?.unwrap_or_default(),
            group,
            addresses,
            last: row.get(5)?,
        })
    })?;
    chats.collect()
}

impl Open {
    fn name_of(&self, chat: &KnownChat) -> String {
        if !chat.title.is_empty() {
            return chat.title.clone();
        }
        let named = chat
            .addresses
            .iter()
            .map(|address| self.contacts.name_of(address).unwrap_or(address));
        named.collect::<Vec<_>>().join(", ")
    }

    fn with(&self, who: &str) -> Vec<i64> {
        let rows = |fits: &dyn Fn(&KnownChat) -> bool| {
            let fitting = self.chats.iter().filter(|chat| fits(chat));
            fitting.map(|chat| chat.row).collect::<Vec<_>>()
        };
        let exact = rows(&|chat| chat.id == who);
        if !exact.is_empty() {
            return exact;
        }
        let has = |chat: &KnownChat, address: &str| {
            chat.addresses.iter().any(|own| same_address(own, address))
        };
        let alone = rows(&|chat| !chat.group && has(chat, who));
        if !alone.is_empty() {
            return alone;
        }
        let in_groups = rows(&|chat| has(chat, who));
        if !in_groups.is_empty() {
            return in_groups;
        }
        let who = who.trim();
        if who.is_empty() {
            return Vec::new();
        }
        let titled = who.to_lowercase();
        let called: Vec<_> = self
            .contacts
            .named()
            .filter(|one| one.is_called(who))
            .collect();
        rows(&|chat| {
            chat.title.to_lowercase().contains(&titled)
                || called
                    .iter()
                    .flat_map(|contact| &contact.addresses)
                    .any(|own| has(chat, &own.address))
        })
    }

    fn about(&self, words: &str) -> Vec<&KnownChat> {
        let wanted = words.trim().to_lowercase();
        let part = bare(&wanted);
        let contacts = self.contacts.named();
        let called: Vec<_> = contacts.filter(|one| one.is_called(&wanted)).collect();
        let fits = |address: &String| {
            same_address(address, &wanted)
                || (!part.is_empty() && bare(&address.to_lowercase()).contains(&part))
                || called.iter().any(|contact| contact.has(address))
        };
        let titled = |chat: &KnownChat| {
            let of_members = chat.title.is_empty() && wanted.contains(',');
            let name = if of_members {
                &self.name_of(chat)
            } else {
                &chat.title
            };
            name.to_lowercase().contains(&wanted)
        };
        let about = self.chats.iter();
        about
            .filter(|chat| titled(chat) || chat.addresses.iter().any(fits))
            .collect()
    }

    fn last_with(&self, person: &[Address]) -> Option<i64> {
        let direct = self.chats.iter().filter(|chat| !chat.group);
        let theirs = direct.filter(|chat| {
            let mut own = person.iter();
            own.any(|own| {
                chat.addresses
                    .iter()
                    .any(|one| same_address(one, &own.address))
            })
        });
        theirs.filter_map(|chat| chat.last).max()
    }

    fn moment(&self, apples: i64) -> rusqlite::Result<Moment> {
        let mut told = self
            .database
            .prepare("select strftime('%w %Y-%m-%d %H:%M', ?1, 'unixepoch', 'localtime')")?;
        let seconds = apples.div_euclid(NANOSECONDS) + APPLES_FIRST_SECOND;
        let here: String = told.query_row([seconds], |row| row.get(0))?;
        let (weekday, rest) = here.split_once(' ').unwrap_or(("", &here));
        let weekday = weekday
            .parse::<usize>()
            .ok()
            .and_then(|day| WEEKDAYS.get(day));
        Ok(Moment {
            unix_ms: apples.div_euclid(1_000_000) + APPLES_FIRST_SECOND * 1_000,
            here: format!("{} {rest}", weekday.copied().unwrap_or_default()),
        })
    }

    fn strangers(&self, words: &str) -> Vec<Person> {
        let words = words.trim().to_lowercase();
        let mut found: Vec<Person> = Vec::new();
        for address in self.chats.iter().flat_map(|chat| &chat.addresses) {
            let fits = same_address(address, &words) || address.to_lowercase().contains(&words);
            let known = self.contacts.named().any(|contact| contact.has(address))
                || found.iter().any(|one| one.name == *address);
            if fits && !known {
                found.push(Person {
                    name: address.clone(),
                    addresses: vec![Address {
                        address: address.clone(),
                        label: None,
                    }],
                    last: None,
                });
            }
        }
        found
    }

    fn time(&self, told: &Time, after: bool) -> Result<i64, Refused> {
        let later = match (after, told.is_day()) {
            (false, _) => "+0 days",
            (true, true) => "+1 day",
            (true, false) => "+1 minute",
        };
        let query = "select cast(strftime('%s', ?1, ?2, 'utc') as integer)";
        let seconds: Option<i64> = self
            .database
            .query_row(query, [told.as_str(), later], |row| row.get(0))
            .map_err(failed)?;
        let past_every_year = i64::MAX;
        Ok(seconds.map_or(past_every_year, |seconds| {
            (seconds - APPLES_FIRST_SECOND).saturating_mul(NANOSECONDS)
        }))
    }

    fn message(
        &self,
        chat_row: i64,
        row: &Row<'_>,
        files: &mut Statement<'_>,
    ) -> rusqlite::Result<Message> {
        let chat = self.chats.iter().find(|chat| chat.row == chat_row);
        let from_me = row.get::<_, i64>("me")? != 0;
        let address = row.get::<_, Option<String>>("address")?;
        let kind = row.get::<_, Option<i64>>("reaction")?.unwrap_or_default();
        let reaction = reaction(kind)
            .map(|kind| {
                let to: Option<String> = row.get("reacted_to")?;
                Ok::<_, rusqlite::Error>(Reaction {
                    kind,
                    emoji: row.get("emoji")?,
                    to: reacted_to(to.as_deref().unwrap_or_default()).to_owned(),
                })
            })
            .transpose()?;
        let files = if row.get::<_, Option<i64>>("files")?.unwrap_or_default() != 0 {
            self.files(files, row.get("row")?)?
        } else {
            Vec::new()
        };
        Ok(Message {
            id: row.get("id")?,
            chat: chat.map(|chat| chat.id.clone()).unwrap_or_default(),
            chat_name: chat.map(|chat| self.name_of(chat)).unwrap_or_default(),
            from: if from_me {
                From::Me
            } else {
                let address = address.unwrap_or_default();
                From::Them {
                    name: self.contacts.name_of(&address).map(str::to_owned),
                    address,
                }
            },
            at: self.moment(row.get("date")?)?,
            text: if reaction.is_some() {
                String::new()
            } else {
                text(row)?
            },
            unread: row.get("unread")?,
            reaction,
            files,
        })
    }
}

fn reacted_to(reference: &str) -> &str {
    reference.rsplit(['/', ':']).next().unwrap_or_default()
}

fn text(row: &Row<'_>) -> rusqlite::Result<String> {
    let styled: Option<Vec<u8>> = row.get("styled")?;
    Ok(words(row.get("text")?, styled.as_deref()))
}

const fn reaction(kind: i64) -> Option<ReactionKind> {
    Some(match kind {
        2000 => ReactionKind::Loved,
        2001 => ReactionKind::Liked,
        2002 => ReactionKind::Disliked,
        2003 => ReactionKind::Laughed,
        2004 => ReactionKind::Emphasized,
        2005 => ReactionKind::Questioned,
        2006..=2999 => ReactionKind::Other,
        _ => return None,
    })
}

const FILES: &str = "select a.transfer_name, a.filename from attachment a
    join message_attachment_join j on j.attachment_id = a.ROWID
    where j.message_id = ?1 order by a.ROWID";

const TOLD: &str = "m.item_type = 0
    and coalesce(m.associated_message_type, 0) not between 3000 and 3999
    and (coalesce(m.associated_message_type, 0) not between 2000 and 2999
      or not exists (select 1 from message back
        where back.associated_message_guid = m.associated_message_guid
          and back.associated_message_type = m.associated_message_type + 1000
          and back.is_from_me = m.is_from_me
          and (m.is_from_me or back.handle_id is m.handle_id)
          and (back.date, back.ROWID) > (m.date, m.ROWID)))";

impl Open {
    fn files(&self, files: &mut Statement<'_>, message: i64) -> rusqlite::Result<Vec<File>> {
        let files = files.query_map([message], |row| {
            let path: Option<String> = row.get(1)?;
            let name: Option<String> = row.get(0)?;
            let last = path.as_deref().and_then(|path| path.rsplit('/').next());
            Ok(File {
                name: name.or(last.map(str::to_owned)).unwrap_or_default(),
                path: path.as_deref().and_then(|path| self.on_this_mac(path)),
            })
        })?;
        files.collect()
    }

    fn on_this_mac(&self, path: &str) -> Option<String> {
        let path = match path.strip_prefix("~/") {
            Some(rest) => self.home.join(rest),
            None => PathBuf::from(path),
        };
        path.exists().then(|| path.display().to_string())
    }
}

struct Query {
    text: String,
    given: Vec<Value>,
}

impl Query {
    fn and(&mut self, part: &str, given: impl IntoIterator<Item = i64>) {
        self.text.push_str(" and ");
        self.text.push_str(part);
        self.given.extend(given.into_iter().map(Value::Integer));
    }
}

fn has_emoji(database: &Connection) -> rusqlite::Result<bool> {
    database.query_row(
        "select exists(select 1 from pragma_table_info('message') where name = 'associated_message_emoji')",
        [],
        |row| row.get(0),
    )
}

fn message_by_row(database: &Connection) -> rusqlite::Result<Statement<'_>> {
    let emoji = if has_emoji(database)? {
        "m.associated_message_emoji"
    } else {
        "null"
    };
    database.prepare(&format!(
        "select m.ROWID as row, m.guid as id, m.text as text, m.attributedBody as styled,
                m.date as date, m.is_from_me as me, {UNREAD} as unread,
                m.associated_message_type as reaction, m.associated_message_guid as reacted_to,
                {emoji} as emoji, m.cache_has_attachments as files, h.id as address
         from message m
         left join handle h on h.ROWID = m.handle_id
         where m.ROWID = ?1"
    ))
}

fn query(open: &Open, which: &Which) -> Result<Query, Refused> {
    let mut query = Query {
        text: format!(
            "select m.ROWID as row, m.guid as id, j.chat_id as chat
             from message m
             join chat_message_join j on j.message_id = m.ROWID
             where {TOLD}"
        ),
        given: Vec::new(),
    };
    if let Some(who) = &which.with {
        let chats = open.with(who);
        if chats.is_empty() {
            return Err(Refused::NobodyFound);
        }
        let places = vec!["?"; chats.len()].join(", ");
        query.and(&format!("j.chat_id in ({places})"), chats);
    }
    if let Some(since) = &which.since {
        query.and("m.date >= ?", [open.time(since, false)?]);
    }
    if let Some(until) = &which.until {
        query.and("m.date < ?", [open.time(until, true)?]);
    }
    if which.unread {
        query.and(UNREAD, []);
    }
    if let Some(before) = &which.before {
        let place = "select date, ROWID from message where guid = ?1";
        let place = open
            .database
            .query_row(place, [before], |row| Ok([row.get(0)?, row.get(1)?]))
            .optional()
            .map_err(failed)?;
        query.and(
            "(m.date, m.ROWID) < (?, ?)",
            place.ok_or(Refused::NoSuchMessage)?,
        );
    }
    query.text.push_str(" order by m.date desc, m.ROWID desc");
    Ok(query)
}

fn found(open: &Open, which: &Which, query: Query) -> rusqlite::Result<Part<Message>> {
    let wanted = which.text.as_ref().map(|text| text.to_lowercase());
    let mut by_row = message_by_row(&open.database)?;
    let mut files = open.database.prepare(FILES)?;
    let mut statement = open.database.prepare(&query.text)?;
    let mut rows = statement.query(params_from_iter(query.given))?;
    let mut items: Vec<Message> = Vec::new();
    let mut last_looked_at = None;
    let mut looked_at = 0;
    while let Some(row) = rows.next()? {
        let id: String = row.get("id")?;
        if items.last().is_some_and(|last| last.id == id) {
            continue;
        }
        if items.len() == which.most || looked_at == MOST_LOOKED_AT {
            return Ok(Part {
                items,
                next: last_looked_at,
            });
        }
        looked_at += 1;
        let mut told = by_row.query([row.get::<_, i64>("row")?])?;
        let Some(message) = told.next()? else {
            continue;
        };
        let fits = match &wanted {
            None => true,
            Some(wanted) => {
                let kind = message
                    .get::<_, Option<i64>>("reaction")?
                    .unwrap_or_default();
                reaction(kind).is_none() && text(message)?.to_lowercase().contains(wanted)
            }
        };
        if fits {
            items.push(open.message(row.get("chat")?, message, &mut files)?);
        }
        last_looked_at = Some(id);
    }
    Ok(Part { items, next: None })
}

fn unread(database: &Connection) -> rusqlite::Result<HashMap<i64, u64>> {
    let mut counts = database.prepare(&format!(
        "select j.chat_id, count(*) from message m
         join chat_message_join j on j.message_id = m.ROWID
         where {UNREAD} group by j.chat_id"
    ))?;
    let counts = counts.query_map([], |row| {
        Ok((row.get(0)?, row.get::<_, i64>(1)?.unsigned_abs()))
    })?;
    counts.collect()
}

fn first<T>(mut all: Vec<T>, most: usize) -> (Vec<T>, bool) {
    let complete = all.len() <= most;
    all.truncate(most);
    (all, complete)
}

impl Library for OnThisMac {
    fn missing(&self) -> Result<Option<Missing>, Refused> {
        let folder = std::fs::read_dir(self.home.join("Library/Messages"));
        Ok(match folder {
            Ok(_) if self.database().exists() => None,
            Err(error) if error.kind() != ErrorKind::NotFound => Some(Missing::FullDiskAccess),
            _ if cfg!(target_os = "macos") => Some(Missing::Messages),
            _ => Some(Missing::Mac),
        })
    }

    fn people(&self, words: &str, most: usize) -> Result<(Vec<Person>, bool), Refused> {
        let open = self.open()?;
        let contacts = open.contacts.named();
        let contacts = contacts.filter(|contact| contact.is_called(words) || contact.has(words));
        let contacts = contacts.map(|contact| Person {
            name: contact.name.clone(),
            addresses: contact.addresses.clone(),
            last: None,
        });
        let mut fitting: Vec<_> = contacts
            .chain(open.strangers(words))
            .map(|person| (open.last_with(&person.addresses), person))
            .collect();
        fitting.sort_by(|(one, a), (other, b)| other.cmp(one).then_with(|| a.name.cmp(&b.name)));
        let (fitting, complete) = first(fitting, most);
        let people = fitting.into_iter().map(|(last, person)| {
            Ok(Person {
                last: last.map(|last| open.moment(last)).transpose()?,
                ..person
            })
        });
        let people = people.collect::<rusqlite::Result<_>>().map_err(failed)?;
        Ok((people, complete))
    }

    fn behind(&self, address: &str) -> Result<Behind, Refused> {
        if let Some(missing) = self.missing()? {
            return Err(Refused::NotReady(missing));
        }
        Ok(self.contacts().map_err(Refused::Failed)?.behind(address))
    }

    fn chats(
        &self,
        words: Option<&str>,
        only_unread: bool,
        most: usize,
    ) -> Result<(Vec<Chat>, bool), Refused> {
        let open = self.open()?;
        let unread = unread(&open.database).map_err(failed)?;
        let of = |chat: &KnownChat| unread.get(&chat.row).copied().unwrap_or_default();
        let fitting = match words {
            Some(words) => open.about(words),
            None => open.chats.iter().collect(),
        };
        let kept = fitting.into_iter().filter(|chat| chat.last.is_some());
        let mut kept: Vec<_> = kept.filter(|chat| !only_unread || of(chat) > 0).collect();
        kept.sort_by_key(|chat| std::cmp::Reverse(chat.last));
        let (kept, complete) = first(kept, most);
        let mut newest = open
            .database
            .prepare(&format!(
                "select m.ROWID from chat_message_join j
                 join message m on m.ROWID = j.message_id
                 where j.chat_id = ?1 and {TOLD}
                 order by j.message_date desc, m.ROWID desc limit 1"
            ))
            .map_err(failed)?;
        let mut by_row = message_by_row(&open.database).map_err(failed)?;
        let mut files = open.database.prepare(FILES).map_err(failed)?;
        let told = kept.into_iter().map(|chat| {
            let row = newest.query_row([chat.row], |row| row.get::<_, i64>(0));
            let newest = row.optional()?.and_then(|row| {
                by_row
                    .query_row([row], |row| open.message(chat.row, row, &mut files))
                    .inspect_err(|error| {
                        tracing::warn!(%error, "a talk's last message could not be read");
                    })
                    .ok()
            });
            let people = chat.addresses.iter().map(|address| {
                let name = open.contacts.name_of(address).map(str::to_owned);
                (address.clone(), name)
            });
            Ok(Chat {
                id: chat.id.clone(),
                name: open.name_of(chat),
                group: chat.group,
                people: people.collect(),
                unread: of(chat),
                last: chat.last.map(|last| open.moment(last)).transpose()?,
                newest,
            })
        });
        let told = told.collect::<rusqlite::Result<_>>().map_err(failed)?;
        Ok((told, complete))
    }

    fn messages(&self, which: &Which) -> Result<Part<Message>, Refused> {
        let open = self.open()?;
        let query = query(&open, which)?;
        found(&open, which, query).map_err(failed)
    }
}
