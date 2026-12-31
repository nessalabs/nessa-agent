import type { AgentsListResult } from "@nessa/client/internal"
import { describe, expect, it, vi } from "vitest"
import { answeringClient, losing, refusing, type Answers } from "@nessa/client/testing"
import {
  channelRules as publishedRules,
  type Project as WireChannel,
} from "@nessa/client/internal"
import { ChannelCreationError } from "../../application/ports"
import { channelRules, emptyDraft } from "../../model/channel-draft"
import { channelGateway } from "./channel-gateway"
import { gatewayChannel } from "./gateway-views"

const model = { provider: "openai", modelId: "gpt-5.6-terra" }

const made: WireChannel = {
  projectId: "ch_abcdefgh27",
  owner: { kind: "person", id: "person" },
  name: "design-review",
  folder: "/Users/me/.nessa/channels/ch_abcdefgh27",
  folderMade: true,
  agent: "codex",
  model: "gpt-5.6-terra",
  approvalMode: "auto",
  notes: "",
  ownBranches: true,
  coordinatorSessionId: null,
  coordinatorOn: false,
  place: { revision: 0, homeBox: null, twins: [] },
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
  startLevels: [],
  fastMode: false,
  approvalModes: [],
})

const codexLists =
  (...modelIds: string[]) =>
  async (): Promise<AgentsListResult> => ({
    items: [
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
      { "projects.create": () => ({ project: { ...made, model: "gpt-7-unreleased" } }) },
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
      { "projects.create": () => ({ project: made }) },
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
      "projects.create": () => ({
        project: { ...made, folderMade: false, folder: "/repo" },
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
    const { source, asked } = over({ "projects.create": () => ({ project: made }) })
    expect(source.issueSources).toBe(true)
    await source.create(
      { ...emptyDraft(model), name: "x", issues: { kind: "github", repository: "o/r" } },
      "r",
    )
    expect(asked[0]?.params).toMatchObject({
      issues: { kind: "github", repository: "o/r" },
    })
    const { source: refused } = over({
      "projects.create": () => {
        throw refusing("project_issues_source_not_found")
      },
    })
    await expect(
      refused.create({ ...emptyDraft(model), name: "x" }, "r"),
    ).rejects.toEqual(new ChannelCreationError("issues-source-not-found"))
  })

  it("says each refusal by kind, and anything else as unavailable", async () => {
    const failing = (error: Error) =>
      over({
        "projects.create": () => {
          throw error
        },
      }).source.create({ ...emptyDraft(model), name: "x" }, "r")
    await expect(failing(refusing("project_folder_refused"))).rejects.toEqual(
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

  it("[WHODOES-009|component|the-window-reads-and-saves] reads and saves who does what", async () => {
    const claude = { agent: "claude", model: "claude-opus-5-6", effort: "medium" }
    const steps = (picked?: typeof claude) => ({
      projectId: made.projectId,
      steps: (["planning", "plan_review", "work", "work_review", "docs"] as const).map(
        (step) =>
          step === "docs"
            ? { step }
            : {
                step,
                suggested: { agent: "codex", model: "gpt-6.2-sol" },
                ...(picked && step === "work" ? { picked } : {}),
                used:
                  picked && step === "work"
                    ? picked
                    : { agent: "codex", model: "gpt-6.2-sol" },
              },
      ),
    })
    const { source, asked } = over({
      "stepAgents.get": () => steps(),
      "stepAgents.set": ({ pick }) => steps(pick as typeof claude | undefined),
    })
    const gpt = { model: { provider: "openai", modelId: "gpt-6.2-sol" } }
    const opus = {
      model: { provider: "anthropic", modelId: "claude-opus-5-6" },
      level: "medium",
    }
    const read = await source.stepAgents?.(made.projectId)
    expect(read?.map(({ step }) => step)).toEqual([
      "planning",
      "plan_review",
      "work",
      "work_review",
      "docs",
    ])
    expect(read?.[2]).toEqual({ step: "work", suggested: gpt, used: gpt })
    expect(read?.[4]).toEqual({ step: "docs" })
    const saved = await source.setStepAgents?.(
      made.projectId,
      { steps: ["work"], pick: opus },
      "req-pick",
    )
    expect(asked[1]?.params).toEqual({
      requestId: "req-pick",
      projectId: made.projectId,
      steps: ["work"],
      pick: claude,
    })
    expect(saved?.[2]).toEqual({ step: "work", suggested: gpt, picked: opus, used: opus })
    await source.setStepAgents?.(made.projectId, { steps: ["work"] }, "req-back")
    expect(asked[2]?.params).toEqual({
      requestId: "req-back",
      projectId: made.projectId,
      steps: ["work"],
    })
  })

  it("copies a project's folder piece by piece, and shows its icon", async () => {
    const digest = `sha256:${"d".repeat(64)}`
    const piece = Uint8Array.of(0, 1, 254, 255)
    const data = btoa(String.fromCharCode(...piece))
    const { source, asked } = over({
      "projects.packFolder": () => ({ pack: { size: 4, digest, history: true } }),
      "projects.readFolderPack": () => ({ data }),
      "projects.writeFolderPack": () => ({ received: 4, seeded: true }),
      "projects.getIcon": () => ({ icon: { mediaType: "image/png", data } }),
    })
    expect(await source.packFolder?.(made.projectId, "p")).toEqual({ size: 4, digest })
    expect(await source.readPack?.(made.projectId, digest, 0)).toEqual(piece)
    expect(
      await source.seedFolder?.(
        made.projectId,
        { digest, size: 4, offset: 0, data: piece },
        "s",
      ),
    ).toEqual({ received: 4, seeded: true })
    expect(await source.readIcon?.(made.projectId)).toBe(`data:image/png;base64,${data}`)
    expect(asked.map(({ params }) => params)).toEqual([
      { requestId: "p", projectId: made.projectId },
      { projectId: made.projectId, digest, offset: 0 },
      {
        requestId: "s",
        projectId: made.projectId,
        digest,
        size: 4,
        offset: 0,
        data,
      },
      { projectId: made.projectId },
    ])
  })

  it("[BASECHOICE-001|unit|branches-read] reads a project's branches, and no repository has none", async () => {
    const items = ["main", "older"]
    const { source } = over({
      "projects.listBranches": () => ({ items, current: "main", truncated: true }),
    })
    expect(await source.branches?.(made.projectId)).toEqual({
      items,
      current: "main",
      whole: false,
    })
    const none = over({
      "projects.listBranches": () => {
        throw refusing("not_a_repository")
      },
    })
    expect(await none.source.branches?.(made.projectId)).toBeNull()
  })

  it("names the owner a project goes to, and who that is", async () => {
    const owner = { kind: "group", id: "g1" } as const
    const { source, asked } = over({
      "owners.list": () => ({
        revision: 1,
        items: [{ owner, name: "Design", people: 3 }],
      }),
      "owners.set": () => {
        throw refusing("owner_required")
      },
    })
    expect(await source.ownerChoices?.(gatewayChannel.id)).toEqual([
      { owner, name: "Design", people: 3 },
    ])
    await expect(source.transferOwner?.(made.projectId, owner, "t")).rejects.toEqual(
      new ChannelCreationError("not_allowed"),
    )
    expect(asked.at(-1)?.params).toEqual({
      requestId: "t",
      projectId: made.projectId,
      to: owner,
    })
  })
})
