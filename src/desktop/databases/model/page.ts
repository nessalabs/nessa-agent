import {
  goesOn,
  lackingIn,
  copyOf,
  isSaidMissing,
  sameTable,
  wholeTable,
  type Database,
  type DatabaseCopy,
  type DatabaseRefusal,
  type FoundHere,
  type Listed,
  type Query,
  type Rows,
  type Table,
  type TableQuery,
} from "./database"

export type Question =
  | { readonly ask: number; readonly about: "find" }
  | { readonly ask: number; readonly about: "tables"; readonly database: Database }
  | {
      readonly ask: number
      readonly about: "rows"
      readonly database: Database
      readonly query: Query
      readonly from: number
    }
  | {
      readonly ask: number
      readonly about: "set_back"
      readonly copy: DatabaseCopy
      readonly replaces: boolean
    }

export interface Failed {
  readonly why: DatabaseRefusal
  readonly message?: string
  readonly asked: Question
}

export interface Page {
  readonly asks: number
  readonly waiting?: Question
  readonly databases?: FoundHere
  readonly lacks?: DatabaseCopy
  readonly open?: Database
  readonly tables?: Listed<Table>
  readonly says?: Query
  readonly shown?: Rows
  readonly typed?: string
  readonly failed?: Failed
}

export type Did =
  | { readonly did: "look" }
  | { readonly did: "turn_ended" }
  | { readonly did: "pick_database"; readonly database: Database }
  | { readonly did: "pick_missing"; readonly copy: DatabaseCopy }
  | { readonly did: "set_back"; readonly copy: DatabaseCopy }
  | { readonly did: "make_missing"; readonly copy: DatabaseCopy }
  | { readonly did: "ask"; readonly query: Query }
  | { readonly did: "more" }
  | { readonly did: "again" }
  | { readonly did: "type"; readonly sql: string }

export type Told =
  | { readonly told: "found"; readonly databases: FoundHere }
  | { readonly told: "tables"; readonly tables: Listed<Table> }
  | { readonly told: "rows"; readonly rows: Rows }
  | { readonly told: "set_back" }
  | { readonly told: "refused"; readonly why: DatabaseRefusal; readonly message?: string }

export type PageEvent = Did | (Told & { readonly ask: number })

export const newPage: Page = { asks: 1, waiting: { ask: 1, about: "find" } }

type Lasting = Pick<Page, "databases" | "typed" | "failed">

const kept = ({ databases, typed, failed }: Page): Lasting => ({
  ...(databases ? { databases } : {}),
  ...(typed === undefined ? {} : { typed }),
  ...(failed ? { failed } : {}),
})

const find = (page: Page): Page => ({
  ...kept(page),
  ...(page.open ? { open: page.open } : {}),
  ...(page.lacks ? { lacks: page.lacks } : {}),
  asks: page.asks + 1,
  waiting: { ask: page.asks + 1, about: "find" },
})

const openOne = (page: Page, database: Database): Page => ({
  ...kept(page),
  open: database,
  asks: page.asks + 1,
  waiting: { ask: page.asks + 1, about: "tables", database },
})

const read = (page: Page, query: Query, from: number): Page => {
  const { open, tables, shown } = page
  if (open === undefined || tables === undefined) return page
  const staysShown = query.by === "sql" || sameTable(query, page.says)
  const ask = page.asks + 1
  return {
    ...kept(page),
    open,
    tables,
    ...(shown && page.says && staysShown ? { shown, says: page.says } : { says: query }),
    asks: ask,
    waiting: { ask, about: "rows", database: open, query, from },
  }
}

const without = <K extends keyof Page>(
  page: Page,
  ...keys: readonly K[]
): Omit<Page, K> =>
  Object.fromEntries(
    Object.entries(page).filter(([key]) => !keys.some((gone) => gone === key)),
  ) as Omit<Page, K>

const setBack = (page: Page, copy: DatabaseCopy, replaces: boolean): Page => ({
  ...without(page, "failed"),
  asks: page.asks + 1,
  waiting: { ask: page.asks + 1, about: "set_back", copy, replaces },
})

