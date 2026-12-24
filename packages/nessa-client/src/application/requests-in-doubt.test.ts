import { describe, expect, it } from "vitest"
import { CallFailed, Refusal } from "./call-errors.js"
import { clientChat } from "./client-chat.js"
import { prepareSubmission, type SubmissionInput } from "./prepared-submission.js"
import { RequestsInDoubt } from "./requests-in-doubt.js"
import { answeringClient, refusing } from "../entrances/testing.js"
import { ConversationErrorCode } from "../generated/product.js"

const chat = "00000000-0000-4000-8000-000000000001"
const other = "00000000-0000-4000-8000-000000000002"
const message = (over: Partial<SubmissionInput> = {}) =>
  prepareSubmission({
    conversationId: chat,
    executionId: "turn",
    requestId: "one",
    mode: "steering",
    text: "Hello",
    ...over,
  })
const refused = () =>
  new Refusal("conversation.steer", "revoked", "no", { message: "revoked", listed: true })
const lost = () => new CallFailed("conversation.steer", "lost", "unknown")

const failed = (call: Promise<unknown>) =>
  call.then(
    () => undefined,
    (error: unknown) => (error as { applied: string }).applied,
  )

function sending(...answers: readonly Error[]) {
  const left = [...answers]
  const { send } = clientChat(
    { request: () => Promise.reject(left.shift()) } as never,
    1_000,
  )
  return (over?: Partial<SubmissionInput>) => failed(send(message(over)))
}

describe("whether a failed chat command may have happened", () => {
  it("[CALL-011|test|only-what-the-gateway-said] is what the gateway said, whatever the code", async () => {
    for (const code of [...Object.values(ConversationErrorCode), "not_taught"])
      for (const applied of ["no", "unknown"] as const) {
        const client = answeringClient({
          "conversation.steer": () => {
            throw refusing(code, { applied })
          },
        })
        expect(await failed(client.chat.send(message())), code).toBe(applied)
      }
  })

  it.each(["not_connected", "too_large"] as const)(
    "[CALL-011|test|never-sent] is no when the client never sent it: %s",
    async (reason) => {
      const send = sending(new CallFailed("conversation.steer", reason, "no"), refused())
      expect(await send()).toBe("no")
      expect(await send()).toBe("no")
    },
  )

  it("[CALL-011|test|another-request] says nothing of another request or another chat", async () => {
    const send = sending(lost(), refused(), refused())
    expect(await send()).toBe("unknown")
    expect(await send({ requestId: "two", executionId: "another" })).toBe("no")
    expect(await send({ conversationId: other })).toBe("no")
  })

  it("[CALL-011|test|leaves-nothing-behind] remembers a thousand IDs, the oldest going first", async () => {
    const doubts = new RequestsInDoubt()
    const ask = (requestId: string, cause: Refusal | CallFailed) =>
      failed(
        doubts.ask(
          { conversationId: chat, requestId },
          () => Promise.reject(cause),
          (_failure, inDoubt) => (inDoubt ? lost() : cause),
        ),
      )
    for (let at = 0; at <= 1_000; at += 1) await ask(`${at}`, lost())
    expect(await ask("0", refused())).toBe("no")
    expect(await ask("1", refused())).toBe("unknown")
  })
})
