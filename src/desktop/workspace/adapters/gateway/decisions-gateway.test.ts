import { NessaRpcError } from "@nessa/client/internal"
import { describe, expect, it } from "vitest"
import { decisionsGateway, type DecisionsClient } from "./decisions-gateway"

function source(decisions: DecisionsClient["conversation"]["decisions"]) {
  return decisionsGateway({
    connected: async () => ({
      conversation: { decisions, pauseAutoPick: async () => false },
    }),
  })
}

describe("decisionsGateway", () => {
  it("reads a conversation the gateway does not hold as no decisions", async () => {
    const reads = source(async () => {
      throw new NessaRpcError("conversation_not_found", "No such conversation")
    })
    await expect(reads.decisions("not-started")).resolves.toEqual([])
  })

  it("still fails a read the gateway refused for another reason", async () => {
    const reads = source(async () => {
      throw new NessaRpcError("unavailable", "Try again")
    })
    await expect(reads.decisions("chat")).rejects.toMatchObject({ code: "unavailable" })
  })

  it("carries whether a returned question can still be shown again", async () => {
    const ask = {
      askId: "a".repeat(32),
      question: "Ship?",
      choices: [
        { label: "Ship", consequence: "Out." },
        { label: "Wait", consequence: "Later." },
      ],
      recommended: 0,
      reason: "Ready.",
      askedAtMs: 1,
    }
    const outcome = {
      state: "returned",
      reason: "A rule covers it.",
      settledBy: "helper",
      atMs: 2,
    } as const
    const reads = source(async () => ({
      decisions: [
        { ask, outcome, canShowAnyway: true },
        { ask: { ...ask, askId: "b".repeat(32) }, outcome },
      ],
      complete: true,
    }))
    const read = await reads.decisions("chat")
    expect(read.map((each) => each.canShowAnyway)).toEqual([true, undefined])
  })
})
