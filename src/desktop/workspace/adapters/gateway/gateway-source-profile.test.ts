// @vitest-environment jsdom
import { describe, expect, it } from "vitest"
import { NessaRpcError } from "@nessa/client"
import { fakeGateway } from "./fake-gateway"
import { gatewaySource, type GatewayClock } from "./gateway-source"

const clock: GatewayClock = { now: () => 1_000_000, after: () => () => {} }
const timing = { callMs: 5000, workspaceCallMs: 20000, retryMs: 1000 }
const chat = "00000000-0000-4000-8000-0000000000a1"
const team = "ch_aaaaaaaaab"

function ready() {
  const gateway = fakeGateway()
  gateway.profiles.push(
    {
      profileId: "pf_one",
      ownerId: "g_team",
      name: "Reviewer",
      agent: "claude",
      model: "claude-opus-5",
      approvalMode: "ask",
      connectorIds: [],
      boundConversations: 0,
    },
    {
      profileId: "pf_two",
      ownerId: "g_team",
      name: "Builder",
      agent: "codex",
      model: "gpt-5",
      approvalMode: "ask",
      connectorIds: [],
      boundConversations: 2,
    },
  )
  const source = gatewaySource({ connect: async () => gateway.client, clock, timing })
  return { gateway, source }
}

const first = {
  sessionId: chat,
  messageId: "m",
  text: "Hello",
  model: { provider: "anthropic", modelId: "claude-opus-5" },
  initiator: "person" as const,
  start: { channelId: team, title: "Hello" },
}

describe("team chat profiles", () => {
  it("binds the chosen profile between opening the chat and sending its first turn", async () => {
    const { gateway, source } = ready()
    const bound: string[] = []
    gateway.once("send", () => {
      bound.push("sent")
      return Promise.reject(new NessaRpcError("internal", "no"))
    })
    await expect(
      source.send({
        ...first,
        profileId: "pf_two",
        onProfileBindingResult: () => bound.push("bound"),
      }),
    ).rejects.toBeDefined()
    expect(bound).toEqual(["bound", "sent"])
    await source.send({ ...first, profileId: "pf_two" })
    expect(
      gateway.calls.map((call) => call.method).filter((method) => method !== "subscribe"),
    ).toEqual(["create", "setProfile", "send", "create", "setProfile", "send"])
    expect(gateway.calls.find((call) => call.method === "setProfile")?.args).toEqual([
      chat,
      "pf_two",
      expect.objectContaining({ requestId: expect.any(String) }),
    ])
    source.dispose()
  })

  it("sends on the existing binding when the implicit default loses the race", async () => {
    const { gateway, source } = ready()
    gateway.profileBindings.set(chat, "pf_two")
    const replies: (boolean | undefined)[] = []
    await source.send({
      ...first,
      start: undefined,
      profileId: "pf_one",
      profileRequestId: "implicit-profile",
      profileIfUnbound: true,
      onProfileBindingResult: (applied) => replies.push(applied),
    })

    expect(gateway.calls.find((call) => call.method === "setProfile")?.args).toEqual([
      chat,
      "pf_one",
      { requestId: "implicit-profile", ifUnbound: true },
    ])
    expect(replies).toEqual([false])
    expect(gateway.profileBindings.get(chat)).toBe("pf_two")
    expect(gateway.count("send")).toBe(1)
    source.dispose()
  })

  it("sends a chat with no profile without binding one", async () => {
    const { gateway, source } = ready()
    await source.send(first)
    expect(gateway.count("setProfile")).toBe(0)
    source.dispose()
  })

  it("does not send a turn when the bind is refused", async () => {
    const { gateway, source } = ready()
    gateway.once("setProfile", () =>
      Promise.reject(new NessaRpcError("profile_not_usable", "no")),
    )
    const bound: string[] = []
    await expect(
      source.send({
        ...first,
        profileId: "pf_two",
        onProfileBindingResult: () => bound.push("bound"),
      }),
    ).rejects.toBeDefined()
    expect(bound).toEqual([])
    expect(gateway.count("send")).toBe(0)
    source.dispose()
  })

  it("reads a new chat's profiles by its channel and a started one's by the chat", async () => {
    const { gateway, source } = ready()
    gateway.profileBindings.set(chat, "pf_one")
    const fresh = await source.profiles?.(chat, team)
    expect(fresh).toEqual({
      profiles: [
        {
          id: "pf_one",
          name: "Reviewer",
          agent: "claude",
          model: "claude-opus-5",
          access: "ask",
        },
        { id: "pf_two", name: "Builder", agent: "codex", model: "gpt-5", access: "ask" },
      ],
    })
    const started = await source.profiles?.(chat)
    expect(started?.bound).toBe("pf_one")
    expect(
      gateway.calls
        .filter((call) => call.method === "profilesFor")
        .map((call) => call.args),
    ).toEqual([[{ channelId: team }], [{ conversationId: chat }]])
    source.dispose()
  })
})
