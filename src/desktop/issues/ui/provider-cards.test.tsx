// @vitest-environment jsdom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { Provider } from "react-redux"
import { expect, it, vi } from "vitest"
import { NessaRpcError, type ProviderBoard } from "@nessa/client/internal"
import { fakeSource, testIndex, testStore } from "../../workspace/testing"
import { inMemoryIssues } from "../adapters/in-memory/in-memory-issues"
import type { IssuesGateway } from "../application/ports"
import type { SourceSeen } from "../model/issue-source"
import { IssuesProvider } from "./issues-context"
import { useProviderCards } from "./provider-cards"

const source: SourceSeen = { kind: "provider", version: 4, sync: { state: "idle" } }
const card = {
  issueId: "first",
  title: "old",
  status: "review" as const,
  native: "Pending",
  labels: [],
}
const board: ProviderBoard = { sourceRevision: 4, more: false, issues: [card] }
const review = {
  title: "private",
  lifecycle: "open" as const,
  revisionCount: 1,
  snapshotId: "bound-v1",
  revisions: [{ files: [] }],
}

it.each(["allowed", "denied", "superseded by sync"])(
  "after review withdrawal, fresh board %s",
  async (access) => {
    vi.stubGlobal("IS_REACT_ACT_ENVIRONMENT", true)
    const root = createRoot(document.createElement("div"))
    try {
      const store = testStore(fakeSource(testIndex()))
      let resolve!: (board: ProviderBoard) => void
      let reject!: (failure: Error) => void
      const recovery = new Promise<ProviderBoard>((yes, no) => {
        resolve = yes
        reject = no
      })
      const read = vi
        .fn<NonNullable<IssuesGateway["providerBoard"]>>()
        .mockResolvedValueOnce(board)
        .mockResolvedValueOnce({ ...board, issues: [{ ...card, reviews: [review] }] })
        .mockRejectedValueOnce(new Error("unavailable"))
        .mockReturnValue(recovery)
      const gateway = { ...inMemoryIssues(), providerBoard: read }
      let check!: () => void
      const timers = {
        now: () => 0,
        after: (_delay: number, run: () => void) => {
          check = run
          return () => undefined
        },
      }
      let cards!: ReturnType<typeof useProviderCards>
      function Probe() {
        cards = useProviderCards("desktop", 1, source)
        return null
      }
      await act(async () =>
        root.render(
          <Provider store={store}>
            <IssuesProvider
              source={{ gateway: () => gateway }}
              timers={timers}
              newId={() => "id"}
            >
              <Probe />
            </IssuesProvider>
          </Provider>,
        ),
      )
      await act(async () => cards.reviews("first"))
      expect(cards.detail?.reviews).toEqual([review])
      const syncing = access === "superseded by sync"
      await act(async () => {
        check()
        if (syncing) cards.sync()
      })
      expect(cards.detail).toBeUndefined()
      expect(cards.board).toBeUndefined()
      expect(cards.pending).toBe(true)
      expect(read).toHaveBeenLastCalledWith("desktop", 4, syncing, undefined)
      if (access !== "denied") {
        const fresh = { ...board, issues: [{ ...card, title: "fresh" }] }
        await act(async () => resolve(fresh))
        expect(cards.board).toEqual(fresh)
      } else {
        await act(async () => reject(new Error("unavailable")))
        expect(cards.board).toBeUndefined()
        expect(cards.failed).toBe("board")
      }
      expect(cards.detail).toBeUndefined()
      expect(read).toHaveBeenCalledTimes(4)
    } finally {
      act(() => root.unmount())
      vi.unstubAllGlobals()
    }
  },
)

