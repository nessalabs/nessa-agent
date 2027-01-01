import {
  executionTargets,
  permissionTargets,
  preparedSubmissionFields,
} from "@nessa/client/internal"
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
import type { ConversationView } from "../../application/view"
import type { PermissionAsk } from "../../model/permission-ask"
import {
  bindConversation,
  controlConversation,
  followConversation,
  retryFailedTurn,
  sayBesideDraft,
  sendDraft,
  setDraft,
  type SendDraftArg,
} from "./slice"

const server = "00000000-0000-4000-8000-000000000001"

const asks: readonly PermissionAsk[] = ["a", "b"].map((id) => ({
  reviewId: id.repeat(32),
  turnId: "run",
  permissionId: id,
  toolId: id,
  title: "Run",
  toolName: "Bash",
  argumentsJson: "{}",
  origin: { kind: "harness" },
  ask: "tool",
  options:
    id === "a" ? [{ id: "deny", label: "Deny", effect: "deny", remembers: false }] : [],
}))

const targets = permissionTargets({
  sessionId: server,
  permissions: asks.map((ask) => ({ ...ask })),
})

const view: ConversationView = {
  sessionId: server,
  title: null,
  agent: "codex",
  model: "gpt-5",
  approvalMode: "ask",
  approvalModes: [{ id: "ask", name: "Ask", description: "Ask first." }],
  revision: "one",
  truncated: false,
  queueComplete: true,
  transcriptState: "complete",
  artifacts: [],
  notes: [],
  unreadable: [],
  unreadableTruncated: false,
  messages: [],
  pending: [],
  reviewsWaiting: [],
  questionsWaiting: [],
  questions: [],
  tools: [],
  permissions: [...asks] as ConversationView["permissions"],
  lifecycle: { phase: "attached" },
  capabilities: {
    queue: true,
    steer: true,
    resume: true,
    permissions: true,
    imageInput: false,
    agentFeatures: {
      permissionDenial: "unknown",
      nativeHookSuppression: "unknown",
      compactionReporting: "unsupported_not_implemented",
      modelSwitchReporting: "unsupported_not_implemented",
      permissionDeferral: "unsupported_not_implemented",
      elicitationForwarding: "unknown",
      preToolPolicy: "unsupported_not_implemented",
      policyEndTurn: "unsupported",
      policyCloseSession: "unsupported",
      incomingElicitation: "unsupported",
      nativeHooks: "off",
    },
  },
}

async function fixture(
  outcomes: Readonly<Record<string, ControlOutcome>> = {},
  gates: Readonly<Record<string, Promise<void>>> = {},
  words: Promise<void>[] = [],
  listed = view,
) {
  const calls: string[] = []
  const modes: string[] = []
  const given: (readonly [string, string | undefined])[] = []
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
        answer: async (target, optionId) => {
          given.push([target.permissionId, optionId])
          await settle(target.permissionId)
        },
        cancel: async (target) => {
          given.push([target.permissionId, undefined])
          await settle(target.permissionId)
        },
        submit: vi.fn(async (prepared) => {
          calls.push("words")
          await words.shift()
          modes.push(preparedSubmissionFields(prepared).mode)
          return echo.submit(prepared)
        }),
        follow: (_id: string, follower: ConversationFollower) => {
          queueMicrotask(() => follower.view(listed))
          return () => {}
        },
      },
    }),
  )
  store.dispatch(bindConversation({ id: "c0", serverId: server }))
  await store.dispatch(followConversation("c0"))
  const chat = () => store.getState().conversation.conversations[0]!
  const send = (words: string, more: Partial<SendDraftArg> = {}) => {
    if (!more.besideDraft) store.dispatch(setDraft({ draft: textContent(words) }))
    return store.dispatch(sendDraft({ id: "c0", content: textContent(words), ...more }))
  }
  return { store, calls, modes, given, chat, send }
}

const answering = { besideDraft: true, answersAsk: "f".repeat(32) } as const

it("[PANELASK-005|test|words-turn-down] words turn down every loaded question and steer the agent", async () => {
  const { given, modes, send } = await fixture()
  await send("look it up yourself")
  expect(given).toEqual([
    ["a", "deny"],
    ["b", undefined],
  ])
  expect(modes).toEqual(["steering"])
})

it("[PANELASK-005|test|every-way-of-sending] Send again turns questions down, and an answer to the agent's own question does not", async () => {
  const again = await fixture()
  await again.send("again", { besideDraft: true })
  expect(again.calls).toEqual(["a", "b", "words"])
  const answer = await fixture()
  await answer.send("Yes", answering)
  expect(answer.calls).toEqual(["words"])
  expect(answer.modes).toEqual(["queued"])
})

it("[PANELASK-005|test|every-way-of-sending] Retry turns down what is still waiting", async () => {
  const outcomes: Record<string, ControlOutcome> = { b: "refused" }
  const { store, calls, chat, send } = await fixture(outcomes)
  await send("not that one")
  expect(calls).toEqual(["a", "b"])
  delete outcomes.b
  const failed = chat().draftTurn
  if (!failed) throw new Error("the words were not kept")
  await store.dispatch(retryFailedTurn({ id: "c0", turnId: failed }))
  expect(calls).toEqual(["a", "b", "a", "b", "words"])
})

