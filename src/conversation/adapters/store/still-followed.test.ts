import { expect, it } from "vitest"
import { createDependencies } from "../../../composition/dependencies"
import { makeStore } from "../../../store"
import { SubmissionRefusedError, type ConversationEffects } from "../../application/ports"
import type { ConversationView } from "../../application/view"
import { textContent } from "../../model"
import { scenarioEffects } from "../scenario/effects"
import { followConversation, pickAccess, sendDraft } from "./slice"

function held() {
  let resolve = () => {}
  const promise = new Promise<void>((done) => (resolve = done))
  return { promise, resolve }
}

const refusals = {
  "refused-while-access-changes": () => new SubmissionRefusedError("agent-unavailable"),
  "unanswered-while-access-changes": () => new Error("socket closed"),
}

it.each(Object.entries(refusals))(
  "[CHATCORE-007|test|%s] a chat is followed again after its message failed",
  async (_, refusal) => {
    const effects = scenarioEffects("echo")
    const access = held()
    const sent = held()
    let isRefusing = false
    let tell: ((view: ConversationView) => void) | undefined
    let seen: ConversationView | undefined
    const store = makeStore(
      createDependencies({
        conversation: {
          ...effects,
          follow: (id, follower: Parameters<ConversationEffects["follow"]>[1]) => {
            tell = (view) => {
              seen = view
              follower.view(view)
            }
            return effects.follow(id, { ...follower, view: tell })
          },
          setApprovalMode: async (_id, mode) => {
            await access.promise
            return mode
          },
          submit: async (prepared) => {
            if (!isRefusing) return effects.submit(prepared)
            sent.resolve()
            throw refusal()
          },
        },
      }),
    )
    const chat = () => store.getState().conversation.conversations[0]
    await store.dispatch(sendDraft({ content: textContent("hello") }))
    await store.dispatch(followConversation("c0"))
    isRefusing = true
    const pick = store.dispatch(pickAccess({ id: "c0", mode: "full" }))
    await expect.poll(() => chat()?.controlPending).toBe(true)
    const send = store.dispatch(sendDraft({ content: textContent("second") }))
    access.resolve()
    await sent.promise
    await Promise.all([pick, send])

    expect(chat()?.controlPending).toBe(false)
    if (!seen) throw new Error("The chat was never read.")
    tell?.({ ...seen, revision: "newer", title: "A newer title" })
    expect(chat()).toMatchObject({ revision: "newer", title: "A newer title" })
  },
)
