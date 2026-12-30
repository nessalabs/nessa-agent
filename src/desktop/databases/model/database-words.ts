import type {
  Cell,
  Column,
  Database,
  DatabaseRefusal,
  Filter,
  Query,
  Rows,
  Table,
  Test,
} from "./database"
import type { Failed } from "./page"

export const addressOf = ({ engine, source, host, port }: Database): string =>
  engine === "sqlite"
    ? source
    : [host ?? "localhost", ...(port === undefined ? [] : [port])].join(":")

export function databaseLabel(database: Database, all: readonly Database[]): string {
  const { name } = database
  const twins = all.filter((other) => other.name === name)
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
}

export const refusalWords = ({ why: code, message }: Failed): string =>
  code === "query" && message ? message : why[code]

export const canTryAgain = ({ why: code }: Failed) =>
  code !== "query" && code !== "too_much"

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
