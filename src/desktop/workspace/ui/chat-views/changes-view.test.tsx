// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, expect, it } from "vitest"
import { ClockProvider } from "../../../../clock"
import {
  createWidgetRegistry,
  WidgetRegistryProvider,
  type WidgetPlugin,
} from "../../../widgets"
import type { ChangesSource } from "../../application/ports"
import {
  closeView,
  followWorkspace,
  loadWorkspace,
  openSession,
  openView,
  setChangesMode,
  toggleChatDetails,
} from "../../adapters/store/commands"
import type { ChangedTurn } from "../../model/changed-turns"
import type {
  ChangedFile,
  ChangeListing,
  SideAnswer,
  GuideAnswer,
} from "../../model/changes"
import {
  controlledAnimationFrames,
  fakeSource,
  flushAnimationFrames,
  settle,
  testStore,
  type AnimationFrames,
} from "../../testing"
import { ChangesProvider } from "../chrome/changes-source"
import { ThreeColumns } from "../layouts/three-columns"

let host: HTMLDivElement
let root: Root
let animation: AnimationFrames

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  animation = controlledAnimationFrames()
  class Observer {
    observe() {}
    unobserve() {}
    disconnect() {}
  }
  Object.assign(globalThis, { ResizeObserver: Observer, IntersectionObserver: Observer })
  Element.prototype.scrollTo ??= () => {}
  Element.prototype.scrollIntoView ??= () => {}
  window.matchMedia ??= ((query: string) => ({
    matches: false,
    media: query,
    addEventListener() {},
    removeEventListener() {},
  })) as unknown as typeof window.matchMedia
  window.localStorage.clear()
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})

afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
  animation.restore()
})

const frames = () => flushAnimationFrames(animation, act)

function file(path: string, newBlob: string): ChangedFile {
  return {
    path,
    oldPath: null,
    status: "modified",
    additions: 3,
    deletions: 1,
    binary: false,
    oldBlob: `old-${path}`,
    newBlob,
    largeStamp: null,
  }
}

function listing(version: string, files: readonly ChangedFile[]): ChangeListing {
  return {
    state: "ready",
    version,
    root: "/repo",
    repository: {
      name: "repo",
      github: null,
      branch: "claude/split-panes",
      baseRef: "main",
      baseCommit: "c0",
    },
    files,
    totals: {
      files: files.length,
      additions: files.length * 3,
      deletions: files.length,
    },
    truncated: false,
  }
}

function changesSource() {
  const reads: string[] = []
  const state: {
    listing: ChangeListing
    guide: GuideAnswer | null
    refused: string | null
    turns: readonly ChangedTurn[]
  } = {
    listing: listing("v1", [file("src/a.ts", "a1"), file("src/b.ts", "b1")]),
    guide: null,
    refused: null,
    turns: [],
  }
  const source: ChangesSource = {
    glance: async () => state.listing,
    turns: async () => ({ turns: state.turns, isKeeping: false }),
    async read(sessionId, turnId) {
      reads.push(turnId === null ? sessionId : `${sessionId} ${turnId}`)
      if (state.refused) throw new Error(state.refused)
      return state.listing
    },
    async file(_, __, ___, side): Promise<SideAnswer> {
      return { state: "ready", text: side === "old" ? "a\n" : "b\n" }
    },
    async guide() {
      return state.guide
    },
  }
  return { source, reads, state }
}

async function render(changes: ChangesSource) {
  const fake = fakeSource()
  const store = testStore(fake)
  await store.dispatch(loadWorkspace())
  await settle()
  store.dispatch(followWorkspace())
  store.dispatch(openSession({ sessionId: "a" }))
  await settle()
  await act(async () =>
    root.render(
      <Provider store={store}>
        <WidgetRegistryProvider registry={createWidgetRegistry<WidgetPlugin>([])}>
          <ClockProvider now={() => 0} elapsed={() => 0}>
            <ChangesProvider source={changes}>
              <ThreeColumns hostKind="browser" browserSurface />
            </ChangesProvider>
          </ClockProvider>
        </WidgetRegistryProvider>
      </Provider>,
    ),
  )
  await frames()
  return { store, fake }
}

const changesRow = () =>
  host.querySelector<HTMLButtonElement>('[data-chat-context-open="changes"]')
const progress = () => document.querySelector('[data-slot="changes-view-progress"]')

it("reads the change when the card opens and shows one row with the branch and its counts", async () => {
  const { source, reads } = changesSource()
  const { store } = await render(source)
  expect(reads).toEqual([])
  const pane = store.getState().workspace.panes?.focused
  await act(async () => void store.dispatch(toggleChatDetails({ pane, instant: true })))
  await settle()
  await frames()
  expect(reads).toEqual(["a"])
  expect(changesRow()?.textContent).toContain("claude/split-panes")
  expect(changesRow()?.textContent).toContain("+6")
  expect(changesRow()?.textContent).toContain("−2")
  await act(async () => changesRow()?.click())
  await settle()
  await frames()
  expect(store.getState().workspace.chatDetails.view).toMatchObject({
    kind: "changes",
    mode: "overview",
  })
})

