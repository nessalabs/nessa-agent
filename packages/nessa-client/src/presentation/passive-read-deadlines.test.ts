import "../protocol/product-shapes-at-once.js"
import { afterEach, describe, expect, it, vi } from "vitest"
import { bounds, passiveReadTiming } from "../generated/product.js"
import { Refusal } from "../application/call-errors.js"
import type { Link } from "../ports/connection.js"
import { systemClock } from "../transport/system-clock.js"
import { systemIds } from "../transport/system-ids.js"
import { WebSocketWire } from "../transport/web-socket-wire.js"
import { WireSession } from "../transport/wire-session.js"
import { Calls } from "../application/calls.js"
import { longestWait } from "../domain/method-waits.js"
import { productMethodRules } from "../generated/product-method-rules.js"
import type { ProductMethods } from "../generated/product-methods.js"
import { checkedAnswer } from "../protocol/answer-rules.js"
import { clientGroups } from "./client-groups.js"

const conversation = "00000000-0000-4000-8000-000000000001"
const scope = {
  receiver: "receiver",
  origin: "gateway",
  stream: conversation,
  incarnation: "incarnation",
  schema: "nessa.physical-frame.v1",
  accessEpoch: "epoch-3",
}
const recordRequest = {
  scope,
  after: "0",
  target: "1",
  maxRecords: 1,
  maxPayloadBytes: bounds.maxPhysicalRecordPayloadBytes,
  maxRecordBytes: bounds.maxPhysicalRecordPayloadBytes,
}
const recordsHead = {
  sessionId: conversation,
  receiverId: "receiver",
  accessEpoch: "3",
}
const catalogueScope = { ...scope, stream: "owner", schema: "catalogue" }
const pass = { scope: catalogueScope, completed: "0", boundary: "1", generation: "1" }
const descriptor = {
  key: { creation: "1", id: conversation },
  revision: "1",
  deleted: false,
}
const manifest = { pass, maxEntries: 1 }

function connection(requestTimeoutMs?: number) {
  const listeners = new Map<string, (event: { data: string }) => void>()
  const sent: { id: string; method: string }[] = []
  const close = vi.fn()
  const socket = {
    readyState: 1,
    send: (data: string) => sent.push(JSON.parse(data)),
    addEventListener: (name: string, handler: (event: { data: string }) => void) =>
      listeners.set(name, handler),
    close,
  } as unknown as WebSocket
  const session = new WireSession(new WebSocketWire(socket, systemClock), {
    clock: systemClock,
    newRunId: systemIds.runId,
    requestTimeoutMs,
  })
  const link: Link = {
    status: "connected",
    peer: { gatewayId: "gateway", organizationId: "org", principalId: "person" },
    sender: session,
  }
  const { sessions } = clientGroups(
    new Calls<ProductMethods>({
      connection: { look: () => link, onChange: () => () => {}, onEvent: () => () => {} },
      clock: systemClock,
      ids: systemIds,
      rules: productMethodRules,
      listsCode: () => true,
      timeoutMs: requestTimeoutMs ?? 30_000,
      longestWait,
      readAnswer: checkedAnswer,
    }),
  )
  return {
    session,
    sessions,
    sent,
    close,
    reply: (index: number, payload: unknown) => {
      const wire = JSON.stringify({ type: "res", id: sent[index].id, ok: true, payload })
      listeners.get("message")!({ data: wire })
      return new TextEncoder().encode(wire).length
    },
    refuse: (index: number) =>
      listeners.get("message")!({
        data: JSON.stringify({
          type: "res",
          id: sent[index].id,
          ok: false,
          error: { code: "read_timeout", message: "Passive read deadline elapsed" },
        }),
      }),
  }
}

afterEach(() => vi.useRealTimers())

