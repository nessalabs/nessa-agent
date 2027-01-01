// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import {
  sampleDatabase,
  sampleDatabases,
  sampleTables,
  type SampleTable,
} from "../adapters/sample-databases"
import type { DatabasesSource } from "../application/ports"
import type { Turn } from "../../ui/use-chat-look"
import type { Question, Told } from "../model/page"
import { DatabaseView } from "./database-view"
import { copyOf, lackingIn, type Database } from "../model/database"
import { useDatabasePage } from "./use-database-page"

const orders = sampleTables[1] as SampleTable
const away = { ...sampleDatabase, source: ".env#LIVE", host: "db.x.com", isHere: false }

let root: Root
let place: HTMLElement

beforeEach(() => {
  vi.stubGlobal("IS_REACT_ACT_ENVIRONMENT", true)
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      unobserve() {}
      disconnect() {}
    },
  )
  place = document.body.appendChild(document.createElement("div"))
  root = createRoot(place)
})

afterEach(async () => {
  await act(async () => root.unmount())
  document.body.replaceChildren()
  vi.unstubAllGlobals()
})

function Page({ source, turn }: { source: DatabasesSource; turn: Turn }) {
  const { page, did } = useDatabasePage({ source, sessionId: "chat", turn })
  return <DatabaseView page={page} did={did} isWorking={turn === "working"} />
}

const show = (source: DatabasesSource, turn: Turn = 1) =>
  act(async () => root.render(<Page source={source} turn={turn} />))
const says = (words: string) =>
  vi.waitFor(() => expect(place.textContent).toContain(words))
const but = (about: Question["about"], told: Told): DatabasesSource => ({
  ask: async (chat, view, question) =>
    question.about === about ? told : sampleDatabases().ask(chat, view, question),
})
const button = (words: string) => {
  const found = [...place.querySelectorAll("button")].find(
    (each) => (each.getAttribute("aria-label") ?? each.textContent) === words,
  )
  if (!found) throw new Error(`no button ${words}`)
  return found
}
const press = (words: string) => act(async () => button(words).click())
const key = (name: string, at: Element | null = document.activeElement) =>
  act(async () => {
    at?.dispatchEvent(new KeyboardEvent("keydown", { key: name, bubbles: true }))
  })
const type = (field: HTMLInputElement | HTMLTextAreaElement, value: string) =>
  act(async () => {
    const proto = Object.getPrototypeOf(field) as object
    Object.getOwnPropertyDescriptor(proto, "value")?.set?.call(field, value)
    field.dispatchEvent(new Event("input", { bubbles: true }))
  })
const field = (label: string) =>
  place.querySelector<HTMLInputElement | HTMLTextAreaElement>(
    `:is(input, textarea)[aria-label="${label}"]`,
  ) as HTMLInputElement | HTMLTextAreaElement
const rows = () => place.querySelectorAll("tbody tr")

it("[DATABASE-009|test|each-state] says what it looks at, or why it shows nothing", async () => {
  const refused = (why: "unreachable" | "unanswered") =>
    ({ told: "refused", why }) as const
  const states: readonly (readonly [DatabasesSource, string])[] = [
    [{ ask: () => new Promise(() => {}) }, "Looking"],
    [sampleDatabases([]), "No database"],
    [sampleDatabases([away]), "shop is on another computer"],
    [but("find", refused("unanswered")), "Can’t look for databases"],
    [but("tables", refused("unreachable")), "Can’t open shop"],
    [sampleDatabases([sampleDatabase], []), "No tables"],
    [sampleDatabases([sampleDatabase], [{ ...orders, rows: [] }]), "No rows"],
    [
      but("rows", { told: "refused", why: "query", message: "no such column" }),
      "no such column",
    ],
    [sampleDatabases([sampleDatabase], [orders]), "200 rows, and there are more"],
  ]
  for (const [source, words] of states) {
    await show(source)
    await says(words)
    await act(async () => root.unmount())
    root = createRoot(place)
  }
})

