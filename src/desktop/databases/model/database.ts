export interface Database {
  readonly source: string
  readonly engine: "postgres" | "sqlite"
  readonly name: string
  readonly host?: string
  readonly port?: number
  readonly isHere: boolean
}

export interface Column {
  readonly name: string
  readonly kind?: string
  readonly isKey: boolean
  readonly pointsTo?: {
    readonly schema?: string
    readonly table: string
    readonly column: string
  }
}

export interface Table {
  readonly schema?: string
  readonly name: string
}

export interface Listed<One> {
  readonly items: readonly One[]
  readonly hasMore: boolean
}

export type WhyMissing =
  | "in_use"
  | "too_large"
  | "too_slow"
  | "no_room"
  | "not_ignored"
  | "not_looked_for"
  | "address"
  | "failed"
  | "server_off"
  | "not_allowed"
  | "no_program"
  | "shared"

export interface DatabaseCopy {
  readonly path: string
  readonly source?: string
  readonly name?: string
  readonly missing?: WhyMissing
  readonly canSetBack: boolean
}

export interface FoundHere extends Listed<Database> {
  readonly copies?: Listed<DatabaseCopy>
}

export type Test = "is" | "is_not" | "contains" | "more" | "less" | "null" | "not_null"

export interface Filter {
  readonly column: string
  readonly test: Test
  readonly value?: string
}

export interface Order {
  readonly column: string
  readonly isDown: boolean
}

export type Query =
  | {
      readonly by: "table"
      readonly table: Table
      readonly filters: readonly Filter[]
      readonly order?: Order
    }
  | { readonly by: "sql"; readonly sql: string }

export type TableQuery = Extract<Query, { readonly by: "table" }>

export interface Cell {
  readonly text?: string
  readonly isCut?: boolean
}

export interface Rows {
  readonly columns: readonly Column[]
  readonly items: readonly (readonly Cell[])[]
  readonly hasMore: boolean
  readonly canGoOn: boolean
  readonly sql: string
}

export type DatabaseRefusal =
  | "another_now"
  | "gone"
  | "no_table"
  | "query"
  | "too_slow"
  | "unreachable"
  | "sign_in"
  | "busy"
  | "elsewhere"
  | "unanswered"
  | "too_much"
  | "not_allowed"
  | "unavailable"
  | "chat_works"
  | "no_copy"
  | "there_now"
  | "in_use"
  | "too_large"
  | "no_room"
  | "not_ignored"

const USUAL_PORT = 5432

const serverIn = (path: string) => {
  const [, host, port] = /^(.*):(\d+)\/[^/]*$/.exec(path) ?? []
  return { host, port: Number(port) }
}

export function copyOf({ copies }: FoundHere, open: Database): DatabaseCopy | undefined {
  const all = copies?.items ?? []
  if (open.engine === "sqlite") return all.find(({ source }) => source === open.source)
  const port = open.port ?? USUAL_PORT
  const named = all.filter(
    ({ name, path }) => name === open.name && serverIn(path).port === port,
  )
  return (
    named.find(({ path }) => serverIn(path).host === (open.host ?? "localhost")) ??
    named.find(({ missing }) => missing === undefined) ??
    named[0]
  )
}

export const isSaidMissing = (found: FoundHere, database: Database) =>
  database.engine === "postgres" && copyOf(found, database)?.missing !== undefined

export const thereFor = (found: FoundHere, copy: DatabaseCopy): Database | undefined =>
  found.items.find(
    (one) => one.engine === "postgres" && copyOf(found, one)?.path === copy.path,
  )

export const lackingIn = ({
  items,
  hasMore,
  copies,
}: FoundHere): readonly DatabaseCopy[] =>
  (copies?.items ?? []).filter(
    ({ missing, source }) =>
      missing !== "shared" &&
      !items.some((one) => one.source === source) &&
      (missing !== undefined || (source !== undefined && !hasMore)),
  )

export const isTable = (a: Table, b: Table) => a.name === b.name && a.schema === b.schema

export const sameTable = (a: Query | undefined, b: Query | undefined) =>
  a?.by === "table" && b?.by === "table" && isTable(a.table, b.table)

export const wholeTable = ({ name, schema }: Table): Query => ({
  by: "table",
  table: { name, ...(schema === undefined ? {} : { schema }) },
  filters: [],
})

export const goesOn = ({ hasMore, canGoOn }: Rows) => hasMore && canGoOn
