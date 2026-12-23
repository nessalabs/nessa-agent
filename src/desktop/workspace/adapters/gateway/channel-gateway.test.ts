import type { AgentsListResult } from "@nessa/client/internal"
import { describe, expect, it, vi } from "vitest"
import {
  channelRules as publishedRules,
  NessaRpcError,
  type Channel as WireChannel,
} from "@nessa/client/internal"
import { ChannelCreationError } from "../../application/ports"
import { channelRules, emptyDraft } from "../../model/channel-draft"
import { channelGateway } from "./channel-gateway"
import { gatewayChannel } from "./gateway-views"

const model = { provider: "openai", modelId: "gpt-5.6-terra" }

const made: WireChannel = {
  channelId: "ch_abcdefgh27",
  owner: { kind: "person", id: "person" },
  name: "design-review",
  folder: "/Users/me/.nessa/channels/ch_abcdefgh27",
  folderMade: true,
  agent: "codex",
  model: "gpt-5.6-terra",
  approvalMode: "auto",
  notes: "",
  coordinatorConversationId: null,
  coordinatorOn: false,
  place: { version: 0, homeBox: null, twins: [] },
  twinOf: null,
  createdAtMs: 1,
}

const unread = (): Promise<AgentsListResult> => Promise.reject(new Error("unread"))

const runnable = (modelId: string) => ({
  modelId,
  displayName: modelId,
  maxContextWindowTokens: 1,
  reasoning: false,
  imageInput: false,
  effortLevels: [],
  fastMode: false,
  approvalModes: [],
})

const codexLists =
  (...modelIds: string[]) =>
  async (): Promise<AgentsListResult> => ({
    agents: [
      {
        agent: "codex",
        defaultModel: "gpt-5.6-terra",
        models: modelIds.map(runnable),
        launchSource: "default",
      },
    ],
    defaultAgent: "codex",
    nativeHooks: { claude: "off", codex: "off" },
    catalog: { revision: 1, source: "baseline", overrideState: "none" },
    snapshotId: 1,
    gatewayEpoch: "0123456789abcdef0123456789abcdef",
    launchSources: [],
    runtimes: [],
  })

describe("making a channel on the gateway", () => {
  it("AGENTSEL-011: answers a channel on a model the gateway does not list on another model its agent runs", async () => {
    const create = vi.fn().mockResolvedValue({ ...made, model: "gpt-7-unreleased" })
    const source = channelGateway({
      connected: async () => ({ channels: { create } }),
      agents: codexLists("gpt-5.6-luna"),
    })
    const channel = await source.create({ ...emptyDraft(model), name: "x" }, "r")
    expect(channel.defaults?.model).toEqual({
      provider: "openai",
      modelId: "gpt-5.6-luna",
    })
  })

  it("asks with the draft in the protocol's words and answers the index's channel", async () => {
    const create = vi.fn().mockResolvedValue(made)
    const source = channelGateway({
      connected: async () => ({ channels: { create } }),
      agents: codexLists("gpt-5.6-terra"),
    })
    const channel = await source.create(
      {
        ...emptyDraft(model),
        name: "  design-review ",
        access: "auto",
        notes: "Check every export.",
        resources: ["/Users/me/brand-kit"],
      },
      "request-1",
    )
    expect(create).toHaveBeenCalledWith({
      requestId: "request-1",
      name: "design-review",
      agent: "codex",
      model: "gpt-5.6-terra",
      approvalMode: "auto",
      notes: "Check every export.",
      resources: ["/Users/me/brand-kit"],
    })
    expect(channel).toMatchObject({
      id: "ch_abcdefgh27",
      name: "design-review",
      folder: made.folder,
      defaults: { model, access: "auto" },
      agents: [{ agent: "codex", model }],
    })
  })

  it("names a chosen folder, leaves out what was left empty, and keeps the gateway's own model while its listing is unread", async () => {
    const create = vi
      .fn()
      .mockResolvedValue({ ...made, folderMade: false, folder: "/repo" })
    const source = channelGateway({
      connected: async () => ({ channels: { create } }),
      agents: unread,
    })
    const channel = await source.create(
      { ...emptyDraft(model), name: "x", folder: "/repo" },
      "r",
    )
    expect(channel.defaults?.model).toEqual(model)
    expect(create.mock.calls[0]?.[0]).toEqual({
      requestId: "r",
      name: "x",
      folder: "/repo",
      agent: "codex",
      model: "gpt-5.6-terra",
      approvalMode: "ask",
    })
  })

  it("names a GitHub repository the issues come from, and says its refusals at that step", async () => {
    const create = vi.fn().mockResolvedValue({ ...made, folderMade: true })
    const source = channelGateway({
      connected: async () => ({ channels: { create } }),
      agents: unread,
    })
    expect(source.issueSources).toBe(true)
    await source.create(
      { ...emptyDraft(model), name: "x", issues: { kind: "github", repository: "o/r" } },
      "r",
    )
    expect(create.mock.calls[0]?.[0]).toMatchObject({
      issues: { kind: "github", repository: "o/r" },
    })
    const refused = channelGateway({
      agents: unread,
      connected: async () => ({
        channels: {
          create: vi
            .fn()
            .mockRejectedValue(
              new NessaRpcError("channel_issues_source_not_found", "no"),
            ),
        },
      }),
    })
    await expect(
      refused.create({ ...emptyDraft(model), name: "x" }, "r"),
    ).rejects.toEqual(new ChannelCreationError("issues-source-not-found"))
  })

  it("says each refusal by kind, and anything else as unavailable", async () => {
    const refusing = (error: unknown) =>
      channelGateway({
        agents: unread,
        connected: async () => ({
          channels: { create: vi.fn().mockRejectedValue(error) },
        }),
      }).create({ ...emptyDraft(model), name: "x" }, "r")
    await expect(
      refusing(new NessaRpcError("channel_folder_refused", "refused")),
    ).rejects.toEqual(new ChannelCreationError("folder-refused"))
    const error = vi.spyOn(console, "error").mockImplementation(() => {})
    await expect(refusing(new Error("lost"))).rejects.toEqual(
      new ChannelCreationError("unavailable"),
    )
    expect(error).toHaveBeenCalled()
    error.mockRestore()
  })
})

