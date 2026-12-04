import { describe, expect, it } from "vitest"
import {
  idleSurface,
  surfaceLoadStep,
  type SurfaceLoad,
  type SurfaceLoadEvent,
} from "./surface-load"

const attempts = [1, 2, 3]
const events: SurfaceLoadEvent[] = [
  { type: "request" },
  ...attempts.map((attempt) => ({ type: "resolved" as const, attempt })),
  ...attempts.map((attempt) => ({ type: "rejected" as const, attempt })),
]

interface Walk {
  readonly state: SurfaceLoad
  readonly started: readonly number[]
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
      started: step.start === undefined ? walk.started : [...walk.started, step.start],
    })
  }
}

const everyStep = [...walks(6, { state: idleSurface, started: [] })]

describe("surfaceLoadStep, over every sequence of six events", () => {
  it("covers every state", () => {
    const kinds = new Set(everyStep.map(({ walk }) => walk.state.kind))
    expect([...kinds].sort()).toEqual(["failed", "idle", "loading", "ready"])
  })

  it("starts a load only from idle or failed, numbered after every earlier one", () => {
    for (const { walk, event } of everyStep) {
      const step = surfaceLoadStep(walk.state, event)
      if (step.start === undefined) continue
      expect(event.type).toBe("request")
      expect(["idle", "failed"]).toContain(walk.state.kind)
      expect(step.start).toBe(walk.started.length + 1)
      expect(step.state).toEqual({ kind: "loading", attempt: step.start })
    }
  })

  it("holds only the newest load: every answer to an older one is stale", () => {
    for (const { walk } of everyStep) {
      if (walk.state.kind === "idle") expect(walk.started).toEqual([])
      else expect(walk.state.attempt).toBe(walk.started.length)
    }
  })

  it("moves only on the answer to the load in flight", () => {
    for (const { walk, event } of everyStep) {
      if (event.type === "request") continue
      const step = surfaceLoadStep(walk.state, event)
      const current =
        walk.state.kind === "loading" && walk.state.attempt === event.attempt
      if (!current) {
        expect(step.state).toBe(walk.state)
        continue
      }
      expect(step.state).toEqual({
        kind: event.type === "resolved" ? "ready" : "failed",
        attempt: event.attempt,
      })
    }
  })

  it("never leaves ready", () => {
    for (const { walk, event } of everyStep) {
      if (walk.state.kind !== "ready") continue
      expect(surfaceLoadStep(walk.state, event)).toEqual({
        state: walk.state,
        start: undefined,
      })
    }
  })

  it("lets a request after a failure try again", () => {
    for (const { walk } of everyStep) {
      if (walk.state.kind !== "failed") continue
      const step = surfaceLoadStep(walk.state, { type: "request" })
      expect(step.start).toBe(walk.state.attempt + 1)
    }
  })
})