it("[DATABASE-009|test|each-state] says that a value is longer than shown", async () => {
  const long = but("rows", {
    told: "rows",
    rows: {
      columns: [{ name: "note", kind: "text", isKey: false }],
      items: [[{ text: "abc", isCut: true }]],
      hasMore: false,
      canGoOn: false,
      sql: "SELECT",
    },
  })
  await show(long)
  await says("abc…")
  await act(async () => (rows()[0] as HTMLElement).click())
  await says("There is more than shown here.")
})

it("[DATABASE-009|test|by-keyboard] goes along the rows, opens one and follows its link", async () => {
  await show(sampleDatabases([sampleDatabase], [orders, sampleTables[0] as SampleTable]))
  await says("1001")
  ;(rows()[0] as HTMLElement).focus()
  await key("ArrowDown")
  expect(document.activeElement).toBe(rows()[1])
  await key("End")
  expect(document.activeElement).toBe(rows()[199])
  await key("Home")
  await key("Enter")
  const panel = place.querySelector("aside")
  expect(panel?.textContent).toContain("1001")
  expect(panel?.contains(document.activeElement)).toBe(true)
  await key("Escape")
  expect(place.querySelector("aside")).toBeNull()
  expect(document.activeElement).toBe(rows()[0])
  await key("Enter")
  const link = place.querySelector<HTMLElement>("aside .database-follow")
  expect(link?.tabIndex).toBe(0)
  await act(async () => link?.click())
  await says("id is 1")
  expect(rows()).toHaveLength(1)
  expect(place.textContent).toContain("Maya Chen")
})

it("[DATABASE-009|test|by-keyboard] orders, filters and shows more", async () => {
  await show(sampleDatabases([sampleDatabase], [orders]))
  await says("200 rows")
  await press("Show more")
  await says("260 rows")
  await press("total_cents")
  await says("200 rows")
  expect(place.querySelector("th[aria-sort=ascending]")?.textContent).toBe("total_cents")
  await press("Filter")
  await type(field("Value"), "1001")
  await act(async () => button("Filter").closest("form")?.requestSubmit())
  await says("id contains 1001")
  expect(rows()).toHaveLength(1)
  expect(field("Value")).toBeNull()
  await press("Remove id contains 1001")
  await says("200 rows")
})

it("[DATABASE-009|test|by-keyboard] closes a menu of the filter and keeps the filter", async () => {
  await show(sampleDatabases([sampleDatabase], [orders]))
  await says("200 rows")
  await press("Filter")
  await type(field("Value"), "1001")
  button("Column: id").focus()
  await key("Enter")
  await vi.waitFor(() => expect(document.querySelector("[role=menu]")).not.toBeNull())
  await key("Escape", document.querySelector("[role=menu]"))
  await vi.waitFor(() => expect(document.querySelector("[role=menu]")).toBeNull())
  expect(field("Value").value).toBe("1001")
  await key("Escape", field("Value"))
  expect(field("Value")).toBeNull()
})

it("[DATABASE-009|test|each-state] adds a change to the one still being read", async () => {
  const asked: Question[] = []
  const rest = sampleDatabases([sampleDatabase], [orders])
  let isSlow = false
  const source: DatabasesSource = {
    ask: (chat, view, question) => {
      asked.push(question)
      return isSlow ? new Promise(() => {}) : rest.ask(chat, view, question)
    },
  }
  await show(source)
  await says("200 rows")
  isSlow = true
  await press("total_cents")
  await press("Filter")
  await type(field("Value"), "7")
  await act(async () => field("Value").closest("form")?.requestSubmit())
  expect(asked.at(-1)).toMatchObject({
    query: {
      filters: [{ column: "id", test: "contains", value: "7" }],
      order: { column: "total_cents", isDown: false },
    },
  })
})

it("[DATABASE-009|test|each-state] orders the table again while SQL is still running", async () => {
  const asked: Question[] = []
  const rest = sampleDatabases([sampleDatabase], [orders])
  const source: DatabasesSource = {
    ask: (chat, view, question) => {
      asked.push(question)
      return question.about === "rows" && question.query.by === "sql"
        ? new Promise(() => {})
        : rest.ask(chat, view, question)
    },
  }
  await show(source)
  await says("200 rows")
  await press("SQL")
  await type(field("SQL"), " ; ")
  expect(button("Run").disabled).toBe(true)
  await type(field("SQL"), "select 1")
  await press("Run")
  await press("total_cents")
  expect(asked.at(-1)).toMatchObject({
    query: { by: "table", order: { column: "total_cents", isDown: false } },
  })
})

