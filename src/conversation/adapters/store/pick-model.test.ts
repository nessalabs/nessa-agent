import { prepareSubmission, preparedSubmissionFields } from "@nessa/client/internal"
import { expect, it, vi } from "vitest"
import type { ModelRequest } from "../../../chat-core"
import { createDependencies } from "../../../composition/dependencies"
import { makeStore } from "../../../store"
import { heldWork } from "../../application/held-work"
import { ModelChangeFailedError } from "../../application/ports"
import { waitingMessageDue } from "../../application/queries/model-pick"
import { textContent, type UserTurn } from "../../model"
import { pendingSwitch, shownModel, takesImages } from "../../model/model-pick"
import { scenarioEffects } from "../scenario/effects"
import {
  chooseModel,
  followConversation,
  refollowConversation,
  setDraft,
  sendDraft,
  sendWaiting,
  takeBackWork,
  waitingTakenBack,
} from "./slice"

const ASTRA = { agent: "codex", modelId: "gpt-6-astra" }
const OPUS = { agent: "claude", modelId: "opus" }
const FIRST = { agent: "scenario", modelId: "scenario" }

async function startedChat() {
  const effects = scenarioEffects("echo")
  const gateway = {
    working: false,
    log: [] as string[],
    requests: [] as ModelRequest[],
    answers: [] as (() => Promise<void>)[],
    reads: true,
    revision: 0,
    saidElsewhere: (sessionId: string, text: string) =>
      effects.submit(
        prepareSubmission({
          sessionId,
          turnId: crypto.randomUUID(),
          requestId: crypto.randomUUID(),
          mode: "queued",
          text,
        }),
      ),
  }
  const dependencies = () =>
    createDependencies({
      conversation: {
        ...effects,
        follow: (id, follower) =>
          effects.follow(id, {
            ...follower,
            view: (view) =>
              gateway.reads
                ? follower.view({
                    ...view,
                    revision: `${view.revision}.${gateway.revision}`,
                    pending: gateway.working
                      ? [
                          {
                            turnId: "busy",
                            text: "busy",
                            attachments: [],
                            files: [],
                            mode: "queued",
                          },
                        ]
                      : [],
                  })
                : follower.failed("unavailable"),
          }),
        changeModel: async (id, request) => {
          gateway.requests.push(request)
          await gateway.answers.shift()?.()
          gateway.log.push(`model ${request.selection.modelId}`)
          return effects.changeModel(id, request)
        },
        submit: async (input) => {
          const { text, ifSelection } = preparedSubmissionFields(input)
          gateway.log.push(ifSelection ? `${text} on ${ifSelection.model}` : text)
          return effects.submit(input)
        },
      },
    })
  const store = makeStore(dependencies())
  const chat = () => store.getState().conversation.conversations[0]!
  const say = (text: string) =>
    store.dispatch(sendDraft({ id: "c0", content: textContent(text) }))
  const pick = ({ agent, modelId }: typeof ASTRA) =>
    store.dispatch(chooseModel({ agent, model: modelId, approvalMode: "ask" }))
  const works = async (working: boolean) => {
    gateway.working = working
    gateway.revision += 1
    await store.dispatch(refollowConversation("c0"))
  }
  const drain = async () => {
    while (waitingMessageDue(chat())) await store.dispatch(sendWaiting({ id: "c0" }))
  }
  const said = () =>
    chat()
      .turns.filter((turn): turn is UserTurn => turn.from === "user")
      .map((turn) => turn.receipt)
  await say("hello")
  gateway.log.length = 0
  return { store, gateway, chat, say, pick, works, drain, said, dependencies }
}

const refuse =
  (code: string, uncertain = false) =>
  async () => {
    throw new ModelChangeFailedError(uncertain, code)
  }

it("[CHATCORE-004|test|same-chat] a pick stays in its chat and the next message makes it", async () => {
  const { store, gateway, chat, say, pick } = await startedChat()
  pick(ASTRA)
  expect(store.getState().conversation.conversations).toHaveLength(1)
  expect(shownModel(chat())).toEqual(ASTRA)
  expect(pendingSwitch(chat())).toEqual({ from: FIRST, to: ASTRA })
  expect(gateway.requests).toEqual([])
  await say("go")
  expect(gateway.log).toEqual(["model gpt-6-astra", "go on gpt-6-astra"])
  expect(chat().stagedModel).toBeUndefined()
  expect(pendingSwitch(chat())).toBeUndefined()
  expect(chat().modelAsked).toBeUndefined()
  expect(shownModel(chat())).toEqual(ASTRA)
  await say("more")
  expect(gateway.log.at(-1)).toBe("more")
})

