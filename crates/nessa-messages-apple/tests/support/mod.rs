use std::path::{Path, PathBuf};

use rusqlite::{params, Connection};

const MESSAGES: &str = "
CREATE TABLE handle(ROWID INTEGER PRIMARY KEY, id TEXT NOT NULL, service TEXT NOT NULL);
CREATE TABLE chat(ROWID INTEGER PRIMARY KEY, guid TEXT UNIQUE NOT NULL, style INTEGER,
  chat_identifier TEXT, service_name TEXT, display_name TEXT);
CREATE TABLE message(ROWID INTEGER PRIMARY KEY, guid TEXT UNIQUE NOT NULL, text TEXT,
  attributedBody BLOB, handle_id INTEGER DEFAULT 0, date INTEGER, is_from_me INTEGER DEFAULT 0,
  is_read INTEGER DEFAULT 0, item_type INTEGER DEFAULT 0, cache_has_attachments INTEGER DEFAULT 0,
  associated_message_guid TEXT, associated_message_type INTEGER DEFAULT 0,
  associated_message_emoji TEXT);
CREATE TABLE chat_message_join(chat_id INTEGER, message_id INTEGER, message_date INTEGER DEFAULT 0,
  PRIMARY KEY(chat_id, message_id));
CREATE TABLE chat_handle_join(chat_id INTEGER, handle_id INTEGER, UNIQUE(chat_id, handle_id));
CREATE TABLE attachment(ROWID INTEGER PRIMARY KEY, filename TEXT, transfer_name TEXT);
CREATE TABLE message_attachment_join(message_id INTEGER, attachment_id INTEGER);
";

const CONTACTS: &str = "
CREATE TABLE ZABCDRECORD(Z_PK INTEGER PRIMARY KEY, ZFIRSTNAME VARCHAR, ZLASTNAME VARCHAR,
  ZNICKNAME VARCHAR, ZORGANIZATION VARCHAR, ZTHUMBNAILIMAGEDATA BLOB);
CREATE TABLE ZABCDPHONENUMBER(Z_PK INTEGER PRIMARY KEY, ZOWNER INTEGER, ZFULLNUMBER VARCHAR,
  ZLABEL VARCHAR);
CREATE TABLE ZABCDEMAILADDRESS(Z_PK INTEGER PRIMARY KEY, ZOWNER INTEGER, ZADDRESS VARCHAR,
  ZLABEL VARCHAR);
";

pub struct Mac {
    folder: tempfile::TempDir,
    messages: Connection,
}

#[derive(Clone, Copy, Default)]
pub struct Said<'a> {
    pub id: &'a str,
    pub chat: i64,
    pub by: Option<i64>,
    pub at: &'a str,
    pub text: Option<&'a str>,
    pub styled: Option<&'a str>,
    pub unread: bool,
    pub reacts: Option<(i64, &'a str)>,
    pub emoji: Option<&'a str>,
    pub file: Option<&'a str>,
}

fn styled(text: &str) -> Vec<u8> {
    let mut bytes =
        b"\x04\x0bstreamtyped\x81\xe8\x03\x84\x84\x08NSString\x01\x94\x84\x01+".to_vec();
    match u8::try_from(text.len()) {
        Ok(length) if length < 0x80 => bytes.push(length),
        _ => {
            bytes.push(0x81);
            bytes.extend(u16::try_from(text.len()).unwrap().to_le_bytes());
        }
    }
    bytes.extend_from_slice(text.as_bytes());
    bytes.extend_from_slice(b"\x86\x84\x02iI");
    bytes
}

fn made(path: &Path, tables: &str) -> Connection {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let made = Connection::open(path).unwrap();
    made.execute_batch(tables).unwrap();
    made
}

