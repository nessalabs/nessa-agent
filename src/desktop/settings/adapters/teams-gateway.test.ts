import { NessaRpcError, type InvitesListResult } from "@nessa/client/internal"
import { answeringClient, refusing, type Answers } from "@nessa/client/testing"
import { describe, expect, it } from "vitest"
import { teamsGateway } from "./teams-gateway"

type PersonInvite = InvitesListResult["items"][number]

const invite = (at: number): PersonInvite => ({
  inviteId: `inv_${at}`,
  email: `p${at}@nessa.dev`,
  role: at % 2 ? "admin" : "member",
  invitedAtSeconds: 10,
  ...(at % 2 ? {} : { expiresAtSeconds: 500 + at, displayName: `P ${at}` }),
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
      "organization.getMembershipSource": () => ({ source: "feed", managed: false }),
    })
    expect(await provider.gateway.invited()).toEqual({
      managed: false,
      reason: "provider",
    })
    const local = over({ "organization.getMembershipSource": () => ({ managed: false }) })
    expect(await local.gateway.invited()).toEqual({ managed: false, reason: "local" })
    expect(provider.sent("invites.list")).toEqual([])
    expect(local.sent("invites.list")).toEqual([])
  })

  it.each([
    [{ managed: false }, "nobody"],
    [{ source: "token" as const, managed: false }, "provider"],
    [{ source: "roster" as const, managed: true }, "gateway"],
  ])("reads who keeps the people from %o as %s", async (answer, membership) => {
    const { gateway } = over({ "organization.getMembershipSource": () => answer })
    expect(await gateway.membership()).toBe(membership)
  })

  it("tells a refusal to say who keeps the people from an answer that never came", async () => {
    const refused = over({
      "organization.getMembershipSource": () => {
        throw new NessaRpcError("not_allowed", "admins only")
      },
    })
    expect(await refused.gateway.membership()).toBe("withheld")

    const lost = teamsGateway({
      connected: async () => {
        throw new Error("closed")
      },
      newId: () => "id",
    })
    await expect(lost.membership()).rejects.toThrow("closed")
  })

  it("reads one cursor page at a time", async () => {
    const roster = over({
      "organization.getMembershipSource": () => ({ source: "roster", managed: true }),
      "invites.list": ({ after }) =>
        after === undefined
          ? { items: [invite(0), invite(1)], next: "inv_1" }
          : { items: [invite(2)] },
    })
    expect(await roster.gateway.invited()).toEqual({
      managed: true,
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
    expect(roster.sent("invites.list")).toEqual([{}, { after: "inv_1" }])
    const listing = over({
      "organization.getMembershipSource": () => ({ source: "listing", managed: true }),
      "invites.list": () => ({ items: [] }),
    })
    expect(await listing.gateway.invited()).toMatchObject({
      whole: true,
    })
  })

  it("sends an invite and a withdrawal as the page worded them", async () => {
    const { gateway, sent } = over({
      "invites.create": () => ({ inviteId: "inv_9" }),
      "invites.revoke": () => ({}),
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
    expect(sent("invites.create")).toEqual([
      { email: "a@b.dev", role: "admin", displayName: "A" },
      { email: "c@b.dev", role: "member" },
    ])
    expect(sent("invites.revoke")).toEqual([{ inviteId: "inv_9" }])
  })
})

describe("teams as Settings reads and changes them", () => {
  it("marks the caller among a team's people, and shows them all when nobody says who that is", async () => {
    const members = {
      groupId: "design",
      revision: 4,
      items: [
        {
          principalId: "mira",
          membershipId: "m1",
          displayName: "Mira",
          role: "admin" as const,
        },
        { principalId: "noor", membershipId: "m2", role: "member" as const },
      ],
    }
    const known = over({
      "groups.listMembers": () => members,
      "owners.listPeople": () => ({
        items: [{ principalId: "mira", you: true }],
        complete: true,
      }),
    })
    const read = await known.gateway.people("design")
    expect(read.map(({ principalId, you, admin }) => [principalId, you, admin])).toEqual([
      ["mira", true, true],
      ["noor", undefined, false],
    ])
    expect(known.sent("owners.listPeople")).toEqual([
      { owner: { kind: "group", id: "design" } },
    ])
    const unknown = over({
      "groups.listMembers": () => members,
      "owners.listPeople": () => {
        throw refusing("not_allowed")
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
      "groups.create": () => ({ groupId: "new", revision: 8 }),
      "groups.rename": changed,
      "groups.move": changed,
      "groups.delete": changed,
      "groups.addMember": changed,
      "groups.removeMember": changed,
    })
    expect(await gateway.create(7, "org", "Design")).toEqual({ id: "new", revision: 8 })
    expect(sent("groups.create")).toEqual([
      { ifRevision: 7, parentId: "org", name: "Design" },
    ])
    expect(await gateway.change(7, "design", { kind: "rename", name: "Studio" })).toBe(8)
    expect(sent("groups.rename")).toEqual([
      { ifRevision: 7, groupId: "design", name: "Studio" },
    ])
    expect(await gateway.change(8, "design", { kind: "move", parentId: "org" })).toBe(9)
    expect(sent("groups.move")).toEqual([
      { ifRevision: 8, groupId: "design", parentId: "org" },
    ])
    expect(await gateway.change(9, "design", { kind: "delete" })).toBe(10)
    expect(sent("groups.delete")).toEqual([{ ifRevision: 9, groupId: "design" }])
  })
})

describe("[MACC-006|test|no-key-says-where-to-add-one] model keys as Settings reads and changes them", () => {
  const keysGateway = () =>
    over({
      "modelKeys.list": ({ groupId }) => ({
        groupId,
        revision: 7,
        items: groupId === "org" ? ["anthropic"] : ["openai"],
        fallsBackToOrganization: groupId !== "org",
      }),
      "modelKeys.set": ({ requestId }) => ({
        requestId,
        applied: true,
        revision: 8,
      }),
      "modelKeys.delete": ({ requestId }) => ({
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
    expect(sent("modelKeys.list")).toEqual([{ groupId: "design" }])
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
    expect(sent("modelKeys.set")).toEqual([
      {
        requestId: "req-1",
        ifRevision: 7,
        groupId: "design",
        provider: "openai",
        apiKey: "sk-one",
      },
    ])
    expect(sent("modelKeys.delete")).toEqual([
      { requestId: "req-2", ifRevision: 8, groupId: "design", provider: "openai" },
    ])
  })
})

describe("[MACC-008|test|the-profile-editor-offers-the-keys-models] a team's profiles as Settings reads them", () => {
  it("offers only the models the gateway names for the team", async () => {
    const { gateway, sent } = over({
      "agentProfiles.list": () => ({
        revision: 4,
        items: [],
        models: [
          { agent: "codex", modelId: "gpt-5.5", displayName: "GPT-5.5" },
          { agent: "claude", modelId: "claude-opus-5", displayName: "Opus 5" },
        ],
      }),
    })
    const read = await gateway.profiles("team")
    expect(sent("agentProfiles.list")).toEqual([{ ownerId: "team" }])
    expect(read.models).toEqual([
      { agent: "codex", modelId: "gpt-5.5", displayName: "GPT-5.5" },
      { agent: "claude", modelId: "claude-opus-5", displayName: "Opus 5" },
    ])
  })
})
