// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import type { AgentView, TimerPress, ViewClock } from "../model"
import { ClockProvider } from "../../clock"
import { TimerCard } from "./timer-card"

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

const facts = { label: "Tea", seconds: 1_200 }
const viewId = "0123456789abcdef0123456789abcdef"
const clock = (more: Partial<ViewClock>): ViewClock => ({
  state: "running",
  revision: 1,
  lengthMs: 1_200_000,
  ...more,
})

let host: HTMLDivElement
let root: Root
const onTimer = vi.fn<(press: TimerPress) => Promise<void>>()
beforeEach(() => {
  vi.useFakeTimers({ now: 0 })
  onTimer.mockReset().mockResolvedValue()
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})
afterEach(() => {
  act(() => root.unmount())
  host.remove()
  vi.useRealTimers()
})

function show(shown?: ViewClock, disabled = false) {
  const view: AgentView = {
    viewId,
    version: "1.0",
    state: "open",
    kind: "timer",
    timer: facts,
    fallback: "A timer is running.",
    ...(shown ? { clock: shown } : {}),
  }
  act(() =>
    root.render(
      <ClockProvider now={() => Date.now()} elapsed={() => Date.now()}>
        <TimerCard view={view} facts={facts} disabled={disabled} onTimer={onTimer} />
      </ClockProvider>,
    ),
  )
}
const names = () =>
  [...host.querySelectorAll("button")].map(
    (each) => each.getAttribute("aria-label") ?? each.textContent,
  )
const press = async (name: string) => {
  const buttons = [...host.querySelectorAll("button")]
  const button = buttons.find((_, index) => names()[index] === name)
  await act(async () => {
    button?.focus()
    button?.click()
  })
}

it("offers what can be done with the timer as it stands (CHATVIEW-015)", async () => {
  show(clock({ endsAtMs: 1_182_000 }))
  expect(host.querySelector('[role="timer"]')?.textContent).toBe("19:42")
  expect(names()).toEqual(["Pause", "Cancel the timer"])
  await act(async () => vi.advanceTimersByTime(2_000))
  expect(host.querySelector('[role="timer"]')?.textContent).toBe("19:40")

  show(clock({ state: "paused", revision: 2, leftMs: 60_000 }))
  expect(names()).toEqual(["Resume", "Cancel the timer"])
  const leftMs = 65_000
  show(clock({ state: "cancelled", revision: 3, leftMs, openUntilMs: 10_000 }))
  expect(names()).toEqual(["Undo"])
  expect(host.textContent).toContain("1:05 left, Tea")
  await act(async () => vi.advanceTimersByTime(10_000))
  expect(names()).toEqual([])
  show(clock({ state: "finished", revision: 4, endsAtMs: 1, openUntilMs: 9e6 }))
  expect(names()).toEqual(["5 more minutes", "Done"])
  show(clock({ state: "finished", revision: 5, endsAtMs: 1 }))
  expect(names()).toEqual(["Restart"])
})

it("presses once on what was seen, and waits for the timer to change (CHATVIEW-015)", async () => {
  show(clock({ endsAtMs: 1_182_000 }))
  await press("Pause")
  await press("Cancel the timer")
  expect(onTimer.mock.calls).toEqual([[{ viewId, ifRevision: 1, control: "pause" }]])
  show(clock({ state: "paused", revision: 2, leftMs: 60_000 }))
  expect(host.querySelector('[role="status"]')?.textContent).toBe("Timer paused")
  await press("Resume")
  expect(onTimer).toHaveBeenLastCalledWith({ viewId, ifRevision: 2, control: "resume" })
})

it("can be pressed again after a message put it away before a press arrived (CHATVIEW-006)", async () => {
  show(clock({ state: "finished", revision: 4, endsAtMs: 1, openUntilMs: 9e6 }))
  await press("Done")
  expect(host.querySelectorAll("button:not(:disabled)")).toHaveLength(0)
  show(clock({ state: "finished", revision: 5, endsAtMs: 1 }))
  await press("Restart")
  expect(onTimer).toHaveBeenLastCalledWith({ viewId, ifRevision: 5, control: "restart" })
})

it("offers Restart after the ring ended under a press that came too late (CHATVIEW-006)", async () => {
  show(clock({ state: "finished", revision: 4, endsAtMs: 1, openUntilMs: 10_000 }))
  await press("5 more minutes")
  await act(async () => vi.advanceTimersByTime(11_000))
  await press("Restart")
  await press("Restart")
  expect(onTimer.mock.calls.map(([asked]) => asked.control)).toEqual(["more", "restart"])
})

it("says when a press did not arrive and lets it be tried again (CHATVIEW-015)", async () => {
  vi.spyOn(console, "warn").mockImplementation(() => {})
  onTimer.mockRejectedValueOnce(new Error("offline"))
  show(clock({ endsAtMs: 1_182_000 }))
  await press("Pause")
  expect(host.querySelector('[role="alert"]')?.textContent).toContain("Try again")
  await press("Pause")
  expect(onTimer).toHaveBeenCalledTimes(2)
  expect(host.querySelector('[role="alert"]')).toBeNull()
})

it("offers nothing it cannot do (CHATVIEW-015)", () => {
  show(clock({ endsAtMs: 1_182_000 }), true)
  expect(host.querySelectorAll("button:not(:disabled)")).toHaveLength(0)
  show()
  expect(host.textContent).toContain("This timer can’t be shown right now")
})
