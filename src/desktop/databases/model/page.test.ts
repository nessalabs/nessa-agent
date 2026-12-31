import { expect, it } from "vitest"
import {
  checkReachable,
  type CheckReachableResult,
  type Invariant,
} from "../../model/check-reachable"
import {
  wholeTable,
  type Database,
  type DatabaseCopy,
  type FoundHere,
  type Query,
  type Rows,
  type Table,
} from "./database"
import {
  databasePage,
  newPage,
  type Did,
  type Page,
  type Question,
  type Told,
} from "./page"

const shop: Database = {
  source: ".env#DATABASE_URL",
  engine: "postgres",
  name: "shop",
  host: "localhost",
  port: 5432,
  isHere: true,
}
const moved: Database = { ...shop, port: 5433 }
const file: Database = {
  source: "dev.db",
  engine: "sqlite",
  name: "dev.db",
  isHere: true,
}
const away: Database = {
  ...shop,
  source: ".env#LIVE",
  host: "db.example.com",
  isHere: false,
}
const mine: DatabaseCopy = { path: "dev.db", source: "dev.db", canSetBack: true }
const lost: DatabaseCopy = {
  path: "lost.db",
  source: "lost.db",
  missing: "in_use",
  canSetBack: true,
}
const found: Database = { ...file, source: "lost.db", name: "lost.db" }

const orders: Table = { schema: "public", name: "orders" }
const items: Table = { schema: "public", name: "items" }
const all = <One>(...these: readonly One[]) => ({ items: these, hasMore: false })
const paid: Query = {
  by: "table",
  table: orders,
  filters: [{ column: "status", test: "is", value: "paid" }],
}
const typed: Query = { by: "sql", sql: "select 1" }

const mark = (database: Database, query: Query, at: number) =>
  JSON.stringify([database.source, database.port, query, at])
const rowsFor = (question: Question, hasMore: boolean): Rows => ({
  columns: [{ name: "id", isKey: true }],
  items:
    question.about === "rows"
      ? [[{ text: mark(question.database, question.query, question.from) }]]
      : [],
  hasMore,
  canGoOn: hasMore,
  sql: "",
})

interface World {
  readonly page: Page
  readonly late: readonly Question[]
  readonly lost: boolean
  readonly unasked: boolean
  readonly silenced: boolean
}
type Step = { readonly do: Did } | { readonly to: Question; readonly told: Told }
type Rule = typeof databasePage

interface Asked {
  readonly dids: readonly Did[]
  readonly found: readonly FoundHere[]
  readonly refusals: readonly Told[]
}

const dids: readonly Did[] = [
  { did: "look" },
  { did: "turn_ended" },
  { did: "again" },
  { did: "more" },
  { did: "type", sql: "select 1" },
  ...[shop, file, away].map((database): Did => ({ did: "pick_database", database })),
  ...[wholeTable(items), paid, typed].map((query): Did => ({
    did: "ask",
    query,
  })),
]
const refusals = (["another_now", "gone", "no_table", "query"] as const).map(
  (why): Told => ({ told: "refused", why }),
)

const whole: Asked = {
  dids,
  found: [[shop, file, away], [moved, file], [away], []].map((one) => all(...one)),
  refusals,
}
const withCopies: Asked = {
  dids: [
    { did: "look" },
    { did: "turn_ended" },
    { did: "again" },
    { did: "type", sql: "select 1" },
    { did: "pick_database", database: file },
    { did: "ask", query: paid },
    { did: "pick_missing", copy: lost },
    { did: "set_back", copy: mine },
    { did: "make_missing", copy: lost },
  ],
  found: [[file], [file, found], []].map((one) => ({
    ...all(...one),
    copies: all(mine, lost),
  })),
  refusals: refusals.slice(1, 2),
}

const answers = (
  question: Question,
  { found, refusals }: Asked = whole,
): readonly Told[] => {
  if (question.about === "find")
    return [
      ...found.map((databases): Told => ({ told: "found", databases })),
      { told: "refused", why: "unanswered" },
    ]
  if (question.about === "set_back")
    return [
      { told: "set_back" },
      { told: "refused", why: "in_use" },
      ...(question.replaces ? [] : [{ told: "refused", why: "there_now" } as const]),
    ]
  if (question.about === "tables")
    return [
      { told: "tables", tables: all(orders, items) },
      { told: "tables", tables: all() },
      ...refusals,
    ]
  return [
    { told: "rows", rows: rowsFor(question, question.from < 1) },
    { told: "rows", rows: rowsFor(question, false) },
    ...refusals,
  ]
}