it("[PANELASK-005|test|words-after-the-answers] sends the words once every question is turned down", async () => {
  let open = () => {}
  const gate = new Promise<void>((done) => {
    open = done
  })
  const { calls, chat, send } = await fixture({}, { a: gate })
  const sent = send("look it up yourself")
  await vi.waitFor(() => expect(chat().controlPending).toBe(true))
  open()
  await sent
  expect(calls).toEqual(["a", "b", "words"])
  expect(chat().controlPending).toBe(false)
  expect(chat().draft).toEqual([])
})

it("[PANELASK-005|test|asked-again-after-a-lost-reply] asking again about an unconfirmed message leaves newer questions waiting", async () => {
  const lost = Promise.reject(new Error("the reply was lost"))
  lost.catch(() => {})
  const listed = { ...view, permissions: [] as ConversationView["permissions"] }
  const { store, calls, chat, send } = await fixture({}, {}, [lost], listed)
  await send("go on")
  const sent = chat().turns.find((turn) => turn.from === "user")
  if (sent?.from !== "user" || !sent.turnId) throw new Error("no message was sent")
  expect(sent.receipt).toBe("unknown")
  listed.permissions = view.permissions
  listed.revision = "two"
  await store.dispatch(followConversation("c0"))
  expect(chat().remote?.permissions).toHaveLength(2)
  await store.dispatch(
    controlConversation({
      id: "c0",
      control: {
        kind: "retry",
        target: executionTargets({
          sessionId: server,
          messages: [{ turnId: sent.turnId }],
          pending: [],
        })[0]!,
      },
    }),
  )
  expect(calls).toEqual(["words", "words"])
})

it.each(["settled", "applied"] as const)(
  "[PANELASK-005|test|already-answered] a question that is %s does not hold the words back",
  async (outcome) => {
    const { calls, send } = await fixture({ a: outcome })
    await send("go on")
    expect(calls).toEqual(["a", "b", "words"])
  },
)

it.each(["refused", "unknown"] as const)(
  "[PANELASK-005|test|words-come-back] keeps the words when a question could not be turned down (%s)",
  async (outcome) => {
    const { calls, chat, send } = await fixture({ b: outcome })
    await send("not that one")
    expect(calls).toEqual(["a", "b"])
    expect(contentText(chat().draft)).toBe("not that one")
    expect(chat().controlPending).toBe(false)
    expect(chat().error).toBeDefined()
  },
)

it("[PANELASK-002|test|allow-all-stops-at-a-failure] several answers stop at the first that is refused", async () => {
  const { store, calls, chat } = await fixture({ a: "refused" })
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
  const { store, calls, chat } = await fixture({ a: "settled" })
  await store.dispatch(
    controlConversation({
      id: "c0",
      control: { kind: "answer", answers: targets.map((target) => ({ target })) },
    }),
  )
  expect(calls).toEqual(["a", "b"])
  expect(chat().error).toBeUndefined()
})

async function held() {
  let open = () => {}
  const gate = new Promise<void>((done) => {
    open = done
  })
  const chat = await fixture({}, { a: gate })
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
  "[PANELASK-005|test|words-stop-an-answer-on-its-way] words sent during Allow all stop it before the next question (other words: %s)",
  async (other) => {
    const { calls, chat, send, open, allowing } = await held()
    await vi.waitFor(() => expect(calls).toEqual(["a"]))
    const sent = send("stop, do something else", other ? {} : answering)
    await new Promise((done) => setTimeout(done))
    expect(calls).toEqual(["a"])
    open()
    await Promise.all([allowing, sent])
    expect(calls).toEqual(other ? ["a", "a", "b", "words"] : ["a", "words"])
    expect(chat().controlPending).toBe(false)
  },
)

it("[PANELASK-005|test|two-messages-keep-their-order] a second message waits for the first and its answers", async () => {
  const { calls, chat, send, open, allowing } = await held()
  await vi.waitFor(() => expect(calls).toEqual(["a"]))
  const first = send("one")
  const second = send("two")
  const third = send("three", answering)
  open()
  await Promise.all([allowing, first, second, third])
  expect(calls).toEqual(["a", "a", "b", "words", "a", "b", "words", "words"])
  const said = chat().turns.flatMap((turn) =>
    turn.from === "user" ? [contentText(turn.content)] : [],
  )
  expect(said).toEqual(["one", "two", "three"])
  expect(chat().controlPending).toBe(false)
})

it("[QUOTE-005|test|unsent-reply-stays] words said beside the draft are taken only when they can go", async () => {
  const { store, calls, chat } = await fixture()
  store.dispatch(setDraft({ draft: textContent("half a thought") }))
  const say = (connected: boolean, id = "c0") =>
    store.dispatch(sayBesideDraft({ id, content: textContent("why?"), connected }))
  expect(say(true, "gone")).toBe(false)
  expect(say(false)).toBe(false)
  await vi.waitFor(() => expect(chat().error).toMatch(/Not connected/))
  expect(calls).toEqual([])
  expect(say(true)).toBe(true)
  await vi.waitFor(() => expect(calls).toContain("words"))
  expect(chat().draft).toEqual(textContent("half a thought"))
})

it("[PANELASK-019|test|sent-again-is-the-answer] words sent again while a decision waits are its answer from the start", async () => {
  const { store, chat } = await fixture()
  const asked = { askId: "a".repeat(32), question: "Ship?", options: ["Ship"] }
  store.dispatch(
    sayBesideDraft({ id: "c0", content: textContent("Ship"), connected: true, asked }),
  )
  expect(chat().turns.at(-1)).toMatchObject({ answered: { ...asked, picked: 0 } })
})