it("[DATABASE-009|test|each-state] says there is none when the only one went away", async () => {
  let isThere = true
  const source: DatabasesSource = {
    ask: async (chat, view, question) => {
      if (question.about !== "tables")
        return sampleDatabases(isThere ? [sampleDatabase] : []).ask(chat, view, question)
      isThere = false
      return { told: "refused", why: "gone" }
    },
  }
  await show(source)
  await says("No database")
})

it("[DATABASE-009|test|by-keyboard] keeps typed SQL when it is refused", async () => {
  await show(sampleDatabases([sampleDatabase], [orders]))
  await says("200 rows")
  await press("SQL")
  await type(field("SQL"), "delete from orders")
  await act(async () => {
    field("SQL").dispatchEvent(
      new KeyboardEvent("keydown", { key: "Enter", metaKey: true, bubbles: true }),
    )
  })
  await says("cannot execute this in a read-only transaction")
  expect(field("SQL").value).toBe("delete from orders")
  expect(rows()).toHaveLength(200)
})

it("[DATABASE-009|test|made-during-the-chat] looks again when the agent’s turn ends", async () => {
  let isMade = false
  const source: DatabasesSource = {
    ask: (chat, view, question) =>
      sampleDatabases(isMade ? [sampleDatabase] : []).ask(chat, view, question),
  }
  await show(source, "working")
  await says("No database")
  isMade = true
  await show(source, 2)
  await says("Maya Chen")
})

const file = { source: "dev.db", engine: "sqlite", name: "dev.db", isHere: true } as const
const own = { path: "dev.db", source: "dev.db", canSetBack: true } as const
const used = {
  path: "app/dev.db",
  source: "app/dev.db",
  missing: "in_use",
  canSetBack: true,
} as const
const big = {
  path: "data/big.db",
  source: "data/big.db",
  missing: "too_large",
  canSetBack: false,
} as const
const inDialog = (words: string) =>
  act(async () => {
    const all = [...document.querySelectorAll<HTMLElement>("[role=dialog] button")]
    const one = all.find((each) => each.textContent === words)
    if (!one) throw new Error(`no ${words} in the dialog`)
    one.click()
  })
const recorded = (source: DatabasesSource) => {
  const asked: Question[] = []
  const ask: DatabasesSource["ask"] = (chat, view, question) => {
    asked.push(question)
    return source.ask(chat, view, question)
  }
  const back = () => asked.filter(({ about }) => about === "set_back")
  return { source: { ask }, back }
}

it("[OWNDATA-008|test|asked-before-it-goes-back] sets the chat’s copy back once the person agrees", async () => {
  const { source, back } = recorded(sampleDatabases([file], [orders], [own]))
  await show(source)
  await says("This chat’s own copy")
  await press("Set back…")
  expect(document.querySelector("[role=dialog]")?.textContent).toContain("is lost")
  await inDialog("Cancel")
  expect(document.querySelector("[role=dialog]")).toBeNull()
  expect(back()).toHaveLength(0)
  await press("Set back…")
  await inDialog("Set back")
  expect(back()).toMatchObject([{ copy: { path: "dev.db" }, replaces: true }])
  await says("200 rows")
})

it("[OWNDATA-008|test|asked-before-it-goes-back] can go back when nothing in it can be read", async () => {
  const { source, back } = recorded({
    ask: async (chat, view, question) =>
      question.about === "rows" && back().length === 0
        ? { told: "refused", why: "query" }
        : sampleDatabases([file], [orders], [own]).ask(chat, view, question),
  })
  await show(source)
  await says("The database refused this query.")
  await press("Set back…")
  await inDialog("Set back")
  await says("200 rows")
})

