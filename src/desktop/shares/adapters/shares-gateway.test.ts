import { describe, expect, it, vi } from "vitest"
import { NessaRpcError, type ShareView } from "@nessa/client/internal"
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

const chats = { guests: vi.fn(), onGuestRefused: vi.fn(() => () => {}) }

function client() {
  const shares = {
    list: vi.fn(),
    received: vi.fn(),
    candidates: vi.fn(),
    grant: vi.fn(async () => ({})),
    revoke: vi.fn(async () => ({})),
  }
  const value = { shares } as unknown as SharesClient
  return { value, shares }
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

  it("hands the chats shared with the person to the window's one conversation owner", () => {
    const { value } = client()
    const listener = vi.fn()
    const gateway = sharesGateway({ connected: async () => value, chats })
    const held = [{ conversationId: "c1", access: "comment" as const }]
    gateway.guests(held)
    gateway.onGuestRefused(listener)
    expect(chats.guests).toHaveBeenCalledWith(held)
    expect(chats.onGuestRefused).toHaveBeenCalledWith(listener)
  })

  it("counts a call refused for one of the codes that say access is gone", () => {
    const refused = (code: string) => new NessaRpcError(code, "refused")
    expect(lostAccess(refused("forbidden"))).toBe(true)
    expect(lostAccess(refused("conversation_deleted"))).toBe(true)
    expect(lostAccess(refused("issue_not_permitted"))).toBe(true)
    expect(lostAccess(refused("rate_limited"))).toBe(false)
    expect(lostAccess(new Error("other", { cause: refused("forbidden") }))).toBe(true)
    expect(lostAccess(new Error("socket closed"))).toBe(false)
  })

  it("lists the linked organization's people and teams after the gateway's own, each with where it is", async () => {
    const { value, shares } = client()
    const own = {
      people: [{ principalId: "owner", displayName: "Owner", you: true }],
      teams: [{ id: "root", name: "Home", people: 1 }],
      complete: true,
    }
    shares.candidates.mockResolvedValue(own)
    const theirs = vi.fn(async () => ({
      people: [{ principalId: "kai", displayName: "Kai", you: false }],
      teams: [{ id: "design", name: "Design", people: 3 }],
      complete: false,
    }))
    const gateway = sharesGateway({
      connected: async () => value,
      chats,
      linked: async () => ({ organizationId: "acme", name: "Acme", candidates: theirs }),
    })
    const read = await gateway.candidates("k")
    const acme = { organizationId: "acme", name: "Acme" }
    expect(read.people.map((each) => [each.id, each.organization])).toEqual([
      ["owner", undefined],
      ["kai", acme],
    ])
    expect(read.teams.map((each) => [each.id, each.organization])).toEqual([
      ["root", undefined],
      ["design", acme],
    ])
    expect(read.complete).toBe(false)
    expect(theirs).toHaveBeenCalledWith("k")
    const alone = sharesGateway({
      connected: async () => value,
      chats,
      linked: async () => {
        throw new Error("organization away")
      },
    })
    expect((await alone.candidates()).people.map((each) => each.id)).toEqual(["owner"])
    const refused = sharesGateway({
      connected: async () => value,
      chats,
      linked: async () => ({
        organizationId: "acme",
        name: "Acme",
        candidates: async () => {
          throw new Error("organization dropped")
        },
      }),
    })
    expect((await refused.candidates()).people.map((each) => each.id)).toEqual(["owner"])
  })

  it("shares with an organization's person by naming the organization, and tells the keeper after every answer", async () => {
    const { value, shares } = client()
    const changed = vi.fn()
    const gateway = sharesGateway({
      connected: async () => value,
      chats,
      changed,
      newId: () => "r",
    })
    const work = { kind: "conversation", id: "c1" } as const
    const subject = { kind: "person", id: "kai", organizationId: "acme" } as const
    await gateway.change({ work, subject, access: "read" })
    expect(shares.grant).toHaveBeenCalledWith({
      requestId: "r",
      resource: work,
      subject,
      access: "read",
    })
    shares.revoke.mockRejectedValueOnce(new NessaRpcError("share_changed", "x"))
    await expect(gateway.change({ work, subject, access: null })).rejects.toThrow()
    expect(changed).toHaveBeenCalledTimes(2)
    shares.list.mockResolvedValue({
      shares: [view({ subject })],
      serverNowMs: 1,
    })
    expect((await gateway.list(work)).shares[0].subject).toEqual(subject)
  })
})
