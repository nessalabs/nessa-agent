import { expect, it } from "vitest"
import type { AgentReadiness } from "./onboarding"
import { setupFrame, type SetupFrame } from "./setup-frame"

const READINESS: readonly AgentReadiness[] = [
  "ready",
  "needs-authentication",
  "not-installed",
  "not-configured",
  "unverified",
  "not-supported",
  "unknown",
]

function expected(
  readiness: AgentReadiness,
  recovery: boolean,
  auditFailure: boolean,
  loginFailed: boolean,
): SetupFrame {
  if (auditFailure) return "long"
  if (readiness === "ready") return "none"
  if (readiness === "needs-authentication" || loginFailed) return "long"
  if (readiness === "not-installed" || readiness === "unverified") return "short"
  return recovery ? "short" : "none"
}

it("[AGENTMISS-001|test|frame-table] chooses one card for every answer, mode and note", () => {
  for (const readiness of READINESS)
    for (const recovery of [false, true])
      for (const auditFailure of [false, true])
        for (const loginFailed of [false, true]) {
          const input = { readiness, recovery, auditFailure, loginFailed }
          expect(setupFrame({ ...input, answered: false }), JSON.stringify(input)).toBe(
            "none",
          )
          expect(setupFrame({ ...input, answered: true }), JSON.stringify(input)).toBe(
            expected(readiness, recovery, auditFailure, loginFailed),
          )
        }
})

it("never offers the short card once the agent is ready or needs signing in", () => {
  for (const readiness of ["ready", "needs-authentication"] as const)
    for (const recovery of [false, true])
      expect(
        setupFrame({
          answered: true,
          readiness,
          recovery,
          auditFailure: false,
          loginFailed: false,
        }),
      ).not.toBe("short")
})
