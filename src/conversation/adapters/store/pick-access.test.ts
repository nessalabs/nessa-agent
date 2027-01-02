import { expect, it } from "vitest"
import { createDependencies } from "../../../composition/dependencies"
import { makeStore } from "../../../store"
import { heldAccessDue } from "../../application/queries/access-pick"
import { ControlFailedError } from "../../application/ports"
import { textContent, type ApprovalMode, type CommandFailure } from "../../model"
import { scenarioEffects } from "../scenario/effects"
import {
  applyHeldAccess,
  pickAccess,
  refollowConversation,
  sendDraft,
  showError,
} from "./slice"

type Refusal = CommandFailure | undefined

async function chatAtWork(refuses?: { with: Refusal }) {
  const gateway = {
    runsAt: "ask" as ApprovalMode,
    queued: true,
    asked: [] as ApprovalMode[],
    refuses,
    unread: false,
    whenAsked: (): unknown => undefined,
  }
  const effects = scenarioEffects("echo")
  let revision = 0
  const store = makeStore(
    createDependencies({
      conversation: {
        ...effects,
        follow: (id, follower) => {
          if (gateway.unread) {
            queueMicrotask(() => follower.failed("unavailable", new Error("lost")))
            return () => {}
          }
          return effects.follow(id, {
            ...follower,
            view: (view) =>
              follower.view({
                ...view,
                revision: `r${(revision += 1)}`,
                approvalMode: gateway.runsAt,
                pending: gateway.queued
                  ? [
                      {
                        turnId: "next",
                        text: "next",
                        attachments: [],
                        files: [],
                        mode: "queued",
                      },
                    ]
                  : [],
              }),
          })
        },
        setApprovalMode: async (_id, mode) => {
          gateway.asked.push(mode)
          gateway.whenAsked()
          if (gateway.refuses)
            throw new ControlFailedError(gateway.refuses.with, "refused")
          gateway.runsAt = mode
          return mode
        },
      },
    }),
  )
  await store.dispatch(sendDraft({ content: textContent("hello") }))
  await store.dispatch(refollowConversation("c0"))
  const chat = () => store.getState().conversation.conversations[0]!
  const comesToRest = async () => {
    gateway.queued = false
    await store.dispatch(refollowConversation("c0"))
  }
  const pick = (mode: ApprovalMode) => store.dispatch(pickAccess({ id: "c0", mode }))
  return { store, gateway, chat, comesToRest, pick }
}

it("sends a pick at once while the agent works", async () => {
  const { gateway, chat, pick } = await chatAtWork()
  expect(chat().phase).not.toBe("idle")
  await pick("full")
  expect(gateway.asked).toEqual(["full"])
  expect(chat().remote?.approvalMode).toBe("full")
  expect(chat().accessHeld).toBeUndefined()
})

for (const failure of ["approval-mode-not-applied", "turn-running"] as const)
  it(`[ACCESS-008|test|kept-while-messages-wait] keeps a pick refused with ${failure} until the chat is at rest`, async () => {
    const { store, gateway, chat, comesToRest, pick } = await chatAtWork({
      with: failure,
    })
    await pick("full")
    expect(chat().accessHeld).toEqual({ mode: "full", from: "ask" })
    expect(chat().error).toBeUndefined()
    expect(heldAccessDue(chat())).toBe(false)
    await store.dispatch(applyHeldAccess("c0"))
    expect(gateway.asked).toEqual(["full"])

    gateway.refuses = undefined
    await comesToRest()
    expect(heldAccessDue(chat())).toBe(true)
    await store.dispatch(applyHeldAccess("c0"))
    expect(gateway.asked).toEqual(["full", "full"])
    expect(chat().remote?.approvalMode).toBe("full")
    expect(chat().accessHeld).toBeUndefined()
  })

