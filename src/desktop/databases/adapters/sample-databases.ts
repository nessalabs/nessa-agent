import type { DatabasesSource } from "../application/ports"
import {
  isTable,
  type Cell,
  type Column,
  type Database,
  type DatabaseCopy,
  type Filter,
  type Query,
  type Table,
} from "../model/database"
import type { Told } from "../model/page"

export interface SampleTable {
  readonly table: Table
  readonly columns: readonly Column[]
  readonly rows: readonly (readonly (string | null)[])[]
}

const PART = 200
const schema = "public"
const id: Column = { name: "id", kind: "integer", isKey: true }
const column = (name: string, kind: string, table?: string): Column => ({
  name,
  kind,
  isKey: false,
  ...(table ? { pointsTo: { schema, table, column: "id" } } : {}),
})

export const sampleDatabase: Database = {
  source: ".env#DATABASE_URL",
  engine: "postgres",
  name: "shop",
  host: "localhost",
  port: 5432,
  isHere: true,
}

const people = ["Maya Chen", "Tomas Ruiz", "Ada Okafor", "Lena Fischer", "Sam Whitlock"]
const goods = ["Canvas tote", "Enamel mug", "Linen apron", "Oak board"]
const states = ["paid", "shipped", "pending", "refunded"]
const at = <One>(all: readonly One[], index: number): One =>
  all[index % all.length] as One

export const sampleTables: readonly SampleTable[] = [
  {
    table: { schema, name: "customers" },
    columns: [id, column("name", "text"), column("email", "text")],
    rows: people.map((name, index) => [
      String(index + 1),
      name,
      `${name.toLowerCase().replace(" ", ".")}@example.com`,
    ]),
  },
  {
    table: { schema, name: "orders" },
    columns: [
      id,
      column("customer_id", "integer", "customers"),
      column("status", "text"),
      column("total_cents", "integer"),
      column("discount_code", "text"),
      column("placed_at", "timestamp without time zone"),
    ],
    rows: Array.from({ length: 260 }, (_, index) => [
      String(1001 + index),
      String((index % people.length) + 1),
      at(states, index * 7 + Math.floor(index / 3)),
      String(700 + ((index * 1370) % 9100)),
      index % 3 === 0 ? "WELCOME10" : null,
      `2026-12-${String((index % 28) + 1).padStart(2, "0")} 10:${String(index % 60).padStart(2, "0")}:00`,
    ]),
  },
  {
    table: { schema, name: "products" },
    columns: [
      id,
      column("name", "text"),
      column("price_cents", "integer"),
      column("listed", "boolean"),
    ],
    rows: goods.map((name, index) => [
      String(index + 1),
      name,
      String(900 + index * 850),
      index === 3 ? "f" : "t",
    ]),
  },
]

const passes = ({ test, value = "" }: Filter, cell: string | null): boolean => {
  if (test === "null" || test === "not_null") return (cell === null) === (test === "null")
  if (cell === null) return false
  if (test === "is") return cell === value
  if (test === "is_not") return cell !== value
  if (test === "contains") return cell.toLowerCase().includes(value.toLowerCase())
  return test === "more" ? Number(cell) > Number(value) : Number(cell) < Number(value)
}

const cellOf = (text: string | null): Cell => (text === null ? {} : { text })
const quoted = (text: string) => `"${text}"`

function sqlOf({ table, filters, order }: Query & { by: "table" }): string {
  const wheres = filters.map(({ column: name, test, value }) =>
    test === "null"
      ? `${quoted(name)} IS NULL`
      : `${quoted(name)} ${test === "more" ? ">" : test === "less" ? "<" : "="} '${value ?? ""}'`,
  )
  return [
    `SELECT * FROM ${quoted(table.schema ?? "main")}.${quoted(table.name)}`,
    ...(wheres.length > 0 ? [`WHERE ${wheres.join(" AND ")}`] : []),
    ...(order ? [`ORDER BY ${quoted(order.column)}${order.isDown ? " DESC" : ""}`] : []),
  ].join("\n")
}

function rowsOf(tables: readonly SampleTable[], query: Query, from: number): Told {
  if (query.by === "sql" && !/^\s*select\b/i.test(query.sql))
    return {
      told: "refused",
      why: "query",
      message: "cannot execute this in a read-only transaction",
    }
  const asked: Query & { by: "table" } =
    query.by === "table"
      ? query
      : { by: "table", table: tables[0]?.table ?? { name: "" }, filters: [] }
  const found = tables.find(({ table }) => isTable(table, asked.table))
  if (!found) return { told: "refused", why: "no_table" }
  const { columns } = found
  const place = (name: string) => columns.findIndex((each) => each.name === name)
  const kept = found.rows.filter((row) =>
    asked.filters.every((filter) => passes(filter, row[place(filter.column)] ?? null)),
  )
  const { order } = asked
  const sorted = order
    ? [...kept].sort(
        (a, b) =>
          (a[place(order.column)] ?? "").localeCompare(
            b[place(order.column)] ?? "",
            "en",
            { numeric: true },
          ) * (order.isDown ? -1 : 1),
      )
    : kept
  const hasMore = sorted.length > from + PART
  return {
    told: "rows",
    rows: {
      columns,
      items: sorted.slice(from, from + PART).map((row) => row.map(cellOf)),
      hasMore,
      canGoOn: hasMore && query.by === "table",
      sql: query.by === "sql" ? query.sql : sqlOf(asked),
    },
  }
}

export function sampleDatabases(
  databases: readonly Database[] = [sampleDatabase],
  tables: readonly SampleTable[] = sampleTables,
  ownCopies?: readonly DatabaseCopy[],
): DatabasesSource {
  let items = databases
  let copies = ownCopies
  const comes = ({ path, source = path }: DatabaseCopy) => {
    copies = copies?.map((one) =>
      one.path === path ? { path, source, canSetBack: true } : one,
    )
    if (!items.some((one) => one.source === source))
      items = [...items, { source, engine: "sqlite", name: path, isHere: true }]
  }
  return {
    ask: async (_chat, _view, question) => {
      if (question.about === "find")
        return {
          told: "found",
          databases: {
            items,
            hasMore: false,
            ...(copies ? { copies: { items: copies, hasMore: false } } : {}),
          },
        }
      if (question.about === "set_back") {
        comes(question.copy)
        return { told: "set_back" }
      }
      if (question.about === "tables")
        return {
          told: "tables",
          tables: { items: tables.map(({ table }) => table), hasMore: false },
        }
      return rowsOf(tables, question.query, question.from)
    },
  }
}

const sampleFile: Database = {
  source: "data/dev.db",
  engine: "sqlite",
  name: "dev.db",
  isHere: true,
}

export const sampleCopies = (): DatabasesSource =>
  sampleDatabases([sampleFile], sampleTables, [
    { path: sampleFile.source, source: sampleFile.source, canSetBack: true },
    { path: "data/history.db", missing: "too_large", canSetBack: false },
  ])
