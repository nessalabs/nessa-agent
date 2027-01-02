// @vitest-environment jsdom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { Provider } from "react-redux"
import { expect, it, vi } from "vitest"
import type { KeptDoc, LiveDocs } from "../../live-docs"
import { makeDesktopStore } from "../../store"
import { inMemoryArtifacts } from "../../workspace/adapters/in-memory/in-memory-artifacts"
import { createQuestionFlights } from "../../workspace/application/question-flights"
import { loadWorkspace } from "../../workspace/adapters/store/commands"
import {
  selectAwayGateways,
  selectOpensChat,
} from "../../workspace/adapters/store/selectors"
import type { GatewaySnapshot } from "../../workspace/model/gateway-id"
import {
  fakeSource,
  keptFilter,
  roomyGrid,
  testStore,
  silentChatActs,
} from "../../workspace/testing"
import { everything } from "../model/library-ask"
import { rowsDrawn } from "../model/library-feed"
import { useLibraryFeed } from "./use-library-feed"

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

const kept: KeptDoc = {
  gatewayId: "home",
  artifactId: "trip",
  about: {
    name: "Trip.md",
    mediaType: "text/markdown",
    size: 1,
    version: 1,
    digest: "d",
    recordedAtMs: 1,
    openedAt: 2,
    publisher: "agent",
  },
}
const local = ["local"]
const both = ["local", "home"]
const home = ["home"]
const nowhere: readonly string[] = []

it("[DOCAWAY-005|test|answered-again] lists what is kept of a gateway only while it is away", async () => {
  const artifacts = inMemoryArtifacts({
    seeds: [],
    now: () => 0,
    digestOf: (id, version) => `${id}-${version}`,
  })
  const asked = vi.spyOn(artifacts, "library")
  const liveDocs = { kept: async () => [kept] } as Partial<LiveDocs> as LiveDocs
  const store = makeDesktopStore({
    workspace: fakeSource(),
    now: () => 0,
    newId: () => "id",
    measure: () => roomyGrid,
    overviewFilter: keptFilter(),
    questionFlights: createQuestionFlights(),
    chatActs: silentChatActs,
    artifacts,
    liveDocs,
  })
  const root = createRoot(document.createElement("div"))
  const drawn: string[][] = []
  function Feed({ on, away }: { on: readonly string[]; away: readonly string[] }) {
    const { feed } = useLibraryFeed(everything, on, away)
    drawn.push(rowsDrawn(feed).map(({ name }) => name))
    return null
  }
  const draw = (on: readonly string[], away: readonly string[]) =>
    act(async () =>
      root.render(
        <Provider store={store}>
          <Feed on={on} away={away} />
        </Provider>,
      ),
    )
  await draw(local, home)
  expect(drawn.at(-1)).toEqual(["Trip.md"])
  expect(asked.mock.calls.map(([gatewayId]) => gatewayId)).not.toContain("home")
  await draw(both, nowhere)
  expect(asked.mock.calls.map(([gatewayId]) => gatewayId)).toContain("home")
  expect(drawn.at(-1)).toEqual([])
  await act(async () => root.unmount())
})

it("[DOCAWAY-005|test|listed-while-away] goes to a chat of an away gateway only when it is listed", async () => {
  const store = testStore(fakeSource())
  await store.dispatch(loadWorkspace())
  const state = store.getState()
  const gateway = (status: GatewaySnapshot["status"]) => ({
    ...state,
    workspace: {
      ...state.workspace,
      gateways: {
        home: {
          gatewayId: "home",
          label: "Home",
          url: "",
          isLocal: false,
          status,
          updatedAtMs: 0,
        },
      },
    },
  })
  expect(selectOpensChat(gateway("disconnected"), "home", "a")).toBe(true)
  expect(selectOpensChat(gateway("disconnected"), "home", "home~gone")).toBe(false)
  expect(selectOpensChat(gateway("connected"), "home", "home~gone")).toBe(true)
  expect(selectAwayGateways(gateway("disconnected"))).toEqual(["home"])
  expect(selectAwayGateways(gateway("auth-refused"))).toEqual(["home"])
})
