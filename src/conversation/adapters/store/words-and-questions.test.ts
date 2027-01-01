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
  SubmissionRefusedError,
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
        answer: async (target) => {
          await settle(target.permissionId)
        },
        cancel: async (target) => {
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
  return { store, calls, modes, chat, send }
}

const answering = { besideDraft: true, answersAsk: "f".repeat(32) } as const

it.each([
  ["typed", {}, "queued"],
  ["typed while the agent can take it at once", { steering: true }, "steering"],
  ["sent beside the draft", { besideDraft: true }, "queued"],
  ["an answer to the agent's own question", answering, "queued"],
] as const)(
  "[PANELASK-005|test|every-way-of-sending] words leave every question waiting: %s",
  async (_name, more, mode) => {
    const { chat, calls, modes, send } = await fixture()
    await send("look it up yourself", more)
    expect(calls).toEqual(["words"])
    expect(modes).toEqual([mode])
    expect(chat().remote?.permissions).toHaveLength(2)
    expect(chat().draft).toEqual([])
  },
)

it("[PANELASK-005|test|every-way-of-sending] Send again leaves every question waiting", async () => {
  const { store, calls, chat, send } = await fixture({}, {}, [
    Promise.reject(new SubmissionRefusedError("agent-unavailable")),
  ])
  await send("not that one")
  const failed = chat().turns.find((turn) => turn.from === "user")
  expect(failed).toMatchObject({ receipt: "failed" })
  await store.dispatch(retryFailedTurn({ id: "c0", turnId: failed!.id }))
  expect(calls).toEqual(["words", "words"])
  expect(chat().remote?.permissions).toHaveLength(2)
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
  "[PANELASK-005|test|words-stop-an-answer-on-its-way] words sent during Allow all leave the next question waiting (other words: %s)",
  async (other) => {
    const { calls, chat, send, open, allowing } = await held()
    await vi.waitFor(() => expect(calls).toEqual(["a"]))
    const sent = send("stop, do something else", other ? {} : answering)
    await new Promise((done) => setTimeout(done))
    expect(calls).toEqual(["a"])
    open()
    await Promise.all([allowing, sent])
    expect(calls).toEqual(["a", "words"])
    expect(chat().controlPending).toBe(false)
  },
)

it("[PANELASK-005|test|two-messages-keep-their-order] messages sent behind an answer go in order", async () => {
  const { calls, chat, send, open, allowing } = await held()
  await vi.waitFor(() => expect(calls).toEqual(["a"]))
  const first = send("one")
  const second = send("two")
  const third = send("three", answering)
  open()
  await Promise.all([allowing, first, second, third])
  expect(calls).toEqual(["a", "words", "words", "words"])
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
