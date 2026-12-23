import type { AgentsListResult } from "@nessa/client/internal"
import { describe, expect, it, vi } from "vitest"
import { answeringClient, losing, refusing, type Answers } from "@nessa/client/testing"
import {
  channelRules as publishedRules,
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

const main = "00000000-0000-4000-8000-0000000000aa"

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

function over(answers: Answers, agents = unread) {
  const { calls, asked } = answeringClient(answers)
  return { source: channelGateway({ connected: async () => calls, agents }), asked }
}

describe("making a channel on the gateway", () => {
  it("AGENTSEL-011: answers a channel on a model the gateway does not list on another model its agent runs", async () => {
    const { source } = over(
      { "channel.create": () => ({ channel: { ...made, model: "gpt-7-unreleased" } }) },
      codexLists("gpt-5.6-luna"),
    )
    const channel = await source.create({ ...emptyDraft(model), name: "x" }, "r")
    expect(channel.defaults?.model).toEqual({
      provider: "openai",
      modelId: "gpt-5.6-luna",
    })
  })

  it("asks with the draft in the protocol's words and answers the index's channel", async () => {
    const { source, asked } = over(
      { "channel.create": () => ({ channel: made }) },
      codexLists("gpt-5.6-terra"),
    )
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
    expect(asked[0]?.params).toEqual({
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
    const { source, asked } = over({
      "channel.create": () => ({
        channel: { ...made, folderMade: false, folder: "/repo" },
      }),
    })
    const channel = await source.create(
      { ...emptyDraft(model), name: "x", folder: "/repo" },
      "r",
    )
    expect(channel.defaults?.model).toEqual(model)
    expect(asked[0]?.params).toEqual({
      requestId: "r",
      name: "x",
      folder: "/repo",
      agent: "codex",
      model: "gpt-5.6-terra",
      approvalMode: "ask",
    })
  })

  it("names a GitHub repository the issues come from, and says its refusals at that step", async () => {
    const { source, asked } = over({ "channel.create": () => ({ channel: made }) })
    expect(source.issueSources).toBe(true)
    await source.create(
      { ...emptyDraft(model), name: "x", issues: { kind: "github", repository: "o/r" } },
      "r",
    )
    expect(asked[0]?.params).toMatchObject({
      issues: { kind: "github", repository: "o/r" },
    })
    const { source: refused } = over({
      "channel.create": () => {
        throw refusing("channel_issues_source_not_found")
      },
    })
    await expect(
      refused.create({ ...emptyDraft(model), name: "x" }, "r"),
    ).rejects.toEqual(new ChannelCreationError("issues-source-not-found"))
  })

  it("says each refusal by kind, and anything else as unavailable", async () => {
    const failing = (error: Error) =>
      over({
        "channel.create": () => {
          throw error
        },
      }).source.create({ ...emptyDraft(model), name: "x" }, "r")
    await expect(failing(refusing("channel_folder_refused"))).rejects.toEqual(
      new ChannelCreationError("folder-refused"),
    )
    const error = vi.spyOn(console, "error").mockImplementation(() => {})
    await expect(failing(losing())).rejects.toEqual(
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
    const { source, asked } = over({
      "channel.setCoordinator": ({ on }) => ({
        channel: { ...made, coordinatorConversationId: main, coordinatorOn: on },
      }),
    })
    const off = await source.setCoordinator?.(made.channelId, false, "req-off")
    expect(asked[0]?.params).toEqual({
      requestId: "req-off",
      channelId: made.channelId,
      on: false,
    })
    expect(off?.coordinatorOn).toBe(false)
    expect(off?.coordinatorConversationId).toBe(main)
    const on = await source.setCoordinator?.(made.channelId, true, "req-on")
    expect(on?.coordinatorOn).toBe(true)
    expect(on?.coordinatorConversationId).toBe(main)
  })

  it("switches the default channel's coordinator by its gateway id", async () => {
    const conversations: WireChannel = {
      channelId: "default",
      owner: made.owner,
      notes: "",
      name: "Conversations",
      folder: "/work",
      folderMade: false,
      agent: null,
      model: null,
      approvalMode: "ask",
      coordinatorConversationId: main,
      coordinatorOn: false,
      place: { version: 0, homeBox: null, twins: [] },
      twinOf: null,
      createdAtMs: 0,
    }
    const { source, asked } = over({
      "channel.setCoordinator": () => ({ channel: conversations }),
    })
    const off = await source.setCoordinator?.(gatewayChannel.id, false, "r")
    expect(asked[0]?.params).toEqual({
      requestId: "r",
      channelId: "default",
      on: false,
    })
    // Read back as the index's Conversations, with its coordinator kept.
    expect(off).toMatchObject({
      id: gatewayChannel.id,
      name: "Conversations",
      folder: "/work",
      coordinatorConversationId: main,
      coordinatorOn: false,
      place: { version: 0, homeBox: null, twins: [] },
    })
  })

  it("copies a project's folder piece by piece, and shows its icon", async () => {
    const digest = `sha256:${"d".repeat(64)}`
    const piece = Uint8Array.of(0, 1, 254, 255)
    const data = btoa(String.fromCharCode(...piece))
    const { source, asked } = over({
      "channel.folderPack": () => ({ pack: { size: 4, digest, history: true } }),
      "channel.folderRead": () => ({ data }),
      "channel.folderSeed": () => ({ received: 4, seeded: true }),
      "channel.icon": () => ({ icon: { mediaType: "image/png", data } }),
    })
    expect(await source.packFolder?.(made.channelId, "p")).toEqual({ size: 4, digest })
    expect(await source.readPack?.(made.channelId, digest, 0)).toEqual(piece)
    expect(
      await source.seedFolder?.(
        made.channelId,
        { digest, size: 4, offset: 0, data: piece },
        "s",
      ),
    ).toEqual({ received: 4, seeded: true })
    expect(await source.readIcon?.(made.channelId)).toBe(`data:image/png;base64,${data}`)
    expect(asked.map(({ params }) => params)).toEqual([
      { requestId: "p", channelId: made.channelId },
      { channelId: made.channelId, digest, offset: 0 },
      {
        requestId: "s",
        channelId: made.channelId,
        digest,
        size: 4,
        offset: 0,
        data,
      },
      { channelId: made.channelId },
    ])
  })

  it("names the owner a project goes to, and who that is", async () => {
    const owner = { kind: "group", id: "g1" } as const
    const { source, asked } = over({
      "owner.choices": () => ({
        revision: 1,
        owners: [{ owner, name: "Design", people: 3 }],
      }),
      "owner.transfer": () => {
        throw refusing("owner_required")
      },
    })
    expect(await source.ownerChoices?.(gatewayChannel.id)).toEqual([
      { owner, name: "Design", people: 3 },
    ])
    await expect(source.transferOwner?.(made.channelId, owner, "t")).rejects.toEqual(
      new ChannelCreationError("forbidden"),
    )
    expect(asked.at(-1)?.params).toEqual({
      requestId: "t",
      channelId: made.channelId,
      to: owner,
    })
  })
})
