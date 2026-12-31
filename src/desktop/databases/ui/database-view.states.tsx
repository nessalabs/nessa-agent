import type { Feature, PlayContext, State } from "@nessalabs/lightbox"
import {
  sampleDatabase,
  sampleDatabases,
  sampleTables,
  type SampleTable,
} from "../adapters/sample-databases"
import type { DatabasesSource } from "../application/ports"
import type { Database, DatabaseRefusal } from "../model/database"
import type { Question, Told } from "../model/page"
import { DatabaseView } from "./database-view"
import { useDatabasePage } from "./use-database-page"

export default {
  title: "Shared/Database of a chat",
  about:
    "The tables and rows of a project’s database beside a chat, with filters, order and SQL that only reads.",
  widths: [1280, 700, 420],
} satisfies Feature

function Page({ source }: { source: DatabasesSource }) {
  const { page, did } = useDatabasePage({ source, sessionId: "chat", isWorking: false })
  return <DatabaseView page={page} did={did} isWorking={false} />
}

const from = (source: DatabasesSource): State => ({
  render: () => (
    <div
      style={{
        height: 720,
        display: "flex",
        flexDirection: "column",
        background: "var(--card)",
      }}
    >
      <div className="artifact-toolbar" style={{ height: 56, flex: "none" }}>
        <span className="artifact-toolbar-title">Database</span>
      </div>
      <Page source={source} />
    </div>
  ),
})

const but = (
  about: Question["about"],
  told: Told | Promise<never>,
  source = sampleDatabases(),
): State =>
  from({
    ask: async (chat, view, question) =>
      question.about === about ? told : source.ask(chat, view, question),
  })
const refused = (
  about: Question["about"],
  why: DatabaseRefusal,
  message?: string,
  source?: DatabasesSource,
) => but(about, { told: "refused", why, ...(message ? { message } : {}) }, source)

const away: Database = {
  source: ".env.production#DATABASE_URL",
  engine: "postgres",
  name: "shop",
  host: "db.northwind-storefront.example.com",
  port: 5432,
  isHere: false,
}
const file: Database = {
  source: "data/dev.sqlite3",
  engine: "sqlite",
  name: "dev.sqlite3",
  isHere: true,
}
const orders = sampleTables[1] as SampleTable
const rest = sampleTables.filter((each) => each !== orders)
const long: SampleTable = {
  table: { schema: "warehouse_reporting_archive", name: "winter_campaign_stock_levels" },
  columns: [
    { name: "id", kind: "uuid", isKey: true },
    { name: "second_warehouse_storage_location", kind: "jsonb", isKey: false },
    { name: "note", kind: "text", isKey: false },
  ],
  rows: [
    ["0b0c6f3e-52a6-4b3e-9a55-0f2b7f0f9a10", `{"rack":"${"A".repeat(120)}"}`, null],
    ["0b0c6f3e-52a6-4b3e-9a55-0f2b7f0f9a11", "{}", "Two\nlines"],
  ],
}

const pressing = (state: State, ...selectors: readonly string[]): State => ({
  ...state,
  play: async ({ find }: PlayContext) => {
    for (const selector of selectors) ((await find(selector)) as HTMLElement).click()
  },
})

export const FirstTable = from(sampleDatabases())
export const Orders = from(sampleDatabases([sampleDatabase], [orders, ...rest]))
export const RowOpen = pressing(
  from(sampleDatabases([sampleDatabase], [orders])),
  "tbody tr",
)
export const Filtering = pressing(
  from(sampleDatabases([sampleDatabase], [orders])),
  ".database-add-filter",
)
export const Sql = pressing(
  from(sampleDatabases([sampleDatabase], [orders])),
  ".database-shows-sql",
)
export const SeveralDatabases = from(sampleDatabases([sampleDatabase, file, away]))
export const LongNames = from(sampleDatabases([file], [long, orders]))
export const LongRow = pressing(LongNames, "tbody tr")
export const Looking = but("find", new Promise<never>(() => {}))
export const ReadingRows = but("rows", new Promise<never>(() => {}))
export const None = from(sampleDatabases([]))
export const OnlyElsewhere = from(sampleDatabases([away]))
export const NotFound = refused("find", "unanswered")
export const CannotOpen = refused("tables", "unreachable")
export const CannotOpenOneOfTwo = refused(
  "tables",
  "sign_in",
  undefined,
  sampleDatabases([sampleDatabase, file]),
)
export const NoTables = from(sampleDatabases([file], []))
export const NoRows = from(
  sampleDatabases([sampleDatabase], [{ ...orders, rows: [] }, ...rest]),
)
export const QueryRefused = refused("rows", "query", 'column "totl_cents" does not exist')
const slowMore = from({
  ask: async (chat, view, question) =>
    question.about === "rows" && question.from > 0
      ? { told: "refused", why: "too_slow" }
      : sampleDatabases([sampleDatabase], [orders, ...rest]).ask(chat, view, question),
})
const own = { path: file.source, source: file.source, canSetBack: true } as const
const big = { path: "data/history.db", missing: "too_large", canSetBack: false } as const
const used = { path: "data/dev.db", missing: "in_use", canSetBack: true } as const
const SET_BACK = ".database-set-back:not(:disabled)"
export const OwnCopy = from(sampleDatabases([file], [orders, ...rest], [own, big]))
export const SetBackAsked = pressing(OwnCopy, SET_BACK)
export const NoCopy = from(sampleDatabases([], sampleTables, [used]))
export const NoCopyOfOne = from(sampleDatabases([], sampleTables, [big, used]))
const onServer = {
  ...sampleDatabase,
  name: `${sampleDatabase.name}_nessa_kqzvtwpdxa`,
}
const ownOnServer = {
  path: `localhost:${sampleDatabase.port ?? 5432}/${sampleDatabase.name}`,
  name: onServer.name,
  canSetBack: false,
} as const
const shared = {
  path: `${away.host}:5432/${away.name}`,
  missing: "shared",
  canSetBack: false,
} as const
export const OwnCopyOnServer = from(
  sampleDatabases([onServer, away], [orders, ...rest], [ownOnServer, shared]),
)
export const NoCopyOnServer = from(
  sampleDatabases([onServer], sampleTables, [{ ...ownOnServer, missing: "not_allowed" }]),
)
const locked: Told = { told: "refused", why: "in_use" }
const setBackLocked = pressing(
  but("set_back", locked, sampleDatabases([file], [orders, ...rest], [own])),
  SET_BACK,
)
export const SetBackRefused: State = {
  ...setBackLocked,
  play: async (context: PlayContext) => {
    await setBackLocked.play?.(context)
    const confirm = () =>
      document.querySelector<HTMLElement>("[data-database-action=confirm]")
    for (let tries = 0; tries < 50 && !confirm(); tries++)
      await new Promise((resolve) => setTimeout(resolve, 20))
    const button = confirm()
    if (!button) throw new Error("the question never came")
    button.click()
  },
}
export const MoreRefused = pressing(slowMore, ".database-foot button")
