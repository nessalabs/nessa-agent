import { answeringClient, losing, refusing } from "@nessa/client/testing"
import { DocErrorCode, toBase64, type DocsListener } from "@nessa/client/internal"
import { expect, it, vi } from "vitest"
import { isAccessOver } from "./access-over"
import { gatewayDocs } from "./gateway-docs"

const liveId = "0123456789abcdef0123456789abcdef"
const piece = 32 * 1024

function docsOver(answers: Parameters<typeof answeringClient>[0]) {
  const { calls, asked } = answeringClient(answers)
  return { docs: gatewayDocs({ calls, docs: { follow: () => () => {} } }), asked }
}

const joined = { liveId, writerId: 4, canWrite: true, head: 9, parts: 6 }

it("joins, and reads every part once and in order", async () => {
  const parts = ["AQ==", "Ag==", "Aw==", "BA==", "BQ==", "Bg=="]
  const { docs, asked } = docsOver({
    "doc.join": () => joined,
    "doc.part": ({ part }) => ({ data: parts[part] ?? "" }),
  })
  const doc = await docs.join("artifact-1", Uint8Array.of(1, 2))
  expect(doc).toEqual({ liveId, writer: 4, canWrite: true, head: 9, parts: 6 })
  expect(await docs.state(doc)).toEqual(Uint8Array.of(1, 2, 3, 4, 5, 6))
  expect(asked[0]).toEqual({
    method: "doc.join",
    params: { artifactId: "artifact-1", have: "AQI=" },
  })
  expect(asked).toHaveLength(7)
})

it("asks for the whole document when what it has is too large to send", async () => {
  const { docs, asked } = docsOver({ "doc.join": () => joined })
  await docs.join("artifact-1", new Uint8Array(piece + 1))
  expect(asked[0]?.params).toEqual({ artifactId: "artifact-1" })
})

it("sends a long change in pieces, each after the one before it", async () => {
  const { docs, asked } = docsOver({
    "doc.change": ({ more }) => (more ? {} : { seq: 12 }),
  })
  expect(await docs.change(liveId, new Uint8Array(piece + 1))).toBe(12)
  expect(asked.map(({ params }) => params)).toEqual([
    { liveId, data: toBase64(new Uint8Array(piece)), piece: 0, more: true },
    { liveId, data: "AA==", piece: 1 },
  ])
})

it("stops at the first piece that is refused", async () => {
  const { docs, asked } = docsOver({
    "doc.change": () => {
      throw refusing(DocErrorCode.TooLarge)
    },
  })
  await expect(docs.change(liveId, new Uint8Array(piece * 3))).rejects.toMatchObject({
    code: DocErrorCode.TooLarge,
  })
  expect(asked).toHaveLength(1)
})

it("says access is over only when the gateway refused, not when the answer was lost", async () => {
  const why = async (failure: () => Error) => {
    const { docs } = docsOver({
      "doc.keep": () => {
        throw failure()
      },
    })
    return docs.keep("artifact-1", 2).catch(isAccessOver)
  }
  expect(await why(() => refusing(DocErrorCode.ArtifactNotFound))).toBe(true)
  expect(await why(() => refusing("forbidden"))).toBe(true)
  expect(await why(() => refusing(DocErrorCode.TemporarilyUnavailable))).toBe(false)
  expect(await why(losing)).toBe(false)
})

it("gives the person's key as bytes, sends no caret as no bytes, and leaves", async () => {
  const { docs, asked } = docsOver({
    "doc.personKey": () => ({ key: toBase64(new Uint8Array(32).fill(7)) }),
    "doc.presence": () => ({}),
    "doc.leave": () => ({}),
  })
  expect(await docs.personKey()).toEqual(new Uint8Array(32).fill(7))
  await docs.presence(liveId, null)
  await docs.leave(liveId)
  expect(asked.slice(1).map(({ params }) => params)).toEqual([
    { liveId, data: "" },
    { liveId },
  ])
})

it("follows changes on the client's own events", () => {
  const stop = vi.fn()
  const follow = vi.fn((_listener: DocsListener) => stop)
  const docs = gatewayDocs({ calls: answeringClient({}).calls, docs: { follow } })
  const listener = {
    changed: vi.fn(),
    presence: vi.fn(),
    ended: vi.fn(),
    unreadable: vi.fn(),
  }
  docs.follow(listener)()
  expect(follow).toHaveBeenCalledWith(listener)
  expect(stop).toHaveBeenCalledOnce()
})
