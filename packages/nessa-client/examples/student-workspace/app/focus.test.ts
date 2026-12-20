import { describe, expect, it } from "vitest"

import {
  FOCUS_MS,
  focusOnGone,
  IDLE_FOCUS,
  pressTimer,
  remainingMs,
  settleFocus,
  type FocusSession,
} from "./focus"

describe("focus session", () => {
  it("[MNTAPP-004|test|student-workspace-focus] starts, pauses and resumes from the clock", () => {
    const started = pressTimer(IDLE_FOCUS, "a", 1_000)
    expect(started).toEqual({ phase: "running", itemId: "a", endsAt: 1_000 + FOCUS_MS })
    expect(remainingMs(started, 61_000)).toBe(FOCUS_MS - 60_000)

    const paused = pressTimer(started, "b", 61_000)
    expect(paused).toEqual({ phase: "paused", itemId: "a", leftMs: FOCUS_MS - 60_000 })
    expect(remainingMs(paused, 9_999_999)).toBe(FOCUS_MS - 60_000)

    const resumed = pressTimer(paused, "b", 100_000)
    expect(resumed).toEqual({
      phase: "running",
      itemId: "a",
      endsAt: 100_000 + FOCUS_MS - 60_000,
    })
  })

  it("[MNTAPP-004|test|student-workspace-focus] finishes at the end time and a press after it starts afresh", () => {
    const running: FocusSession = { phase: "running", itemId: "a", endsAt: 5_000 }
    expect(settleFocus(running, 4_999)).toBe(running)
    expect(settleFocus(running, 5_000)).toEqual({ phase: "finished", itemId: "a" })
    expect(remainingMs(running, 9_000)).toBe(0)

    const late = pressTimer(running, "b", 6_000)
    expect(late).toEqual({ phase: "running", itemId: "b", endsAt: 6_000 + FOCUS_MS })
  })

  it("[MNTAPP-004|test|student-workspace-focus] ends when its task is done or removed", () => {
    const running = pressTimer(IDLE_FOCUS, "a", 0)
    expect(focusOnGone(running, new Set(["a", "b"]))).toBe(running)
    expect(focusOnGone(running, new Set(["b"]))).toBe(IDLE_FOCUS)
    expect(focusOnGone(IDLE_FOCUS, new Set())).toBe(IDLE_FOCUS)
  })
})
