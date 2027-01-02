// @vitest-environment jsdom
import { act, StrictMode } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeAll, beforeEach, expect, it, vi } from "vitest"
import { createPullChecks } from "../application/pull-checks"
import type { AgentView } from "../model/agent-view"
import { pullFreshMs, type PullRead } from "../model/pull-checks"
import { AgentViewCard, loadFactCards } from "./agent-view"
import { PullChecksProvider, type ReadsPullChecks } from "./pull-checks-context"

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

const running: Extract<PullRead, { kind: "read" }> = {
  kind: "read",
  pull: {
    title: "Fix the export menu",
    state: "open",
    checks: "pending",
    runs: [
      { name: "Lint", status: "pass" },
      { name: "Unit tests", status: "pending" },
    ],
    everyCheckTold: true,
  },
}

const view: AgentView = {
  viewId: "view",
  version: "1.0",
  state: "open",
  kind: "checks",
  checks: { repository: "nessalabs/nessa-agent", number: 3 },
  fallback: "The checks passed.",
}

let sights: { seen: (isIntersecting: boolean) => void }[] = []
let host: HTMLDivElement
let root: Root
let visibility: DocumentVisibilityState = "visible"
const read = vi.fn<() => Promise<PullRead>>()

beforeAll(loadFactCards)

beforeEach(() => {
  vi.useFakeTimers()
  sights = []
  visibility = "visible"
  read.mockReset().mockResolvedValue(running)
  vi.stubGlobal(
    "IntersectionObserver",
    class {
      constructor(changed: IntersectionObserverCallback) {
        sights.push({
          seen: (isIntersecting) =>
            changed(
              [{ isIntersecting } as IntersectionObserverEntry],
              this as unknown as IntersectionObserver,
            ),
        })
      }
      observe() {}
      disconnect() {}
    },
  )
  vi.spyOn(document, "visibilityState", "get").mockImplementation(() => visibility)
  host = document.body.appendChild(document.createElement("div"))
  root = createRoot(host)
})
afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
  vi.unstubAllGlobals()
  vi.restoreAllMocks()
  vi.useRealTimers()
})

const pass = (ms: number) => act(() => vi.advanceTimersByTimeAsync(ms))
const onScreen = async (isIntersecting: boolean) => {
  await act(async () => sights.at(-1)?.seen(isIntersecting))
  await pass(0)
}
const windowShows = async (state: DocumentVisibilityState) => {
  visibility = state
  await act(async () => void document.dispatchEvent(new Event("visibilitychange")))
  await pass(0)
}

const start = Date.now()
let reads: ReadsPullChecks
beforeEach(() => {
  reads = {
    checks: createPullChecks({
      elapsed: () => Date.now() - start,
      after: (ms, run) => {
        const timer = setTimeout(run, ms)
        return () => clearTimeout(timer)
      },
    }),
    placeOf: () => ({ gateway: "here", read }),
  }
})
const show = (...views: readonly AgentView[]) =>
  act(async () =>
    root.render(
      <StrictMode>
        <PullChecksProvider value={reads}>
          {(views.length > 0 ? views : [view]).map((shown) => (
            <AgentViewCard
              key={shown.viewId}
              view={shown}
              sessionId="chat"
              onPress={() => {}}
              onTimer={async () => {}}
            />
          ))}
        </PullChecksProvider>
      </StrictMode>,
    ),
  )

it("reads while it is on screen in a window that shows (CHATVIEW-034)", async () => {
  await show()
  await pass(pullFreshMs.settled)
  expect(read).not.toHaveBeenCalled()
  expect(host.textContent).toContain("nessa-agent #3Reading its checks")
  await onScreen(true)
  expect(read).toHaveBeenCalledTimes(1)
  expect(host.textContent).toContain("1 of 2 passed")
  expect(host.textContent).toContain("Waiting for Unit tests")
  await windowShows("hidden")
  await pass(pullFreshMs.settled)
  expect(read).toHaveBeenCalledTimes(1)
  await windowShows("visible")
  expect(read).toHaveBeenCalledTimes(2)
  await onScreen(false)
  await pass(pullFreshMs.settled)
  expect(read).toHaveBeenCalledTimes(2)
})