const wellAnswered = (question: Question, now: readonly Database[]): Told => {
  if (question.about === "find") return { told: "found", databases: all(...now) }
  if (question.about === "set_back") return { told: "set_back" }
  const { source, port } = question.database
  const isNow = now.some((one) => one.source === source && one.port === port)
  if (!isNow) return { told: "refused", why: "another_now" }
  return question.about === "tables"
    ? { told: "tables", tables: all(orders, items) }
    : { told: "rows", rows: rowsFor(question, false) }
}

const getsThere = (
  rule: Rule,
  page: Page,
  now: readonly Database[],
  steps = 12,
): boolean => {
  if (page.waiting === undefined && page.shown && !page.failed) return true
  if (steps === 0) return false
  const next =
    page.waiting === undefined
      ? rule(page, { did: "again" })
      : rule(page, {
          ...wellAnswered(page.waiting, now),
          ask: page.waiting.ask,
        })
  return getsThere(rule, next, now, steps - 1)
}

const isAnotherNow = ({ why }: { why: string }) =>
  ["gone", "another_now", "no_table"].includes(why)
const same = (a: Question | undefined, b: Question) =>
  JSON.stringify({ ...a, ask: 0 }) === JSON.stringify({ ...b, ask: 0 })

const never = (): never => {
  throw new Error("nothing is asked")
}
const steps =
  (asked: Asked) =>
  ({ page, late }: World): readonly Step[] => [
    ...asked.dids.map((did): Step => ({ do: did })),
    ...(page.waiting ? answers(page.waiting, asked) : []).map((told): Step => ({
      to: page.waiting ?? never(),
      told,
    })),
    ...late.flatMap((to) =>
      answers(to, asked)
        .filter(({ told }, at, all) => all.findIndex((one) => one.told === told) === at)
        .map((told): Step => ({ to, told })),
    ),
  ]

const played =
  (rule: Rule) =>
  ({ page, late }: World, step: Step): World => {
    const next =
      "do" in step ? rule(page, step.do) : rule(page, { ...step.told, ask: step.to.ask })
    const waited = page.waiting
    const isLate =
      waited && waited.ask !== next.waiting?.ask && !("to" in step && step.to === waited)
    return {
      page: next,
      late: [
        ...late.filter((one) => !("to" in step && step.to === one)),
        ...(isLate ? [waited] : []),
      ].slice(-1),
      lost: "to" in step && page.typed !== next.typed,
      unasked:
        next.waiting !== waited &&
        next.waiting?.about === "set_back" &&
        next.waiting.replaces &&
        !("do" in step && step.do.did === "set_back"),
      silenced:
        "to" in step &&
        step.told.told === "found" &&
        waited?.ask === step.to.ask &&
        page.failed?.asked.about === "set_back" &&
        next.failed !== page.failed,
    }
  }

const keyOf = ({ page, late, lost, unasked, silenced }: World) =>
  JSON.stringify([
    {
      ...page,
      asks: 0,
      databases: page.databases !== undefined,
      failed: page.failed && {
        why: page.failed.why,
        asked: { ...page.failed.asked, ask: 0 },
      },
      waiting: page.waiting && { ...page.waiting, ask: 0 },
    },
    late.map((one) => ({ ...one, ask: 0 })),
    lost,
    unasked,
    silenced,
  ])

const invariants = (rule: Rule): readonly Invariant<World, Step>[] => [
  {
    name: "rows-are-what-the-page-says",
    check: ({ page: { shown, says, open } }) =>
      shown === undefined ||
      (says !== undefined &&
        open !== undefined &&
        shown.items.every((row, at) => row[0]?.text === mark(open, says, at))),
  },
  { name: "typed-is-not-lost-to-an-answer", check: ({ lost }) => !lost },
  {
    name: "only-this-computer-is-opened",
    check: ({ page: { open, waiting } }) =>
      open?.host !== away.host &&
      (waiting === undefined ||
        waiting.about === "find" ||
        waiting.about === "set_back" ||
        waiting.database.host !== away.host),
  },
  {
    name: "shows-one-or-says-it-is-missing",
    check: ({ page: { open, shown, lacks } }) =>
      lacks === undefined || (open === undefined && shown === undefined),
  },
  {
    name: "waits-for-what-sets-back",
    check: ({ late }) => late.every(({ about }) => about !== "set_back"),
  },
  { name: "loses-nothing-unasked", check: ({ unasked }) => !unasked },
  { name: "says-why-it-was-refused", check: ({ silenced }) => !silenced },
  {
    name: "can-go-on",
    check: ({ page }) =>
      page.waiting !== undefined ||
      (getsThere(rule, page, [shop, file]) && getsThere(rule, page, [moved, file])),
  },
  {
    name: "again-asks-what-was-refused",
    check: ({ page }) =>
      page.waiting !== undefined ||
      page.failed === undefined ||
      isAnotherNow(page.failed) ||
      (page.failed.asked.about === "set_back" && page.failed.asked.replaces) ||
      same(rule(page, { did: "again" }).waiting, page.failed.asked),
  },
]

