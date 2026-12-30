import { expect, it } from "vitest"
import type { TurnMessage } from "../../model/transcript"
import { emptyTranscript } from "../../model/transcript"
import { initialWorkspace } from "../../application/workspace-state"
import { selectTurnTaken } from "./selectors"

const message = (more: Partial<TurnMessage> = {}): TurnMessage => ({
  id: "press",
  role: "user",
  at: 0,
  parts: [],
  ...more,
})

it("takes a message as sent once it is in the chat or its sending is over (CHATVIEW-018)", () => {
  const taken = (outbox: readonly TurnMessage[], messages: readonly TurnMessage[] = []) =>
    selectTurnTaken(
      {
        workspace: {
          ...initialWorkspace,
          outbox: { chat: outbox },
          transcripts: { chat: { ...emptyTranscript("chat"), messages } },
        },
      },
      "chat",
      "press",
    )
  expect(taken([])).toBe(false)
  expect(taken([message({ delivery: { state: "sending" } })])).toBe(false)
  expect(taken([message({ delivery: { state: "failed", reason: "unavailable" } })])).toBe(
    false,
  )
  expect(taken([message()])).toBe(true)
  expect(taken([], [message()])).toBe(true)
})
