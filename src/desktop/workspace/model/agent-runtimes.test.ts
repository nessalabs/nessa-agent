import type { AgentRuntimeStatus } from "@nessa/client/internal"
import { describe, expect, it } from "vitest"
import { heldStamp, holdRuntimes, type HeldRuntimes } from "./agent-runtimes"

const status = (
  agent: string,
  generation: number,
  rest: Partial<AgentRuntimeStatus> = {},
): AgentRuntimeStatus => ({
  agent,
  state: "ready",
  provisional: false,
  pinned: false,
  generation,
  ...rest,
})

const held = (
  gatewayEpoch: string,
  ...statuses: AgentRuntimeStatus[]
): HeldRuntimes<AgentRuntimeStatus> => ({
  gatewayEpoch,
  statuses,
})

describe("holding agent runtime statuses", () => {
  it("takes the first listing as it is", () => {
    const first = held("a", status("claude", 1))
    expect(holdRuntimes(undefined, first)).toBe(first)
  })

  it("keeps a newer status when an older one arrives later in the same process", () => {
    const now = held("a", status("claude", 3, { state: "outdated" }), status("codex", 2))
    const late = held("a", status("claude", 2, { state: "ready" }), status("codex", 4))
    const kept = holdRuntimes(now, late)
    expect(
      kept.statuses.map((each) => [each.agent, each.generation, each.state]),
    ).toEqual([
      ["claude", 3, "outdated"],
      ["codex", 4, "ready"],
    ])
  })

  it("replaces everything when another gateway process answers, whatever its generations", () => {
    const now = held("a", status("claude", 7))
    const restarted = held("b", status("claude", 1, { state: "missing" }))
    expect(holdRuntimes(now, restarted)).toBe(restarted)
  })

  it("answers the same object when nothing is newer", () => {
    const now = held("a", status("claude", 3), status("codex", 2))
    expect(holdRuntimes(now, held("a", status("claude", 3), status("codex", 1)))).toBe(
      now,
    )
  })

  it("takes a generation's settled status over its resolving one, never back", () => {
    const looking = held("a", status("codex", 3, { state: "resolving" }))
    const found = held("a", status("codex", 3, { state: "outdated" }))
    expect(holdRuntimes(looking, found)).toEqual(found)
    const late = held("a", status("codex", 3, { state: "resolving" }))
    expect(holdRuntimes(found, late)).toBe(found)
  })

  it("names the stamp of an agent it holds", () => {
    const now = held("a", status("claude", 3))
    expect(heldStamp(now, "claude")).toEqual({
      gatewayEpoch: "a",
      generation: 3,
      settled: true,
    })
    expect(heldStamp(now, "codex")).toBeUndefined()
    expect(heldStamp(undefined, "claude")).toBeUndefined()
  })
})
