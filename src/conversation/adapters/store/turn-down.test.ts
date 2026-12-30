import { permissionTargets } from "@nessa/client/internal"
import { expect, it, vi } from "vitest"
import { makeStore } from "../../../store"
import { createDependencies } from "../../../composition/dependencies"
import {
  ControlFailedError,
  type ControlOutcome,
  type ConversationFollower,
} from "../../application/ports"
import { contentText, textContent } from "../../model"
import { scenarioEffects } from "../scenario/effects"
import { bindConversation, controlConversation, sendDraft, setDraft } from "./slice"

const server = "00000000-0000-4000-8000-000000000001"

const targets = permissionTargets({
  sessionId: server,
  permissions: ["a", "b"].map((id) => ({
    reviewId: id.repeat(32),
    turnId: "run",
    permissionId: id,
    options: [{ id: "deny" }],
  })),
})

function fixture(
  outcomes: Readonly<Record<string, ControlOutcome>> = {},
  gates: Readonly<Record<string, Promise<void>>> = {},
) {
  const calls: string[] = []
  const settle = async (id: string) => {
    calls.push(id)
    await gates[id]
    const outcome = outcomes[id]
    if (outcome) throw new ControlFailedError(undefined, outcome, new Error("not taken"))
  }
  const echo = scenarioEffects("echo")
  const store = makeStore(
    createDependencies({
      conversation: {
        ...echo,
        create: async (sessionId: string) => ({ sessionId }),
        answer: async (target) => settle(target.permissionId),
        cancel: async (target) => settle(target.permissionId),
        submit: vi.fn(async (prepared) => {
          calls.push("words")
          return echo.submit(prepared)
        }),
        follow: (_id: string, follower: ConversationFollower) => {
          queueMicrotask(() => follower.failed("unavailable"))
          return () => {}
        },
      },
    }),
  )
  store.dispatch(bindConversation({ id: "c0", serverId: server }))
  const chat = () => store.getState().conversation.conversations[0]!
  const send = (words: string, asked = true) => {
    store.dispatch(setDraft({ draft: textContent(words) }))
    return store.dispatch(
      sendDraft({
        id: "c0",
        content: textContent(words),
        turnDown: asked
          ? [{ target: targets[0]!, optionId: "deny" }, { target: targets[1]! }]
          : [],
      }),
    )
  }
  return { store, calls, chat, send }
}

it("[PANELASK-005|test|words-after-the-answers] sends the words once every question is turned down", async () => {
  let open = () => {}
  const gate = new Promise<void>((done) => {
    open = done
  })
  const { calls, chat, send } = fixture({}, { a: gate })
  const sent = send("look it up yourself")
  await vi.waitFor(() => expect(chat().controlPending).toBe(true))
  open()
  await sent
  expect(calls).toEqual(["a", "b", "words"])
  expect(chat().controlPending).toBe(false)
  expect(chat().draft).toEqual([])
})

it.each(["settled", "applied"] as const)(
  "[PANELASK-005|test|already-answered] a question that is %s does not hold the words back",
  async (outcome) => {
    const { calls, send } = fixture({ a: outcome })
    await send("go on")
    expect(calls).toEqual(["a", "b", "words"])
  },
)

it.each(["refused", "unknown"] as const)(
  "[PANELASK-005|test|words-come-back] keeps the words when a question could not be turned down (%s)",
  async (outcome) => {
    const { calls, chat, send } = fixture({ b: outcome })
    await send("not that one")
    expect(calls).toEqual(["a", "b"])
    expect(contentText(chat().draft)).toBe("not that one")
    expect(chat().controlPending).toBe(false)
    expect(chat().error).toBeDefined()
  },
)

it("[PANELASK-002|test|allow-all-stops-at-a-failure] several answers stop at the first that is refused", async () => {
  const { store, calls, chat } = fixture({ a: "refused" })
  await store.dispatch(
    controlConversation({
      id: "c0",
      control: { kind: "answer", answers: targets.map((target) => ({ target })) },
    }),
  )
  expect(calls).toEqual(["a"])
  expect(chat().error).toBeDefined()
})

it("[PANELASK-006|test|answered-elsewhere] an answer to a question already settled says nothing", async () => {
  const { store, calls, chat } = fixture({ a: "settled" })
  await store.dispatch(
    controlConversation({
      id: "c0",
      control: { kind: "answer", answers: targets.map((target) => ({ target })) },
    }),
  )
  expect(calls).toEqual(["a", "b"])
  expect(chat().error).toBeUndefined()
})

function held() {
  let open = () => {}
  const gate = new Promise<void>((done) => {
    open = done
  })
  const chat = fixture({}, { a: gate })
  const allowing = chat.store.dispatch(
    controlConversation({
      id: "c0",
      control: {
        kind: "answer",
        answers: targets.map((target) => ({ target, optionId: "allow" })),
      },
    }),
  )
  return { ...chat, open: () => open(), allowing }
}

it.each([true, false])(
  "[PANELASK-005|test|words-stop-an-answer-on-its-way] words sent during Allow all stop it before the next question (question settled: %s)",
  async (asked) => {
    const { calls, chat, send, open, allowing } = held()
    await vi.waitFor(() => expect(calls).toEqual(["a"]))
    const sent = send("stop, do something else", asked)
    open()
    await Promise.all([allowing, sent])
    expect([...calls].sort()).toEqual(asked ? ["a", "a", "b", "words"] : ["a", "words"])
    expect(calls.at(-1)).toBe("words")
    expect(chat().controlPending).toBe(false)
  },
)

it("[PANELASK-005|test|two-messages-keep-their-order] a second message waits for the first and its answers", async () => {
  const { calls, chat, send, open, allowing } = held()
  await vi.waitFor(() => expect(calls).toEqual(["a"]))
  const first = send("one")
  const second = send("two")
  const third = send("three", false)
  open()
  await Promise.all([allowing, first, second, third])
  expect(calls).toEqual(["a", "a", "b", "words", "a", "b", "words", "words"])
  const said = chat().turns.flatMap((turn) =>
    turn.from === "user" ? [contentText(turn.content)] : [],
  )
  expect(said).toEqual(["one", "two", "three"])
  expect(chat().controlPending).toBe(false)
})