it("[CHATCORE-004|test|picked-back] picking the model the chat runs on leaves nothing to change", async () => {
  const { gateway, chat, say, pick } = await startedChat()
  pick(ASTRA)
  pick(FIRST)
  expect(chat().stagedModel).toBeUndefined()
  await say("go")
  expect(gateway.log).toEqual(["go"])
})

it("[CHATCORE-005|test|waits-in-order] messages wait for the running turn and go in order on the picked model", async () => {
  const { gateway, chat, say, pick, works, drain, said } = await startedChat()
  await works(true)
  pick(ASTRA)
  await say("one")
  await say("two")
  pick(OPUS)
  await say("three")
  expect(gateway.log).toEqual([])
  expect(said()).toEqual(["delivered", "queued", "waiting", "waiting", "waiting"])
  await drain()
  expect(gateway.log).toEqual([])
  await works(false)
  await drain()
  expect(gateway.log).toEqual([
    "model gpt-6-astra",
    "one on gpt-6-astra",
    "two on gpt-6-astra",
    "model opus",
    "three on opus",
  ])
  expect(chat().stagedModel).toBeUndefined()
})

it("[PANELASK-019|test|one-answer-for-a-decision] words that wait for another model keep the decision they were sent to", async () => {
  const { store, chat, pick, works, drain } = await startedChat()
  const asked = { askId: "a".repeat(32), question: "Ship?", options: ["Ship"] }
  const last = () =>
    chat()
      .turns.filter((turn) => turn.from === "user")
      .at(-1)
  await works(true)
  pick(ASTRA)
  await store.dispatch(sendDraft({ id: "c0", content: textContent("Ship"), asked }))
  expect(last()).toMatchObject({ receipt: "waiting", sentWhileAsked: asked })
  expect(last()).not.toHaveProperty("answered")
  const whenSent: unknown[] = []
  const stop = store.subscribe(() => {
    const turn = last()
    if (turn?.from === "user" && turn.receipt === "sending")
      whenSent.push(turn.sentWhileAsked)
  })
  await works(false)
  await drain()
  stop()
  expect(whenSent[0]).toEqual(asked)
})

it("[CHATCORE-005|test|busy-after-all] a turn the chat did not show yet makes the message wait again", async () => {
  const { gateway, say, pick, works, drain, said } = await startedChat()
  gateway.answers.push(refuse("turn_running"))
  pick(ASTRA)
  await say("go")
  expect(said().at(-1)).toBe("waiting")
  await drain()
  expect(gateway.requests).toHaveLength(1)
  await works(true)
  await drain()
  await works(false)
  await drain()
  expect(gateway.log).toEqual(["model gpt-6-astra", "go on gpt-6-astra"])
})

it("[CHATCORE-006|test|refused] a refused change drops the pick, gives the words back and says why", async () => {
  const { gateway, chat, say, pick, works, drain, said } = await startedChat()
  await works(true)
  pick(ASTRA)
  await say("one")
  await say("two")
  gateway.answers.push(refuse("agent_sign_in_required"))
  await works(false)
  await drain()
  expect(gateway.log).toEqual([])
  expect(said()).toEqual(["delivered", "failed", "failed"])
  expect(chat().stagedModel).toBeUndefined()
  expect(shownModel(chat())).toEqual(FIRST)
  expect(chat().draft).toEqual(textContent("one"))
  expect(chat().error).toBe(
    "Codex isn’t signed in where this chat runs. Sign it in there, then choose it again.",
  )
  await say("on the old one")
  expect(gateway.log).toEqual(["on the old one"])
})

it("[CHATCORE-006|test|unknown] a lost answer keeps the pick and the next send asks with the same request", async () => {
  const { gateway, chat, say, pick } = await startedChat()
  gateway.answers.push(refuse("model_change_uncertain", true))
  pick(ASTRA)
  await say("go")
  expect(gateway.log).toEqual([])
  expect(chat().draft).toEqual(textContent("go"))
  expect(chat().error).toBe("The model change isn’t confirmed. Sending checks it first.")
  pick(FIRST)
  expect(chat().stagedModel).toEqual(FIRST)
  pick(ASTRA)
  await say("go")
  expect(gateway.requests[1]).toEqual(gateway.requests[0])
  expect(gateway.log).toEqual(["model gpt-6-astra", "go on gpt-6-astra"])
})

it("[CHATCORE-006|test|not-read-again] nothing is sent when the chat cannot be read after the change", async () => {
  const { gateway, chat, say, pick, said } = await startedChat()
  gateway.answers.push(async () => void (gateway.reads = false))
  pick(ASTRA)
  await say("go")
  expect(gateway.log).toEqual(["model gpt-6-astra"])
  expect(said().at(-1)).toBe("failed")
  expect(chat().draft).toEqual(textContent("go"))
})

