import {
  NessaRpcError,
  type SharesGetCandidatesResult,
  type ShareView,
} from "@nessa/client/internal"
import { answeringClient, losing, refusing, type Answers } from "@nessa/client/testing"
import { describe, expect, it, vi } from "vitest"
import { shareChanged, shareRefusalText } from "../model/share-refusal"
import { lostAccess, sharesGateway, type LinkedOrganization } from "./shares-gateway"

const view = (over: Partial<ShareView> = {}): ShareView => ({
  resource: { kind: "session", id: "c1" },
  subject: { kind: "person", id: "kai" },
  access: "comment",
  revision: 3,
  title: "Chat",
  owner: { kind: "person", id: "mira" },
  sharedBy: "mira",
  sharedAtMs: 1,
  ...over,
})
const work = { kind: "session", id: "c1" } as const
const kai = { kind: "person", id: "kai" } as const

function sharing(
  answers: Answers,
  parts: {
    linked?: () => Promise<LinkedOrganization | undefined>
    changed?: () => void
  } = {},
) {
  const { calls, asked } = answeringClient(answers)
  const chats = { guests: vi.fn(), onGuestRefused: vi.fn(() => () => {}) }
  return {
    gateway: sharesGateway({ connected: async () => calls, chats, ...parts }),
    asked,
    chats,
  }
}

const refusal = (failing: Promise<unknown>) =>
  failing.then(
    () => {
      throw new Error("the change was taken")
    },
    (error: unknown) => error,
  )

