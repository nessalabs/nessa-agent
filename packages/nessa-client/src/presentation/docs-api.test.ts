import { describe, expect, it, vi } from "vitest"
import protocol from "../../../../protocol/product/v1.json"
import { NessaRpcError } from "../application/rpc-error.js"
import { DocErrorCode } from "../generated/product.js"
import { toBase64 } from "./transfers.js"
import {
  createDocsApi,
  docPieceBytes,
  NessaDocError,
  type DocsListener,
} from "./docs-api.js"

const liveId = "0123456789abcdef0123456789abcdef"
const piece = docPieceBytes
const by = { kind: "person", name: "Ana", person: "person-1" }

function wire(answer: (method: string, params: never) => unknown) {
  const handlers = new Map<string, (payload: unknown) => void>()
  const request = vi.fn(async (method: string, params: unknown) =>
    answer(method, params as never),
  )
  const onEvent = (event: string, handler: (payload: unknown) => void) => {
    handlers.set(event, handler)
    return () => handlers.delete(event)
  }
  return { request, onEvent, handlers }
}

describe("live documents API", () => {
  it.each([
    ["DocChangeParams", "data"],
    ["DocJoinParams", "have"],
    ["DocPartResult", "data"],
    ["DocChanged", "data"],
  ])("sends pieces as large as the protocol's %s.%s takes", (name, field) => {
    const { properties } = (
      protocol.$defs as unknown as Record<
        string,
        { properties: Record<string, { maxLength?: number }> }
      >
    )[name]
    const longest = properties[field].maxLength
    expect(toBase64(new Uint8Array(docPieceBytes)).length).toBe(longest)
  })

  it("joins, and reads every part once and in order", async () => {
    const parts = ["AQ==", "Ag==", "Aw==", "BA==", "BQ==", "Bg=="]
    const session = wire((method, { part }: { part: number }) =>
      method === "doc.join"
        ? { liveId, writerId: 4, canWrite: true, head: 9, parts: parts.length }
        : { data: parts[part] },
    )
    const docs = createDocsApi(session)
    const joined = await docs.join("artifact-1", Uint8Array.of(1, 2))
    expect(joined).toEqual({ liveId, writer: 4, canWrite: true, head: 9, parts: 6 })
    expect(await docs.state(joined)).toEqual(Uint8Array.of(1, 2, 3, 4, 5, 6))
    expect(session.request.mock.calls[0]).toEqual([
      "doc.join",
      { artifactId: "artifact-1", have: "AQI=" },
    ])
    expect(session.request).toHaveBeenCalledTimes(7)
  })

  it("asks for the whole document when what it has is too large to send", async () => {
    const session = wire(() => ({
      liveId,
      writerId: 1,
      canWrite: false,
      head: 0,
      parts: 1,
    }))
    await createDocsApi(session).join("artifact-1", new Uint8Array(piece + 1))
    expect(session.request).toHaveBeenCalledWith("doc.join", { artifactId: "artifact-1" })
  })

  it("sends a long change in pieces, each after the one before it", async () => {
    const session = wire((_, { more }: { more?: boolean }) => (more ? {} : { seq: 12 }))
    const seq = await createDocsApi(session).change(liveId, new Uint8Array(piece + 1))
    expect(seq).toBe(12)
    const sent = session.request.mock.calls.map(([, params]) => params)
    expect(sent).toMatchObject([
      { piece: 0, more: true },
      { piece: 1, data: "AA==" },
    ])
    expect(sent[1]).not.toHaveProperty("more")
  })

  it("stops at a piece that is refused, and says why", async () => {
    const session = wire(() => {
      throw new NessaRpcError("too_large", "too large")
    })
    const failed = await createDocsApi(session)
      .change(liveId, new Uint8Array(piece * 3))
      .catch((cause: unknown) => cause)
    expect(failed).toBeInstanceOf(NessaDocError)
    expect(failed).toMatchObject({ refusal: DocErrorCode.TooLarge, code: "too_large" })
    expect(session.request).toHaveBeenCalledTimes(1)
  })

  it("tells an unanswered call from a refused one", async () => {
    const session = wire(() => {
      throw new Error("closed")
    })
    const failed = await createDocsApi(session)
      .leave(liveId)
      .catch((cause: unknown) => cause)
    expect(failed).toMatchObject({ refusal: undefined, code: undefined })
  })

  it("gives the key that locks what a person's computers keep", async () => {
    const session = wire(() => ({ key: toBase64(new Uint8Array(32).fill(7)) }))
    const key = await createDocsApi(session).personKey()
    expect(key).toEqual(new Uint8Array(32).fill(7))
    expect(session.request).toHaveBeenCalledWith("doc.personKey", {})
  })

  it("asks whether a document may be kept, and for unused writer numbers", async () => {
    const session = wire(() => ({ canWrite: true, writers: [4, 9] }))
    const kept = await createDocsApi(session).keep("artifact-1", 2)
    expect(kept).toEqual({ canWrite: true, writers: [4, 9] })
    expect(session.request).toHaveBeenCalledWith("doc.keep", {
      artifactId: "artifact-1",
      numbers: 2,
    })
  })

  it("says no caret with no bytes", async () => {
    const session = wire(() => ({}))
    await createDocsApi(session).presence(liveId, null)
    expect(session.request).toHaveBeenCalledWith("doc.presence", { liveId, data: "" })
  })

  it("follows changes, people and endings, and reports what it can't read", () => {
    const session = wire(() => ({}))
    const listener = {
      changed: vi.fn<DocsListener["changed"]>(),
      presence: vi.fn<DocsListener["presence"]>(),
      ended: vi.fn<DocsListener["ended"]>(),
      unreadable: vi.fn<DocsListener["unreadable"]>(),
    }
    const stop = createDocsApi(session).follow(listener)
    const tell = (event: string, payload: unknown) =>
      session.handlers.get(event)?.(payload)
    tell("doc.changed", { liveId, seq: 3, data: "AQ==", by })
    tell("doc.presence", { liveId, writerId: 6, by, here: true, data: "" })
    tell("doc.ended", { liveId, reason: "reload" })
    tell("doc.changed", { liveId, seq: "three" })
    tell("doc.presence", { liveId, writerId: 6, by: { kind: "robot" } })
    expect(listener.changed).toHaveBeenCalledWith({
      liveId,
      seq: 3,
      data: Uint8Array.of(1),
      more: false,
      by,
    })
    expect(listener.presence).toHaveBeenCalledWith({ liveId, writer: 6, by, here: true })
    expect(listener.ended).toHaveBeenCalledWith(liveId, "reload")
    expect(listener.unreadable).toHaveBeenCalledTimes(1)
    stop()
    expect(session.handlers.size).toBe(0)
  })
})
