import type { PersonInvitesResult } from "@nessa/client/internal"
import { answeringClient, refusing, type Answers } from "@nessa/client/testing"
import { describe, expect, it } from "vitest"
import { teamsGateway } from "./teams-gateway"

type PersonInvite = PersonInvitesResult["invites"][number]

const invite = (at: number): PersonInvite => ({
  inviteId: `inv_${at}`,
  email: `p${at}@nessa.dev`,
  role: at % 2 ? "admin" : "member",
  invitedAt: 10,
  ...(at % 2 ? {} : { expiresAt: 500 + at, displayName: `P ${at}` }),
})

function over(answers: Answers) {
  const { calls, asked } = answeringClient(answers)
  let ids = 0
  const gateway = teamsGateway({
    connected: async () => calls,
    newId: () => `req-${++ids}`,
  })
  return {
    gateway,
    sent: (method: string) =>
      asked.filter((each) => each.method === method).map(({ params }) => params),
  }
}

describe("[IDP-012|test|the-gateway-read-pages-until-the-end] invites as Settings reads them", () => {
  it("asks for no invites where admins do not manage people", async () => {
    const provider = over({
      "person.membership": () => ({ source: "feed", managed: false }),
    })
    expect(await provider.gateway.invited()).toEqual({
      managed: false,
      reason: "provider",
    })
    const local = over({ "person.membership": () => ({ managed: false }) })
    expect(await local.gateway.invited()).toEqual({ managed: false, reason: "local" })
    expect(provider.sent("person.invites")).toEqual([])
    expect(local.sent("person.invites")).toEqual([])
  })

  it("reads one cursor page at a time and says who keeps the invites", async () => {
    const roster = over({
      "person.membership": () => ({ source: "roster", managed: true }),
      "person.invites": ({ after }) =>
        after === undefined
          ? { invites: [invite(0), invite(1)], next: "inv_1" }
          : { invites: [invite(2)] },
    })
    expect(await roster.gateway.invited()).toEqual({
      managed: true,
      keeper: "gateway",
      whole: false,
      next: "inv_1",
      invites: [
        {
          id: "inv_0",
          email: "p0@nessa.dev",
          role: "member",
          name: "P 0",
          expiresAt: 500,
        },
        { id: "inv_1", email: "p1@nessa.dev", role: "admin" },
      ],
    })
    expect(await roster.gateway.invited("inv_1")).toEqual({
      managed: true,
      keeper: "gateway",
      whole: true,
      invites: [
        {
          id: "inv_2",
          email: "p2@nessa.dev",
          role: "member",
          name: "P 2",
          expiresAt: 502,
        },
      ],
    })
    expect(roster.sent("person.invites")).toEqual([{}, { after: "inv_1" }])
    const listing = over({
      "person.membership": () => ({ source: "listing", managed: true }),
      "person.invites": () => ({ invites: [] }),
    })
    expect(await listing.gateway.invited()).toMatchObject({
      keeper: "provider",
      whole: true,
    })
  })

  it("sends an invite and a withdrawal as the page worded them", async () => {
    const { gateway, sent } = over({
      "person.invite": () => ({ inviteId: "inv_9" }),
      "person.withdrawInvite": () => ({}),
    })
    await gateway.sendInvite({
      kind: "invite",
      invite: { email: "a@b.dev", role: "admin", name: "A" },
    })
    await gateway.sendInvite({
      kind: "invite",
      invite: { email: "c@b.dev", role: "member" },
    })
    await gateway.sendInvite({ kind: "withdraw", id: "inv_9" })
    expect(sent("person.invite")).toEqual([
      { email: "a@b.dev", role: "admin", displayName: "A" },
      { email: "c@b.dev", role: "member" },
    ])
    expect(sent("person.withdrawInvite")).toEqual([{ inviteId: "inv_9" }])
  })
})

describe("teams as Settings reads and changes them", () => {
  it("marks the caller among a team's people, and shows them all when nobody says who that is", async () => {
    const members = {
      groupId: "design",
      revision: 4,
      members: [
        { principalId: "mira", membershipId: "m1", displayName: "Mira" },
        { principalId: "noor", membershipId: "m2" },
      ],
    }
    const known = over({
      "group.members": () => members,
      "owner.people": () => ({
        people: [{ principalId: "mira", you: true }],
        complete: true,
      }),
    })
    const read = await known.gateway.people("design")
    expect(read.map(({ principalId, you }) => [principalId, you])).toEqual([
      ["mira", true],
      ["noor", undefined],
    ])
    expect(known.sent("owner.people")).toEqual([
      { owner: { kind: "group", id: "design" } },
    ])
    const unknown = over({
      "group.members": () => members,
      "owner.people": () => {
        throw refusing("forbidden")
      },
    })
    expect(await unknown.gateway.people("design")).toHaveLength(2)
  })

  it("names the revision, the team and the person in each change", async () => {
    let revision = 7
    const changed = ({ groupId }: { groupId: string }) => ({
      groupId,
      revision: ++revision,
    })
    const { gateway, sent } = over({
      "group.create": () => ({ groupId: "new", revision: 8 }),
      "group.rename": changed,
      "group.move": changed,
      "group.delete": changed,
      "group.addMember": changed,
      "group.removeMember": changed,
    })
    expect(await gateway.create(7, "org", "Design")).toEqual({ id: "new", revision: 8 })
    expect(sent("group.create")).toEqual([
      { revision: 7, parentId: "org", name: "Design" },
    ])
    expect(await gateway.change(7, "design", { kind: "rename", name: "Studio" })).toBe(8)
    expect(sent("group.rename")).toEqual([
      { revision: 7, groupId: "design", name: "Studio" },
    ])
    expect(await gateway.change(8, "design", { kind: "move", parentId: "org" })).toBe(9)
    expect(sent("group.move")).toEqual([
      { revision: 8, groupId: "design", parentId: "org" },
    ])
    expect(await gateway.change(9, "design", { kind: "delete" })).toBe(10)
    expect(sent("group.delete")).toEqual([{ revision: 9, groupId: "design" }])
  })
})

describe("[MACC-006|test|no-key-says-where-to-add-one] model keys as Settings reads and changes them", () => {
  const keysGateway = () =>
    over({
      "modelAccount.get": ({ groupId }) => ({
        groupId,
        revision: 7,
        keys: groupId === "org" ? ["anthropic"] : ["openai"],
        fallsBackToOrganization: groupId !== "org",
      }),
      "modelAccount.setKey": ({ requestId }) => ({
        requestId,
        applied: true,
        revision: 8,
      }),
      "modelAccount.clearKey": ({ requestId }) => ({
        requestId,
        applied: true,
        revision: 9,
      }),
    })

  it("reads one account and passes on the gateway's own fallback", async () => {
    const { gateway, sent } = keysGateway()
    expect(await gateway.modelKeys("design")).toEqual({
      revision: 7,
      keys: ["openai"],
      fallsBackToOrganization: true,
    })
    expect(sent("modelAccount.get")).toEqual([{ groupId: "design" }])
  })

  it("sends each change at the revision given, under a request id of its own, and answers the saved revision", async () => {
    const { gateway, sent } = keysGateway()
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
    expect(sent("modelAccount.setKey")).toEqual([
      {
        requestId: "req-1",
        revision: 7,
        groupId: "design",
        provider: "openai",
        apiKey: "sk-one",
      },
    ])
    expect(sent("modelAccount.clearKey")).toEqual([
      { requestId: "req-2", revision: 8, groupId: "design", provider: "openai" },
    ])
  })
})
