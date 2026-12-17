import { describe, expect, it } from "vitest"
import {
  idleSurface,
  surfaceLoadStep,
  type SurfaceLoad,
  type SurfaceLoadEvent,
} from "./surface-load"

const events: SurfaceLoadEvent[] = [
  { type: "request" },
  { type: "resolved" },
  { type: "rejected" },
]

interface Walk {
  readonly state: SurfaceLoad
  readonly starts: number
  readonly answered: boolean
}

function* walks(
  depth: number,
  walk: Walk,
): Generator<{ walk: Walk; event: SurfaceLoadEvent }> {
  if (depth === 0) return
  for (const event of events) {
    yield { walk, event }
    const step = surfaceLoadStep(walk.state, event)
    yield* walks(depth - 1, {
      state: step.state,
      starts: walk.starts + (step.start ? 1 : 0),
      answered:
        walk.answered || (event.type !== "request" && walk.state.kind === "loading"),
    })
  }
}

const everyStep = [...walks(8, { state: idleSurface, starts: 0, answered: false })]

describe("surfaceLoadStep, over every sequence of eight events", () => {
  it("covers every state", () => {
    const kinds = new Set(everyStep.map(({ walk }) => walk.state.kind))
    expect([...kinds].sort()).toEqual(["failed", "idle", "loading", "ready"])
  })

  it("starts one load per window, and only from idle", () => {
    for (const { walk, event } of everyStep) {
      expect(walk.starts).toBeLessThanOrEqual(1)
      const step = surfaceLoadStep(walk.state, event)
      if (!step.start) continue
      expect(event.type).toBe("request")
      expect(walk.state.kind).toBe("idle")
      expect(step.state).toEqual({ kind: "loading" })
    }
  })

  it("moves only on the answer to the load in flight", () => {
    for (const { walk, event } of everyStep) {
      if (event.type === "request") continue
      const step = surfaceLoadStep(walk.state, event)
      if (walk.state.kind !== "loading") {
        expect(step.state).toBe(walk.state)
        continue
      }
      expect(step.state).toEqual({
        kind: event.type === "resolved" ? "ready" : "failed",
      })
    }
  })

  it("never leaves ready or failed: a failed load is tried again only by a fresh window", () => {
    for (const { walk, event } of everyStep) {
      if (walk.state.kind !== "ready" && walk.state.kind !== "failed") continue
      expect(walk.answered).toBe(true)
      expect(surfaceLoadStep(walk.state, event)).toEqual({
        state: walk.state,
        start: false,
      })
    }
  })
})
