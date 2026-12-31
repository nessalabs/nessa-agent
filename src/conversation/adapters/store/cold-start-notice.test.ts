import "../../../../packages/nessa-client/src/protocol/product-shapes-at-once"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { systemClock } from "../../../../packages/nessa-client/src/transport/system-clock"
import { systemIds } from "../../../../packages/nessa-client/src/transport/system-ids"
import { WebSocketWire } from "../../../../packages/nessa-client/src/transport/web-socket-wire"
import { WireSession } from "../../../../packages/nessa-client/src/transport/wire-session"
import { Calls } from "../../../../packages/nessa-client/src/application/calls"
import { clientChat } from "../../../../packages/nessa-client/src/application/client-chat"
import { longestWait } from "../../../../packages/nessa-client/src/domain/method-waits"
import { productMethodRules } from "../../../../packages/nessa-client/src/generated/product-method-rules"
import { type ProductMethods } from "../../../../packages/nessa-client/src/generated/product-methods"
import { clientGroups } from "../../../../packages/nessa-client/src/presentation/client-groups"
import { checkedAnswer } from "../../../../packages/nessa-client/src/protocol/answer-rules"
import { makeStore } from "../../../store"
import { createDependencies } from "../../../composition/dependencies"
import { textContent } from "../../model"
import { conversationNotice } from "../../ui/notification"
import { gatewayEffects, type ChatConnection } from "../gateway/effects"
import { sendDraft } from "./slice"

const unexpectedWait = () => Promise.reject(new Error("no wait expected"))

function fakeSocket() {
  const sent: string[] = []
  const listeners = new Map<string, Set<(event: { data?: unknown }) => void>>()
  const socket = {
    readyState: 1,
    send(raw: string) {
      sent.push(raw)
    },
    addEventListener(type: string, handler: (event: { data?: unknown }) => void) {
      const set = listeners.get(type) ?? new Set()
      set.add(handler)
      listeners.set(type, set)
    },
    close() {},
  } as unknown as WebSocket
  const deliver = (raw: string) => {
    for (const handler of listeners.get("message") ?? []) handler({ data: raw })
  }
  return { socket, sent, deliver }
}

function requestId(raw: string): string {
  return (JSON.parse(raw) as { id: string }).id
}

beforeEach(() => vi.useFakeTimers())
afterEach(() => vi.useRealTimers())

it("uses the configured ordinary deadline when an admitted command never answers", async () => {
  const timeoutMs = 25
  const { socket, sent, deliver } = fakeSocket()
  const wire = new WireSession(new WebSocketWire(socket, systemClock), {
    clock: systemClock,
    newRunId: systemIds.runId,
    requestTimeoutMs: timeoutMs,
  })
  let next = 0
  const requester = new Calls<ProductMethods>({
    connection: {
      look: () => ({
        status: "connected",
        peer: { gatewayId: "gateway", organizationId: "here", principalId: "person" },
        sender: wire,
      }),
      onChange: () => () => {},
      onEvent: () => () => {},
    },
    clock: systemClock,
    ids: { requestId: () => `id-${next++}` },
    rules: productMethodRules,
    listsCode: () => true,
    timeoutMs,
    longestWait,
    readAnswer: checkedAnswer,
  })
  const client = {
    ...clientGroups(requester),
    chat: clientChat(requester, timeoutMs),
  } as unknown as ChatConnection
  const store = makeStore(
    createDependencies({
      conversation: gatewayEffects(
        () => client,
        unexpectedWait,
        () => 0,
      ),
    }),
  )

  const sending = store.dispatch(sendDraft({ content: textContent("first message") }))
  await vi.advanceTimersByTimeAsync(0)
  deliver(
    JSON.stringify({
      type: "res",
      id: requestId(sent[0]!),
      ok: true,
      payload: { sessionId: JSON.parse(sent[0]!).params.sessionId },
    }),
  )
  await vi.advanceTimersByTimeAsync(0)
  expect(sent).toHaveLength(2)

  await vi.advanceTimersByTimeAsync(26)
  await sending.catch(() => undefined)

  const tab = store.getState().conversation.conversations[0]!
  expect(tab.failure).toBeUndefined()
  expect(tab.turns[0]).toMatchObject({ receipt: "unknown" })
  expect(conversationNotice(tab)).toMatchObject({
    title: "Delivery unknown",
    retry: { kind: "submission" },
  })
})
