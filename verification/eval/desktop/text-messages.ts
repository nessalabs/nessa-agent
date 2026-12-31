import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs"
import { tmpdir } from "node:os"
import { dirname, join } from "node:path"
import { DatabaseSync } from "node:sqlite"

const APPLES_FIRST_SECOND = 978_307_200

const MESSAGES = `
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
`

const CONTACTS = `
CREATE TABLE ZABCDRECORD(Z_PK INTEGER PRIMARY KEY, ZFIRSTNAME VARCHAR, ZLASTNAME VARCHAR,
  ZNICKNAME VARCHAR, ZORGANIZATION VARCHAR, ZTHUMBNAILIMAGEDATA BLOB);
CREATE TABLE ZABCDPHONENUMBER(Z_PK INTEGER PRIMARY KEY, ZOWNER INTEGER, ZFULLNUMBER VARCHAR,
  ZLABEL VARCHAR);
CREATE TABLE ZABCDEMAILADDRESS(Z_PK INTEGER PRIMARY KEY, ZOWNER INTEGER, ZADDRESS VARCHAR,
  ZLABEL VARCHAR);
`

export type MadeUpMessage = {
  readonly id: string
  readonly text: string
  readonly at: Date
  readonly fromMe?: boolean
  readonly unread?: boolean
  readonly number?: string
  readonly reacts?: { readonly type: number; readonly to: string }
}

export function madeUpMac(
  who: {
    readonly first: string
    readonly last: string
    readonly number: string
    readonly picture?: Uint8Array
  },
  said: readonly MadeUpMessage[],
) {
  const home = mkdtempSync(join(tmpdir(), "nessa-messages-"))
  const made = (path: string, tables: string) => {
    const file = join(home, path)
    mkdirSync(dirname(file), { recursive: true })
    const database = new DatabaseSync(file)
    database.exec(tables)
    return database
  }
  const book = made(
    "Library/Application Support/AddressBook/AddressBook-v22.abcddb",
    CONTACTS,
  )
  book
    .prepare(
      "insert into ZABCDRECORD(Z_PK, ZFIRSTNAME, ZLASTNAME, ZTHUMBNAILIMAGEDATA) values(1, ?, ?, ?)",
    )
    .run(who.first, who.last, who.picture ? Uint8Array.of(1, ...who.picture) : null)
  book
    .prepare("insert into ZABCDPHONENUMBER(ZOWNER, ZFULLNUMBER) values(1, ?)")
    .run(who.number)
  book.close()

  const messages = made("Library/Messages/chat.db", MESSAGES)
  const talkId = `any;-;${who.number}`
  const talkWith = (number: string) => {
    const known = messages.prepare("select ROWID as row from handle where id = ?")
    const found = known.get(number)
    if (found) return Number(found.row)
    const { lastInsertRowid: row } = messages
      .prepare("insert into handle(id, service) values(?, 'iMessage')")
      .run(number)
    messages
      .prepare(
        "insert into chat(ROWID, guid, style, chat_identifier) values(?, ?, 45, ?)",
      )
      .run(row, `any;-;${number}`, number)
    messages.prepare("insert into chat_handle_join values(?, ?)").run(row, row)
    return Number(row)
  }
  const say = ({ id, text, at, number = who.number, ...rest }: MadeUpMessage) => {
    const { fromMe = false, unread = false, reacts } = rest
    const talk = talkWith(number)
    const date =
      BigInt(Math.floor(at.getTime() / 1000) - APPLES_FIRST_SECOND) * 1_000_000_000n
    const { lastInsertRowid: row } = messages
      .prepare(
        `insert into message(guid, text, handle_id, date, is_from_me, is_read,
           associated_message_type, associated_message_guid) values(?, ?, ?, ?, ?, ?, ?, ?)`,
      )
      .run(
        ...[id, text, fromMe ? 0 : talk, date, fromMe ? 1 : 0, unread ? 0 : 1],
        ...[reacts?.type ?? 0, reacts ? `p:0/${reacts.to}` : null],
      )
    messages.prepare("insert into chat_message_join values(?, ?, ?)").run(talk, row, date)
  }
  talkWith(who.number)
  said.forEach(say)
  const [allowed, sent] = [join(home, "allowed"), join(home, "sent")]
  writeFileSync(
    join(home, "osascript"),
    `#!/bin/sh
if [ ! -e '${allowed}' ]; then printf '%s\\n' -1743 'Not authorized to send Apple events to Messages.'; exit; fi
if [ $# -gt 2 ]; then printf '%s\\t%s\\0' "$3" "$4" >> '${sent}'; fi
echo 0
`,
    { mode: 0o700 },
  )
  return {
    talkId,
    say,
    allowSending: () => writeFileSync(allowed, ""),
    sent: () =>
      existsSync(sent) ? readFileSync(sent, "utf8").split("\0").slice(0, -1) : [],
    env: { NESSA_MESSAGES_HOME: home },
    remove: () => {
      messages.close()
      rmSync(home, { recursive: true, force: true })
    },
  }
}
