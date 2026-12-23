import { describe, expect, it } from "vitest"
import { NessaRpcError } from "../ports/rpc-error.js"
import { createTeamApi, teamRefusal } from "./team-api.js"

function recording(reply: object) {
  const asked: unknown[] = []
  let next = 0
  const api = createTeamApi(
    {
      request: async (method: string, params: { requestId?: string }) => {
        asked.push([method, params])
        return params.requestId === undefined
          ? reply
          : { ...reply, requestId: params.requestId }
      },
    } as never,
    () => `request-${++next}`,
  )
  return { api, asked }
}

const profileChange = {
  requestId: "request-1",
  applied: true,
  revision: 2,
  profileId: "pf_aaaaaaaaaa",
}

describe("team profiles and connectors", () => {
  it("lists profiles, for one owner when named", async () => {
    const list = { revision: 1, profiles: [] }
    const { api, asked } = recording(list)
    expect(await api.profiles()).toEqual(list)
    await api.profiles("group-1")
    expect(asked).toEqual([
      ["profile.list", {}],
      ["profile.list", { ownerId: "group-1" }],
    ])
  })

  it("lists the profiles one chat, or a new chat in one channel, may run on", async () => {
    const list = { revision: 1, profiles: [], conversationProfileId: "pf_aaaaaaaaaa" }
    const { api, asked } = recording(list)
    expect(
      await api.profilesFor({ conversationId: "00000000-0000-4000-8000-000000000001" }),
    ).toEqual(list)
    await api.profilesFor({ channelId: "ch_aaaaaaaaaa" })
    expect(asked).toEqual([
      ["profile.list", { conversationId: "00000000-0000-4000-8000-000000000001" }],
      ["profile.list", { channelId: "ch_aaaaaaaaaa" }],
    ])
  })

  it("sends each profile change with a fresh request id and the revision read", async () => {
    const { api, asked } = recording(profileChange)
    await api.saveProfile(1, {
      ownerId: "group-1",
      name: "Reviewers",
      agent: "claude",
      model: "claude-model",
    })
    await api.attachConnector(2, "pf_aaaaaaaaaa", "cn_aaaaaaaaaa")
    await api.detachConnector(3, "pf_aaaaaaaaaa", "cn_aaaaaaaaaa")
    await api.removeProfile(4, "pf_aaaaaaaaaa")
    expect(asked).toEqual([
      [
        "profile.save",
        {
          requestId: "request-1",
          revision: 1,
          ownerId: "group-1",
          name: "Reviewers",
          agent: "claude",
          model: "claude-model",
        },
      ],
      [
        "profile.attachConnector",
        {
          requestId: "request-2",
          revision: 2,
          profileId: "pf_aaaaaaaaaa",
          connectorId: "cn_aaaaaaaaaa",
        },
      ],
      [
        "profile.detachConnector",
        {
          requestId: "request-3",
          revision: 3,
          profileId: "pf_aaaaaaaaaa",
          connectorId: "cn_aaaaaaaaaa",
        },
      ],
      [
        "profile.remove",
        { requestId: "request-4", revision: 4, profileId: "pf_aaaaaaaaaa" },
      ],
    ])
  })

  it("creates and removes connectors and binds a conversation", async () => {
    const { api, asked } = recording({
      requestId: "request-1",
      applied: true,
      revision: 1,
      connectorId: "cn_aaaaaaaaaa",
    })
    await api.createConnector(0, {
      ownerId: "group-1",
      kind: "remote_mcp",
      name: "Docs",
      url: "https://mcp.example.com/",
    })
    await api.removeConnector(1, "cn_aaaaaaaaaa")
    expect(asked).toEqual([
      [
        "connector.create",
        {
          requestId: "request-1",
          revision: 0,
          ownerId: "group-1",
          kind: "remote_mcp",
          name: "Docs",
          url: "https://mcp.example.com/",
        },
      ],
      [
        "connector.remove",
        { requestId: "request-2", revision: 1, connectorId: "cn_aaaaaaaaaa" },
      ],
    ])
    const bound = recording({ requestId: "request-1", applied: true })
    await bound.api.setProfile("conversation-1", "pf_aaaaaaaaaa")
    expect(bound.asked).toEqual([
      [
        "conversation.setProfile",
        {
          conversationId: "conversation-1",
          requestId: "request-1",
          profileId: "pf_aaaaaaaaaa",
        },
      ],
    ])
  })

  it("sends an implicit binding with the supplied request ID", async () => {
    const { api, asked } = recording({ requestId: "implicit", applied: false })
    await expect(
      api.setProfile("conversation-1", "pf_aaaaaaaaaa", {
        requestId: "implicit",
        ifUnbound: true,
      }),
    ).resolves.toEqual({ requestId: "implicit", applied: false })
    expect(asked).toEqual([
      [
        "conversation.setProfile",
        {
          conversationId: "conversation-1",
          profileId: "pf_aaaaaaaaaa",
          requestId: "implicit",
          ifUnbound: true,
        },
      ],
    ])
  })

  it("rejects an answer that is not the declared shape", async () => {
    const { api } = recording({ revision: 8 })
    await expect(api.removeProfile(1, "pf_aaaaaaaaaa")).rejects.toThrow()
  })

  it("names a known refusal and nothing else", () => {
    expect(teamRefusal(new NessaRpcError("profile_in_use", "in use"))).toBe(
      "profile_in_use",
    )
    expect(teamRefusal(new NessaRpcError("connector_in_use", "in use"))).toBe(
      "connector_in_use",
    )
    expect(teamRefusal(new NessaRpcError("bogus", "bogus"))).toBeUndefined()
    expect(teamRefusal(new Error("profile_in_use"))).toBeUndefined()
  })
})
