import { describe, expect, it, vi } from "vitest"
import type { PeopleApi } from "@nessa/client"
import { teamsGateway, type TeamsClient } from "./teams-gateway"

type PersonInvite = Awaited<ReturnType<PeopleApi["invites"]>>["invites"][number]

const invite = (at: number): PersonInvite => ({
  inviteId: `inv_${at}`,
  email: `p${at}@nessa.dev`,
  role: at % 2 ? "admin" : "member",
  invitedAt: 10,
  ...(at % 2 ? {} : { expiresAt: 500 + at, displayName: `P ${at}` }),
})

function gatewayWith(people: Partial<TeamsClient["people"]>) {
  const client = { people } as unknown as TeamsClient
  return teamsGateway({ connected: () => Promise.resolve(client), newId: () => "req-1" })
}

describe("[IDP-012|test|the-gateway-read-pages-until-the-end] invites as Settings reads them", () => {
  it("asks for no invites where admins do not manage people", async () => {
    const invites = vi.fn()
    const gateway = gatewayWith({
      membership: () => Promise.resolve({ source: "feed", managed: false }),
      invites,
    })
    expect(await gateway.invited()).toEqual({ managed: false })
    expect(invites).not.toHaveBeenCalled()
  })

  it("reads every page and says who keeps the invites", async () => {
    const invites = vi.fn((after?: string) =>
      Promise.resolve(
        after === undefined
          ? { invites: [invite(0), invite(1)], next: "inv_1" }
          : { invites: [invite(2)] },
      ),
    )
    const roster = gatewayWith({
      membership: () => Promise.resolve({ source: "roster", managed: true }),
      invites,
    })
    expect(await roster.invited()).toEqual({
      managed: true,
      keeper: "gateway",
      whole: true,
      invites: [
        {
          id: "inv_0",
          email: "p0@nessa.dev",
          role: "member",
          name: "P 0",
          expiresAt: 500,
        },
        { id: "inv_1", email: "p1@nessa.dev", role: "admin" },
        {
          id: "inv_2",
          email: "p2@nessa.dev",
          role: "member",
          name: "P 2",
          expiresAt: 502,
        },
      ],
    })
    expect(invites.mock.calls).toEqual([[undefined], ["inv_1"]])
    const listing = gatewayWith({
      membership: () => Promise.resolve({ source: "listing", managed: true }),
      invites: () => Promise.resolve({ invites: [] }),
    })
    expect(await listing.invited()).toMatchObject({ keeper: "provider", whole: true })
  })

  it("stops after sixteen pages and says the list is cut short", async () => {
    let asked = 0
    const gateway = gatewayWith({
      membership: () => Promise.resolve({ source: "roster", managed: true }),
      invites: () => {
        asked += 1
        return Promise.resolve({ invites: [invite(asked)], next: `inv_${asked}` })
      },
    })
    const read = await gateway.invited()
    expect(asked).toBe(16)
    expect(read).toMatchObject({ managed: true, whole: false })
  })

  it("sends an invite and a withdrawal as the page worded them", async () => {
    const sent = vi.fn(() => Promise.resolve({ inviteId: "inv_9" }))
    const withdrawn = vi.fn(() => Promise.resolve())
    const gateway = gatewayWith({ invite: sent, withdrawInvite: withdrawn })
    await gateway.sendInvite({
      kind: "invite",
      invite: { email: "a@b.dev", role: "admin", name: "A" },
    })
    await gateway.sendInvite({
      kind: "invite",
      invite: { email: "c@b.dev", role: "member" },
    })
    await gateway.sendInvite({ kind: "withdraw", id: "inv_9" })
    expect(sent.mock.calls).toEqual([
      ["a@b.dev", "admin", "A"],
      ["c@b.dev", "member", undefined],
    ])
    expect(withdrawn.mock.calls).toEqual([["inv_9"]])
  })
})

describe("[MACC-006|test|no-key-says-where-to-add-one] model keys as Settings reads and changes them", () => {
  function keysGateway() {
    const get = vi.fn((groupId: string) =>
      Promise.resolve({
        groupId,
        revision: 7,
        keys: groupId === "org" ? ["anthropic" as const] : ["openai" as const],
        fallsBackToOrganization: groupId !== "org",
      }),
    )
    const setKey = vi.fn(() =>
      Promise.resolve({ requestId: "x", applied: true, revision: 8 }),
    )
    const clearKey = vi.fn(() =>
      Promise.resolve({ requestId: "x", applied: true, revision: 9 }),
    )
    let ids = 0
    const client = { modelAccounts: { get, setKey, clearKey } } as unknown as TeamsClient
    const gateway = teamsGateway({
      connected: () => Promise.resolve(client),
      newId: () => `req-${++ids}`,
    })
    return { gateway, get, setKey, clearKey }
  }

  it("reads the organization's keys beside a team's, and only its own for the organization", async () => {
    const { gateway, get } = keysGateway()
    expect(await gateway.modelKeys("design", "org")).toEqual({
      revision: 7,
      keys: ["openai"],
      organizationKeys: ["anthropic"],
    })
    expect(await gateway.modelKeys("org", "org")).toEqual({
      revision: 7,
      keys: ["anthropic"],
    })
    expect(get.mock.calls).toEqual([["design"], ["org"], ["org"]])
  })

  it("reads both accounts again until they are at one revision", async () => {
    const revisions = [7, 8, 8, 8]
    const get = vi.fn((groupId: string) =>
      Promise.resolve({
        groupId,
        revision: revisions.shift() ?? 8,
        keys: [],
        fallsBackToOrganization: false,
      }),
    )
    const client = { modelAccounts: { get } } as unknown as TeamsClient
    const gateway = teamsGateway({
      connected: () => Promise.resolve(client),
      newId: () => "req",
    })
    expect((await gateway.modelKeys("design", "org")).revision).toBe(8)
    expect(get).toHaveBeenCalledTimes(4)
  })

  it("sends each change at the revision given, under a request id of its own, and answers the saved revision", async () => {
    const { gateway, setKey, clearKey } = keysGateway()
    expect(
      await gateway.changeKey(7, "design", {
        kind: "set",
        provider: "openai",
        key: "sk-one",
      }),
    ).toBe(8)
    expect(
      await gateway.changeKey(8, "design", { kind: "clear", provider: "openai" }),
    ).toBe(9)
    expect(setKey.mock.calls).toEqual([["req-1", 7, "design", "openai", "sk-one"]])
    expect(clearKey.mock.calls).toEqual([["req-2", 8, "design", "openai"]])
  })
})