const ended = (status: "pass" | "fail"): PullRead => ({
  kind: "read",
  pull: {
    ...running.pull,
    checks: status,
    runs: running.pull.runs.map(({ name }) => ({ name, status })),
  },
})
const passed = ended("pass")

it("tells an ending only on the card that saw it (CHATVIEW-036)", async () => {
  const heard = () =>
    [...host.querySelectorAll("[role=status]")].map(({ textContent }) => textContent)
  const news = "Fix the export menu: All 2 checks passed"
  const other = { ...view, viewId: "other" }
  await show(view, other)
  for (const { seen } of sights) await act(async () => seen(true))
  await pass(0)
  await show({ ...view, state: "ended" }, other)
  read.mockResolvedValue(passed)
  await pass(pullFreshMs.moving)
  expect(heard()).toEqual(["", news])
  read.mockResolvedValue(ended("fail"))
  await pass(pullFreshMs.settled)
  expect(heard()).toEqual(["", ""])

  read.mockResolvedValue(running)
  await pass(pullFreshMs.settled)
  read.mockResolvedValue(passed)
  const moved = { repository: "nessalabs/nessa-agent", number: 4 }
  await show({ ...view, state: "ended" }, { ...other, checks: moved })
  await pass(0)
  expect(host.textContent).toContain("All 2 checks passed")
  expect(heard()).toEqual(["", ""])
})

it("tells how the checks ended, and not how it found them (CHATVIEW-036)", async () => {
  const news = () => host.querySelector("[role=status]")?.textContent
  read.mockResolvedValueOnce(passed)
  await show()
  await onScreen(true)
  expect(host.textContent).toContain("All 2 checks passed")
  expect(news()).toBe("")
  await pass(pullFreshMs.settled)
  expect(host.textContent).toContain("1 of 2 passed")
  for (const next of [passed, running, passed]) {
    read.mockResolvedValue(next)
    await pass(pullFreshMs.settled)
    expect(news()).toBe(
      next === running ? "" : "Fix the export menu: All 2 checks passed",
    )
  }
})

it("forgets what it told when another account signs in (CHATVIEW-035)", async () => {
  const news = () => host.querySelector("[role=status]")?.textContent
  reads.checks.signedInAs("here", 1)
  await show()
  await onScreen(true)
  for (const next of [passed, running]) {
    read.mockResolvedValue(next)
    await pass(pullFreshMs.moving)
    expect(news()).toBe(next === passed ? "Fix the export menu: All 2 checks passed" : "")
    read.mockReturnValue(new Promise(() => {}))
    await act(async () => reads.checks.signedInAs("here", next === passed ? 2 : 3))
    expect(host.textContent).toBe("nessa-agent #3Reading its checks")
    read.mockResolvedValue(passed)
    await act(async () => reads.checks.signedInAs("here", 1))
    await pass(0)
    expect(host.textContent).toContain("All 2 checks passed")
    expect(news()).toBe("")
    read.mockResolvedValue(running)
    await pass(pullFreshMs.settled)
  }
})

it("reads nothing once the agent ended it, and does not take its word (CHATVIEW-035)", async () => {
  await show({ ...view, state: "ended" })
  await onScreen(true)
  await pass(pullFreshMs.settled)
  expect(read).not.toHaveBeenCalled()
  expect(host.textContent).toBe("nessa-agent #3No longer followed")
})

it("says why, and nothing where the person may not read it (CHATVIEW-035)", async () => {
  read.mockResolvedValue({ kind: "trouble", why: "signedOut" })
  await show()
  await onScreen(true)
  expect(host.textContent).toContain("Connect GitHub in Settings")
  read.mockResolvedValue({ kind: "notTheirs" })
  await pass(pullFreshMs.settled)
  expect(host.textContent).toBe("nessa-agent #3Open it on GitHub")
  expect(host.querySelector("a")?.href).toBe(
    "https://github.com/nessalabs/nessa-agent/pull/3",
  )
})