const finds = (page: Page, databases: FoundHere): Page => {
  const { failed } = page
  const refusedCopy = failed?.asked.about === "set_back" ? failed.asked.copy : undefined
  const looksFor = refusedCopy ?? page.lacks ?? page.open
  const here = databases.items.filter(
    (one) => one.isHere && !isSaidMissing(databases, one),
  )
  const missing = lackingIn(databases)
  const isIt = (one: DatabaseCopy) =>
    looksFor !== undefined &&
    ("path" in looksFor ? one.path === looksFor.path : one.source === looksFor.source)
  const stays = missing.find(isIt)
  const next =
    here.find((one) => one.source === looksFor?.source) ?? (stays ? undefined : here[0])
  if (next) return openOne({ ...page, databases }, next)
  const lacks = stays ?? missing[0]
  const none = { ...without(page, "open", "lacks", "failed"), databases }
  if (lacks === undefined) return none
  return {
    ...none,
    lacks,
    ...(failed && lacks.path === refusedCopy?.path ? { failed } : {}),
  }
}

const refused = (page: Page, asked: Question, failed: Failed): Page => {
  const isFirst = page.failed === undefined
  const now: Page = { ...without(page, "waiting"), failed }
  if (asked.about === "find" || !isFirst) return now
  if (asked.about === "set_back") return find(now)
  if (failed.why === "gone") {
    const copy = now.databases && copyOf(now.databases, asked.database)
    return find({
      ...without(now, "open"),
      ...(copy?.missing === undefined ? {} : { lacks: copy }),
    })
  }
  if (failed.why === "another_now") return find(now)
  if (failed.why === "no_table" && asked.about === "rows")
    return openOne(now, asked.database)
  return now
}

const hears = (page: Page, asked: Question, told: Told): Page => {
  if (told.told === "refused")
    return refused(page, asked, {
      why: told.why,
      asked,
      ...(told.message === undefined ? {} : { message: told.message }),
    })
  const now: Page = without(page, "waiting")
  if (told.told === "found" && asked.about === "find") return finds(now, told.databases)
  if (told.told === "set_back" && asked.about === "set_back") return find(now)
  if (told.told === "tables" && asked.about === "tables") {
    const first = told.tables.items[0]
    const next = { ...now, tables: told.tables }
    return first ? read(next, wholeTable(first), 0) : next
  }
  if (told.told === "rows" && asked.about === "rows") {
    const before = asked.from > 0 ? (page.shown?.items ?? []) : []
    const items = [...before, ...told.rows.items]
    return { ...now, says: asked.query, shown: { ...told.rows, items } }
  }
  return page
}

const isElsewhereNow = ({ why }: Failed) => why === "gone" || why === "another_now"

const again = (page: Page, failed: Failed | undefined): Page => {
  if (failed?.asked.about === "set_back" && !failed.asked.replaces)
    return setBack(page, failed.asked.copy, false)
  if (failed && (failed.asked.about === "find" || isElsewhereNow(failed)))
    return find(page)
  if (failed?.why === "no_table" && page.open) return openOne(page, page.open)
  if (failed?.asked.about === "rows" && page.tables)
    return read(page, failed.asked.query, failed.asked.from)
  if (page.open === undefined) return find(page)
  if (!page.tables?.items.length) return openOne(page, page.open)
  return page.says ? read(page, page.says, 0) : page
}

export const newestTable = ({ waiting, says }: Page): TableQuery | undefined => {
  if (waiting?.about === "rows" && waiting.query.by === "table") return waiting.query
  return says?.by === "table" ? says : undefined
}

export function databasePage(page: Page, event: PageEvent): Page {
  if ("told" in event)
    return event.ask === page.waiting?.ask ? hears(page, page.waiting, event) : page
  if (page.waiting?.about === "set_back" && event.did !== "type") return page
  const fresh: Page = without(page, "failed")
  switch (event.did) {
    case "look":
      return find(fresh)
    case "turn_ended":
      return page.waiting === undefined && !page.tables?.items.length ? find(fresh) : page
    case "pick_database":
      return event.database.isHere
        ? openOne(without(fresh, "typed"), event.database)
        : page
    case "pick_missing":
      return {
        ...kept(without(fresh, "typed")),
        asks: page.asks,
        lacks: event.copy,
      }
    case "set_back":
      return event.copy.canSetBack ? setBack(page, event.copy, true) : page
    case "make_missing":
      return event.copy.canSetBack ? setBack(page, event.copy, false) : page
    case "ask":
      if (page.tables === undefined) return page
      return read(
        event.query.by === "table" ? without(fresh, "typed") : fresh,
        event.query,
        0,
      )
    case "more":
      return page.waiting === undefined && page.shown && goesOn(page.shown) && page.says
        ? read(fresh, page.says, page.shown.items.length)
        : page
    case "again":
      return page.waiting === undefined ? again(fresh, page.failed) : page
    case "type":
      return { ...page, typed: event.sql }
  }
}
