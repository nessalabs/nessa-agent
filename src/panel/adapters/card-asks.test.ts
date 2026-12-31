// @vitest-environment jsdom
import { expect, it, vi } from "vitest"

import { createDependencies } from "../../composition/dependencies"
import {
  scenarioEffects,
  SubmissionRefusedError,
  type ConversationEffects,
} from "../../conversation/testing"
import type { OwnerAskView } from "../../conversation"
import { sessionReady } from "../../session/adapters/store/slice"
import { makeStore } from "../../store"
import type { CardAsk } from "../model/card"
import { cardAsks } from "./card-asks"

const CHAT = "00000000-0000-4000-8000-000000000001"
const TURN = "00000000-0000-4000-8000-000000000002"
const ONE = "ab".repeat(16)

const ask = (askId: string, more: Partial<OwnerAskView> = {}): OwnerAskView => ({
  askId,
  question: "Which size?",
  choices: [
    { label: "S", consequence: "Small" },
    { label: "M", consequence: "Medium" },
  ],
  recommended: 0,
  reason: "Small fits",
  ...more,
})

function bench(change: (effects: ConversationEffects) => Partial<ConversationEffects>) {
  const effects = scenarioEffects("echo")
  let tell = (_asks: OwnerAskView[]) => {}
  const stopped = vi.fn()
  const store = makeStore(
    createDependencies({
      conversation: {
        ...effects,
        followList: (_archived, follower) => {
          tell = (asks) =>
            follower.list({
              conversations: asks.map((ask) => ({ sessionId: CHAT, title: null, ask })),
            } as never)
          return stopped
        },
        ...change(effects),
      },
    }),
  )
  const connect = () => store.dispatch(sessionReady({ hello: {}, health: {} } as never))
  const told: (readonly CardAsk[])[] = []
  const asks = cardAsks(store)
  const stop = asks.follow((waiting) => told.push(waiting))
  const chat = () =>
    store
      .getState()
      .conversation.conversations.find((item) => item.serverConversationId === CHAT)
  const pick = () =>
    asks.answer({
      askId: ONE,
      label: "M",
      turn: TURN,
      screen: { app: "Mail", reach: "all" },
    })
  return {
    connect,
    told,
    stop,
    stopped,
    chat,
    pick,
    tell: (asks: OwnerAskView[]) => tell(asks),
  }
}

it("[ONSCREEN-010|test|only-plain-questions] offers only questions a card can answer", () => {
  const { connect, told, tell, stop, stopped } = bench(() => ({}))
  tell([ask("early")])
  expect(told).toEqual([])
  connect()
  tell([
    ask(ONE),
    ask("access", { access: { mode: "auto", grants: [] } }),
    ask("folder", {
      choices: [{ label: "Pick", consequence: "Pick a folder", picks: "folder" }],
    }),
    ask("screening", { screeningDeadlineMs: 5 }),
  ])
  expect(told).toEqual([
    [
      {
        askId: ONE,
        question: "Which size?",
        choices: [
          { label: "S", means: "Small" },
          { label: "M", means: "Medium" },
        ],
      },
    ],
  ])
  stop()
  expect(stopped).toHaveBeenCalledTimes(1)
})

it("[ONSCREEN-012|test|answers-that-question] sends the choice to the chat that asked, as its own turn with the field", async () => {
  const sent: unknown[] = []
  const { connect, tell, pick, chat } = bench((effects) => ({
    submit: (prepared) => {
      sent.push(prepared)
      return effects.submit(prepared)
    },
  }))
  connect()
  tell([ask(ONE)])
  expect(await pick()).toBe("sent")
  expect(sent).toEqual([
    expect.objectContaining({
      sessionId: CHAT,
      turnId: TURN,
      ifAskId: ONE,
      mode: "queued",
      text: "M",
      screen: { app: "Mail", reach: "all" },
    }),
  ])
  expect(chat()).toBeDefined()
  tell([])
  expect(await pick()).toBe("refused")
  expect(sent).toHaveLength(1)
})

it("[ONSCREEN-012|test|refused-or-unsure] tells an answer that was refused from one that may have been taken", async () => {
  for (const [error, outcome] of [
    [new SubmissionRefusedError("question-changed"), "gone"],
    [new SubmissionRefusedError("invalid-request"), "refused"],
    [new Error("the connection went away"), "unsure"],
  ] as const) {
    const { connect, tell, pick, chat } = bench(() => ({
      submit: () => Promise.reject(error),
    }))
    connect()
    tell([ask(ONE)])
    expect(await pick()).toBe(outcome)
    const turns = chat()?.turns.filter((turn) => turn.from === "user") ?? []
    expect(turns).toHaveLength(outcome === "unsure" ? 1 : 0)
    expect(chat()?.draft).toEqual([])
  }
})
