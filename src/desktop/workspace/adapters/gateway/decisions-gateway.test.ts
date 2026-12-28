import { chatsStay } from "../../model/chat-place"
import { answeringClient, refusing, type Answers } from "@nessa/client/testing"
import { describe, expect, it } from "vitest"
import { decisionsGateway } from "./decisions-gateway"

const chat = "00000000-0000-4000-8000-000000000001"

function source(answers: Answers) {
  const { calls, asked } = answeringClient(answers)
  return {
    reads: decisionsGateway({ chats: chatsStay, connected: async () => calls }),
    asked,
  }
}

const refuses = (code: string) => ({
  "sessions.listDecisions": () => {
    throw refusing(code)
  },
})

describe("decisionsGateway", () => {
  it("reads a conversation the gateway does not hold as no decisions", async () => {
    const { reads } = source(refuses("session_not_found"))
    await expect(reads.decisions(chat)).resolves.toEqual([])
  })

  it("still fails a read the gateway refused for another reason", async () => {
    const { reads } = source(refuses("unavailable"))
    await expect(reads.decisions(chat)).rejects.toMatchObject({ code: "unavailable" })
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
    const { reads } = source({
      "sessions.listDecisions": () => ({
        items: [
          { ask, outcome, canShowAnyway: true },
          { ask: { ...ask, askId: "b".repeat(32) }, outcome },
        ],
        complete: true,
      }),
    })
    const read = await reads.decisions(chat)
    expect(read.map((each) => each.canShowAnyway)).toEqual([true, undefined])
  })

  it("holds auto-pick on one question of the chat, and says when it no longer waits", async () => {
    const { reads, asked } = source({
      "decisions.setAutoPick": () => ({ applied: false }),
    })
    const askId = "a".repeat(32)
    expect(await reads.pauseAutoPick(chat, askId, true)).toBe(false)
    expect(asked).toEqual([
      {
        method: "decisions.setAutoPick",
        params: { sessionId: chat, askId, paused: true },
      },
    ])
  })
})
