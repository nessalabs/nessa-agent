import { describe, expect, it } from "vitest"
import { NessaRpcError } from "../application/rpc-error.js"
import { createPeopleApi, personRefusal } from "./people-api.js"

describe("people", () => {
  it("renames a person at the revision it was read from", async () => {
    const asked: unknown[] = []
    const api = createPeopleApi({
      request: async (method: string, params: unknown) => {
        asked.push([method, params])
        return { revision: 9 }
      },
    } as never)
    expect(await api.rename(8, "person-1", "Ada Lovelace")).toEqual({ revision: 9 })
    expect(asked).toEqual([
      [
        "person.rename",
        { revision: 8, principalId: "person-1", displayName: "Ada Lovelace" },
      ],
    ])
  })

  it("asks who decides membership and manages the roster's invites and people", async () => {
    const asked: unknown[] = []
    const answers: Record<string, unknown> = {
      "person.membership": { source: "roster" },
      "person.invite": { inviteId: "inv_1" },
      "person.invites": {
        invites: [
          {
            inviteId: "inv_1",
            email: "grace@example.com",
            role: "member",
            invitedAt: 100,
            expiresAt: 200,
          },
        ],
      },
    }
    const api = createPeopleApi({
      request: async (method: string, params: unknown) => {
        asked.push([method, params])
        return answers[method] ?? {}
      },
    } as never)
    expect(await api.membership()).toEqual({ source: "roster" })
    expect(await api.invite("grace@example.com", "member")).toEqual({ inviteId: "inv_1" })
    expect(await api.invite("ada@example.com", "admin", "Ada")).toEqual({
      inviteId: "inv_1",
    })
    expect((await api.invites()).invites[0]?.email).toBe("grace@example.com")
    expect((await api.invites("inv_1")).invites).toHaveLength(1)
    expect(await api.withdrawInvite("inv_1")).toBeUndefined()
    expect(await api.remove("person-1")).toBeUndefined()
    expect(await api.restore("person-1", "member")).toBeUndefined()
    expect(await api.setRole("person-1", "admin")).toBeUndefined()
    expect(asked).toEqual([
      ["person.membership", {}],
      ["person.invite", { email: "grace@example.com", role: "member" }],
      ["person.invite", { email: "ada@example.com", role: "admin", displayName: "Ada" }],
      ["person.invites", {}],
      ["person.invites", { after: "inv_1" }],
      ["person.withdrawInvite", { inviteId: "inv_1" }],
      ["person.remove", { principalId: "person-1" }],
      ["person.restore", { principalId: "person-1", role: "member" }],
      ["person.setRole", { principalId: "person-1", role: "admin" }],
    ])
  })

  it("names the refusals this build knows", () => {
    expect(
      personRefusal(
        new NessaRpcError("membership_managed_by_provider", "at the provider"),
      ),
    ).toBe("membership_managed_by_provider")
    expect(personRefusal(new NessaRpcError("invite_not_found", "gone"))).toBe(
      "invite_not_found",
    )
    expect(personRefusal(new NessaRpcError("person_standing_conflict", "no"))).toBe(
      "person_standing_conflict",
    )
    expect(personRefusal(new NessaRpcError("revision_conflict", "moved"))).toBe(
      "revision_conflict",
    )
    expect(personRefusal(new NessaRpcError("something_else", "no"))).toBeUndefined()
    expect(personRefusal(new Error("no"))).toBeUndefined()
  })
})
