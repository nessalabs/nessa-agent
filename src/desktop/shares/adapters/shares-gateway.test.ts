import { describe, expect, it, vi } from "vitest"
import {
  NessaConversationMutationError,
  NessaRpcError,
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

const chats = { watch: vi.fn(() => () => {}) }

function client() {
  const shares = {
    list: vi.fn(),
    received: vi.fn(),
    candidates: vi.fn(),
    grant: vi.fn(async () => ({})),
    revoke: vi.fn(async () => ({})),
  }
  const conversation = { read: vi.fn(), submit: vi.fn(), message: vi.fn() }
  const issues = {
    read: vi.fn(),
    comment: vi.fn(),
    readText: vi.fn(async () => ({ text: "the whole comment" })),
  }
  const value = {
    shares,
    conversation,
    issues,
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
    const read = await sharesGateway({ connected: async () => value, chats }).list({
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
    const read = await sharesGateway({ connected: async () => value, chats }).received()
    expect(read.shares).toHaveLength(2)
    expect(read.nowMs).toBe(9)
    expect(shares.received).toHaveBeenLastCalledWith("n")
  })

  it("names the revision it read on a change, and none on a new share", async () => {
    const { value, shares } = client()
    const gateway = sharesGateway({
      connected: async () => value,
      chats,
      newId: () => "r",
    })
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
    await sharesGateway({ connected: async () => value, chats, newId: () => "r" })
      .chatSteps("c1")
      .comment("hi")
    expect(conversation.message).toHaveBeenCalledWith("c1", "hi", "record_only", {
      requestId: "r",
    })
  })

  it("reads and comments on a shared issue on its owner's board", async () => {
    const { value, issues } = client()
    const gateway = sharesGateway({ connected: async () => value, chats })
    const owner = { kind: "group", id: "g" } as const
    await gateway.readIssue("i1", owner)
    await gateway.commentIssue("i1", owner, "looks right")
    expect(issues.read).toHaveBeenCalledWith("i1", { owner })
    await gateway.readIssue("i1", owner, "e9")
    expect(issues.read).toHaveBeenLastCalledWith("i1", { owner, before: "e9" })
    expect(issues.comment).toHaveBeenCalledWith({
      owner,
      issue: "i1",
      body: "looks right",
    })
    await expect(gateway.readComment("i1", owner, "e3")).resolves.toBe(
      "the whole comment",
    )
    expect(issues.readText).toHaveBeenCalledWith({
      owner,
      issue: "i1",
      entryId: "e3",
      field: "body",
    })
  })

  it("says when there is more than the pages it read, and reads further when asked", async () => {
    const { value, shares } = client()
    shares.received.mockImplementation(async (cursor?: { n: number }) => ({
      shares: [view({ resource: { kind: "conversation", id: `c${cursor?.n ?? 0}` } })],
      serverNowMs: 1,
      next: { n: (cursor?.n ?? 0) + 1 },
    }))
    const gateway = sharesGateway({ connected: async () => value, chats })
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
      chats,
      newId: () => crypto.randomUUID(),
    })
    const steps = gateway.chatSteps(chat)
    await expect(steps.send("hello")).rejects.toThrow()
    await steps.send("hello")
    expect(conversation.submit).toHaveBeenCalledTimes(1)
    expect(repeat).toHaveBeenCalledTimes(1)
    // Settled: the next send is a new one.
    await steps.send("hello")
    expect(conversation.submit).toHaveBeenCalledTimes(2)
    // A chat opened again holds nothing from before.
    conversation.submit.mockRejectedValueOnce(
      new NessaConversationMutationError("c1", "r2", "e2", new Error("closed"), repeat),
    )
    await expect(steps.send("again")).rejects.toThrow()
    await gateway.chatSteps(chat).send("again")
    expect(conversation.submit).toHaveBeenCalledTimes(4)
    expect(repeat).toHaveBeenCalledTimes(1)
  })

  it("follows a shared chat through the window's own conversation reader", () => {
    const { value } = client()
    const stop = vi.fn()
    const watch = vi.fn(() => stop)
    const follower = { transcript: vi.fn(), lost: vi.fn() }
    const end = sharesGateway({
      connected: async () => value,
      chats: { watch },
    }).followChat("c1", follower)
    expect(watch).toHaveBeenCalledWith("c1", {
      transcript: follower.transcript,
      refused: follower.lost,
    })
    end()
    expect(stop).toHaveBeenCalledTimes(1)
  })

  it("reads a shared chat's earlier turns through the same reader", async () => {
    const { value } = client()
    const loadEarlier = vi.fn(async () => true)
    const gateway = sharesGateway({
      connected: async () => value,
      chats: { watch: vi.fn(() => () => {}), loadEarlier },
    })
    await expect(gateway.earlierChat("c1")).resolves.toBe(true)
    expect(loadEarlier).toHaveBeenCalledWith("c1")
  })

  it("counts a call refused for one of the codes that say access is gone", () => {
    const refused = (code: string) => new NessaRpcError(code, "refused")
    expect(lostAccess(refused("forbidden"))).toBe(true)
    expect(lostAccess(refused("conversation_deleted"))).toBe(true)
    expect(lostAccess(refused("rate_limited"))).toBe(false)
    expect(lostAccess(new Error("other", { cause: refused("forbidden") }))).toBe(true)
    expect(lostAccess(new Error("socket closed"))).toBe(false)
  })
})
