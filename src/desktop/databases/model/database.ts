export interface Database {
  readonly source: string
  readonly kind: "postgres" | "sqlite"
  readonly name: string
  readonly host?: string
  readonly port?: number
  readonly isHere: boolean
}

export interface Column {
  readonly name: string
  readonly kind: string
  readonly isKey: boolean
  readonly pointsTo?: { readonly table: string; readonly column: string }
}

export interface Table {
  readonly name: string
  readonly schema?: string
  readonly columns: readonly Column[]
}

export type Test = "is" | "is_not" | "contains" | "more" | "less" | "null" | "not_null"

export interface Filter {
  readonly column: string
  readonly test: Test
  readonly value?: string
}

export interface Order {
  readonly column: string
  readonly down: boolean
}

export type Query =
  | {
      readonly by: "table"
      readonly table: string
      readonly schema?: string
      readonly filters: readonly Filter[]
      readonly order?: Order
    }
  | { readonly by: "sql"; readonly sql: string }

export interface Cell {
  readonly text: string | null
  readonly isCut?: boolean
}

export interface Rows {
  readonly columns: readonly string[]
  readonly rows: readonly (readonly Cell[])[]
  readonly hasMore: boolean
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
  | "unavailable"

export const sameDatabase = (a: Database, b: Database) =>
  a.source === b.source &&
  a.kind === b.kind &&
  a.name === b.name &&
  a.host === b.host &&
  a.port === b.port

export const sameTable = (a: Query | undefined, b: Query | undefined) =>
  a?.by === "table" && b?.by === "table" && a.table === b.table && a.schema === b.schema

export const wholeTable = ({ name, schema }: Table): Query => ({
  by: "table",
  table: name,
  ...(schema === undefined ? {} : { schema }),
  filters: [],
})
