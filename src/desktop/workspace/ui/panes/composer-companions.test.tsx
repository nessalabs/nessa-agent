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
import type { FoundServers } from "../../../services/model/found-server"
import { sampleFoundServers, sampleServices } from "../../../services/testing"
import { ServicesContext } from "../../../services/ui/services-context"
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

type Has = "database" | "requests" | "server" | "found"

const sampleHas = (has: Has) =>
  sampleServices(
    has === "server" ? undefined : [],
    undefined,
    has === "found" ? { a: sampleFoundServers } : undefined,
  )

async function shown(
  has: Has,
  lease?: TranscriptLease,
  services = sampleHas(has),
  companions: readonly Companion[] = [],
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
  const asks = [
    vi.spyOn(databases, "ask"),
    vi.spyOn(requests, "find"),
    vi.spyOn(services, "find"),
  ]
  await act(async () => {
    root.render(
      <Provider store={store}>
        <ServicesContext value={services}>
          <DatabasesProvider value={databases}>
            <RequestsProvider value={requests}>
              <ComposerCompanions sessionId="a" />
            </RequestsProvider>
          </DatabasesProvider>
        </ServicesContext>
      </Provider>,
    )
    await settle()
  })
  return { source, hasAsked: () => asks.some((ask) => ask.mock.calls.length > 0) }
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
  const { hasAsked } = await shown(has, { state: "live", environment: "ssh" })
  expect(button()).toBeNull()
  expect(hasAsked()).toBe(false)
}

it("[DATABASE-009|test|not-in-simple] has the button in Advanced mode, and asks nothing in Simple mode", () =>
  simpleHasNone("database", "database"))

it("[DATABASE-009|test|only-own-chats-here] has none, and asks nothing, for a chat that works on another machine", () =>
  elsewhereHasNone("database"))

it("[APITEST-009|test|not-in-simple] has API in Advanced mode, and asks nothing in Simple mode", () =>
  simpleHasNone("requests", "requests"))

it("[APITEST-009|test|only-own-chats-here] has no API, and asks nothing, for a chat that works on another machine", () =>
  elsewhereHasNone("requests"))

it("[APITEST-009|test|service-that-answers] has API when only a server answers", () =>
  simpleHasNone("server", "requests"))

it("[FOUNDSERVER-010|test|found-only] [FOUNDSERVER-010|test|not-in-simple] has Services when only a server was found, and looks for none in Simple mode", () =>
  simpleHasNone("found", "services"))

it("[FOUNDSERVER-010|test|only-own-chats-here] looks for no server for a chat that works on another machine", () =>
  elsewhereHasNone("found"))

it("[FOUNDSERVER-010|test|made-during-the-chat] has Services when a turn ends and a server runs", async () => {
  changeFeatures({ kind: "mode", mode: "advanced" })
  const found: Record<string, FoundServers> = {}
  const turn = (status: "running" | "idle", revision: number) =>
    summary("a", "nessa", revision, status, { revision })
  const { source } = await shown("found", undefined, sampleServices([], undefined, found))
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

it("has one Services button for a chat with its own and with others in its folder", async () => {
  changeFeatures({ kind: "mode", mode: "advanced" })
  const own = { appId: null, view: "services", title: "Services", status: "1 running" }
  const { hasAsked } = await shown("found", undefined, undefined, [own])
  expect(button()?.getAttribute("aria-label")).toBe("Open Services, 1 running")
  expect(hasAsked()).toBe(true)
  expect(place.querySelector("[data-companions]")).toBeNull()
})
