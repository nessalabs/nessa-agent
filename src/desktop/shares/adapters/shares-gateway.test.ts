import { describe, expect, it, vi } from "vitest"
import {
  NessaConversationMutationError,
  NessaThreadSubscriptionError,
  type ShareView,
} from "@nessa/client"
import { lostAccess, sharesGateway, type SharesClient } from "./shares-gateway"

const view = (over: Partial<ShareView> = {}): ShareView =>
  ({
    resource: { kind: "conversation", id: "c1" },
    subject: { kind: "person", id: "kai" },
    access: "comment",
    revision: 3,
    title: "Chat",
    owner: { kind: "person", id: "mira" },
    ...over,
  }) as ShareView

function client() {
  const shares = {
    list: vi.fn(),
    received: vi.fn(),
    candidates: vi.fn(),
    grant: vi.fn(async () => ({})),
    revoke: vi.fn(async () => ({})),
  }
  const conversation = { read: vi.fn(), submit: vi.fn(), message: vi.fn() }
  const issues = { read: vi.fn(), comment: vi.fn() }
  const value = {
    shares,
    conversation,
    issues,
    subscribe: vi.fn(),
  } as unknown as SharesClient
  return { value, shares, conversation, issues }
}

describe("sharing over the gateway client", () => {
  it("reads whether a share ended by the gateway's clock, not the window's", async () => {
    const { value, shares } = client()
    shares.list.mockResolvedValue({
      shares: [view({ endsAtMs: 500 }), view({ subject: { kind: "group", id: "g" } })],
      serverNowMs: 1_000,
    })
    const read = await sharesGateway({ connected: async () => value }).list({
      kind: "conversation",
      id: "c1",
    })
    expect(read.nowMs).toBe(1_000)
    expect(read.shares.map((share) => share.ended)).toEqual([true, false])
  })

  it("walks the received pages and keeps the newest clock", async () => {
    const { value, shares } = client()
    shares.received
      .mockResolvedValueOnce({ shares: [view()], serverNowMs: 5, next: "n" })
      .mockResolvedValueOnce({
        shares: [view({ resource: { kind: "issue", id: "i" } })],
        serverNowMs: 9,
      })
    const read = await sharesGateway({ connected: async () => value }).received()
    expect(read.shares).toHaveLength(2)
    expect(read.nowMs).toBe(9)
    expect(shares.received).toHaveBeenLastCalledWith("n")
  })

  it("names the revision it read on a change, and none on a new share", async () => {
    const { value, shares } = client()
    const gateway = sharesGateway({ connected: async () => value, newId: () => "r" })
    const work = { kind: "conversation", id: "c1" } as const
    const subject = { kind: "person", id: "kai" } as const
    await gateway.change({ work, subject, access: "read" })
    await gateway.change({
      work,
      subject,
      access: "use",
      endsAtMs: 9,
      expectedRevision: 3,
    })
    await gateway.change({ work, subject, access: null, expectedRevision: 4 })
    expect(shares.grant.mock.calls).toEqual([
      [{ requestId: "r", resource: work, subject, access: "read" }],
      [
        {
          requestId: "r",
          resource: work,
          subject,
          access: "use",
          endsAtMs: 9,
          expectedRevision: 3,
        },
      ],
    ])
    expect(shares.revoke).toHaveBeenCalledWith({
      requestId: "r",
      resource: work,
      subject,
      expectedRevision: 4,
    })
  })

  it("leaves a comment as a note the agent is never handed", async () => {
    const { value, conversation } = client()
    await sharesGateway({ connected: async () => value, newId: () => "r" }).comment(
      "c1",
      "hi",
    )
    expect(conversation.message).toHaveBeenCalledWith("c1", "hi", "record_only", {
      requestId: "r",
    })
  })

  it("reads and comments on a shared issue on its owner's board", async () => {
    const { value, issues } = client()
    const gateway = sharesGateway({ connected: async () => value })
    const owner = { kind: "group", id: "g" } as const
    await gateway.readIssue("i1", owner)
    await gateway.commentIssue("i1", owner, "looks right")
    expect(issues.read).toHaveBeenCalledWith("i1", { owner })
    expect(issues.comment).toHaveBeenCalledWith({
      owner,
      issue: "i1",
      body: "looks right",
    })
  })

  it("says when there is more than the pages it read, and reads further when asked", async () => {
    const { value, shares } = client()
    shares.received.mockImplementation(async (cursor?: { n: number }) => ({
      shares: [view({ resource: { kind: "conversation", id: `c${cursor?.n ?? 0}` } })],
      serverNowMs: 1,
      next: { n: (cursor?.n ?? 0) + 1 },
    }))
    const gateway = sharesGateway({ connected: async () => value })
    const first = await gateway.received(2)
    expect(first.shares).toHaveLength(2)
    expect(first.more).toBe(true)
    const further = await gateway.received(4)
    expect(further.shares).toHaveLength(4)
    expect(further.more).toBe(true)
  })

  it("sends again with the first identity when a send's answer was lost", async () => {
    const { value, conversation } = client()
    const chat = "8f14e45f-ceea-4e67-a2b4-0c1f5e6d7a8b"
    const repeat = vi.fn(async () => ({}))
    conversation.submit.mockRejectedValueOnce(
      new NessaConversationMutationError(
        "c1",
        "r1",
        "e1",
        new Error("socket closed"),
        repeat,
      ),
    )
    const gateway = sharesGateway({
      connected: async () => value,
      newId: () => crypto.randomUUID(),
    })
    await expect(gateway.send(chat, "hello")).rejects.toThrow()
    await gateway.send(chat, "hello")
    expect(conversation.submit).toHaveBeenCalledTimes(1)
    expect(repeat).toHaveBeenCalledTimes(1)
    // Settled: the next send is a new one.
    await gateway.send(chat, "hello")
    expect(conversation.submit).toHaveBeenCalledTimes(2)
  })

  it("opens a chat's stream again after it drops, reading the chat again, until access is lost", async () => {
    vi.useFakeTimers()
    try {
      const { value } = client()
      const ending = (reason: string, code?: string) =>
        new NessaThreadSubscriptionError({
          reason,
          ...(code ? { code } : {}),
        } as ConstructorParameters<typeof NessaThreadSubscriptionError>[0])
      const stream = (end: Error) => ({
        close: vi.fn(async () => {}),
        async *[Symbol.asyncIterator]() {
          yield { events: [] }
          throw end
        },
      })
      const subscribe = value.subscribe as unknown as ReturnType<typeof vi.fn>
      subscribe
        .mockResolvedValueOnce(stream(ending("disconnected")))
        .mockResolvedValueOnce(stream(ending("refused", "forbidden")))
      const changes = vi.fn()
      const lost = vi.fn()
      sharesGateway({ connected: async () => value }).followChat("c1", changes, lost)
      await vi.advanceTimersByTimeAsync(0)
      // Opened: read again, then the batch it carried.
      expect(changes).toHaveBeenCalledTimes(2)
      expect(lost).not.toHaveBeenCalled()
      await vi.advanceTimersByTimeAsync(1_000)
      expect(subscribe).toHaveBeenCalledTimes(2)
      // Opened again: the same.
      expect(changes).toHaveBeenCalledTimes(4)
      expect(lost).toHaveBeenCalledTimes(1)
      await vi.advanceTimersByTimeAsync(60_000)
      expect(subscribe).toHaveBeenCalledTimes(2)
    } finally {
      vi.useRealTimers()
    }
  })

  it("counts a stream ended as refused for lost access, and nothing else it ends for", () => {
    const end = (reason: string, code?: string) =>
      new NessaThreadSubscriptionError({
        reason,
        ...(code ? { code } : {}),
      } as ConstructorParameters<typeof NessaThreadSubscriptionError>[0])
    expect(lostAccess(end("refused", "forbidden"))).toBe(true)
    expect(lostAccess(end("refused", "conversation_deleted"))).toBe(true)
    expect(lostAccess(end("refused", "rate_limited"))).toBe(false)
    expect(lostAccess(end("disconnected"))).toBe(false)
    expect(lostAccess(new Error("other", { cause: end("refused", "forbidden") }))).toBe(
      true,
    )
  })
})