it("shows no Changes row when the folder is not in a repository", async () => {
  const { source, state } = changesSource()
  state.listing = { state: "notRepository" }
  const { store } = await render(source)
  const pane = store.getState().workspace.panes?.focused
  await act(async () => void store.dispatch(toggleChatDetails({ pane, instant: true })))
  await settle()
  await frames()
  expect(host.querySelector('[data-chat-context-section="changes"]')).toBeNull()
})

it("opens Diff with the sidebar hidden the first time, and keeps marks per device by diff", async () => {
  const { source, state } = changesSource()
  const { store } = await render(source)
  await act(
    async () => void store.dispatch(openView({ kind: "changes", sessionId: "a" })),
  )
  await settle()
  await frames()
  expect(
    document.querySelector('[data-changes-view][data-changes-mode="overview"]'),
  ).not.toBeNull()
  await act(async () => void store.dispatch(setChangesMode({ mode: "diff" })))
  await settle()
  await frames()
  expect(store.getState().workspace.chatDetails.view).toMatchObject({
    mode: "diff",
    sidebarHidden: true,
  })
  expect(progress()?.textContent).toBe("0/2")
  const box = document.querySelector<HTMLInputElement>(
    '[data-slot="diff-file"][data-path="src/a.ts"] input[type="checkbox"], [data-slot="diff-file"][data-path="src/a.ts"] [role="checkbox"]',
  )
  expect(box).not.toBeNull()
  await act(async () => box?.click())
  await frames()
  expect(progress()?.textContent).toBe("1/2")
  expect(window.localStorage.getItem("nessa.changes.reviewMarks")).toContain("src/a.ts")
  await act(async () => void store.dispatch(closeView()))
  await act(
    async () => void store.dispatch(openView({ kind: "changes", sessionId: "a" })),
  )
  await act(async () => void store.dispatch(setChangesMode({ mode: "diff" })))
  await settle()
  await frames()
  expect(progress()?.textContent).toBe("1/2")
  state.listing = listing("v2", [file("src/a.ts", "a2"), file("src/b.ts", "b1")])
  await act(async () => void store.dispatch(closeView()))
  await act(
    async () => void store.dispatch(openView({ kind: "changes", sessionId: "a" })),
  )
  await act(async () => void store.dispatch(setChangesMode({ mode: "diff" })))
  await settle()
  await frames()
  expect(progress()?.textContent).toBe("0/2")
})

it("reads the change again when a turn settles while the view is open", async () => {
  const { source, reads } = changesSource()
  const { store, fake } = await render(source)
  await act(
    async () => void store.dispatch(openView({ kind: "changes", sessionId: "a" })),
  )
  await settle()
  await frames()
  expect(reads).toEqual(["a"])
  const held = fake.transcripts.get("a")
  if (!held) throw new Error("no transcript")
  const working: typeof held = {
    ...held,
    activity: { label: "Editing a.ts", since: 0 },
    revision: held.revision + 1,
  }
  await act(async () => fake.emit({ kind: "transcript", transcript: working }))
  await settle()
  expect(reads).toEqual(["a"])
  const settled = { ...working, activity: null, revision: working.revision + 1 }
  await act(async () => fake.emit({ kind: "transcript", transcript: settled }))
  await settle()
  await frames()
  expect(reads).toEqual(["a", "a"])
})

it("says a guide was written for an earlier version of the change", async () => {
  const { source, state } = changesSource()
  state.guide = {
    root: "/repo",
    version: "v0",
    guide: {
      overview: {
        title: "Split panes",
        summary: "s",
        points: ["p"],
        flow: { unchanged: "same" },
      },
      parts: [{ title: "One", body: "b", files: [{ path: "src/a.ts" }] }],
    },
  }
  const { store } = await render(source)
  await act(
    async () => void store.dispatch(openView({ kind: "changes", sessionId: "a" })),
  )
  await settle()
  await frames()
  expect(document.body.textContent).toContain(
    "Written for an earlier version of this change",
  )
})

it("says a later read failed over the listing it still shows, with Try again", async () => {
  const { source, state, reads } = changesSource()
  const { store, fake } = await render(source)
  await act(
    async () => void store.dispatch(openView({ kind: "changes", sessionId: "a" })),
  )
  await settle()
  await frames()
  state.refused = "git failed"
  const held = fake.transcripts.get("a")
  if (!held) throw new Error("no transcript")
  const working = {
    ...held,
    activity: { label: "Editing a.ts", since: 0 },
    revision: held.revision + 1,
  }
  await act(async () => fake.emit({ kind: "transcript", transcript: working }))
  await settle()
  const done = { ...working, activity: null, revision: working.revision + 1 }
  await act(async () => fake.emit({ kind: "transcript", transcript: done }))
  await settle()
  await frames()
  const failure = document.querySelector("[data-changes-failure]")
  expect(failure?.textContent).toContain("git failed")
  expect(document.querySelector("[data-changes-view]")).not.toBeNull()
  state.refused = null
  await act(async () => failure?.querySelector<HTMLButtonElement>("button")?.click())
  await settle()
  await frames()
  expect(reads).toEqual(["a", "a", "a"])
  expect(document.querySelector("[data-changes-failure]")).toBeNull()
})