it("[CHATCORE-005|test|taken-back] taking the picking message back leaves the change to the next one", async () => {
  const { store, gateway, chat, say, pick, works, drain } = await startedChat()
  await works(true)
  pick(ASTRA)
  await say("one")
  await say("two")
  store.dispatch(waitingTakenBack({ id: "c0", turnId: chat().turns.at(-2)!.id }))
  expect(chat().draft).toEqual(textContent("one"))
  await works(false)
  await drain()
  expect(gateway.log).toEqual(["model gpt-6-astra", "two on gpt-6-astra"])
})

it("[CHATCORE-006|test|refused] a message written while the change is asked for comes back with it", async () => {
  const { gateway, chat, say, pick, said } = await startedChat()
  let answer = () => {}
  gateway.answers.push(async () => {
    await new Promise<void>((done) => (answer = done))
    await refuse("model_unavailable")()
  })
  pick(ASTRA)
  const first = say("one")
  await new Promise((done) => setTimeout(done))
  expect(chat().modelAsked?.state).toBe("asking")
  await say("two")
  answer()
  await first
  expect(said()).toEqual(["delivered", "failed", "failed"])
  expect(chat().error).toBe("This model isn’t available. Choose another model.")
  expect(gateway.log).toEqual([])
})

it("[CHATCORE-005|test|taken-back] a message taken back before its change is asked for asks for nothing", async () => {
  const { store, gateway, chat, say, pick } = await startedChat()
  pick(ASTRA)
  const sending = say("one")
  store.dispatch(waitingTakenBack({ id: "c0", turnId: chat().turns.at(-1)!.id }))
  await sending
  expect(gateway.requests).toEqual([])
  expect(chat().draft).toEqual(textContent("one"))
  expect(chat().stagedModel).toEqual(ASTRA)
  expect(chat().controlPending).toBe(false)
})

it("[CHATCORE-005|test|taken-back] while a change is asked for, only the message it is for stays", async () => {
  const { store, gateway, chat, say, pick } = await startedChat()
  let answer = () => {}
  gateway.answers.push(() => new Promise<void>((done) => (answer = done)))
  pick(ASTRA)
  const first = say("one")
  await vi.waitFor(() => expect(chat().modelAsked?.state).toBe("asking"))
  pick(OPUS)
  await say("two")
  const [one, two] = chat().turns.slice(-2)
  store.dispatch(waitingTakenBack({ id: "c0", turnId: one!.id }))
  expect(chat().turns).toContain(one)
  store.dispatch(waitingTakenBack({ id: "c0", turnId: two!.id }))
  expect(chat().draft).toEqual(textContent("two"))
  answer()
  await first
  expect(gateway.log).toEqual(["model gpt-6-astra", "one on gpt-6-astra"])
  expect(chat().stagedModel).toEqual(OPUS)
})

it("[CHATCORE-005|test|never-waits] a spoken message takes the pick at rest and never waits for it", async () => {
  const { store, gateway, chat, pick, works, say } = await startedChat()
  const speak = (text: string) =>
    store.dispatch(
      sendDraft({
        id: "c0",
        content: textContent(text),
        besideDraft: true,
        leavesAsks: true,
        neverWaits: true,
      }),
    )
  await works(true)
  pick(ASTRA)
  await say("waits")
  await speak("now")
  expect(gateway.log).toEqual(["now"])
  store.dispatch(waitingTakenBack({ id: "c0", turnId: chat().turns.at(-1)!.id }))
  await works(false)
  await speak("at rest")
  expect(gateway.log).toEqual(["now", "model gpt-6-astra", "at rest on gpt-6-astra"])
})

it("[CHATCORE-005|test|kept-over-a-restart] a waiting message and its pick outlive the panel opening again", async () => {
  const { gateway, store, say, pick, works, dependencies } = await startedChat()
  await works(true)
  pick(ASTRA)
  await say("one")
  const held = JSON.parse(JSON.stringify(heldWork(store.getState().conversation, [])))
  gateway.working = false
  const reopened = makeStore(dependencies())
  await reopened.dispatch(takeBackWork(held))
  const id = reopened.getState().conversation.activeId
  const chat = () => reopened.getState().conversation.conversations[0]!
  expect(shownModel(chat())).toEqual(ASTRA)
  expect(waitingMessageDue(chat())).toBe(false)
  await reopened.dispatch(refollowConversation(id))
  await reopened.dispatch(sendWaiting({ id }))
  expect(gateway.log).toEqual(["model gpt-6-astra", "one on gpt-6-astra"])
})

