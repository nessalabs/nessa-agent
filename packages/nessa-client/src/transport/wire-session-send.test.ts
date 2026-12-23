import { expect, it, vi } from "vitest"
import { bounds, ProductMethod } from "../generated/product.js"
import type { SendNews } from "../ports/connection.js"
import { countedIds } from "../ports/testing/counted-ids.js"
import { FakeWire } from "../ports/testing/fake-wire.js"
import { ManualClock } from "../ports/testing/manual-clock.js"
import { WireSession } from "./wire-session.js"

function fixture() {
  const clock = new ManualClock()
  const wire = new FakeWire()
  wire.accept()
  const session = new WireSession(wire, {
    clock,
    newRunId: countedIds().runId,
    requestTimeoutMs: 1_000,
  })
  const answer = (id: string, payload: unknown) =>
    wire.say(JSON.stringify({ type: "res", id, ok: true, payload }))
  return { clock, wire, session, answer }
}
const large = { content: "x".repeat(bounds.maxOrdinaryResponseBytes) }
const failed = (request: Promise<unknown>) => request.catch((error: unknown) => error)

it("stays open when a large answer comes for a read nobody waits for any more", async () => {
  const { clock, session, answer } = fixture()
  const heard = vi.fn()
  const cancelled = session.send(ProductMethod.ConversationRecordsPage, {}, heard)
  cancelled.forget()
  const late = failed(session.request(ProductMethod.ConversationRecordsPage, {}))
  await clock.advance(1_000)
  expect(await late).toMatchObject({ runId: "run-2" })
  const other = session.request(ProductMethod.ServerHealth, {})
  answer(cancelled.runId, large)
  answer("run-2", large)
  expect(session.isOpen).toBe(true)
  answer("run-3", { ok: 1 })
  await expect(other).resolves.toEqual({ ok: 1 })
  expect(heard).not.toHaveBeenCalled()
})

it.each([
  ProductMethod.ConversationRecordsHead,
  ProductMethod.ConversationRecordsPage,
  ProductMethod.ConversationCatalogueHead,
  ProductMethod.ConversationCatalogueManifest,
  ProductMethod.ConversationCatalogueResolve,
])("takes a large answer to %s, waited for or forgotten", (method) => {
  const { session, answer } = fixture()
  const news: SendNews["type"][] = []
  const waited = session.send(method, {}, ({ type }) => news.push(type))
  const forgotten = session.send(method, {}, ({ type }) => news.push(type))
  forgotten.forget()
  answer(waited.runId, large)
  answer(forgotten.runId, large)
  expect(news).toEqual(["answered"])
  expect(session.isOpen).toBe(true)
})

it("keeps a listener's mistake from reaching the wire", () => {
  const { wire, session, answer } = fixture()
  const mistake = () => {
    throw new Error("listener")
  }
  const answered = session.send("a", {}, mistake)
  const refused = session.send("a", {}, mistake)
  expect(() => answer(answered.runId, {})).not.toThrow()
  const error = { code: "forbidden", message: "no" }
  const refusal = { type: "res", id: refused.runId, ok: false, error }
  expect(() => wire.say(JSON.stringify(refusal))).not.toThrow()
  expect(session.isOpen).toBe(true)
})

it("closes on a second large answer to a forgotten read, or one to another forgotten request", () => {
  const twice = fixture()
  const read = twice.session.send(ProductMethod.ConversationRecordsPage, {}, () => {})
  read.forget()
  twice.answer(read.runId, large)
  expect(twice.session.isOpen).toBe(true)
  twice.answer(read.runId, large)
  expect(twice.session.termination).toMatchObject({ code: 1009 })

  const ordinary = fixture()
  const health = ordinary.session.send(ProductMethod.ServerHealth, {}, () => {})
  health.forget()
  ordinary.answer(health.runId, large)
  expect(ordinary.session.termination).toMatchObject({ code: 1009 })
})

it("remembers only the newest 256 forgotten reads", () => {
  const { session, answer } = fixture()
  const reads = Array.from({ length: 257 }, () =>
    session.send(ProductMethod.ConversationRecordsPage, {}, () => {}),
  )
  for (const read of reads) read.forget()
  answer(reads[1].runId, large)
  expect(session.isOpen).toBe(true)
  answer(reads[0].runId, large)
  expect(session.isOpen).toBe(false)
})

it("tells every request and close observer of a loss, even when one of them throws", () => {
  const { wire, session } = fixture()
  const news: SendNews["type"][] = []
  const closed = vi.fn()
  session.onClose(closed)
  session.send("a", {}, () => {
    throw new Error("listener")
  })
  session.send("b", {}, ({ type }) => news.push(type))
  wire.drop()
  expect(news).toEqual(["lost"])
  expect(closed).toHaveBeenCalledOnce()
})

it("is no longer open when it says a request was lost", () => {
  const { wire, session } = fixture()
  const open: boolean[] = []
  session.send("a", {}, () => {
    open.push(session.isOpen)
  })
  const stillOpen = vi.spyOn(wire, "isOpen", "get").mockReturnValue(true)
  session.dispatchClose(1009, "too large")
  expect(open).toEqual([false])
  stillOpen.mockRestore()
})

it("tells a request of a loss once, also when hearing it forgets the request", () => {
  const { wire, session } = fixture()
  const heard = vi.fn(() => sent.forget())
  const sent = session.send("a", {}, heard)
  wire.drop()
  session.dispatchClose()
  expect(heard).toHaveBeenCalledOnce()
})

it("leaves no timer for a request that never left", async () => {
  const { clock, wire, session } = fixture()
  const text = "x".repeat(bounds.maxRequestFrameBytes)
  await failed(session.request("a", { text }))
  expect(clock.waiting).toBe(0)
  wire.drop()
  await failed(session.request("a", {}))
  expect(clock.waiting).toBe(0)
})

it("forgets a request at its time limit", async () => {
  const { clock, session } = fixture()
  const forget = vi.fn()
  vi.spyOn(session, "send").mockReturnValue({ runId: "run-1", forget })
  const late = failed(session.request("a", {}))
  await clock.advance(999)
  expect(forget).not.toHaveBeenCalled()
  await clock.advance(1)
  expect(await late).toMatchObject({ runId: "run-1" })
  expect(forget).toHaveBeenCalledOnce()
})

it("says once that a request was lost when the wire closes while sending", () => {
  const { wire, session } = fixture()
  const news: SendNews["type"][] = []
  vi.spyOn(wire, "send").mockImplementation(() => {
    session.dispatchClose()
    throw new Error("closed")
  })
  session.send("a", {}, ({ type }) => news.push(type))
  expect(news).toEqual(["lost"])
})
