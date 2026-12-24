// @vitest-environment jsdom
import { describe, expect, it } from "vitest"
import { NessaRpcError } from "@nessa/client/internal"
import { fakeGateway, row, view } from "./fake-gateway"
import { fixtureListing } from "../in-memory/fixture-catalog"
import { testStore } from "../../testing"
import {
  followWorkspace,
  loadWorkspace,
  pickProfile,
  readChatProfiles,
  resendMessage,
  sendMessage,
} from "../store/commands"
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
      boundSessions: 0,
    },
    {
      profileId: "pf_two",
      ownerId: "g_team",
      name: "Builder",
      agent: "codex",
      model: "gpt-5",
      approvalMode: "ask",
      connectorIds: [],
      boundSessions: 2,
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
  start: { projectId: team, title: "Hello" },
}

describe("team chat profiles", () => {
  it.each([false, true])(
    "sends once on a different profile in an existing chat, lost bind answer %s",
    async (lost) => {
      const { gateway, source } = ready()
      gateway.agentsCatalog = fixtureListing
      const { projectId: channelId } = await gateway.createChannel({
        requestId: "team",
        name: "team",
        owner: { kind: "group", id: "g_team" },
        agent: "claude",
        model: first.model.modelId,
      })
      gateway.rows.set(chat, { ...row(chat), projectId: channelId })
      gateway.views.set(chat, view(chat, { model: first.model.modelId }))
      gateway.profileBindings.set(chat, "pf_one")
      const store = testStore(source)
      store.dispatch(followWorkspace())
      await store.dispatch(loadWorkspace())
      await source.transcript(chat)
      await store.dispatch(readChatProfiles(chat))
      store.dispatch(pickProfile({ sessionId: chat, profileId: "pf_two" }))
      if (lost)
        gateway.once("setProfile", async (normal) => {
          normal()
          throw new Error("lost binding reply")
        })
      const message = { sessionId: chat, messageId: "m", initiator: "person" as const }
      const result = await store.dispatch(sendMessage({ ...message, text: "Build" }))
      if (lost) {
        expect(result).toBe("unknown")
        expect(gateway.count("send")).toBe(0)
        expect(await store.dispatch(resendMessage(message))).toBe("sent")
      } else expect(result).toBe("sent")
      const binds = gateway.calls.filter((call) => call.method === "setProfile")
      expect(binds).toHaveLength(lost ? 2 : 1)
      expect(binds[0].args).toEqual([
        chat,
        "pf_two",
        { requestId: expect.any(String), ifUnbound: false },
      ])
      if (lost) expect(binds[1].args).toEqual(binds[0].args)
      expect(gateway.profileBindings.get(chat)).toBe("pf_two")
      expect(gateway.count("switchAgent")).toBe(0)
      expect(gateway.count("setModel")).toBe(0)
      expect(gateway.count("send")).toBe(1)
      expect(gateway.calls.find((call) => call.method === "send")?.args[4]).toMatchObject(
        {
          expectedSelection: { agent: "codex", model: "gpt-5" },
        },
      )
      source.dispose()
    },
  )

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
      gateway.calls
        .map((call) => call.method)
        .filter((method) => method !== "followView"),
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