describe("passive read response deadlines", () => {
  it("retains record correlation and its large-page allowance past 30 seconds", async () => {
    vi.useFakeTimers()
    const socket = connection()
    const records = socket.sessions
    const head = records.getRecordsHead(recordsHead)
    const page = records.listRecords({
      sessionId: conversation,
      accessEpoch: "3",
      request: recordRequest,
    })
    const failures = vi.fn()
    void head.catch(failures)
    void page.catch(failures)
    await vi.advanceTimersByTimeAsync(35_000)
    socket.reply(0, { scope, head: "1" })
    const bytes = socket.reply(1, {
      request: recordRequest,
      items: [
        {
          position: "1",
          id: "record",
          payload: btoa("x".repeat(bounds.maxPhysicalRecordPayloadBytes)),
        },
      ],
    })
    expect(bytes).toBeGreaterThan(bounds.maxOrdinaryResponseBytes)
    expect(bytes).toBeLessThan(bounds.maxRecordResponseBytes)
    expect(socket.close).not.toHaveBeenCalled()
    expect(failures).not.toHaveBeenCalled()
    await expect(head).resolves.toEqual({ scope, head: "1" })
    expect(atob((await page).items[0].payload)).toHaveLength(
      bounds.maxPhysicalRecordPayloadBytes,
    )
    expect(socket.close).not.toHaveBeenCalled()
    const health = socket.session.request("gateway.getHealth", {})
    socket.reply(2, { uptimeMs: 1 })
    await expect(health).resolves.toEqual({ uptimeMs: 1 })
  })

  it("accepts late catalogue head, list and entry replies", async () => {
    vi.useFakeTimers()
    const socket = connection()
    const catalogue = socket.sessions
    const head = catalogue.getCatalogHead({ receiverId: "receiver", accessEpoch: "3" })
    const entries = catalogue.listCatalog({ request: manifest, accessEpoch: "3" })
    const resolved = catalogue.getCatalogEntry({
      pass,
      descriptor,
      maxPayloadBytes: 3,
      accessEpoch: "3",
    })
    const failures = vi.fn()
    for (const pending of [head, entries, resolved]) void pending.catch(failures)
    await vi.advanceTimersByTimeAsync(35_000)
    expect(failures).not.toHaveBeenCalled()
    socket.reply(0, { scope: catalogueScope, head: "1" })
    socket.reply(1, { request: manifest, items: [descriptor], hasMore: false })
    socket.reply(2, { pass, descriptor, entry: descriptor, payload: "AQID" })
    await expect(head).resolves.toEqual({ scope: catalogueScope, head: "1" })
    await expect(entries).resolves.toMatchObject({ items: [descriptor] })
    expect((await resolved).payload).toBe("AQID")
    expect(socket.close).not.toHaveBeenCalled()
  })

  it("keeps a longer configured passive deadline and ordinary 30-second deadlines", async () => {
    vi.useFakeTimers()
    const socket = connection(60_000)
    const pending = socket.sessions.getRecordsHead(recordsHead)
    const failures = vi.fn()
    void pending.catch(failures)
    await vi.advanceTimersByTimeAsync(50_000)
    expect(failures).not.toHaveBeenCalled()
    socket.reply(0, { scope, head: "1" })
    await expect(pending).resolves.toEqual({ scope, head: "1" })
    const ordinary = connection().session.request("gateway.getHealth", {})
    const failed = expect(ordinary).rejects.toThrow("request timeout: gateway.getHealth")
    await vi.advanceTimersByTimeAsync(30_001)
    await failed
  })

  it("expires an unanswered passive read at the published floor", async () => {
    vi.useFakeTimers()
    const socket = connection(25)
    const pending = socket.sessions.getCatalogHead({
      receiverId: "receiver",
      accessEpoch: "3",
    })
    const failures = vi.fn()
    void pending.catch(failures)
    await vi.advanceTimersByTimeAsync(passiveReadTiming.minRequestTimeoutMs - 1)
    expect(failures).not.toHaveBeenCalled()
    const failed = expect(pending).rejects.toMatchObject({
      name: "CallFailed",
      method: "sessions.getCatalogHead",
      reason: "timed_out",
    })
    await vi.advanceTimersByTimeAsync(1)
    await failed
    expect(failures).toHaveBeenCalledOnce()
    expect(socket.close).not.toHaveBeenCalled()
  })

  it("preserves a delayed typed server read_timeout instead of timing out locally", async () => {
    vi.useFakeTimers()
    const socket = connection()
    const pending = socket.sessions.getRecordsHead(recordsHead)
    const outcome = pending.catch((error: unknown) => error)
    await vi.advanceTimersByTimeAsync(35_000)
    socket.refuse(0)
    const error = await outcome
    expect(error).toBeInstanceOf(Refusal)
    expect(error).toMatchObject({ code: "read_timeout" })
    expect(socket.close).not.toHaveBeenCalled()
  })
})