it("[OWNDATA-008|test|not-while-the-chat-works] waits for the turn, and says why it was refused", async () => {
  const locked = { told: "refused", why: "in_use" } as const
  const rest = sampleDatabases([file], [orders], [own])
  const source: DatabasesSource = {
    ask: async (chat, view, question) =>
      question.about === "set_back" ? locked : rest.ask(chat, view, question),
  }
  await show(source, "working")
  await says("200 rows")
  expect(button("Set back…").disabled).toBe(true)
  await show(source, 2)
  await press("Set back…")
  await inDialog("Set back")
  await says("Another program is using it, or didn’t close it properly.")
  await says("200 rows")
  const labels = [...document.querySelectorAll("button")].map((one) => one.textContent)
  expect(labels).not.toContain("Try again")
})

it("[OWNDATA-008|test|what-has-no-copy] says what has no copy and why, and tries again", async () => {
  await show(sampleDatabases([], [orders], [used]))
  await says("No copy of dev.db")
  await says("Another program was using it.")
  await press("Try again")
  await says("200 rows")
  await act(async () => root.unmount())
  root = createRoot(place)

  await show(sampleDatabases([file], [orders], [own, big]))
  await says("200 rows")
  button("Database: dev.db").focus()
  await key("Enter")
  await vi.waitFor(() => expect(document.querySelector("[role=menu]")).not.toBeNull())
  const items = [...document.querySelectorAll<HTMLElement>("[role=menuitemradio]")]
  const missing = items.find((each) => each.textContent?.includes("data/big.db"))
  await key("Enter", missing ?? null)
  await says("No copy of big.db")
  await says("It is larger than 1 GB.")
  expect(button("Look again")).toBeTruthy()
})

it("[OWNDATA-008|test|made-by-the-chat-meanwhile] shows what the chat has made there itself", async () => {
  const lost = { ...own, missing: "in_use" } as const
  const before = sampleDatabases([], [orders], [lost])
  const after = sampleDatabases([file], [orders], [lost])
  let isThere = false
  const { source, back } = recorded({
    ask: async (chat, view, question) => {
      if (question.about !== "set_back")
        return (isThere ? after : before).ask(chat, view, question)
      isThere = true
      return { told: "refused", why: "there_now" }
    },
  })
  await show(source)
  await press("Try again")
  await says("The chat has made this database itself by now.")
  await says("200 rows")
  expect(back()).toMatchObject([{ replaces: false }])
})

it("[OWNDATA-008|test|what-has-no-copy] offers a copy whose file is gone", async () => {
  const { source, back } = recorded(sampleDatabases([], [orders], [own]))
  await show(source)
  await says("No copy of dev.db")
  await says("It isn’t there any more.")
  await press("Try again")
  await says("200 rows")
  expect(back()).toMatchObject([{ replaces: false }])
})

it("[OWNDATA-008|test|what-has-no-copy] says why it failed this time", async () => {
  const lost = { ...own, missing: "too_slow" } as const
  const rest = sampleDatabases([], [orders], [lost])
  await show({
    ask: async (chat, view, question) =>
      question.about === "set_back"
        ? { told: "refused", why: "no_room" }
        : rest.ask(chat, view, question),
  })
  await says("Copying it took too long.")
  await press("Try again")
  await says("The disk is full.")
})

it("[OWNDATA-008|test|what-has-no-copy] leaves out a copy it can’t look at", () => {
  const { source: _source, ...elsewhere } = own
  const copies = { items: [elsewhere, own], hasMore: false }
  expect(lackingIn({ items: [], hasMore: false, copies })).toEqual([own])
  expect(lackingIn({ items: [], hasMore: true, copies })).toEqual([])
})

const onServer: Database = {
  source: ".env#DATABASE_URL",
  engine: "postgres",
  name: "shop_nessa_kqzvtwpdxa",
  host: "localhost",
  port: 5433,
  isHere: true,
}
const ownOnServer = {
  path: "localhost:5433/shop",
  name: onServer.name,
  canSetBack: false,
} as const
const elsewhere: Database = { ...onServer, name: "stock", host: "db.shop", isHere: false }
const shared = {
  path: "db.shop:5432/stock",
  missing: "shared",
  canSetBack: false,
} as const

