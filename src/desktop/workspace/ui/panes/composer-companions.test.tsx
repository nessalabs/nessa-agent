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
import { sampleServices } from "../../../services/testing"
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
import { emptyTranscript, type TranscriptLease } from "../../model/transcript"
import { fakeSource, settle, testStore } from "../../testing"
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

async function shown(
  has: "database" | "requests" | "server" | "nothing",
  lease?: TranscriptLease,
  ways: ToolsSource = sampleTools(),
) {
  const source = fakeSource()
  const store = testStore(source)
  await store.dispatch(loadWorkspace())
  store.dispatch(followWorkspace())
  await settle()
  await store.dispatch(openSession({ sessionId: "a" }))
  source.emit({
    kind: "transcript",
    transcript: { ...emptyTranscript("a"), revision: 100, ...(lease ? { lease } : {}) },
  })
  await settle()
  const databases = sampleDatabases(has === "database" ? undefined : [])
  const requests = sampleRequests(has === "requests" ? undefined : [])
  const asks = [vi.spyOn(databases, "ask"), vi.spyOn(requests, "find")]
  const services = has === "server" ? sampleServices() : undefined
  await act(async () => {
    root.render(
      <Provider store={store}>
        <ToolsContext value={tools(ways)}>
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
  return () => asks.some((ask) => ask.mock.calls.length > 0)
}

const button = () => place.querySelector("[data-companion]")

const simpleHasNone = async (has: "database" | "requests" | "server", key: string) => {
  const hasAsked = await shown(has)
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

const elsewhereHasNone = async (has: "database" | "requests") => {
  changeFeatures({ kind: "mode", mode: "advanced" })
  const hasAsked = await shown(has, { state: "live", environment: "ssh" })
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
  const hasAsked = await shown(
    "nothing",
    undefined,
    sampleTools({}, { services: "always" }),
  )
  expect(button()?.getAttribute("data-companion")).toBe("/services")
  expect(hasAsked()).toBe(true)
})

it("[PROJTOOLS-003|test|off-is-never-looked-for] has no button and asks nothing for tools that are Off", async () => {
  advanced()
  const off = sampleTools({}, { database: "off", api: "off" })
  const hasAsked = await shown("database", undefined, off)
  expect(button()).toBeNull()
  expect(hasAsked()).toBe(false)
})

it("[PROJTOOLS-003|test|not-where-it-cannot-work] has no button of an Always tool in a chat that works elsewhere", async () => {
  advanced()
  const ways = { services: "always", database: "always", api: "always" } as const
  const elsewhere = { state: "live", environment: "ssh" } as const
  const hasAsked = await shown("database", elsewhere, sampleTools({}, ways))
  expect(button()).toBeNull()
  expect(hasAsked()).toBe(false)
})

it("[PROJTOOLS-003|test|not-read-yet] has no button and asks nothing while the choice can't be read", async () => {
  advanced()
  const unread = { ...sampleTools(), read: () => Promise.reject(new Error("unread")) }
  const hasAsked = await shown("database", undefined, unread)
  expect(button()).toBeNull()
  expect(hasAsked()).toBe(false)
})