describe("the flow's bounds", () => {
  it("are the ones the client publishes from the protocol", () => {
    const {
      maxChannels: _,
      maxTwins: _t,
      maxTwinGatewayBytes: _g,
      maxCopyBytes: _c,
      copyChunkBytes: _p,
      ...asked
    } = publishedRules
    expect(channelRules).toEqual(asked)
  })

  it("switches a made channel's coordinator and keeps its main chat while off", async () => {
    const setCoordinator = vi
      .fn()
      .mockResolvedValueOnce({
        ...made,
        coordinatorConversationId: "main",
        coordinatorOn: false,
        place: { version: 0, homeBox: null, twins: [] },
        twinOf: null,
      })
      .mockResolvedValueOnce({
        ...made,
        coordinatorConversationId: "main",
        coordinatorOn: true,
        place: { version: 0, homeBox: null, twins: [] },
        twinOf: null,
      })
    const source = channelGateway({
      agents: unread,
      connected: async () => ({ channels: { create: vi.fn(), setCoordinator } }),
    })
    const off = await source.setCoordinator?.(made.channelId, false, "req-off")
    expect(setCoordinator).toHaveBeenCalledWith({
      requestId: "req-off",
      channelId: made.channelId,
      on: false,
    })
    expect(off?.coordinatorOn).toBe(false)
    expect(off?.coordinatorConversationId).toBe("main")
    const on = await source.setCoordinator?.(made.channelId, true, "req-on")
    expect(on?.coordinatorOn).toBe(true)
    expect(on?.coordinatorConversationId).toBe("main")
  })

  it("switches the default channel's coordinator by its gateway id", async () => {
    const setCoordinator = vi.fn().mockResolvedValue({
      channelId: "default",
      name: "Conversations",
      folder: "/work",
      folderMade: false,
      agent: null,
      model: null,
      approvalMode: "ask",
      coordinatorConversationId: "main",
      coordinatorOn: false,
      place: { version: 0, homeBox: null, twins: [] },
      twinOf: null,
      createdAtMs: 0,
    })
    const source = channelGateway({
      agents: unread,
      connected: async () => ({ channels: { create: vi.fn(), setCoordinator } }),
    })
    const off = await source.setCoordinator?.(gatewayChannel.id, false, "r")
    expect(setCoordinator).toHaveBeenCalledWith({
      requestId: "r",
      channelId: "default",
      on: false,
    })
    // Read back as the index's Conversations, with its coordinator kept.
    expect(off).toMatchObject({
      id: gatewayChannel.id,
      name: "Conversations",
      folder: "/work",
      coordinatorConversationId: "main",
      coordinatorOn: false,
      place: { version: 0, homeBox: null, twins: [] },
    })
  })
})
