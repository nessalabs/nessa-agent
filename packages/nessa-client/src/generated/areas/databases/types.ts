/* eslint-disable */
/* Generated from protocol/product/v1.json and manifest.json. Do not edit. */
/** Why nothing was read from a database, or why one wasn't set back. session_not_found: the caller has no such session. session_works_elsewhere: it has no folder on this computer. database_gone: it is not there any more. database_is_another: the project names another one there now. database_elsewhere: it is on another computer. database_table_not_found: it has no such table. database_query_refused: it refused the query, and message says why. database_too_slow: it took too long. database_unreachable: nothing answers there. database_sign_in_refused: it refused the project's sign-in. database_not_answered: the reader ended without an answer. database_question_replaced: the same view asked something newer. databases_busy: too many are read at once. session_is_working: its agent works, or its worktree is still being set up. database_copy_not_found: the session has no copy of it to set back. database_there_now: a missing copy was asked for, and the session has made a database there itself. database_not_ignored: Git doesn't ignore it, so a copy would be added with the session's work. database_in_use: another program kept it locked. database_too_large: it is larger than Nessa copies. database_no_room: the disk is full. */
export const DatabaseErrorCode = {
  SessionNotFound: "session_not_found",
  SessionWorksElsewhere: "session_works_elsewhere",
  DatabaseGone: "database_gone",
  DatabaseIsAnother: "database_is_another",
  DatabaseElsewhere: "database_elsewhere",
  DatabaseTableNotFound: "database_table_not_found",
  DatabaseQueryRefused: "database_query_refused",
  DatabaseTooSlow: "database_too_slow",
  DatabaseUnreachable: "database_unreachable",
  DatabaseSignInRefused: "database_sign_in_refused",
  DatabaseNotAnswered: "database_not_answered",
  DatabaseQuestionReplaced: "database_question_replaced",
  DatabasesBusy: "databases_busy",
  SessionIsWorking: "session_is_working",
  DatabaseCopyNotFound: "database_copy_not_found",
  DatabaseThereNow: "database_there_now",
  DatabaseNotIgnored: "database_not_ignored",
  DatabaseInUse: "database_in_use",
  DatabaseTooLarge: "database_too_large",
  DatabaseNoRoom: "database_no_room",
} as const
export type DatabaseErrorCode = (typeof DatabaseErrorCode)[keyof typeof DatabaseErrorCode]
/** Why a database refused a query. */
export interface DatabaseQueryRefusedDetails {
  /** The database's own words, cut to 500 letters. They can name tables, columns and values. */
  message: string
}
/** What kind of database it is. */
export const DatabaseEngine = { Postgres: "postgres", Sqlite: "sqlite" } as const
export type DatabaseEngine = (typeof DatabaseEngine)[keyof typeof DatabaseEngine]
/** A database that a project names in its files, or has as a file. Never its address, user or password. */
export interface Database {
  /** Where it was found, from the session's folder: a .env file and the name in it, as .env#DATABASE_URL, or a SQLite file. */
  source: string
  /** Its kind. */
  engine: DatabaseEngine
  /** What it is called. */
  name: string
  /** The host its address names. Left out for a file. */
  host?: string
  /** The port its address names. Left out for a file. */
  port?: number
  /** Whether it is on this computer. Only then can it be read. */
  isHere: boolean
}
/** A table or a view. */
export interface DatabaseTable {
  /** The schema it is in. Left out for SQLite. */
  schema?: string
  /** Its name. */
  name: string
}
/** The column of another table that a column refers to. */
export interface DatabaseColumnTarget {
  /** The schema of that table. Left out for SQLite. */
  schema?: string
  /** That table. */
  table: string
  /** That table's column. */
  column: string
}
/** A column of an answer. */
export interface DatabaseColumn {
  /** Its name. */
  name: string
  /** The kind the database gives it, such as integer. */
  kind?: string
  /** Whether it is part of the table's primary key. Always false for typed SQL. */
  isKey: boolean
  /** What it refers to, when it is a foreign key by itself. */
  pointsTo?: DatabaseColumnTarget
}
/** One value, as text. */
export interface DatabaseCell {
  /** The value as the database writes it. Left out for null. */
  text?: string
  /** There is more of it than shown. Left out when it is whole. */
  isCut?: boolean
}
/** How a filter compares. is, is_not and contains go by the text of a value; more and less go by the column's kind; null and not_null take no value. */
export const DatabaseTest = {
  Is: "is",
  IsNot: "is_not",
  Contains: "contains",
  More: "more",
  Less: "less",
  Null: "null",
  NotNull: "not_null",
} as const
export type DatabaseTest = (typeof DatabaseTest)[keyof typeof DatabaseTest]
/** Keep the rows whose column passes a test. */
export interface DatabaseFilter {
  /** The column. */
  column: string
  /** How it compares. */
  test: DatabaseTest
  /** What it compares with. Left out for null and not_null. */
  value?: string
}
/** Order the rows by a column. */
export interface DatabaseOrder {
  /** The column. */
  column: string
  /** Largest first. */
  isDown: boolean
}
/** Why a worktree has no copy of a database of its project. in_use: another program kept it locked. too_large: it is larger than Nessa copies. too_slow: copying took too long. no_room: the disk was full. not_ignored: Git doesn't ignore it. not_looked_for: it is in a place where Nessa doesn't look. address: a .env file names the project's data in a way Nessa can't change, so an ignored file was left out, and a committed one stays as it is. failed: it could not be read. server_off: its server could not be reached. not_allowed: its user can't sign in there, or may not make databases. no_program: others are using it, and pg_dump for its version is not here. shared: it is on another computer, so everyone who uses it shares it. */
export const DatabaseCopyMissing = {
  InUse: "in_use",
  TooLarge: "too_large",
  TooSlow: "too_slow",
  NoRoom: "no_room",
  NotIgnored: "not_ignored",
  NotLookedFor: "not_looked_for",
  Address: "address",
  Failed: "failed",
  ServerOff: "server_off",
  NotAllowed: "not_allowed",
  NoProgram: "no_program",
  Shared: "shared",
} as const
export type DatabaseCopyMissing =
  (typeof DatabaseCopyMissing)[keyof typeof DatabaseCopyMissing]
