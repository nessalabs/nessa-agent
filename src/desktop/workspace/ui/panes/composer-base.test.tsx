// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { changeFeatures } from "../../../app-mode"
import { makeDesktopStore, type DesktopStore } from "../../../store"
import type { ComposerBase } from "../../../ui/composer-base-picker"
import { createQuestionFlights } from "../../application/question-flights"
import type { ChannelSource } from "../../application/ports"
import { chooseBase } from "../../adapters/store/base-commands"
import { loadWorkspace, newSession } from "../../adapters/store/commands"
import { workspaceActions } from "../../adapters/store/slice"
import { LOCAL_GATEWAY_ID, type GatewayConnectionState } from "../../model/gateway-id"
import type { ProjectBranches } from "../../model/chat-base"
import {
  fakeSource,
  keptFilter,
  listCatalog,
  roomyGrid,
  settle,
  shown,
} from "../../testing"
import { useComposerBase } from "./composer-base"

let root: Root
let base: ComposerBase | undefined
const main: ProjectBranches = { items: ["main"], current: "main", whole: true }

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  root = createRoot(document.createElement("div"))
  changeFeatures({ kind: "mode", mode: "advanced" })
})

afterEach(async () => {
  await act(async () => root.unmount())
  changeFeatures({ kind: "mode", mode: "simple" })
  vi.restoreAllMocks()
})

function Reads({ sessionId }: { sessionId: string }) {
  base = useComposerBase(sessionId)
  return null
}

async function newChat(branches: NonNullable<ChannelSource["branches"]>) {
  const store = makeDesktopStore({
    workspace: fakeSource(),
    now: () => 1000,
    newId: () => crypto.randomUUID(),
    measure: () => roomyGrid,
    overviewFilter: keptFilter(),
    questionFlights: createQuestionFlights(),
    channels: { branches } as unknown as ChannelSource,
  })
  listCatalog(store)
  await store.dispatch(loadWorkspace())
  store.dispatch(newSession({ channelId: "empty" }))
  const [sessionId] = shown(store).slice(-1)
  await act(async () => {
    root.render(
      <Provider store={store}>
        <Reads sessionId={sessionId} />
      </Provider>,
    )
    await settle()
  })
  return { store, sessionId }
}

const connection = (store: DesktopStore, status: GatewayConnectionState) =>
  act(async () => {
    store.dispatch(
      workspaceActions.gatewaysUpdated({
        gateways: [
          {
            gatewayId: LOCAL_GATEWAY_ID,
            label: "Local",
            url: "",
            isLocal: true,
            status,
            updatedAtMs: 1,
          },
        ],
      }),
    )
    await settle()
  })

it("[BASECHOICE-001|component|only-where-offered] reads no branches in Simple mode, and keeps showing a worktree chosen before", async () => {
  changeFeatures({ kind: "mode", mode: "simple" })
  const branches = vi.fn(async () => main)
  const { store, sessionId } = await newChat(branches)
  expect(base).toBeUndefined()
  expect(branches).not.toHaveBeenCalled()
  await act(async () => {
    store.dispatch(chooseBase({ sessionId, from: "main" }))
    await settle()
  })
  expect(base?.from).toBe("main")
})

it("[BASECHOICE-001|component|no-repository] shows no place for a project without a repository", async () => {
  await newChat(async () => null)
  expect(base).toBeUndefined()
})

it("[BASECHOICE-001|component|read-again-after-reconnecting] offers the place once the branches can be read again", async () => {
  vi.spyOn(console, "warn").mockImplementation(() => {})
  let isUp = false
  const { store } = await newChat(async () => {
    if (!isUp) throw new Error("disconnected")
    return main
  })
  expect(base).toBeUndefined()
  isUp = true
  await connection(store, "connected")
  expect(base?.branches).toEqual(["main"])
})

it("[BASECHOICE-001|component|newest-read-counts] drops an answer that a newer read has overtaken", async () => {
  const answers: ((branches: ProjectBranches | null) => void)[] = []
  const { store } = await newChat(() => new Promise((resolve) => answers.push(resolve)))
  await connection(store, "reconnecting")
  expect(answers).toHaveLength(2)
  await act(async () => {
    answers[1]?.(main)
    await settle()
    answers[0]?.(null)
    await settle()
  })
  expect(base?.branches).toEqual(["main"])
})