it("[ACCESS-008|test|refusal-at-rest-is-said] says a refusal that no work explains, and keeps nothing", async () => {
  const atRest = await chatAtWork({ with: "approval-mode-not-applied" })
  await atRest.comesToRest()
  await atRest.pick("full")
  expect(atRest.chat().accessHeld).toBeUndefined()
  expect(atRest.chat().failure).toBe("approval-mode-not-applied")

  const other = await chatAtWork({ with: "approval-mode-unavailable" })
  await other.pick("full")
  expect(other.chat().accessHeld).toBeUndefined()
  expect(other.chat().failure).toBe("approval-mode-unavailable")

  const again = await chatAtWork({ with: "approval-mode-not-applied" })
  await again.pick("full")
  await again.comesToRest()
  await again.store.dispatch(applyHeldAccess("c0"))
  expect(again.gateway.asked).toEqual(["full", "full"])
  expect(again.chat().accessHeld).toBeUndefined()
  expect(again.chat().failure).toBe("approval-mode-not-applied")
})

it("[ACCESS-008|test|dropped-by-another-change] drops what is kept for a change made elsewhere, or for the mode it runs at", async () => {
  const elsewhere = await chatAtWork({ with: "approval-mode-not-applied" })
  await elsewhere.pick("full")
  elsewhere.gateway.runsAt = "auto"
  await elsewhere.comesToRest()
  expect(elsewhere.chat().accessHeld).toBeUndefined()

  const back = await chatAtWork({ with: "approval-mode-not-applied" })
  await back.pick("full")
  await back.pick("ask")
  expect(back.chat().accessHeld).toBeUndefined()
  expect(back.gateway.asked).toEqual(["full"])
})

it("leaves another notice alone when it asks for a kept pick", async () => {
  const { store, gateway, chat, comesToRest, pick } = await chatAtWork({
    with: "turn-running",
  })
  await pick("auto")
  store.dispatch(showError({ id: "c0", message: "The last message was not sent." }))
  gateway.refuses = undefined
  await comesToRest()
  await store.dispatch(applyHeldAccess("c0"))
  expect(chat().remote?.approvalMode).toBe("auto")
  expect(chat().error).toBe("The last message was not sent.")
})

it("keeps a pick whose work ended, or began, before the refusal arrived", async () => {
  const ended = await chatAtWork({ with: "approval-mode-not-applied" })
  ended.gateway.whenAsked = () => (ended.gateway.queued = false)
  await ended.pick("full")
  expect(ended.chat().error).toBeUndefined()
  expect(heldAccessDue(ended.chat())).toBe(true)

  const began = await chatAtWork({ with: "approval-mode-not-applied" })
  await began.comesToRest()
  began.gateway.whenAsked = () => (began.gateway.queued = true)
  await began.pick("full")
  expect(began.chat().error).toBeUndefined()
  expect(began.chat().accessHeld).toEqual({ mode: "full", from: "ask" })
  expect(heldAccessDue(began.chat())).toBe(false)
})

it("forgets a kept pick once another is taken, also when the chat can't be read after it", async () => {
  const { gateway, chat, comesToRest, pick } = await chatAtWork({ with: "turn-running" })
  await pick("full")
  gateway.refuses = undefined
  gateway.whenAsked = () => (gateway.unread = true)
  await pick("auto")
  expect(chat().readError).toBe("unavailable")
  gateway.unread = false
  gateway.runsAt = "ask"
  await comesToRest()
  expect(chat().accessHeld).toBeUndefined()
  expect(gateway.asked).toEqual(["full", "auto"])
})

it("says what went wrong when the mode was taken but the rest was not, or the answer was lost", async () => {
  const taken = await chatAtWork({ with: "agent-unavailable" })
  taken.gateway.whenAsked = () => (taken.gateway.runsAt = "full")
  await taken.pick("full")
  expect(taken.chat().remote?.approvalMode).toBe("full")
  expect(taken.chat().failure).toBe("agent-unavailable")

  const lost = await chatAtWork({ with: "turn-running" })
  await lost.pick("full")
  lost.gateway.refuses = { with: "not-connected" }
  await lost.comesToRest()
  await lost.store.dispatch(applyHeldAccess("c0"))
  expect(lost.chat().accessHeld).toBeUndefined()
  expect(lost.chat().failure).toBe("not-connected")
})
