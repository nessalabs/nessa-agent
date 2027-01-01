// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { changeFeatures } from "../../../app-mode"
import { sampleDatabases } from "../../../databases/adapters/sample-databases"
import { DatabasesProvider } from "../../../databases/ui/databases-context"
import { sampleRequests } from "../../../requests/adapters/sample-requests"
import { RequestsProvider } from "../../../requests/ui/requests-context"
import type { ServicesSource } from "../../../services/application/ports"
import type { FoundServers } from "../../../services/model/found-server"
import { sampleFoundServers, sampleServices } from "../../../services/testing"
import { ServicesContext } from "../../../services/ui/services-context"
import { sampleTools } from "../../../tools/adapters/sample-tools"
import type { ToolsSource } from "../../../tools/application/ports"
import { toolChoices } from "../../../tools/application/tool-choices"
import { ToolsContext } from "../../../tools/ui/tools-context"
import {
  followWorkspace,
  loadWorkspace,
  openSession,
} from "../../adapters/store/commands"
import type { Companion } from "../../model/companion"
import { emptyTranscript, type TranscriptLease } from "../../model/transcript"
import { fakeSource, settle, summary, testStore } from "../../testing"
import { ComposerCompanions } from "./composer-companions"

let root: Root
let place: HTMLElement

beforeEach(() => {
  vi.stubGlobal("IS_REACT_ACT_ENVIRONMENT", true)
  place = document.body.appendChild(document.createElement("div"))
  root = createRoot(place)
})

afterEach(async () => {
  await act(async () => root.unmount())
  changeFeatures({ kind: "mode", mode: "simple" })
  document.body.replaceChildren()
  vi.unstubAllGlobals()
})

const tools = (source: ToolsSource) => toolChoices(source, () => () => {})

type Has = "database" | "requests" | "server" | "found" | "nothing"

const sampleHas = (has: Has) =>
  sampleServices(
    has === "server" ? undefined : [],
    undefined,
    has === "found" ? { a: sampleFoundServers } : undefined,
  )

interface Beside {
  lease?: TranscriptLease
  services?: ServicesSource
  companions?: readonly Companion[]
  ways?: ToolsSource
}

async function shown(
  has: Has,
  {
    lease,
    services = sampleHas(has),
    companions = [],
    ways = sampleTools(),
  }: Beside = {},
) {
  const source = fakeSource()
  const store = testStore(source)
  await store.dispatch(loadWorkspace())
  store.dispatch(followWorkspace())
  await settle()
  await store.dispatch(openSession({ sessionId: "a" }))
  source.emit({
    kind: "transcript",
    transcript: {
      ...emptyTranscript("a"),
      companions,
      revision: 100,
      ...(lease ? { lease } : {}),
    },
  })
  await settle()
  const databases = sampleDatabases(has === "database" ? undefined : [])
  const requests = sampleRequests(has === "requests" ? undefined : [])
  const choices = tools(ways)
  const asks = [
    vi.spyOn(databases, "ask"),
    vi.spyOn(requests, "find"),
    vi.spyOn(services, "find"),
  ]
  await act(async () => {
    root.render(
      <Provider store={store}>
        <ToolsContext value={choices}>
          <ServicesContext value={services}>
            <DatabasesProvider value={databases}>
              <RequestsProvider value={requests}>
                <ComposerCompanions sessionId="a" />
              </RequestsProvider>
            </DatabasesProvider>
          </ServicesContext>
        </ToolsContext>
      </Provider>,
    )
    await settle()
  })
  return {
    source,
    choices,
    hasAsked: () => asks.some((ask) => ask.mock.calls.length > 0),
  }
}

const button = () => place.querySelector("[data-companion]")

const simpleHasNone = async (has: Has, key: string) => {
  const { hasAsked } = await shown(has)
  expect(button()).toBeNull()
  expect(hasAsked()).toBe(false)
  await act(async () => {
    changeFeatures({ kind: "mode", mode: "advanced" })
    await settle()
  })
  await vi.waitFor(() => expect(button()?.getAttribute("data-companion")).toBe(`/${key}`))
  await act(async () => changeFeatures({ kind: "mode", mode: "simple" }))
  expect(button()).toBeNull()
}

const elsewhereHasNone = async (has: Exclude<Has, "server">) => {
  changeFeatures({ kind: "mode", mode: "advanced" })
  const { hasAsked } = await shown(has, { lease: { state: "live", environment: "ssh" } })
  expect(button()).toBeNull()
  expect(hasAsked()).toBe(false)
}

it("[DATABASE-009|test|not-in-simple][PROJTOOLS-003|test|simple-mode-has-none][PROJTOOLS-003|test|when-it-helps] has the button in Advanced mode, and asks nothing in Simple mode", () =>
  simpleHasNone("database", "database"))