impl Mac {
    pub fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let messages = made(&folder.path().join("Library/Messages/chat.db"), MESSAGES);
        Self { folder, messages }
    }

    pub fn home(&self) -> PathBuf {
        self.folder.path().to_owned()
    }

    pub fn book(&self, source: Option<&str>) -> Connection {
        let mut folder = self.home().join("Library/Application Support/AddressBook");
        if let Some(source) = source {
            folder = folder.join("Sources").join(source);
        }
        made(&folder.join("AddressBook-v22.abcddb"), CONTACTS)
    }

    pub fn handle(&self, address: &str) -> i64 {
        let add = "insert into handle(id, service) values(?1, 'iMessage')";
        self.messages.execute(add, [address]).unwrap();
        self.messages.last_insert_rowid()
    }

    pub fn chat(&self, id: &str, title: &str, handles: &[i64]) -> i64 {
        let style = if id.contains(";+;") { 43 } else { 45 };
        let add =
            "insert into chat(guid, style, chat_identifier, display_name) values(?1, ?2, ?3, ?4)";
        let identifier = id.rsplit(';').next().unwrap();
        self.messages
            .execute(add, params![id, style, identifier, title])
            .unwrap();
        let chat = self.messages.last_insert_rowid();
        for handle in handles {
            let add = "insert into chat_handle_join values(?1, ?2)";
            self.messages.execute(add, [chat, *handle]).unwrap();
        }
        chat
    }

    pub fn lose_date(&self, id: &str) {
        let lose = "update message set date = null where guid = ?1";
        assert_eq!(self.messages.execute(lose, [id]).unwrap(), 1);
    }

    pub fn say(&self, said: Said<'_>) {
        let seconds: i64 = self
            .messages
            .query_row(
                "select cast(strftime('%s', ?1, 'utc') as integer) - 978307200",
                [said.at],
                |row| row.get(0),
            )
            .unwrap();
        let (kind, to) = said.reacts.unwrap_or_default();
        self.messages
            .execute(
                "insert into message(guid, text, attributedBody, handle_id, date, is_from_me,
                   is_read, cache_has_attachments, associated_message_type,
                   associated_message_guid, associated_message_emoji)
                 values(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![
                    said.id,
                    said.text,
                    said.styled.map(styled),
                    said.by.unwrap_or_default(),
                    seconds * 1_000_000_000,
                    said.by.is_none(),
                    !said.unread,
                    said.file.is_some(),
                    kind,
                    to,
                    said.emoji,
                ],
            )
            .unwrap();
        let message = self.messages.last_insert_rowid();
        let add = "insert into chat_message_join values(?1, ?2, ?3)";
        let date = seconds * 1_000_000_000;
        self.messages
            .execute(add, [said.chat, message, date])
            .unwrap();
        if let Some(file) = said.file {
            let add = "insert into attachment(filename, transfer_name) values(?1, ?2)";
            let path = format!("~/Library/Messages/Attachments/ab/{file}");
            self.messages.execute(add, [path.as_str(), file]).unwrap();
            let attachment = self.messages.last_insert_rowid();
            let add = "insert into message_attachment_join values(?1, ?2)";
            self.messages.execute(add, [message, attachment]).unwrap();
        }
    }
}

pub fn contact(book: &Connection, first: &str, last: &str, nickname: Option<&str>) -> i64 {
    let add = "insert into ZABCDRECORD(ZFIRSTNAME, ZLASTNAME, ZNICKNAME) values(?1, ?2, ?3)";
    book.execute(add, params![first, last, nickname]).unwrap();
    book.last_insert_rowid()
}

pub fn picture(book: &Connection, person: i64, kept: &[u8]) {
    let add = "update ZABCDRECORD set ZTHUMBNAILIMAGEDATA = ?2 where Z_PK = ?1";
    book.execute(add, params![person, kept]).unwrap();
}

pub fn phone(book: &Connection, owner: i64, number: &str) {
    let add = "insert into ZABCDPHONENUMBER(ZOWNER, ZFULLNUMBER, ZLABEL) values(?1, ?2, '_$!<Mobile>!$_')";
    book.execute(add, params![owner, number]).unwrap();
}

pub fn email(book: &Connection, owner: i64, address: &str) {
    let add = "insert into ZABCDEMAILADDRESS(ZOWNER, ZADDRESS, ZLABEL) values(?1, ?2, 'Work')";
    book.execute(add, params![owner, address]).unwrap();
}