it("spec_provider_023_desktop_states shows only the latest discussion read, refreshes on change and tells revoked apart", async () => {
  vi.stubGlobal("IS_REACT_ACT_ENVIRONMENT", true)
  const root = createRoot(document.createElement("div"))
  try {
    const store = testStore(fakeSource(testIndex()))
    const talk = (comments: { author: string; body: string }[]) => ({
      ...board,
      issues: [{ ...card, discussion: { body: "Steps", comments } }],
    })
    const pending: ((board: ProviderBoard) => void)[] = []
    const read = vi
      .fn<NonNullable<IssuesGateway["providerBoard"]>>()
      .mockResolvedValueOnce(board)
      .mockImplementationOnce(() => new Promise((yes) => pending.push(yes)))
      .mockImplementationOnce(() => new Promise((yes) => pending.push(yes)))
      .mockResolvedValueOnce(talk([{ author: "maya", body: "new" }]))
      .mockResolvedValueOnce(talk([{ author: "maya", body: "new" }]))
      .mockRejectedValueOnce(new NessaRpcError("not_allowed", "not_allowed"))
      .mockRejectedValueOnce(new Error("unavailable"))
    const gateway = { ...inMemoryIssues(), providerBoard: read }
    let check!: () => void
    const timers = {
      now: () => 0,
      after: (_delay: number, run: () => void) => {
        check = run
        return () => undefined
      },
    }
    let cards!: ReturnType<typeof useProviderCards>
    function Probe() {
      cards = useProviderCards("desktop", 1, source)
      return null
    }
    await act(async () =>
      root.render(
        <Provider store={store}>
          <IssuesProvider
            source={{ gateway: () => gateway }}
            timers={timers}
            newId={() => "id"}
          >
            <Probe />
          </IssuesProvider>
        </Provider>,
      ),
    )
    await act(async () => cards.inspect("first"))
    expect(cards.discussion).toEqual({ state: "loading" })
    expect(read).toHaveBeenLastCalledWith("desktop", 4, false, { discussion: "first" })
    await act(async () => cards.discuss())
    await act(async () => pending[0]?.(talk([{ author: "old", body: "stale" }])))
    expect(cards.discussion).toEqual({ state: "loading" })
    await act(async () => pending[1]?.(talk([])))
    expect(cards.discussion).toMatchObject({
      state: "shown",
      discussion: { comments: [] },
    })
    expect(cards.board?.issues).toHaveLength(1)
    await act(async () => check())
    expect(read).toHaveBeenLastCalledWith("desktop", 4, true, { discussion: "first" })
    expect(cards.discussion).toMatchObject({
      state: "shown",
      discussion: { comments: [{ author: "maya", body: "new" }] },
    })
    await act(async () => cards.discuss())
    expect(cards.discussion).toEqual({ state: "revoked" })
    await act(async () => cards.discuss())
    expect(cards.discussion).toEqual({ state: "unavailable" })
    await act(async () => cards.inspect(""))
    expect(cards.discussion).toBeUndefined()
  } finally {
    act(() => root.unmount())
    vi.unstubAllGlobals()
  }
})

it("spec_provider_023_window_discussion drops the discussion when hidden or the source changes", async () => {
  vi.stubGlobal("IS_REACT_ACT_ENVIRONMENT", true)
  let hidden = false
  vi.spyOn(document, "hidden", "get").mockImplementation(() => hidden)
  const root = createRoot(document.createElement("div"))
  try {
    const store = testStore(fakeSource(testIndex()))
    const talk = {
      ...board,
      issues: [{ ...card, discussion: { body: "Steps", comments: [] } }],
    }
    const read = vi
      .fn<NonNullable<IssuesGateway["providerBoard"]>>()
      .mockResolvedValueOnce(board)
      .mockResolvedValue(talk)
    const gateway = { ...inMemoryIssues(), providerBoard: read }
    const timers = { now: () => 0, after: () => () => undefined }
    let cards!: ReturnType<typeof useProviderCards>
    function Probe({ seen }: { seen: SourceSeen }) {
      cards = useProviderCards("desktop", 1, seen)
      return null
    }
    const render = (seen: SourceSeen) =>
      root.render(
        <Provider store={store}>
          <IssuesProvider
            source={{ gateway: () => gateway }}
            timers={timers}
            newId={() => "id"}
          >
            <Probe seen={seen} />
          </IssuesProvider>
        </Provider>,
      )
    await act(async () => render(source))
    await act(async () => cards.inspect("first"))
    expect(cards.discussion?.state).toBe("shown")
    hidden = true
    await act(async () => document.dispatchEvent(new Event("visibilitychange")))
    expect(cards.discussion).toEqual({ state: "loading", hidden: true })
    const calls = read.mock.calls.length
    hidden = false
    await act(async () => document.dispatchEvent(new Event("visibilitychange")))
    expect(read.mock.calls.length).toBe(calls + 1)
    expect(cards.discussion?.state).toBe("shown")
    let answer!: (board: ProviderBoard) => void
    read.mockReturnValueOnce(new Promise((yes) => (answer = yes)))
    await act(async () => cards.discuss())
    expect(cards.discussion).toEqual({ state: "loading" })
    hidden = true
    await act(async () => document.dispatchEvent(new Event("visibilitychange")))
    await act(async () => answer(talk))
    expect(cards.discussion).toEqual({ state: "loading", hidden: true })
    hidden = false
    await act(async () => document.dispatchEvent(new Event("visibilitychange")))
    expect(cards.discussion?.state).toBe("shown")
    await act(async () =>
      render({ ...source, sync: { state: "idle", lastOutcome: "complete" } }),
    )
    expect(cards.detail?.issueId).toBe("first")
    expect(cards.discussion?.state).toBe("shown")
    await act(async () => render({ ...source, version: 5 }))
    expect(cards.discussion).toBeUndefined()
  } finally {
    act(() => root.unmount())
    vi.restoreAllMocks()
    vi.unstubAllGlobals()
  }
})