it("[CHATCORE-004|test|not-made-yet] a chat the gateway never made starts on the pick", async () => {
  const effects = scenarioEffects("echo")
  const made: (string | undefined)[] = []
  const store = makeStore(
    createDependencies({
      conversation: {
        ...effects,
        create: async (id, selection) => {
          made.push(selection?.model)
          if (made.length === 1) throw new Error("not set up")
          return effects.create(id, selection)
        },
      },
    }),
  )
  const content = textContent("hello")
  await store.dispatch(sendDraft({ id: "c0", content }))
  store.dispatch(
    chooseModel({ agent: "codex", model: ASTRA.modelId, approvalMode: "ask" }),
  )
  await store.dispatch(sendDraft({ id: "c0", content }))
  const chat = store.getState().conversation.conversations[0]!
  expect(made).toEqual([undefined, ASTRA.modelId])
  expect(chat.remote?.model).toBe(ASTRA.modelId)
  expect(chat.stagedModel).toBeUndefined()
})

it("[CHATCORE-006|test|still-followed] the chat is still followed after a refused change", async () => {
  const { store, gateway, chat, say, pick } = await startedChat()
  await store.dispatch(followConversation("c0"))
  gateway.answers.push(refuse("model_unavailable"))
  pick(ASTRA)
  await say("go")
  await gateway.saidElsewhere(chat().serverConversationId!, "from the window")
  await new Promise((done) => setTimeout(done))
  expect(
    chat().turns.some(
      (turn) => turn.from === "assistant" && turn.text === "from the window",
    ),
  ).toBe(true)
})

it("[CHATCORE-005|test|waits-in-order] a message sent again waits behind the newer pick", async () => {
  const { store, gateway, chat, say, pick, works, drain } = await startedChat()
  gateway.answers.push(refuse("model_unavailable"))
  pick(ASTRA)
  await say("two")
  const failed = chat().turns.at(-1)!.id
  store.dispatch(setDraft({ id: "c0", draft: [] }))
  await works(true)
  pick(OPUS)
  await store.dispatch(
    sendDraft({ id: "c0", content: textContent("one"), besideDraft: true }),
  )
  await store.dispatch(
    sendDraft({ id: "c0", content: textContent("two"), retryTurnId: failed }),
  )
  await works(false)
  await drain()
  expect(gateway.log).toEqual(["model opus", "one on opus", "two on opus"])
})

it("[CHATCORE-005|test|never-waits] a spoken message that finds the agent busy leaves the waiting one its pick", async () => {
  const { store, gateway, say, pick, works, drain, said } = await startedChat()
  let answer = () => {}
  gateway.answers.push(async () => {
    await new Promise<void>((done) => (answer = done))
    await refuse("turn_running")()
  })
  pick(ASTRA)
  const spoken = store.dispatch(
    sendDraft({
      id: "c0",
      content: textContent("spoken"),
      besideDraft: true,
      neverWaits: true,
    }),
  )
  await new Promise((done) => setTimeout(done))
  await say("typed")
  answer()
  await spoken
  expect(said()).toEqual(["delivered", "failed", "waiting"])
  await works(false)
  await drain()
  expect(gateway.log).toEqual(["model gpt-6-astra", "typed on gpt-6-astra"])
})

it("[CHATCORE-005|test|picture-for-the-picked-agent] a picture is held back by the running agent only until another is picked", async () => {
  const { chat, pick } = await startedChat()
  const blind = () => {
    const { remote, ...rest } = chat()
    return {
      ...rest,
      remote: {
        ...remote!,
        capabilities: { ...remote!.capabilities, imageInput: false },
      },
    }
  }
  expect(takesImages(blind())).toBe(false)
  pick(ASTRA)
  expect(takesImages(blind())).toBe(true)
})

it("[CHATCORE-005|test|taken-back] a message whose picture can't go back in the message box stays", async () => {
  const { store, chat, say, pick, works } = await startedChat()
  await works(true)
  pick(ASTRA)
  await store.dispatch(
    sendDraft({
      id: "c0",
      besideDraft: true,
      content: [
        ...textContent("look"),
        {
          type: "image-reference",
          digest: `sha256:${"a".repeat(64)}`,
          mediaType: "image/png",
          size: 4,
        },
      ],
    }),
  )
  await say("next")
  const pictured = chat().turns.at(-2)!
  expect(pictured).toMatchObject({ receipt: "waiting" })
  store.dispatch(waitingTakenBack({ id: "c0", turnId: pictured.id }))
  expect(chat().turns).toContain(pictured)
})
