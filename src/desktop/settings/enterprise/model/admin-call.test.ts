import { describe, expect, it, vi } from "vitest"
import {
  adminCall,
  idleCall,
  notThereCode,
  type AdminCallEvent,
  type AdminCallState,
} from "./admin-call"

const events = (versions: readonly number[]): AdminCallEvent[] => [
  { kind: "start" },
  { kind: "dismiss" },
  ...versions.flatMap((version): AdminCallEvent[] => [
    { kind: "answered", version },
    { kind: "failed", version, code: "enterprise_last_admin" },
    { kind: "failed", version, code: notThereCode },
  ]),
]

function walk(
  depth: number,
  visit: (state: AdminCallState, trail: AdminCallEvent[]) => void,
) {
  const go = (state: AdminCallState, trail: AdminCallEvent[]) => {
    visit(state, trail)
    if (trail.length === depth) return
    for (const event of events([1, 2, 3])) go(adminCall(state, event), [...trail, event])
  }
  go(idleCall, [])
}

vi.setConfig({ testTimeout: 30_000 })

describe("[ENTORG-028|property|one-call-at-a-time] admin call", () => {
  it("keeps one call in flight and numbers each start above every earlier one", () => {
    walk(5, (state, trail) => {
      const starts = trail.filter((event) => event.kind === "start").length
      expect(state.next).toBeLessThanOrEqual(starts + 1)
      if (state.kind === "running") expect(state.version).toBeLessThan(state.next)
    })
  })

  it("drops an answer or failure whose version is not the one in flight", () => {
    walk(5, (state) => {
      for (const version of [1, 2, 3]) {
        if (state.kind === "running" && state.version === version) continue
        expect(adminCall(state, { kind: "answered", version })).toBe(state)
        expect(adminCall(state, { kind: "failed", version, code: "x" })).toBe(state)
      }
    })
  })

  it("never lets a second start replace the call in flight", () => {
    walk(5, (state) => {
      if (state.kind === "running")
        expect(adminCall(state, { kind: "start" })).toBe(state)
    })
  })

  it("names a method the gateway does not have as unavailable, any other code as a refusal", () => {
    const running = adminCall(idleCall, { kind: "start" })
    if (running.kind !== "running") throw new Error("start")
    expect(
      adminCall(running, { kind: "failed", version: running.version, code: notThereCode })
        .kind,
    ).toBe("unavailable")
    expect(
      adminCall(running, { kind: "failed", version: running.version, code: "forbidden" }),
    ).toMatchObject({
      kind: "refused",
      code: "forbidden",
    })
  })
})