const shownTurn = (turnId: string, files = 1): ChangedTurn => ({
  turnId,
  changed: { files, additions: 5, deletions: 2 },
  others: 0,
  isWhole: true,
})
const picker = () => document.querySelector<HTMLElement>("[data-turn-picker]")
const openPicker = async () => {
  await act(async () => {
    picker()?.dispatchEvent(
      new MouseEvent("pointerdown", { bubbles: true, cancelable: true, button: 0 }),
    )
  })
  await frames()
  return [...document.querySelectorAll<HTMLElement>('[role="menuitemradio"]')]
}

it("[TURNCARD-003|test|picks-a-turn] shows one turn on its diff and every turn to pick from", async () => {
  const { source, state, reads } = changesSource()
  state.turns = [shownTurn("one"), shownTurn("two", 0), shownTurn("three")]
  const { store } = await render(source)
  const view = { kind: "changes", sessionId: "a", turnId: "three" } as const
  await act(async () => void store.dispatch(openView(view)))
  await settle()
  await frames()
  expect(reads).toEqual(["a three"])
  expect(picker()?.textContent).toBe("Latest turn")
  expect(document.querySelector('[data-changes-mode="diff"]')).not.toBeNull()
  expect(document.querySelector('[aria-label="Review mode"]')).toBeNull()
  const offered = await openPicker()
  expect(offered.map((each) => each.getAttribute("aria-checked"))).toEqual([
    "true",
    "false",
    "false",
    "false",
  ])
  expect(offered[1]?.textContent).toContain("No changes")
  await act(async () => offered[3]?.click())
  await settle()
  await frames()
  expect(reads).toEqual(["a three", "a"])
  expect(picker()?.textContent).toBe("All of this chat")
  expect(document.querySelector('[aria-label="Review mode"]')).not.toBeNull()
})

it("[TURNCARD-003|test|not-tracked] says that a turn was not tracked and still lets another be picked", async () => {
  const { source, state } = changesSource()
  state.turns = [
    shownTurn("one"),
    { turnId: "two", changed: null, others: 0, isWhole: true },
  ]
  state.listing = { state: "turnNotKept" }
  const { store } = await render(source)
  const view = { kind: "changes", sessionId: "a", turnId: "two" } as const
  await act(async () => void store.dispatch(openView(view)))
  await settle()
  await frames()
  const empty = document.querySelector('[data-changes-unavailable="turnNotKept"]')
  expect(empty?.textContent).toContain("was not tracked")
  expect((await openPicker())[0]?.textContent).toContain("Not tracked")
})

it("[TURNCARD-003|test|nothing-changed] says that a turn changed nothing, or that not all of it was tracked", async () => {
  const { source, state } = changesSource()
  state.turns = [shownTurn("one"), shownTurn("two", 0)]
  const ready = listing("v1", [])
  if (ready.state !== "ready") throw new Error("not ready")
  state.listing = ready
  const { store } = await render(source)
  const opens = async (turnId: string) => {
    await act(
      async () =>
        void store.dispatch(openView({ kind: "changes", sessionId: "a", turnId })),
    )
    await settle()
    await frames()
    return document.querySelector('[data-changes-unavailable="none"]')?.textContent
  }
  expect(await opens("two")).toBe("No changes to show")
  expect(picker()?.textContent).toBe("Latest turn")
  state.listing = { ...ready, truncated: true }
  expect(await opens("one")).toBe("Not tracked")
})

it("[TURNCARD-004|test|others-are-listed-apart] lists what else changed under the turn's own files", async () => {
  const { source, state } = changesSource()
  const ready = listing("v1", [file("src/a.ts", "a1")])
  if (ready.state !== "ready") throw new Error("not ready")
  const items = [{ path: "split.tsx", sessionId: "b" }, { path: "README.md" }]
  state.listing = { ...ready, others: { files: 3, items } }
  const { store } = await render(source)
  const view = { kind: "changes", sessionId: "a", turnId: "one" } as const
  await act(async () => void store.dispatch(openView(view)))
  await settle()
  await frames()
  const rows = [...document.querySelectorAll(".also-changed li")]
  expect(rows[0]?.querySelector('[data-chat-pill="b"]')).not.toBeNull()
  expect(rows.slice(1).map((row) => row.textContent)).toEqual([
    "README.mdNot sure who",
    "1 more",
  ])
  expect(progress()?.textContent).toBe("0/1")
})
