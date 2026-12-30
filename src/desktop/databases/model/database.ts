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
  | "not_allowed"
  | "unavailable"

export const sameDatabase = (a: Database, b: Database) =>
  a.source === b.source &&
  a.engine === b.engine &&
  a.name === b.name &&
  a.host === b.host &&
  a.port === b.port

export const isTable = (a: Table, b: Table) => a.name === b.name && a.schema === b.schema

export const sameTable = (a: Query | undefined, b: Query | undefined) =>
  a?.by === "table" && b?.by === "table" && isTable(a.table, b.table)

export const wholeTable = ({ name, schema }: Table): Query => ({
  by: "table",
  table: { name, ...(schema === undefined ? {} : { schema }) },
  filters: [],
})

export const goesOn = ({ hasMore, canGoOn }: Rows) => hasMore && canGoOn
