// @vitest-environment jsdom
import { expect, it, vi } from "vitest"

import { createDependencies } from "../../composition/dependencies"
import {
  scenarioEffects,
  SubmissionRefusedError,
  type ConversationEffects,
} from "../../conversation/testing"
import { sessionReady } from "../../session/adapters/store/slice"
import { makeStore } from "../../store"
import { cardReplies } from "./card-replies"

const CHAT = "00000000-0000-4000-8000-000000000001"
const ASKED = "00000000-0000-4000-8000-000000000002"
const REPLY = "00000000-0000-4000-8000-000000000003"

function bench(
  change: (effects: ConversationEffects) => Partial<ConversationEffects> = () => ({}),
) {
  const effects = scenarioEffects("echo")
  const store = makeStore(
    createDependencies({ conversation: { ...effects, ...change(effects) } }),
  )
  store.dispatch(sessionReady({ hello: {}, health: {} } as never))
  const replies = cardReplies(store)
  const send = (turn: string, text = "More water") =>
    replies.send({ chat: CHAT, text, turn, screen: { app: "Mail", reach: "all" } })
  const chat = () =>
    store
      .getState()
      .conversation.conversations.find((item) => item.serverConversationId === CHAT)
  const said = () => chat()?.turns.filter((turn) => turn.from === "user") ?? []
  return { replies, send, said, chat }
}

it("[ONSCREEN-022|test|next-message] a reply is the person's next message in that chat, with the field, and answers no question", async () => {
  const sent: object[] = []
  const { send } = bench((effects) => ({
    submit: (prepared) => {
      sent.push(prepared)
      return effects.submit(prepared)
    },
  }))
  expect(await send(REPLY)).toBe("sent")
  expect(sent).toEqual([
    expect.objectContaining({
      sessionId: CHAT,
      turnId: REPLY,
      mode: "queued",
      text: "More water",
      screen: { app: "Mail", reach: "all" },
    }),
  ])
  expect(sent[0]).not.toHaveProperty("ifAskId", expect.anything())
})

it("[ONSCREEN-022|test|refused-or-unsure] tells a reply that was refused from one that may have been taken", async () => {
  for (const [error, outcome, left] of [
    [new SubmissionRefusedError("invalid-request"), "refused", 0],
    [new SubmissionRefusedError("conversation-deleted"), "gone", 0],
    [new SubmissionRefusedError("conversation-not-found"), "gone", 0],
    [new Error("the connection went away"), "unsure", 1],
  ] as const) {
    const { send, said } = bench(() => ({ submit: () => Promise.reject(error) }))
    expect(await send(REPLY)).toBe(outcome)
    expect(said()).toHaveLength(left)
  }
})

it("[ONSCREEN-022|test|answered-in-the-chat] tells the card once a newer message was taken in the chat of its turn", async () => {
  const { replies, send } = bench()
  let turn: string | null = null
  const spoken = vi.fn()
  const stop = replies.follow({ replying: () => turn, spoken })
  await send(ASKED)
  turn = ASKED
  expect(spoken).not.toHaveBeenCalled()
  await send(REPLY)
  expect(spoken).toHaveBeenCalledWith(ASKED)
  stop()
})

it("[ONSCREEN-022|test|deleted-chat] a reply to a deleted chat leaves no tab that it opened, and closes no other", async () => {
  for (const isOpen of [false, true]) {
    let isDeleted = false
    const { send, chat } = bench((effects) => ({
      submit: (prepared) =>
        isDeleted
          ? Promise.reject(new SubmissionRefusedError("conversation-deleted"))
          : effects.submit(prepared),
    }))
    if (isOpen) await send(ASKED)
    isDeleted = true
    expect(await send(REPLY)).toBe("gone")
    expect(chat() !== undefined).toBe(isOpen)
  }
})
