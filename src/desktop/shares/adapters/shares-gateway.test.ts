import { describe, expect, it, vi } from "vitest"
import type { ShareView } from "@nessa/client"
import { sharesGateway, type SharesClient } from "./shares-gateway"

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

function client(over: Partial<SharesClient["shares"]> = {}) {
  const shares = {
    list: vi.fn(),
    received: vi.fn(),
    candidates: vi.fn(),
    grant: vi.fn(async () => ({})),
    revoke: vi.fn(async () => ({})),
    ...over,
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
})
