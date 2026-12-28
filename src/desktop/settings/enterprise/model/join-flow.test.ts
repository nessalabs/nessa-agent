import { describe, expect, it } from "vitest"
import { reachableStates } from "../../../model/check-reachable"
import {
  closedJoin,
  joinFlow,
  joinVersion,
  type JoinEvent,
  type JoinState,
} from "./join-flow"
import type { InspectedInvite } from "./enterprise-admin"

const invite = (name: string): InspectedInvite => ({
  enterpriseName: name,
  organizationName: `${name}-org`,
  expiresAtMs: 5,
  authorityOrigin: `https://${name}.example`,
  fingerprint: "AAAA-BBBB-CCCC-DDDD",
})

const events: JoinEvent[] = [
  { kind: "open" },
  { kind: "open", waiting: { token: "NESSA-INVITE-1.own", invite: invite("own") } },
  { kind: "type", token: "NESSA-INVITE-1.x" },
  { kind: "inspect" },
  { kind: "join" },
  { kind: "back" },
  { kind: "close" },
  ...[1, 2].flatMap((version): JoinEvent[] => [
    { kind: "inspected", version, invite: invite(`e${version}`) },
    { kind: "joined", version },
    { kind: "failed", version, code: "invite_token_invalid" },
    { kind: "failed", version, code: "method_not_found" },
  ]),
]

const explored = reachableStates<JoinState, JoinEvent>({
  initial: closedJoin,
  actions: events,
  step: joinFlow,
  maxDepth: 5,
})

describe("[ENTORG-029|property|join-review-before-join] join flow", () => {
  it("joins only from a review of the token that was inspected, never from a stale answer", () => {
    for (const { state } of explored.states) {
      if (state.kind === "joining") expect(state.token).not.toBe("")
      for (const version of [1, 2]) {
        if (joinVersion(state) === version) continue
        expect(joinFlow(state, { kind: "joined", version })).toBe(state)
        expect(joinFlow(state, { kind: "failed", version, code: "x" })).toBe(state)
        expect(joinFlow(state, { kind: "inspected", version, invite: invite("z") })).toBe(
          state,
        )
      }
    }
  })

  it("starts no join without a review, and no inspection without a token", () => {
    for (const { state } of explored.states) {
      if (state.kind === "joining") expect(joinFlow(state, { kind: "join" })).toBe(state)
      else if (state.kind !== "review")
        expect(joinFlow(state, { kind: "join" }).kind).not.toBe("joining")
      if (state.kind === "token" && state.token.trim() === "")
        expect(joinFlow(state, { kind: "inspect" })).toBe(state)
    }
  })

  it("keeps the review the answer named, and shows a refusal on the step that asked", () => {
    for (const { state } of explored.states) {
      const version = joinVersion(state)
      if (version === undefined) continue
      const failed = joinFlow(state, { kind: "failed", version, code: "invite_expired" })
      expect(failed.kind).toBe(state.kind === "inspecting" ? "token" : "review")
      const missing = joinFlow(state, {
        kind: "failed",
        version,
        code: "method_not_found",
      })
      expect(missing.kind).toBe("unavailable")
    }
  })

  it("numbers every call above the ones before, also across a close", () => {
    for (const { state, path } of explored.states) {
      const version = joinVersion(state)
      if (version !== undefined) expect(version).toBeLessThan(state.next)
      expect(state.next).toBeLessThanOrEqual(path.length + 1)
    }
  })
})