describe("sharing over the gateway client", () => {
  it("reads whether a share ended by the gateway's clock, not the window's", async () => {
    const { gateway, asked } = sharing({
      "shares.list": () => ({
        items: [view({ endsAtMs: 500 }), view({ subject: { kind: "group", id: "g" } })],
        serverNowMs: 1_000,
      }),
    })
    const read = await gateway.list(work)
    expect(read.nowMs).toBe(1_000)
    expect(read.shares.map((share) => share.ended)).toEqual([true, false])
    expect(asked).toEqual([{ method: "shares.list", params: { resource: work } }])
  })

  it("walks the received pages, keeps the newest clock, and says when there is more", async () => {
    const next = (id: string) => ({
      resource: { kind: "issue" as const, id },
      subject: kai,
    })
    let page = 0
    const { gateway, asked } = sharing({
      "shares.listReceived": () => {
        page += 1
        return {
          items: [view({ resource: { kind: "issue", id: `i${page}` } })],
          serverNowMs: page === 1 ? 9 : 5,
          ...(page < 3 ? { next: next(`i${page}`) } : {}),
        }
      },
    })
    const all = await gateway.received()
    expect(all.shares.map((share) => share.work.id)).toEqual(["i1", "i2", "i3"])
    expect(all.nowMs).toBe(9)
    expect(all.more).toBeUndefined()
    expect(asked.map(({ params }) => params)).toEqual([
      {},
      { after: next("i1") },
      { after: next("i2") },
    ])
    page = 0
    const first = await gateway.received(2)
    expect(first.shares).toHaveLength(2)
    expect(first.more).toBe(true)
  })

  it("names the revision it read on a change, and none on a new share", async () => {
    const { gateway, asked } = sharing({
      "shares.set": ({ requestId }) => ({ requestId, applied: true, revision: 1 }),
      "shares.revoke": ({ requestId }) => ({ requestId, applied: true }),
    })
    await gateway.change({ work, subject: kai, access: "read" })
    await gateway.change({
      work,
      subject: kai,
      access: "use",
      endsAtMs: 9,
      expectedRevision: 3,
    })
    await gateway.change({ work, subject: kai, access: null, expectedRevision: 4 })
    expect(asked).toEqual([
      {
        method: "shares.set",
        params: { requestId: "request-1", resource: work, subject: kai, access: "read" },
      },
      {
        method: "shares.set",
        params: {
          requestId: "request-2",
          resource: work,
          subject: kai,
          access: "use",
          endsAtMs: 9,
          ifRevision: 3,
        },
      },
      {
        method: "shares.revoke",
        params: {
          requestId: "request-3",
          resource: work,
          subject: kai,
          ifRevision: 4,
        },
      },
    ])
  })

  it.each([
    ["not_allowed", "Only someone in the owning team can share it."],
    ["invalid_request", "That can't be shared like that. Pick an end date after today."],
    ["share_not_found", "That isn't there any more."],
    [
      "share_subject_not_found",
      "That person or team isn't in this organization any more.",
    ],
    ["revision_moved", "Someone changed this share just now. Here it is as it stands."],
    ["share_limit_reached", "This is shared with as many people as it can be."],
    ["unavailable", "That didn't go through. Try again."],
    ["overloaded", "That didn't go through. Try again."],
    ["constructor", "That didn't go through. Try again."],
  ])("says why a change refused as %s was not made", async (code, text) => {
    const changed = vi.fn()
    const refuse = () => {
      throw refusing(code)
    }
    const { gateway } = sharing(
      { "shares.set": refuse, "shares.revoke": refuse },
      { changed },
    )
    const onlyWhenSharing = ["share_subject_not_found", "share_limit_reached"].includes(
      code,
    )
    const changes = onlyWhenSharing ? (["read"] as const) : (["read", null] as const)
    for (const access of changes) {
      const error = await refusal(gateway.change({ work, subject: kai, access }))
      expect(shareRefusalText(error)).toBe(text)
      expect(shareChanged(error)).toBe(code === "revision_moved")
    }
    expect(changed).toHaveBeenCalledTimes(changes.length)
  })

  it("asks to try again when a change's answer was lost, and tells the keeper", async () => {
    const changed = vi.fn()
    const { gateway } = sharing(
      {
        "shares.set": () => {
          throw losing()
        },
      },
      { changed },
    )
    const error = await refusal(gateway.change({ work, subject: kai, access: "read" }))
    expect(shareRefusalText(error)).toBe("That didn't go through. Try again.")
    expect(changed).toHaveBeenCalledOnce()
  })

  it("hands the chats shared with the person to the window's one conversation owner", () => {
    const { gateway, chats } = sharing({})
    const listener = vi.fn()
    const held = [{ conversationId: "c1", access: "comment" as const }]
    gateway.guests(held)
    gateway.onGuestRefused(listener)
    expect(chats.guests).toHaveBeenCalledWith(held)
    expect(chats.onGuestRefused).toHaveBeenCalledWith(listener)
  })

  it("counts a call refused for one of the codes that say access is gone", async () => {
    const refused = (code: string) => new NessaRpcError(code, "refused")
    expect(lostAccess(refused("not_allowed"))).toBe(true)
    expect(lostAccess(refused("session_deleted"))).toBe(true)
    expect(lostAccess(refused("not_allowed"))).toBe(true)
    expect(lostAccess(refused("rate_limited"))).toBe(false)
    expect(lostAccess(new Error("other", { cause: refused("not_allowed") }))).toBe(true)
    expect(lostAccess(new Error("socket closed"))).toBe(false)
    const { gateway } = sharing({
      "shares.listSessions": () => {
        throw refusing("project_not_found")
      },
    })
    expect(lostAccess(await refusal(gateway.chats("p")))).toBe(true)
  })

  it("lists people and teams of other organizations of the enterprise under theirs, and only those its own gateway may share with", async () => {
    const elsewhere = (organization: string, name: string) => [
      {
        organization: { organization, name },
        people: [{ id: "noor", name: "Noor" }],
        teams: [{ id: "legal", name: "Legal" }],
      },
    ]
    const nobody = { people: [], teams: [], complete: true }
    const { gateway } = sharing(
      {
        "shares.getCandidates": () => ({
          ...nobody,
          elsewhere: elsewhere("globex", "Globex"),
        }),
      },
      {
        linked: async () => ({
          organizationId: "acme",
          name: "Acme",
          candidates: async () => ({
            ...nobody,
            elsewhere: elsewhere("initech", "Initech"),
          }),
        }),
      },
    )
    const organization = { organizationId: "globex", name: "Globex" }
    expect(await gateway.candidates()).toEqual({
      people: [{ id: "noor", name: "Noor", you: false, organization }],
      teams: [{ id: "legal", name: "Legal", organization }],
      complete: true,
    })
  })

  it("lists the linked organization's people and teams after the gateway's own, each with where it is", async () => {
    const own: SharesGetCandidatesResult = {
      people: [{ principalId: "owner", displayName: "Owner", you: true }],
      teams: [{ id: "root", name: "Home", people: 1 }],
      complete: true,
    }
    const answers: Answers = { "shares.getCandidates": () => own }
    const theirs = vi.fn(async () => ({
      people: [{ principalId: "kai", displayName: "Kai", you: false }],
      teams: [{ id: "design", name: "Design", people: 3 }],
      complete: false,
    }))
    const acme = { organizationId: "acme", name: "Acme" }
    const { gateway, asked } = sharing(answers, {
      linked: async () => ({ ...acme, candidates: theirs }),
    })
    const read = await gateway.candidates("k")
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
    expect(asked).toEqual([{ method: "shares.getCandidates", params: { query: "k" } }])
    const away = async (): Promise<never> => {
      throw new Error("organization away")
    }
    for (const linked of [away, async () => ({ ...acme, candidates: away })]) {
      const alone = sharing(answers, { linked })
      expect((await alone.gateway.candidates()).people.map((each) => each.id)).toEqual([
        "owner",
      ])
      expect(alone.asked).toEqual([{ method: "shares.getCandidates", params: {} }])
    }
  })

  it("shares with an organization's person by naming the organization", async () => {
    const subject = { ...kai, organizationId: "acme" }
    const { gateway, asked } = sharing({
      "shares.set": ({ requestId }) => ({ requestId, applied: true, revision: 1 }),
      "shares.list": () => ({ items: [view({ subject })], serverNowMs: 1 }),
    })
    await gateway.change({ work, subject, access: "read" })
    expect(asked[0]?.params).toMatchObject({ subject })
    expect((await gateway.list(work)).shares[0]?.subject).toEqual(subject)
  })
})