it("[DATABASE-009|test|only-own-chats-here] has none, and asks nothing, for a chat that works on another machine", () =>
  elsewhereHasNone("database"))

it("[APITEST-009|test|not-in-simple] has API in Advanced mode, and asks nothing in Simple mode", () =>
  simpleHasNone("requests", "requests"))

it("[APITEST-009|test|only-own-chats-here] has no API, and asks nothing, for a chat that works on another machine", () =>
  elsewhereHasNone("requests"))

it("[APITEST-009|test|service-that-answers] has API when only a server answers", () =>
  simpleHasNone("server", "requests"))

const advanced = () => changeFeatures({ kind: "mode", mode: "advanced" })

it("[PROJTOOLS-003|test|always-with-nothing] has the button of a tool that is Always when there is nothing yet", async () => {
  advanced()
  const ways = sampleTools({}, { services: "always" })
  const { hasAsked } = await shown("nothing", { ways })
  expect(button()?.getAttribute("data-companion")).toBe("/services")
  expect(hasAsked()).toBe(true)
})

it("[PROJTOOLS-003|test|off-is-never-looked-for] has no button and asks nothing for tools that are Off", async () => {
  advanced()
  const ways = sampleTools({}, { services: "off", database: "off", api: "off" })
  const { hasAsked } = await shown("found", { ways })
  expect(button()).toBeNull()
  expect(hasAsked()).toBe(false)
})

it("[PROJTOOLS-003|test|not-where-it-cannot-work] has no button of an Always tool in a chat that works elsewhere", async () => {
  advanced()
  const ways = { services: "always", database: "always", api: "always" } as const
  const elsewhere = { state: "live", environment: "ssh" } as const
  const { hasAsked } = await shown("found", {
    lease: elsewhere,
    ways: sampleTools({}, ways),
  })
  expect(button()).toBeNull()
  expect(hasAsked()).toBe(false)
})

it("[PROJTOOLS-003|test|not-read-yet] has no button and asks nothing while the choice can't be read", async () => {
  advanced()
  const ways = { ...sampleTools(), read: () => Promise.reject(new Error("unread")) }
  const { hasAsked } = await shown("found", { ways })
  expect(button()).toBeNull()
  expect(hasAsked()).toBe(false)
})

it("[FOUNDSERVER-010|test|found-only] [FOUNDSERVER-010|test|not-in-simple] has Services when only a server was found, and looks for none in Simple mode", () =>
  simpleHasNone("found", "services"))

it("[FOUNDSERVER-010|test|only-own-chats-here] looks for no server for a chat that works on another machine", () =>
  elsewhereHasNone("found"))

it("[FOUNDSERVER-010|test|made-during-the-chat] has Services when a turn ends and a server runs", async () => {
  changeFeatures({ kind: "mode", mode: "advanced" })
  const found: Record<string, FoundServers> = {}
  const turn = (status: "running" | "idle", revision: number) =>
    summary("a", "desktop", revision, status, { revision })
  const services = sampleServices([], undefined, found)
  const { source } = await shown("found", { services })
  expect(button()).toBeNull()
  found.a = sampleFoundServers
  await act(async () => {
    source.emit({ kind: "session", session: turn("running", 2) })
    await settle()
  })
  expect(button()).toBeNull()
  await act(async () => {
    source.emit({ kind: "session", session: turn("idle", 3) })
    await settle()
  })
  await vi.waitFor(() =>
    expect(button()?.getAttribute("data-companion")).toBe("/services"),
  )
})

it("[SERVICES-010|test|not-in-simple] has a chat's own services in Advanced mode, and not in Simple mode or when they are Off", async () => {
  const own = { appId: null, view: "services", title: "Services", status: "1 running" }
  const ways = sampleTools()
  const { choices } = await shown("nothing", { companions: [own], ways })
  expect(button()).toBeNull()
  await act(async () => {
    changeFeatures({ kind: "mode", mode: "advanced" })
    await settle()
  })
  await vi.waitFor(() =>
    expect(button()?.getAttribute("data-companion")).toBe("/services"),
  )
  await act(async () => {
    await choices.at("local", undefined).choose("services", "off")
    await settle()
  })
  await vi.waitFor(() => expect(button()).toBeNull())
})

it("has one Services button for a chat with its own and with others in its folder", async () => {
  changeFeatures({ kind: "mode", mode: "advanced" })
  const own = { appId: null, view: "services", title: "Services", status: "1 running" }
  const { hasAsked } = await shown("found", { companions: [own] })
  expect(button()?.getAttribute("aria-label")).toBe("Open Services, 1 running")
  expect(hasAsked()).toBe(true)
  expect(place.querySelector("[data-companions]")).toBeNull()
})