/** How one of the project's databases stands in the session's own worktree. */
export interface DatabaseCopy {
  /** The file, from the worktree's folder. Names it in databases.setBack. For a database on a server, its host, port and name in the project. */
  path: string
  /** The file as Database.source names it, from the session's folder. Left out when it is outside that folder. */
  source?: string
  /** For a database on a server of this computer: its name there as the session's worktree has it, also when there is no copy. Database.name says the same. */
  name?: string
  /** Why there is no copy. Left out when there is one. */
  missing?: DatabaseCopyMissing
  /** Whether it can be set back to what the project has, or tried again when it is missing. */
  canSetBack: boolean
}
/** The project's databases in the session's own worktree. */
export interface DatabaseCopies {
  /** The missing ones first. */
  items: DatabaseCopy[]
  /** There may be more: Nessa couldn't look at all of the project, or there are more than an answer holds. */
  hasMore: boolean
}
/** Find the databases of a session's project (databases.list): the ones that .env files in its folder name, and SQLite files. Admitted as opening a terminal in its project is. */
export interface DatabasesListParams {
  /** The session whose folder has the database. */
  sessionId: string
}
/** The databases that were found (databases.list). */
export interface DatabasesListResult {
  /** In a steady order, each once. */
  items: Database[]
  /** There are more than an answer holds. */
  hasMore: boolean
  /** How the project's databases stand in the session's own worktree. Left out when it works in the project's folder. */
  copies?: DatabaseCopies
}
/** List the tables of a database (databases.listTables). Admitted as opening a terminal in the session's project is. */
export interface DatabasesListTablesParams {
  /** The session whose folder has the database. */
  sessionId: string
  /** Names the view that asks, a UUID it picks. */
  viewId: string
  /** Counts the questions of this view. The one with the highest number is the newest: it ends the others, and a lower one that comes while it is being answered is refused. */
  number: number
  /** The database, as databases.list gave it. */
  database: Database
}
/** The tables and views the project's sign-in may read (databases.listTables). */
export interface DatabasesListTablesResult {
  /** By schema and name, the usual schema first. */
  items: DatabaseTable[]
  /** There are more than an answer holds. */
  hasMore: boolean
}
/** Read rows of a table, or of a query that only reads (databases.listRows). Names either a table or sql. Admitted as opening a terminal in the session's project is. */
export interface DatabasesListRowsParams {
  /** The session whose folder has the database. */
  sessionId: string
  /** Names the view that asks, a UUID it picks. */
  viewId: string
  /** Counts the questions of this view. The one with the highest number is the newest: it ends the others, and a lower one that comes while it is being answered is refused. */
  number: number
  /** The database, as databases.list gave it. */
  database: Database
  /** The table to read. Left out when sql is there. */
  table?: DatabaseTable
  /** All of them must hold. Only with a table. */
  filters?: DatabaseFilter[]
  /** Only with a table. Its primary key is always added, so that parts fit together. */
  order?: DatabaseOrder
  /** One query that only reads. */
  sql?: string
  /** How many rows to pass over: 0, or how many the parts before had. Only with a table. */
  from: number
}
/** One part of the rows (databases.listRows): at most 200 rows and 48 KiB. */
export interface DatabasesListRowsResult {
  /** The columns, in order. */
  columns: DatabaseColumn[]
  /** The rows, each with one value for each column. */
  items: DatabaseCell[][]
  /** There are more rows. */
  hasMore: boolean
  /** The next part can be asked for. False for a table without a primary key, and for sql. */
  canGoOn: boolean
  /** The query that was read, without what Nessa puts around it. */
  sql: string
}
/** Put what the project's database has now in place of the session's own copy, or make that copy when it is missing (databases.setBack). What the session changed in it is gone. Refused while its agent works. Admitted as opening a terminal in its project is. */
export interface DatabasesSetBackParams {
  /** Stable action identifier retained for retries of one logical command. A repeat of one that may have been done is answered and not done again. */
  requestId: string
  /** The session whose worktree has the copy. */
  sessionId: string
  /** DatabaseCopy.path. */
  path: string
  /** Whether the person agreed to lose what is there now. Without it only a missing copy is made. */
  replaces: boolean
}
/** The copy has what the project has now, and the agent will be told (databases.setBack). */
export interface DatabasesSetBackResult {}
