// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { changeFeatures } from "../../../app-mode"
import { makeDesktopStore } from "../../../store"
import type { ComposerBase } from "../../../ui/composer-base-picker"
import { createQuestionFlights } from "../../application/question-flights"
import type { ChannelSource } from "../../application/ports"
import { chooseBase } from "../../adapters/store/base-commands"
import { followWorkspace, loadWorkspace, newSession } from "../../adapters/store/commands"
import type { ProjectBranches } from "../../model/chat-base"
import {
  fakeSource,
  keptFilter,
  listCatalog,
  roomyGrid,
  settle,
  shown,
  silentChatActs,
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
  const source = fakeSource()
  const store = makeDesktopStore({
    workspace: source,
    now: () => 1000,
    newId: () => crypto.randomUUID(),
    measure: () => roomyGrid,
    overviewFilter: keptFilter(),
    questionFlights: createQuestionFlights(),
    chatActs: silentChatActs,
    channels: { branches } as unknown as ChannelSource,
  })
  listCatalog(store)
  await store.dispatch(loadWorkspace())
  store.dispatch(followWorkspace())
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
  return { store, source, sessionId }
}

const listedAgain = (source: ReturnType<typeof fakeSource>) =>
  act(async () => {
    source.emit({ kind: "resync" })
    await settle(20)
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
  const { source } = await newChat(async () => {
    if (!isUp) throw new Error("disconnected")
    return main
  })
  expect(base).toBeUndefined()
  isUp = true
  await listedAgain(source)
  expect(base?.branches).toEqual(["main"])
})

it("[BASECHOICE-001|component|newest-read-counts] drops an answer that a newer read has overtaken", async () => {
  const answers: ((branches: ProjectBranches | null) => void)[] = []
  const { source } = await newChat(() => new Promise((resolve) => answers.push(resolve)))
  await listedAgain(source)
  expect(answers).toHaveLength(2)
  await act(async () => {
    answers[1]?.(main)
    await settle()
    answers[0]?.(null)
    await settle()
  })
  expect(base?.branches).toEqual(["main"])
})

it("[BASECHOICE-001|component|a-later-read-fails] stops calling the branches whole, or one of them current, once a later read fails", async () => {
  vi.spyOn(console, "warn").mockImplementation(() => {})
  let isUp = true
  const { source } = await newChat(async () => {
    if (!isUp) throw new Error("disconnected")
    return main
  })
  expect(base).toMatchObject({ whole: true, current: "main" })
  isUp = false
  await listedAgain(source)
  expect(base).toMatchObject({ whole: false, branches: ["main"] })
  expect(base?.current).toBeUndefined()
  isUp = true
  await listedAgain(source)
  expect(base).toMatchObject({ whole: true, current: "main" })
})
