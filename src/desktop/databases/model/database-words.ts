import { copyOf } from "./database"
import type {
  Cell,
  Column,
  Database,
  DatabaseCopy,
  DatabaseRefusal,
  Filter,
  FoundHere,
  Query,
  Rows,
  Table,
  Test,
  WhyMissing,
} from "./database"
import type { Failed } from "./page"

export const addressOf = ({ engine, source, host, port }: Database): string =>
  engine === "sqlite"
    ? source
    : [host ?? "localhost", ...(port === undefined ? [] : [port])].join(":")

export const nameIn = (found: FoundHere, database: Database): string => {
  const copy = database.engine === "postgres" ? copyOf(found, database) : undefined
  return copy ? copyName(copy) : database.name
}

export function databaseLabel(database: Database, found: FoundHere): string {
  const name = nameIn(found, database)
  const twins = found.items.filter((other) => nameIn(found, other) === name)
  if (twins.length < 2) return name
  const where = addressOf(database)
  const isPlain = twins.filter((other) => addressOf(other) === where).length === 1
  return `${name}, ${isPlain ? where : database.source}`
}

export const tableLabel = ({ schema, name }: Table): string =>
  schema === undefined || schema === "public" ? name : `${schema}.${name}`

const why: Readonly<Record<DatabaseRefusal, string>> = {
  another_now: "The project names another database now.",
  gone: "It isn’t there any more.",
  no_table: "This table isn’t there any more.",
  query: "The database refused this query.",
  too_slow: "The database took too long.",
  unreachable: "Nothing answers there. The database may not be running.",
  sign_in: "The database refused the project’s user or password.",
  busy: "Too many databases are being read. Try again in a moment.",
  elsewhere: "It is on another computer, and Nessa can’t open those yet.",
  unanswered: "Nessa didn’t get an answer.",
  too_much: "This is too much to ask at once. Use shorter SQL, or fewer filters.",
  not_allowed: "You need permission to use terminals in this project.",
  unavailable: "Databases can’t be read in this chat.",
  chat_works: "The chat is at work. Try again when it’s done.",
  no_copy: "This chat has no copy of it.",
  there_now: "The chat has made this database itself by now.",
  in_use: "Another program is using it, or didn’t close it properly.",
  too_large: "It is larger than 1 GB.",
  no_room: "The disk is full.",
  not_ignored: "Git doesn’t ignore it, so a copy would be added with this chat’s work.",
}

const whyMissing: Readonly<Record<WhyMissing, string>> = {
  in_use: "Another program was using it.",
  too_large: why.too_large,
  too_slow: "Copying it took too long.",
  no_room: "The disk was full.",
  not_ignored: why.not_ignored,
  not_looked_for: "It is in a place where Nessa doesn’t look.",
  address: "An address in it names the project’s own data, and Nessa can’t change it.",
  failed: "It couldn’t be read.",
  server_off: "Its server didn’t answer.",
  not_allowed: "The project’s user can’t sign in there, or may not make databases.",
  no_program:
    "Other programs are using it, and pg_dump for its version isn’t on this computer.",
  shared: "It isn’t on this computer. Everyone who uses it shares it.",
}

export const missingWords = ({ missing }: DatabaseCopy): string =>
  missing === undefined ? why.gone : whyMissing[missing]

export const copyName = ({ path }: DatabaseCopy): string =>
  path.slice(path.lastIndexOf("/") + 1)

export const refusalWords = ({ why: code, message }: Failed): string =>
  code === "query" && message ? message : why[code]

const wouldLose = ({ asked }: Failed) => asked.about === "set_back" && asked.replaces

export const canTryAgain = (failed: Failed) =>
  failed.why !== "query" &&
  failed.why !== "too_much" &&
  failed.why !== "there_now" &&
  !wouldLose(failed)

export const rowTitle = (
  title: string,
  columns: readonly Column[],
  row: readonly Cell[],
): string => {
  const key = columns.findIndex(({ isKey }) => isKey)
  return [title, row[key]?.text].filter(Boolean).join(" ")
}

export const testLabels: Readonly<Record<Test, string>> = {
  is: "is",
  is_not: "is not",
  contains: "contains",
  more: "is more than",
  less: "is less than",
  null: "is null",
  not_null: "is not null",
}

export const takesValue = (test: Test) => test !== "null" && test !== "not_null"

export const filterWords = ({ column, test, value }: Filter): string =>
  [column, testLabels[test], ...(takesValue(test) ? [value || "“”"] : [])].join(" ")

export function rowsWords({ items, hasMore, canGoOn }: Rows): string {
  const count = items.length
  const counted = `${count.toLocaleString("en")} ${count === 1 ? "row" : "rows"}`
  if (!hasMore) return counted
  return canGoOn ? `${counted}, and there are more` : `The first ${counted}`
}

const numbers =
  /^(?:(?:small|big|tiny|medium)?int|integer|numeric|decimal|real|double|float|money|(?:small|big)?serial)/i

export const isNumber = ({ kind, isKey, pointsTo }: Column) =>
  !isKey && pointsTo === undefined && kind !== undefined && numbers.test(kind)

export const filtersOf = (query: Query | undefined): readonly Filter[] =>
  query?.by === "table" ? query.filters : []
