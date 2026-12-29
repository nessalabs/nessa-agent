import { describe, expect, it } from "vitest"
import type { HeldRuntimes } from "../../workspace/model/agent-runtimes"
import {
  answered,
  asked,
  isChecking,
  isUpdating,
  noChecks,
  unasked,
  settled,
} from "./runtime-checks"

const held = (
  gatewayEpoch: string,
  generation: number,
  state = "ready",
): HeldRuntimes => ({
  gatewayEpoch,
  statuses: [{ agent: "claude", generation, state }],
})

describe("waiting on a Re-check", () => {
  it("checks from the press until a status at or after the answered generation arrives", () => {
    let checks = asked(noChecks, ["claude"], held("a", 2))
    expect(isChecking(checks, "claude")).toBe(true)
    checks = answered(checks, "a", [{ agent: "claude", generation: 4 }], held("a", 2))
    expect(isChecking(checks, "claude")).toBe(true)
    checks = settled(checks, held("a", 3))
    expect(isChecking(checks, "claude")).toBe(true)
    checks = settled(checks, held("a", 4))
    expect(isChecking(checks, "claude")).toBe(false)
  })

  it("keeps checking while the answered generation is still looking", () => {
    let checks = asked(noChecks, ["claude"], held("a", 2))
    checks = answered(
      checks,
      "a",
      [{ agent: "claude", generation: 3 }],
      held("a", 3, "resolving"),
    )
    expect(isChecking(checks, "claude")).toBe(true)
    checks = settled(checks, held("a", 3, "outdated"))
    expect(isChecking(checks, "claude")).toBe(false)
  })

  it("stops at the answer when its status arrived first", () => {
    let checks = asked(noChecks, ["claude"], held("a", 2))
    checks = answered(checks, "a", [{ agent: "claude", generation: 3 }], held("a", 5))
    expect(isChecking(checks, "claude")).toBe(false)
  })

  it("RUNUPD-026: says updating only while an update it asked for is not answered by a status", () => {
    let checks = asked(noChecks, ["claude"], held("a", 2), true)
    expect(isUpdating(checks, "claude")).toBe(true)
    checks = answered(checks, "a", [{ agent: "claude", generation: 3 }], held("a", 2))
    expect(isUpdating(checks, "claude")).toBe(true)
    checks = settled(checks, held("a", 3))
    expect(isUpdating(checks, "claude")).toBe(false)
    checks = asked(checks, ["claude"], held("a", 3))
    expect(isChecking(checks, "claude")).toBe(true)
    expect(isUpdating(checks, "claude")).toBe(false)
  })

  it("stops when the command is unasked", () => {
    const checks = unasked(asked(noChecks, ["claude"], held("a", 2)), ["claude"])
    expect(isChecking(checks, "claude")).toBe(false)
  })

  it("waits on the process that replaced the one it asked until its listing arrives", () => {
    let checks = asked(noChecks, ["claude"], held("a", 9))
    checks = answered(checks, "b", [{ agent: "claude", generation: 2 }], held("a", 9))
    expect(isChecking(checks, "claude")).toBe(true)
    checks = settled(checks, held("b", 1))
    expect(isChecking(checks, "claude")).toBe(true)
    checks = settled(checks, held("b", 2))
    expect(isChecking(checks, "claude")).toBe(false)
  })

  it("drops an answer from a process the window has already seen replaced", () => {
    let checks = asked(noChecks, ["claude"], held("a", 9))
    checks = answered(checks, "a", [{ agent: "claude", generation: 10 }], held("b", 1))
    expect(isChecking(checks, "claude")).toBe(false)
  })

  it("drops a target when the window moves to another process", () => {
    let checks = asked(noChecks, ["claude"], held("a", 2))
    checks = answered(checks, "a", [{ agent: "claude", generation: 4 }], held("a", 2))
    checks = settled(checks, held("c", 1))
    expect(isChecking(checks, "claude")).toBe(false)
  })

  it("answers the same checks when nothing settles", () => {
    const checks = answered(
      asked(noChecks, ["claude"], held("a", 2)),
      "a",
      [{ agent: "claude", generation: 4 }],
      held("a", 2),
    )
    expect(settled(checks, held("a", 3))).toBe(checks)
  })
})