it("[SERVERDATA-007|test|own-on-the-page] names the project’s database and says whose it is", async () => {
  await show(sampleDatabases([onServer], [orders], [ownOnServer]))
  await says("200 rows")
  await says("This chat’s own copy")
  expect(document.querySelector(".database-name")?.textContent).toBe("shop")
  expect(document.querySelector(`[title="${onServer.name}"]`)).toBeTruthy()
})

it("[SERVERDATA-007|test|another-server-is-not-it] says a database of another port is shared", async () => {
  const other = { ...onServer, port: 5432 }
  await show(sampleDatabases([other], [orders], [ownOnServer]))
  await says("Shared by the project’s chats")
})

it("[SERVERDATA-007|test|two-servers-on-one-port-there] tells the copy of one server from the other’s", async () => {
  const onOther = { ...onServer, source: ".env#B", host: "127.0.0.2" }
  const lost = {
    ...ownOnServer,
    path: ownOnServer.path.replace("localhost", "127.0.0.2"),
    missing: "server_off",
  } as const
  const both = sampleDatabases([onServer, onOther], [orders], [lost, ownOnServer])
  await show(both)
  await says("This chat’s own copy")
  const found = {
    items: [onServer, onOther],
    hasMore: false,
    copies: { items: [lost, ownOnServer], hasMore: false },
  }
  expect(copyOf(found, onServer)).toBe(ownOnServer)
  expect(copyOf(found, onOther)).toBe(lost)
  const oneServer = { ...onServer, host: "127.0.0.1" }
  expect(copyOf(found, oneServer)).toBe(ownOnServer)
})

it("[SERVERDATA-007|test|no-copy-on-the-page] opens no database that isn’t there", async () => {
  const lost = { ...ownOnServer, missing: "server_off" } as const
  await show(sampleDatabases([onServer], [orders], [lost]))
  await says("No copy of shop")
  await says("Its server didn’t answer.")
})

it("[SERVERDATA-007|test|made-by-the-chat-there] opens one the chat has made there itself", async () => {
  const lost = { ...ownOnServer, missing: "server_off" } as const
  const other = { path: "localhost:5433/a", name: "a_nessa_kqzvtwpdxa" } as const
  const first = { ...lost, ...other }
  const all = sampleDatabases([onServer], [orders], [first, lost])
  let isMade = false
  await show({
    ask: async (chat, view, question) =>
      question.about === "tables" && !isMade
        ? { told: "refused", why: "gone" }
        : all.ask(chat, view, question),
  })
  await says("No copy of a")
  button("Database: localhost:5433/a").focus()
  await key("Enter")
  await vi.waitFor(() => expect(document.querySelector("[role=menu]")).not.toBeNull())
  const items = [...document.querySelectorAll<HTMLElement>("[role=menuitemradio]")]
  await key("Enter", items.find((each) => each.textContent?.includes("shop")) ?? null)
  await says("No copy of shop")
  await press("Look again")
  await says("No copy of shop")
  isMade = true
  await press("Look again")
  await says("200 rows")
  expect(button("Database: shop")).toBeTruthy()
})

it("[SERVERDATA-007|test|a-shared-one-is-no-problem] keeps the page of a database elsewhere", async () => {
  await show(sampleDatabases([elsewhere], [orders], [shared]))
  await says("stock is on another computer")
})

it("[OWNDATA-008|test|says-when-more-are-missing] says so when not each copy is listed", async () => {
  const all = sampleDatabases([file], [orders], [own])
  await show({
    ask: async (chat, view, question) => {
      const told = await all.ask(chat, view, question)
      return told.told === "found"
        ? {
            ...told,
            databases: { ...told.databases, copies: { items: [own], hasMore: true } },
          }
        : told
    },
  })
  await says("200 rows")
  button("Database: dev.db").focus()
  await key("Enter")
  await vi.waitFor(() =>
    expect(document.querySelector("[role=menu]")?.textContent).toContain(
      "There are more",
    ),
  )
})