const explore = (rule: Rule, asked: Asked = whole): CheckReachableResult<World, Step> =>
  checkReachable<World, Step>({
    initial: { page: newPage, late: [], lost: false, unasked: false, silenced: false },
    actions: steps(asked),
    step: played(rule),
    key: keyOf,
    invariants: invariants(rule),
    maxStates: 200_000,
  })

it("[DATABASE-008|test|every-order] shows the rows the page says, in every order of picks and answers", () => {
  const seen = explore(databasePage)
  expect(seen.violation).toBeUndefined()
  expect(seen.truncated).toBe(false)
  expect(seen.visited).toBeGreaterThan(500)
}, 60_000)

it("[DATABASE-008|test|controls-that-break-it] is caught when a part of it is taken away", () => {
  const broken: Readonly<Record<string, Rule>> = {
    "rows-are-what-the-page-says": (page, event) =>
      databasePage(
        page,
        "told" in event && page.waiting ? { ...event, ask: page.waiting.ask } : event,
      ),
    "typed-is-not-lost-to-an-answer": (page, event) => {
      const { typed: _typed, ...next } = databasePage(page, event)
      return "told" in event ? next : databasePage(page, event)
    },
    "only-this-computer-is-opened": (page, event) =>
      databasePage(
        page,
        "did" in event && event.did === "pick_database"
          ? { ...event, database: { ...event.database, isHere: true } }
          : event,
      ),
    "can-go-on": (page, event) =>
      databasePage(
        page,
        "told" in event && event.told === "refused" && event.why === "another_now"
          ? { ...event, why: "unreachable" }
          : event,
      ),
    "again-asks-what-was-refused": (page, event) => {
      const { failed: _failed, ...forgets } = page
      const isAgain = "did" in event && event.did === "again"
      return databasePage(isAgain ? forgets : page, event)
    },
  }
  for (const [name, rule] of Object.entries(broken))
    expect(explore(rule).violation?.invariant, name).toBe(name)
}, 60_000)

it("[DATABASE-008|test|every-order] stops by itself, whatever is answered", () => {
  const longest = (page: Page, seen = 0): number =>
    page.waiting === undefined || seen > 12
      ? seen
      : Math.max(
          ...answers(page.waiting).map((told) =>
            longest(databasePage(page, { ...told, ask: page.asks }), seen + 1),
          ),
        )
  expect(longest(newPage)).toBeLessThanOrEqual(6)
})

it("[OWNDATA-008|test|what-has-no-copy] opens what is there before what is missing", () => {
  const env: DatabaseCopy = { path: ".env", missing: "address", canSetBack: false }
  const databases = { ...all(file), copies: all(env) }
  const page = databasePage(newPage, { told: "found", databases, ask: 1 })
  expect([page.open, page.lacks]).toEqual([file, undefined])
})

it("[OWNDATA-008|test|every-order] shows a copy or says it is missing, and waits until it is set back", () => {
  const seen = explore(databasePage, withCopies)
  expect(seen.violation).toBeUndefined()
  expect(seen.truncated).toBe(false)
  const broken: Readonly<Record<string, Rule>> = {
    "shows-one-or-says-it-is-missing": (page, event) => {
      const next = databasePage(page, event)
      const isPicked = "did" in event && event.did === "pick_missing"
      return isPicked && page.open ? { ...next, open: page.open } : next
    },
    "waits-for-what-sets-back": (page, event) => {
      const { waiting, ...rest } = page
      const isLook = "did" in event && event.did === "look"
      return databasePage(isLook && waiting?.about === "set_back" ? rest : page, event)
    },
    "says-why-it-was-refused": (page, event) => {
      const next = databasePage(page, event)
      const { failed, ...silent } = next
      return "told" in event && event.told === "found" && next.lacks && failed
        ? silent
        : next
    },
    "loses-nothing-unasked": (page, event) => {
      const asked = page.failed?.asked
      const isAgain = "did" in event && event.did === "again"
      return isAgain && !page.waiting && asked?.about === "set_back" && asked.replaces
        ? databasePage(page, { did: "set_back", copy: asked.copy })
        : databasePage(page, event)
    },
  }
  for (const [name, rule] of Object.entries(broken))
    expect(explore(rule, withCopies).violation?.invariant, name).toBe(name)
}, 60_000)
