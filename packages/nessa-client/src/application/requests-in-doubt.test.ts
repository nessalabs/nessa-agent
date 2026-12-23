import { describe, expect, it } from "vitest"
import { NessaConversationMutationError } from "./conversation-mutation-error.js"
import { NessaSessionUnavailableError } from "./managed-session.js"
import { RequestsInDoubt } from "./requests-in-doubt.js"
import { NessaRequestTooLargeError } from "../ports/request-too-large-error.js"
import { NessaRpcError } from "../ports/rpc-error.js"
import { ConversationErrorCode } from "../generated/product.js"
import { createConversationApi } from "../presentation/conversation-api.js"
import { createMcpAppsApi } from "../presentation/mcp-apps-api.js"

const chat = "00000000-0000-4000-8000-000000000001"
const refused = (applied: "no" | "unknown", code = "revoked", details?: unknown) =>
  new NessaRpcError(code, code, details, undefined, applied)
const lost = () => new Error("connection lost")
const unsent = () => new NessaSessionUnavailableError()

function gateway(...answers: readonly unknown[]) {
  const left = [...answers]
  const api = createConversationApi(
    {
      request: async () => {
        const next = left.shift()
        if (next instanceof Error) throw next
        return next
      },
    },
    () => "generated",
  )
  const message = api.prepare(chat, "Hello", [], [], { requestId: "one" })
  return { api, send: () => api.submit(message) }
}

const failed = (call: Promise<unknown>) =>
  call.then(
    () => undefined,
    (error: unknown) => (error as { uncertain: boolean }).uncertain,
  )

describe("whether a failed chat command may have happened", () => {
  it("[CALL-011|test|only-what-the-gateway-said] is what the gateway said, whatever the code", async () => {
    for (const code of [...Object.values(ConversationErrorCode), "not_taught"])
      for (const applied of ["no", "unknown"] as const) {
        const { send } = gateway(refused(applied, code))
        expect(await failed(send()), code).toBe(applied === "unknown")
      }
  })

  it("[CALL-011|test|never-sent] is no when the client never sent it", async () => {
    const tooLarge = new NessaRequestTooLargeError("conversation.send", 9)
    for (const cause of [unsent(), tooLarge]) {
      const { send } = gateway(cause, refused("no"))
      expect(await failed(send())).toBe(false)
      expect(await failed(send())).toBe(false)
    }
  })

  it.each([
    ["a lost answer", lost()],
    ["a refusal that cannot tell", refused("unknown")],
    ["an answer that cannot be read", { unreadable: true }],
  ])(
    "[CALL-011|test|earlier-try-in-doubt] stays unknown after %s, until the request is answered",
    async (_name, first) => {
      const taken = { executionId: "generated", disposition: "queued" }
      const { send } = gateway(first, refused("no"), unsent(), taken, refused("no"))
      expect(await failed(send())).toBe(true)
      expect(await failed(send())).toBe(true)
      expect(await failed(send())).toBe(true)
      expect(await failed(send())).toBeUndefined()
      expect(await failed(send())).toBe(false)
    },
  )

  it("[CALL-011|test|earlier-try-in-doubt] stays unknown through the error's own retry", async () => {
    const { send } = gateway(lost(), refused("no"))
    const first = (await send().catch(
      (error: unknown) => error,
    )) as NessaConversationMutationError<unknown>
    expect(await failed(first.retry())).toBe(true)
  })

  it("[CALL-011|test|same-message-again] stays unknown for the same message under a new request", async () => {
    const { api, send } = gateway(lost(), refused("no"))
    expect(await failed(send())).toBe(true)
    const again = api.prepare(chat, "Hello", [], [], { requestId: "two" })
    expect(await failed(api.submit(again))).toBe(true)
  })

  it("[CALL-011|test|another-request] says nothing of another request or another chat", async () => {
    const { api, send } = gateway(lost(), refused("no"), refused("no"))
    expect(await failed(send())).toBe(true)
    const other = api.prepare(chat, "Hello", [], [], {
      requestId: "two",
      executionId: "another",
    })
    expect(await failed(api.submit(other))).toBe(false)
    const elsewhere = api.prepare(
      "00000000-0000-4000-8000-000000000002",
      "Hello",
      [],
      [],
      { requestId: "one" },
    )
    expect(await failed(api.submit(elsewhere))).toBe(false)
  })

  it("[CALL-011|test|another-request] says nothing of a control on the message in doubt", async () => {
    const { api, send } = gateway(lost(), refused("no"))
    expect(await failed(send())).toBe(true)
    const message = api.prepare(chat, "Hello", [], [], { requestId: "one" })
    const remove = api.remove(message.target, { requestId: "two" })
    expect(await failed(remove)).toBe(false)
  })

  it("[CALL-011|test|gateway-settles-the-choice] ends when the gateway says what became of the whole choice", async () => {
    const settled = refused("no", "model_change_uncertain", {
      selectionOutcome: "notApplied",
    })
    const { api } = gateway(lost(), refused("no"), settled, refused("no"))
    const pick = () => api.setModel(chat, "m", { requestId: "pick" })
    expect(await failed(pick())).toBe(true)
    expect(await failed(pick())).toBe(true)
    expect(await failed(pick())).toBe(false)
    expect(await failed(pick())).toBe(false)
  })

  it("[CALL-011|test|earlier-try-in-doubt] holds for an app's calls and for letting an app go", async () => {
    const app = {
      executionId: "turn",
      toolId: "tool",
      instanceId: "00000000-0000-4000-8000-000000000003",
    }
    const answers = [lost(), refused("no")]
    const make = () => {
      const left = [...answers]
      return createMcpAppsApi(
        { request: () => Promise.reject(left.shift()) },
        { get: () => Promise.reject(new Error("unused")) },
        () => "generated",
        () => () => undefined,
      )
    }
    const calls = make()
    const tool = () =>
      calls.callTool(chat, app, "charts", "list", undefined, { requestId: "one" })
    expect(await failed(tool())).toBe(true)
    expect(await failed(tool())).toBe(true)
    const releases = make()
    const release = () => releases.releaseApp(chat, app, { requestId: "one" })
    expect(await failed(release())).toBe(true)
    expect(await failed(release())).toBe(true)
  })

  it("[CALL-011|test|leaves-nothing-behind] remembers a thousand IDs, the oldest going first", async () => {
    const doubts = new RequestsInDoubt()
    const ask = (requestId: string, cause: Error) =>
      doubts.ask(
        { conversationId: chat, requestId },
        () => Promise.reject(cause),
        (failure, inDoubt) =>
          new NessaConversationMutationError(
            chat,
            requestId,
            undefined,
            failure,
            async () => undefined,
            inDoubt,
          ),
      )
    for (let at = 0; at <= 1_000; at += 1) await failed(ask(`${at}`, lost()))
    expect(await failed(ask("0", refused("no")))).toBe(false)
    expect(await failed(ask("1", refused("no")))).toBe(true)
  })
})
